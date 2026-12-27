//! Exact, read-only lookup through the Beatport v4 catalog API using the caller's OAuth access.
use super::{BeatportGeneric, COOLDOWN, REQUESTS};
use crate::catalog_lookup::{self, identity, valid_text, Candidate};
use crate::request_policy::{PacedRequest, ProviderRequests};
use anyhow::{ensure, Context, Result};
use reqwest::{blocking::Client, StatusCode};
use serde::Deserialize;
use std::io::{Read, Write};
use std::time::Duration;

const API: &str = "https://api.beatport.com/v4/catalog";
// Fetch track detail for every ID in a complete, small search. Search summaries can omit
// an artist or mix. The detailed catalog recording supplies the credit and release membership.
const MAX_TRACKS: usize = 5;
const MAX_RELEASE_TRACKS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selector {
    Search,
    Track(u64),
    Release(u64),
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    artist: Option<String>,
    title: Option<String>,
    track_id: Option<String>,
    release_id: Option<String>,
    url: Option<String>,
}

fn catalog_id(value: &str) -> Result<u64> {
    ensure!(
        !value.is_empty()
            && !value.starts_with('0')
            && value.bytes().all(|c| c.is_ascii_digit()),
        "Expected a positive decimal Beatport ID"
    );
    value.parse().context("Beatport ID is too large")
}

fn url_selector(value: &str) -> Result<Selector> {
    ensure!(valid_text(value) && !value.contains('\\'), "Invalid Beatport URL");
    let url = reqwest::Url::parse(value).context("Invalid Beatport URL")?;
    ensure!(
        url.scheme() == "https"
            && matches!(url.host_str(), Some("beatport.com" | "www.beatport.com"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none(),
        "Expected an official HTTPS Beatport track or release URL"
    );
    let path = url.path().strip_suffix('/').unwrap_or(url.path());
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["", "track", slug, id] if valid_slug(slug) => Ok(Selector::Track(catalog_id(id)?)),
        ["", "release", slug, id] if valid_slug(slug) => Ok(Selector::Release(catalog_id(id)?)),
        _ => anyhow::bail!("Expected an official Beatport track or release URL"),
    }
}

fn request(input: impl Read) -> Result<(Request, Selector)> {
    let req: Request = serde_json::from_slice(&catalog_lookup::read_limited(input, 8192)?)
        .context("Expected a JSON object with artist/title and at most one Beatport selector")?;
    let selector = match (&req.track_id, &req.release_id, &req.url) {
        (None, None, None) => Selector::Search,
        (Some(id), None, None) => Selector::Track(catalog_id(id)?),
        (None, Some(id), None) => Selector::Release(catalog_id(id)?),
        (None, None, Some(url)) => url_selector(url)?,
        _ => anyhow::bail!("Provide at most one of track_id, release_id or url"),
    };
    ensure!(
        req.artist.as_deref().is_none_or(valid_text)
            && req.title.as_deref().is_none_or(valid_text),
        "artist and title must each contain 1 to 512 UTF-8 bytes without control characters"
    );
    ensure!(
        matches!(selector, Selector::Track(_)) || (req.artist.is_some() && req.title.is_some()),
        "artist and title are required for Beatport search and release lookup"
    );
    Ok((req, selector))
}

#[derive(Deserialize)]
struct TrackId {
    id: u64,
}

#[derive(Deserialize)]
struct Search {
    count: usize,
    page: Option<usize>,
    per_page: Option<usize>,
    next: Option<String>,
    tracks: Vec<TrackId>,
}

#[derive(Deserialize)]
struct Release {
    id: u64,
    label: Option<BeatportGeneric>,
    track_count: Option<usize>,
}

#[derive(Deserialize)]
struct ReleaseTracks {
    count: Option<usize>,
    next: Option<String>,
    results: Vec<TrackId>,
}

#[derive(Deserialize)]
struct Track {
    id: u64,
    name: String,
    mix_name: String,
    artists: Vec<BeatportGeneric>,
    release: Release,
    genre: Option<BeatportGeneric>,
    sub_genre: Option<BeatportGeneric>,
    slug: Option<String>,
}

fn credit(artists: &[BeatportGeneric], wanted: Option<&str>) -> Option<String> {
    let names: Vec<_> = artists.iter().map(|a| a.name.trim()).collect();
    // API credits are ordered artist records. Preserve each complete name and its order.
    [", ", " & "]
        .into_iter()
        .map(|join| names.join(join))
        .find(|name| valid_text(name) && wanted.is_none_or(|wanted| identity(name) == wanted))
}

fn edition(name: &str, mix: &str, wanted: Option<&str>) -> Option<String> {
    let name = name.trim();
    let mix = mix.trim();
    if mix.is_empty() {
        return wanted.is_none_or(|wanted| identity(name) == wanted).then(|| name.to_owned());
    }
    let mix = mix
        .strip_prefix('(')
        .and_then(|m| m.strip_suffix(')'))
        .or_else(|| mix.strip_prefix('[').and_then(|m| m.strip_suffix(']')))
        .unwrap_or(mix)
        .trim();
    if mix.is_empty() {
        return None;
    }
    let suffixes = [
        format!(" ({mix})"),
        format!(" [{mix}]"),
        format!(" - {mix}"),
        format!(" {mix}"),
    ];
    let base = identity(name);
    if suffixes[..3]
        .iter()
        .any(|suffix| base.ends_with(&format!(" {}", identity(suffix))))
    {
        return wanted.is_none_or(|wanted| base == wanted).then(|| name.to_owned());
    }
    suffixes
        .into_iter()
        .map(|suffix| format!("{name}{suffix}"))
        .find(|title| valid_text(title) && wanted.is_none_or(|wanted| identity(title) == wanted))
}

fn tag(value: Option<BeatportGeneric>) -> Option<String> {
    value
        .filter(|v| v.id > 0 && valid_text(&v.name) && v.name.trim().len() <= 128)
        .map(|v| v.name.trim().to_owned())
}

fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 200
        && slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && slug.as_bytes()[0].is_ascii_alphanumeric()
        && slug.as_bytes()[slug.len() - 1].is_ascii_alphanumeric()
}

