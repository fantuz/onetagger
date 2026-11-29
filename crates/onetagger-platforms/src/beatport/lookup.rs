//! Exact, read-only lookup through the Beatport v4 catalog API using the caller's OAuth access.
use super::{BeatportGeneric, COOLDOWN, REQUESTS};
use crate::catalog_lookup::{self, identity, valid_text, Candidate, Request};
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

fn credit(artists: &[BeatportGeneric], wanted: &str) -> Option<String> {
    let names: Vec<_> = artists.iter().map(|a| a.name.trim()).collect();
    // API credits are ordered artist records. Preserve each complete name and its order.
    [", ", " & "]
        .into_iter()
        .map(|join| names.join(join))
        .find(|name| valid_text(name) && identity(name) == wanted)
}

fn edition(name: &str, mix: &str, wanted: &str) -> Option<String> {
    let name = name.trim();
    let mix = mix.trim();
    if mix.is_empty() {
        return (identity(name) == wanted).then(|| name.to_owned());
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
        return (base == wanted).then(|| name.to_owned());
    }
    suffixes
        .into_iter()
        .map(|suffix| format!("{name}{suffix}"))
        .find(|title| valid_text(title) && identity(title) == wanted)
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

fn lookup(
    req: Request,
    output: impl Write,
    mut fetch: impl FnMut(&str, &[(&str, &str)]) -> Result<Vec<u8>>,
) -> Result<()> {
    let limit = MAX_TRACKS.to_string();
    let params = [
        ("q", req.title.trim()),
        ("artist_name", req.artist.trim()),
        ("type", "tracks"),
        ("page", "1"),
        ("per_page", &limit),
    ];
    let search: Search = serde_json::from_slice(&fetch("/search/", &params)?)
        .context("Invalid Beatport track search")?;
    ensure!(
        search.tracks.len() <= MAX_TRACKS
            && search.count >= search.tracks.len()
            && search.page.is_none_or(|p| p == 1)
            && search
                .per_page
                .is_none_or(|n| n > 0 && n >= search.tracks.len()),
        "Inconsistent Beatport track search"
    );
    if search.next.is_some() || search.count > search.tracks.len() {
        return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
    }
    let artist = identity(&req.artist);
    let title = identity(&req.title);
    let mut seen = Vec::new();
    let mut selected = None;
    for hit in search.tracks {
        ensure!(hit.id > 0, "Invalid Beatport search identifier");
        if seen.contains(&hit.id) {
            continue;
        }
        seen.push(hit.id);
        let track: Track = serde_json::from_slice(&fetch(&format!("/tracks/{}/", hit.id), &[])?)
            .context("Invalid Beatport track detail")?;
        ensure!(track.id == hit.id, "Beatport returned a different track");
        ensure!(
            valid_text(&track.name) && (track.mix_name.is_empty() || valid_text(&track.mix_name)),
            "Invalid Beatport title or mix"
        );
        let Some(title) = edition(&track.name, &track.mix_name, &title) else {
            continue;
        };
        // A track without usable credits cannot establish uniqueness for this edition.
        if track.artists.is_empty()
            || track.artists.iter().any(|a| {
                a.id <= 0
                    || !valid_text(&a.name)
                    || matches!(
                        identity(&a.name).as_str(),
                        "various artists" | "unknown artist"
                    )
            })
        {
            return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
        }
        let Some(artist) = credit(&track.artists, &artist) else {
            continue;
        };
        ensure!(track.release.id > 0, "Invalid Beatport release identifier");
        if selected.is_some() {
            return catalog_lookup::write(output, "Beatport", "ambiguous", vec![]);
        }
        selected = Some((track, artist, title));
    }
    let Some((track, artist, title)) = selected else {
        return catalog_lookup::write(output, "Beatport", "no_match", vec![]);
    };
    let release = if track.release.label.is_none() {
        let release: Release =
            serde_json::from_slice(&fetch(&format!("/releases/{}/", track.release.id), &[])?)
                .context("Invalid Beatport release detail")?;
        ensure!(
            release.id == track.release.id,
            "Beatport returned a different release"
        );
        release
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
    ensure!(
        response.status().is_success(),
        "Beatport returned HTTP {}",
        response.status()
    );
    catalog_lookup::read_response(response)
        .map_err(|_| anyhow::anyhow!("Beatport response was unreadable or exceeded 1 MiB"))
}

pub fn run(input: impl Read, output: impl Write) -> Result<()> {
    let req = catalog_lookup::request(input)?;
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
    lookup(req, output, |path, params| {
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
            artist: artist.into(),
            title: title.into(),
        };
        let mut out = Vec::new();
        let mut reads = Vec::new();
        lookup(req, &mut out, |path, params| {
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
                artist: "Álba, Sea & Air".into(),
                title: "Rhythm (Extended Mix)".into(),
            };
            let mut out = Vec::new();
            let result = lookup(req, &mut out, |path, _| {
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
                for status in ["401 Unauthorized", "403 Forbidden", "429 Too Many Requests"] {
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