#[derive(Debug)]
struct CatalogItemNotFound;

impl std::fmt::Display for CatalogItemNotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Beatport returned HTTP 404")
    }
}

impl std::error::Error for CatalogItemNotFound {}

fn optional_item<T>(response: Result<T>) -> Result<Option<T>> {
    match response {
        Ok(item) => Ok(Some(item)),
        Err(error) if error.is::<CatalogItemNotFound>() => Ok(None),
        Err(error) => Err(error),
    }
}

fn track_detail(
    id: u64,
    fetch: &mut impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<Track> {
    let track: Track = serde_json::from_slice(&fetch(&format!("/tracks/{id}/"), &[])?)
        .context("Invalid Beatport track detail")?;
    ensure!(track.id == id, "Beatport returned a different track");
    Ok(track)
}

fn release_detail(
    id: u64,
    fetch: &mut impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<Release> {
    let release: Release = serde_json::from_slice(&fetch(&format!("/releases/{id}/"), &[])?)
        .context("Invalid Beatport release detail")?;
    ensure!(release.id == id, "Beatport returned a different release");
    Ok(release)
}

fn search(
    artist: &str,
    title: &str,
    fetch: &mut impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<Option<Vec<u64>>> {
    let limit = MAX_TRACKS.to_string();
    let params = [
        ("q", title.trim()),
        ("artist_name", artist.trim()),
        ("type", "tracks"),
        ("page", "1"),
        ("per_page", limit.as_str()),
    ];
    let search: Search = serde_json::from_slice(&fetch("/search/", &params)?)
        .context("Invalid Beatport track search")?;
    ensure!(
        search.tracks.len() <= MAX_TRACKS
            && search.count >= search.tracks.len()
            && search.page.is_none_or(|p| p == 1)
            && search.per_page.is_none_or(|n| n > 0 && n >= search.tracks.len()),
        "Inconsistent Beatport track search"
    );
    if search.next.is_some() || search.count > search.tracks.len() {
        return Ok(None);
    }
    let mut ids = Vec::new();
    for hit in search.tracks {
        ensure!(hit.id > 0, "Invalid Beatport search identifier");
        if !ids.contains(&hit.id) {
            ids.push(hit.id);
        }
    }
    Ok(Some(ids))
}

enum IdentityMatch {
    Exact { artist: String, title: String },
    Unverified,
    Different,
}

fn match_identity(track: &Track, artist: Option<&str>, title: Option<&str>) -> Result<IdentityMatch> {
    ensure!(
        valid_text(&track.name) && (track.mix_name.is_empty() || valid_text(&track.mix_name)),
        "Invalid Beatport title or mix"
    );
    let Some(title) = edition(&track.name, &track.mix_name, title) else {
        return Ok(IdentityMatch::Different);
    };
    // A track without usable credits cannot establish uniqueness for this edition.
    if track.artists.is_empty()
        || track.artists.iter().any(|a| {
            a.id <= 0
                || !valid_text(&a.name)
                || matches!(identity(&a.name).as_str(), "various artists" | "unknown artist")
        })
    {
        return Ok(IdentityMatch::Unverified);
    }
    let Some(artist) = credit(&track.artists, artist) else {
        return Ok(IdentityMatch::Different);
    };
    ensure!(track.release.id > 0, "Invalid Beatport release identifier");
    Ok(IdentityMatch::Exact { artist, title })
}

fn release_track_ids(
    release: &Release,
    fetch: &mut impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<Option<Vec<u64>>> {
    if release.track_count.is_some_and(|count| count > MAX_RELEASE_TRACKS) {
        return Ok(None);
    }
    let limit = MAX_RELEASE_TRACKS.to_string();
    let params = [("page", "1"), ("per_page", limit.as_str())];
    let Some(bytes) = optional_item(fetch(&format!("/releases/{}/tracks/", release.id), &params))? else {
        return Ok(None);
    };
    let page: ReleaseTracks = serde_json::from_slice(&bytes)
        .context("Invalid Beatport release track list")?;
    let count = page.results.len();
    if page.next.is_some()
        || count > MAX_RELEASE_TRACKS
        || (page.count.is_none() && release.track_count.is_none())
        || page.count.is_some_and(|reported| reported != count)
        || release.track_count.is_some_and(|reported| reported != count)
    {
        return Ok(None);
    }
    let mut ids = Vec::with_capacity(count);
    for track in page.results {
        ensure!(track.id > 0, "Invalid Beatport release track identifier");
        if ids.contains(&track.id) {
            return Ok(None);
        }
        ids.push(track.id);
    }
    Ok(Some(ids))
}

fn lookup(
    req: Request,
    selector: Selector,
    output: impl Write,
    mut fetch: impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<()> {
    let artist = req.artist.as_deref().map(identity);
    let title = req.title.as_deref().map(identity);
    let matches = |track: &Track| match_identity(track, artist.as_deref(), title.as_deref());
    let mut selected = None;
    let mut verified_release = None;
    let mut consider = |track: Track| -> Result<bool> {
        match matches(&track)? {
            IdentityMatch::Exact { artist, title } if selected.is_none() => {
                selected = Some((track, artist, title));
                Ok(true)
            }
            IdentityMatch::Different => Ok(true),
            IdentityMatch::Exact { .. } | IdentityMatch::Unverified => Ok(false),
        }
    };
    match selector {
        Selector::Search => {
            let Some(ids) = search(
                req.artist.as_deref().context("Search artist missing")?,
                req.title.as_deref().context("Search title missing")?,
                &mut fetch,
            )? else {
                return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
            };
            for id in ids {
                if !consider(track_detail(id, &mut fetch)?)? {
                    return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
                }
            }
        }
        Selector::Track(id) => {
            if let Some(track) = optional_item(track_detail(id, &mut fetch))? {
                if !consider(track)? {
                    return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
                }
            }
        }
        Selector::Release(id) => {
            let Some(release) = optional_item(release_detail(id, &mut fetch))? else {
                return catalog_lookup::write(output, "Beatport", "no_match", vec![]);
            };
            let Some(ids) = release_track_ids(&release, &mut fetch)? else {
                return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
            };
            for track_id in ids {
                let Some(track) = optional_item(track_detail(track_id, &mut fetch))? else {
                    return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
                };
                ensure!(
                    track.release.id == id,
                    "Beatport returned a track outside the requested release"
                );
                if !consider(track)? {
                    return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
                }
            }
            verified_release = Some(release);
        }
    }
    let Some((track, artist, title)) = selected else {
        return catalog_lookup::write(output, "Beatport", "no_match", vec![]);
    };
    let release = if let Some(release) = verified_release {
        release
    } else if track.release.label.is_none() {
        release_detail(track.release.id, &mut fetch)?
    } else {
        track.release
    };
    let genre = tag(track.genre);
    let style = tag(track.sub_genre).filter(|style| {
        genre
            .as_ref()
            .is_none_or(|g| identity(g) != identity(style))
    });
    let hit = Candidate {
        track_id: track.id.to_string(),
        release_id: release.id.to_string(),
        artist,
        title,
        genres: genre.into_iter().collect(),
        styles: style.into_iter().collect(),
        genre_scope: "track",
        label: tag(release.label).unwrap_or_default(),
        track_position: String::new(),
        track_slug: track.slug.filter(|s| valid_slug(s)).unwrap_or_default(),
    };
    catalog_lookup::write(output, "Beatport", "matched", vec![hit])
}

fn access_token() -> Option<String> {
    std::env::var("ONETAGGER_BEATPORT_TOKEN")
        .ok()
        .filter(|t| !t.is_empty() && t.len() <= 8192 && t.bytes().all(|c| c.is_ascii_graphic()))
}

pub fn configured() -> bool {
    access_token().is_some()
}

fn get(
    client: &Client,
    budget: &ProviderRequests,
    url: &str,
    token: &str,
    params: &[(&str, &str)],
) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .bearer_auth(token)
        .query(params)
        .send_paced(budget, 2)
        .map_err(|error| match error.downcast::<reqwest::Error>() {
            Ok(http) => anyhow::Error::new(http.without_url()),
            Err(limited) => limited,
        })?;
    if matches!(
        response.status(),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
    ) {
        return Err(anyhow::Error::new(crate::CatalogAccessDenied)
            .context("Beatport rejected catalog access"));
    }
    if response.status() == StatusCode::NOT_FOUND {
        return Err(CatalogItemNotFound.into());
    }
    ensure!(
        response.status().is_success(),
        "Beatport returned HTTP {}",
        response.status()
    );
    catalog_lookup::read_response(response)
        .map_err(|_| anyhow::anyhow!("Beatport response was unreadable or exceeded 1 MiB"))
}

pub fn run(input: impl Read, output: impl Write) -> Result<()> {
    let (req, selector) = request(input)?;
    let token = access_token()
        .context("Set ONETAGGER_BEATPORT_TOKEN to a provider-issued catalog access token")?;
    let client = Client::builder()
        .https_only(true)
        .user_agent("OneTagger/lookup (+https://github.com/fantuz/onetagger)")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .build()?;
    COOLDOWN.check()?;
    std::thread::sleep(Duration::from_millis(500));
    lookup(req, selector, output, |path, params| {
        get(&client, &REQUESTS, &format!("{API}{path}"), &token, params)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cooldown::ProviderCooldown;
    use serde_json::{json, Value};

    fn track(id: u64) -> Value {
        json!({"id":id, "name":"Rhythm", "mix_name":"Extended Mix", "slug":"rhythm",
            "artists":[{"id":6,"name":"Álba"},{"id":7,"name":"Sea & Air"}],
            "release":{"id":21,"label":{"id":42,"name":"Tidal Wax"}},
            "genre":{"id":20,"name":"House"}, "sub_genre":{"id":24,"name":"Deep House"}})
    }

    fn lookup_rows(artist: &str, title: &str, items: &[Value], page: Value) -> Result<Value> {
        let req = Request {
            artist: Some(artist.into()),
            title: Some(title.into()),
            ..Request::default()
        };
        let mut out = Vec::new();
        let mut reads = Vec::new();
        lookup(req, Selector::Search, &mut out, |path, params| {
            if path == "/search/" {
                assert_eq!(
                    params,
                    [
                        ("q", title),
                        ("artist_name", artist),
                        ("type", "tracks"),
                        ("page", "1"),
                        ("per_page", "5")
                    ]
                );
                return Ok(serde_json::to_vec(&page)?);
            }
            assert!(params.is_empty());
            let id: u64 = path
                .strip_prefix("/tracks/")
                .unwrap()
                .strip_suffix('/')
                .unwrap()
                .parse()?;
            assert!(!reads.contains(&id), "Fetched a repeated catalog ID");
            let detail = &items[reads.len()];
            reads.push(id);
            Ok(serde_json::to_vec(detail)?)
        })?;
        assert_eq!(reads.len(), items.len());
        Ok(serde_json::from_slice(&out)?)
    }

    fn page(ids: &[u64]) -> Value {
        json!({"count":ids.len(),"page":1,"per_page":5,"tracks":ids.iter().map(|id| json!({"id":id})).collect::<Vec<_>>()})
    }

    #[test]
    fn unique_detail_preserves_every_artist_mix_catalog_id_and_tag_scope() {
        let result = lookup_rows(
            "Álba & Sea & Air",
            "rhythm (EXTENDED MIX)",
            &[track(1)],
            page(&[1, 1]),
        )
        .unwrap();
        assert_eq!(
            result,
            json!({"schema":2,"provider":"Beatport","status":"matched","candidates":[{
            "track_id":"1","release_id":"21","artist":"Álba & Sea & Air","title":"Rhythm (Extended Mix)",
            "genres":["House"],"styles":["Deep House"],"genre_scope":"track","label":"Tidal Wax","track_slug":"rhythm"}]})
        );
        for (artist, title) in [
            ("Álba", "Rhythm (Extended Mix)"),
            ("Sea & Air, Álba", "Rhythm (Extended Mix)"),
            ("Álba, Sea & Air", "Rhythm"),
            ("Álba, Sea & Air", "Rhythm (Radio Edit)"),
        ] {
            assert_eq!(
                lookup_rows(artist, title, &[track(1)], page(&[1])).unwrap()["status"],
                "no_match"
            );
        }
        let mut explicit = track(1);
        explicit["name"] = json!("Rhythm [Extended Mix]");
        explicit["mix_name"] = json!("(Extended Mix)");
        assert_eq!(
            lookup_rows(
                "Álba, Sea & Air",
                "Rhythm [Extended Mix]",
                &[explicit],
                page(&[1])
            )
            .unwrap()["status"],
            "matched"
        );
    }

    #[test]
    fn partial_search_multiple_tracks_and_incomplete_credits_never_emit_evidence() {
        let run = |items: &[Value], p: Value| {
            lookup_rows("Álba, Sea & Air", "Rhythm (Extended Mix)", items, p)
        };
        for p in [
            json!({"count":7,"tracks":[{"id":1}]}),
            json!({"count":1,"next":"https://other.invalid","tracks":[{"id":1}]}),
        ] {
            assert_eq!(
                run(&[], p).unwrap(),
                json!({"schema":2,"provider":"Beatport","status":"ambiguous","candidates":[]})
            );
        }
        let mut other = track(2);
        other["release"]["id"] = json!(44);
        assert_eq!(
            run(&[track(1), other], page(&[1, 2])).unwrap()["status"],
            "ambiguous"
        );
        let mut no_credits = track(2);
        no_credits["artists"] = json!([]);
        assert_eq!(
            run(&[track(1), no_credits], page(&[1, 2])).unwrap()["status"],
            "ambiguous"
        );
        assert_eq!(run(&[], page(&[])).unwrap()["status"], "no_match");
        assert!(run(&[], json!({"count":0,"tracks":[{"id":1}]})).is_err());
        assert!(run(&[], page(&[0])).is_err());
        assert!(run(&[track(7)], page(&[1])).is_err());
        let mut missing_mix = track(1);
        missing_mix.as_object_mut().unwrap().remove("mix_name");
        assert!(run(&[missing_mix], page(&[1])).is_err());
    }

    #[test]
    fn optional_metadata_never_adds_a_spurious_genre_style_label_or_link() {
        let mut detail = track(3);
        detail["slug"] = json!("../wrong");
        detail["sub_genre"] = json!({"id":6,"name":"house"});
        detail["release"]["label"] = json!({"id":42,"name":"bad\nlabel"});
        let r = lookup_rows(
            "Álba, Sea & Air",
            "Rhythm - Extended Mix",
            &[detail],
            page(&[3]),
        )
        .unwrap();
        let item = &r["candidates"][0];
        assert!(item.get("track_slug").is_none() && item.get("styles").is_none());
        assert_eq!(item["label"], "");
        assert_eq!(item["genres"], json!(["House"]));
    }

    #[test]
    fn absent_embedded_label_is_read_only_from_the_confirmed_release() {
        let mut detail = track(1);
        detail["release"].as_object_mut().unwrap().remove("label");
        for (release, expected) in [
            (
                json!({"id":21,"label":{"id":51,"name":"Deep Wax"}}),
                Some("Deep Wax"),
            ),
            (json!({"id":21}), Some("")),
            (json!({"id":22,"label":{"id":51,"name":"Other Wax"}}), None),
            (json!({"id":"bad"}), None),
        ] {
            let req = Request {
                artist: Some("Álba, Sea & Air".into()),
                title: Some("Rhythm (Extended Mix)".into()),
                ..Request::default()
            };
            let mut out = Vec::new();
            let result = lookup(req, Selector::Search, &mut out, |path, _| {
                Ok(serde_json::to_vec(&match path {
                    "/search/" => page(&[1]),
                    "/tracks/1/" => detail.clone(),
                    "/releases/21/" => release.clone(),
                    _ => panic!("unexpected path {path}"),
                })?)
            });
            match expected {
                Some(label) => {
                    result.unwrap();
                    assert_eq!(
                        serde_json::from_slice::<Value>(&out).unwrap()["candidates"][0]["label"],
                        label
                    );
                }
                None => assert!(result.is_err() && out.is_empty()),
            }
        }
    }


    type FixtureResponse = (&'static str, &'static [(&'static str, &'static str)], Option<Value>);

    fn explicit_lookup(input: &str, responses: &[FixtureResponse]) -> Result<Value> {
        let (req, selector) = request(input.as_bytes())?;
        let mut calls = responses.iter();
        let mut output = Vec::new();
        let result = lookup(req, selector, &mut output, |path, params| {
            let (expected_path, expected_params, response) =
                calls.next().unwrap_or_else(|| panic!("unexpected request: {path}"));
            assert_eq!(path, *expected_path);
            assert_eq!(params, *expected_params);
            match response {
                Some(response) => Ok(serde_json::to_vec(response)?),
                None => Err(CatalogItemNotFound.into()),
            }
        });
        assert!(calls.next().is_none(), "a fixture request was skipped");
        if result.is_err() {
            assert!(output.is_empty());
        }
        result?;
        Ok(serde_json::from_slice(&output)?)
    }

    #[test]
    fn explicit_track_can_resolve_without_metadata_and_validates_optional_identity() {
        for input in [
            r#"{"track_id":"21"}"#,
            r#"{"url":"https://www.beatport.com/track/rhythm/21/?x=y#track"}"#,
            r#"{"track_id":"21","title":"Rhythm (Extended Mix)"}"#,
            r#"{"track_id":"21","artist":"Álba, Sea & Air"}"#,
        ] {
            let result = explicit_lookup(input, &[("/tracks/21/", &[], Some(track(21)))]).unwrap();
            assert_eq!(
                result,
                json!({"schema":2,"provider":"Beatport","status":"matched","candidates":[{
                "track_id":"21","release_id":"21","artist":"Álba, Sea & Air","title":"Rhythm (Extended Mix)",
                "genres":["House"],"styles":["Deep House"],"genre_scope":"track","label":"Tidal Wax","track_slug":"rhythm"}]})
            );
        }
        let input = r#"{"track_id":"21","artist":"Other Person"}"#;
        let result = explicit_lookup(input, &[("/tracks/21/", &[], Some(track(21)))]).unwrap();
        assert_eq!(result["status"], "no_match");
        assert_eq!(result["candidates"], json!([]));
        let input = r#"{"track_id":"21","title":"Rhythm (Radio Edit)"}"#;
        assert_eq!(
            explicit_lookup(input, &[("/tracks/21/", &[], Some(track(21)))]).unwrap()["status"],
            "no_match"
        );
        let input = r#"{"track_id":"21"}"#;
        assert_eq!(
            explicit_lookup(input, &[("/tracks/21/", &[], None)]).unwrap()["status"],
            "no_match"
        );
        assert!(explicit_lookup(input, &[("/tracks/21/", &[], Some(track(22)))]).is_err());
    }

    #[test]
    fn explicit_request_requires_one_typed_selector_and_keeps_network_inputs_bounded() {
        for input in [
            r#"{"track_id":21}"#,
            r#"{"track_id":"0"}"#,
            r#"{"track_id":"01"}"#,
            r#"{"track_id":"21_"}"#,
            r#"{"track_id":"18446744073709551616"}"#,
            r#"{"track_id":"21","release_id":"21"}"#,
            r#"{"track_id":"21","url":"https://beatport.com/track/rhythm/21"}"#,
            r#"{"track_id":"21","artist":""}"#,
            r#"{"track_id":"21","track_id":"22"}"#,
            r#"{"track_id":"21","path":"music.flac"}"#,
            r#"{"release_id":"21","title":"Rhythm (Extended Mix)"}"#,
            r#"{"title":"Rhythm (Extended Mix)"}"#,
            r#"{"url":"https://beatport.com/release/rhythm/21"}"#,
            r#"{"url":"http://www.beatport.com/track/rhythm/21"}"#,
            r#"{"url":"https://www.beatport.com.example/track/rhythm/21"}"#,
            r#"{"url":"https://example.com@www.beatport.com/track/rhythm/21"}"#,
            r#"{"url":"https://www.beatport.com:1234/track/rhythm/21"}"#,
            r#"{"url":"https://www.beatport.com/artist/rhythm/21"}"#,
            r#"{"url":"https://www.beatport.com/track/rhythm/%32%31"}"#,
        ] {
            assert!(request(input.as_bytes()).is_err(), "accepted {input}");
        }
    }

    const RELEASE_REQUEST: &str =
        r#"{"release_id":"21","artist":"Álba, Sea & Air","title":"Rhythm (Extended Mix)"}"#;
    const RELEASE_DETAILS: &str = "/releases/21/";
    const RELEASE_TRACKS: &str = "/releases/21/tracks/";
    const PAGE: &[(&str, &str)] = &[("page", "1"), ("per_page", "12")];

    fn release() -> Value {
        json!({"id":21,"track_count":2,"label":{"id":99,"name":"Release Label"}})
    }

    fn release_page() -> Value {
        json!({"count":2,"next":null,"results":[{"id":1}, {"id":2}]})
    }

    #[test]
    fn explicit_release_requires_one_exact_verified_member_and_uses_release_label() {
        let mut radio_edit = track(2);
        radio_edit["mix_name"] = json!("Radio Edit");
        for input in [
            RELEASE_REQUEST,
            r#"{"url":"https://beatport.com/release/rhythm/21","artist":"Álba, Sea & Air","title":"Rhythm (Extended Mix)"}"#,
        ] {
            let report = explicit_lookup(input, &[
                (RELEASE_DETAILS, &[], Some(release())),
                (RELEASE_TRACKS, PAGE, Some(release_page())),
                ("/tracks/1/", &[], Some(track(1))),
                ("/tracks/2/", &[], Some(radio_edit.clone())),
            ]).unwrap();
            assert_eq!(report["status"], "matched");
            assert_eq!(report["candidates"][0]["track_id"], "1");
            assert_eq!(report["candidates"][0]["release_id"], "21");
            assert_eq!(report["candidates"][0]["label"], "Release Label");
        }
        let wrong_edition = RELEASE_REQUEST.replace("Extended Mix", "Dub Mix");
        let report = explicit_lookup(&wrong_edition, &[
            (RELEASE_DETAILS, &[], Some(release())),
            (RELEASE_TRACKS, PAGE, Some(release_page())),
            ("/tracks/1/", &[], Some(track(1))),
            ("/tracks/2/", &[], Some(radio_edit)),
        ]).unwrap();
        assert_eq!(report["status"], "no_match");
    }

    #[test]
    fn explicit_release_rejects_incomplete_duplicated_or_conflicting_membership() {
        let mut no_count = release();
        no_count.as_object_mut().unwrap().remove("track_count");
        for (detail, page) in [
            (release(), None),
            (release(), Some(json!({"count":3,"results":[{"id":1}, {"id":2}]}))),
            (release(), Some(json!({"count":2,"next":"https://example.invalid/page2","results":[{"id":1},{"id":2}]}))),
            (release(), Some(json!({"count":2,"results":[{"id":1},{"id":1}]}))),
            (no_count, Some(json!({"results":[{"id":1},{"id":2}]}))),
        ] {
            let report = explicit_lookup(RELEASE_REQUEST, &[
                (RELEASE_DETAILS, &[], Some(detail)),
                (RELEASE_TRACKS, PAGE, page),
            ]).unwrap();
            assert_eq!(report["status"], "ambiguous");
            assert_eq!(report["candidates"], json!([]));
        }
        let mut oversized = release();
        oversized["track_count"] = json!(13);
        let report = explicit_lookup(RELEASE_REQUEST, &[
            (RELEASE_DETAILS, &[], Some(oversized)),
        ]).unwrap();
        assert_eq!(report["status"], "ambiguous");
        let report = explicit_lookup(RELEASE_REQUEST, &[
            (RELEASE_DETAILS, &[], None),
        ]).unwrap();
        assert_eq!(report["status"], "no_match");
        assert!(explicit_lookup(RELEASE_REQUEST, &[
            (RELEASE_DETAILS, &[], Some(json!({"id":22}))),
        ]).is_err());

        for second in [Some(track(2)), None] {
            let report = explicit_lookup(RELEASE_REQUEST, &[
                (RELEASE_DETAILS, &[], Some(release())),
                (RELEASE_TRACKS, PAGE, Some(release_page())),
                ("/tracks/1/", &[], Some(track(1))),
                ("/tracks/2/", &[], second),
            ]).unwrap();
            assert_eq!(report["status"], "ambiguous");
            assert_eq!(report["candidates"], json!([]));
        }
        let mut mismatched_release = track(1);
        mismatched_release["release"]["id"] = json!(22);
        for track in [track(2), mismatched_release] {
            assert!(explicit_lookup(RELEASE_REQUEST, &[
                (RELEASE_DETAILS, &[], Some(release())),
                (RELEASE_TRACKS, PAGE, Some(release_page())),
                ("/tracks/1/", &[], Some(track)),
            ]).is_err());
        }
    }

    #[test]
    fn denied_and_throttled_http_responses_have_separate_cli_errors() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;
        static TEST_COOLDOWN: ProviderCooldown = ProviderCooldown::new();
        let budget = ProviderRequests::new(&TEST_COOLDOWN);
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/search/", socket.local_addr().unwrap());
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        std::thread::scope(|threads| {
            let server = threads.spawn(|| {
                for status in [
                    "401 Unauthorized",
                    "403 Forbidden",
                    "404 Not Found",
                    "429 Too Many Requests",
                ] {
                    let (mut stream, _) = socket.accept().unwrap();
                    let mut request = BufReader::new(&stream);
                    let mut first = String::new();
                    request.read_line(&mut first).unwrap();
                    let path = first.split_whitespace().nth(1).unwrap();
                    let uri = reqwest::Url::parse(&url).unwrap().join(path).unwrap();
                    assert_eq!(uri.query_pairs().collect::<Vec<_>>()[0].1, "Álba & Sea");
                    let headers: Vec<_> = request.lines().map(|h| h.unwrap()).take_while(|h| !h.is_empty()).collect();
                    assert!(headers.iter().any(|h| h.eq_ignore_ascii_case("authorization: Bearer fixture-token")));
                    write!(stream, "HTTP/1.1 {status}\r\nRetry-After: 60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                }
            });
            for _ in 0..2 {
                let error = get(
                    &client,
                    &budget,
                    &url,
                    "fixture-token",
                    &[("artist_name", "Álba & Sea")],
                )
                .unwrap_err();
                assert!(error.downcast_ref::<crate::CatalogAccessDenied>().is_some());
                assert!(!format!("{error:#}").contains("fixture-token"));
            }
            assert!(optional_item(get(
                &client,
                &budget,
                &url,
                "fixture-token",
                &[("artist_name", "Álba & Sea")],
            )).unwrap().is_none());
            let error = get(
                &client,
                &budget,
                &url,
                "fixture-token",
                &[("artist_name", "Álba & Sea")],
            )
            .unwrap_err();
            assert_eq!(
                error
                    .downcast_ref::<crate::ProviderRateLimited>()
                    .unwrap()
                    .retry_after_seconds(),
                60
            );
            server.join().unwrap();
        });
    }
}
