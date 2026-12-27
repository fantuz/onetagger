//! Read-only Jamendo track genres for the CLI. Search each of the catalog's two
//! track types, so a verified standalone single needs no invented album ID.
use crate::catalog_lookup::{self, identity, valid_text, Candidate, Request};
use crate::cooldown::{retry_delay, ProviderCooldown};
use crate::request_pacer::RequestPacer;
use anyhow::{anyhow, ensure, Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;
use std::io::{Read, Write};
use std::time::Duration;

const CLIENT_ID_ENV: &str = "ONETAGGER_JAMENDO_CLIENT_ID";
const API: &str = "https://api.jamendo.com/v3.0/tracks/";
const LIMIT: usize = 25;
const REQUEST_INTERVAL: Duration = Duration::from_secs(1);
static PACER: RequestPacer = RequestPacer::new();
static COOLDOWN: ProviderCooldown = ProviderCooldown::new();

pub fn configured() -> bool {
    std::env::var(CLIENT_ID_ENV).is_ok_and(|id| !id.trim().is_empty())
}

#[derive(Deserialize)]
struct Page {
    headers: Headers,
    results: Option<Value>,
}

#[derive(Deserialize)]
struct Headers {
    status: String,
    code: u32,
    results_count: Option<Value>,
    results_fullcount: Option<Value>,
    #[serde(default)]
    warnings: String,
}

#[derive(Deserialize)]
struct Track {
    #[serde(default)]
    id: Value,
    #[serde(default)]
    artist_id: Value,
    artist_name: String,
    name: String,
    album_id: Option<Value>,
    album_name: Option<String>,
    musicinfo: Option<MusicInfo>,
}

#[derive(Deserialize)]
struct MusicInfo {
    tags: Option<Tags>,
}

#[derive(Deserialize)]
struct Tags {
    #[serde(default)]
    genres: Vec<String>,
}

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        let text = value.as_str()?;
        let n = text.parse::<u64>().ok()?;
        (n.to_string() == text).then_some(n)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    AlbumTrack,
    Single,
}

impl Kind {
    fn parameter(self) -> &'static str {
        match self {
            Self::AlbumTrack => "albumtrack",
            Self::Single => "single",
        }
    }
}

impl Track {
    fn matches(&self, artist: &str, title: &str) -> bool {
        valid_text(&self.artist_name)
            && valid_text(&self.name)
            && identity(&self.artist_name) == artist
            && identity(&self.name) == title
    }

    fn ids(&self, kind: Kind) -> Option<(u64, u64, Option<u64>)> {
        let track = number(&self.id).filter(|&n| n > 0)?;
        let artist = number(&self.artist_id).filter(|&n| n > 0)?;
        let album = self.album_id.as_ref().and_then(number).filter(|&n| n > 0);
        if album.is_none() {
            let absent = self
                .album_id
                .as_ref()
                .is_none_or(|v| v.as_str() == Some("") || number(v) == Some(0));
            if kind != Kind::Single
                || !absent
                || self
                    .album_name
                    .as_ref()
                    .is_some_and(|v| !v.trim().is_empty())
            {
                return None;
            }
        }
        Some((track, artist, album))
    }

    fn genres(&self) -> Vec<String> {
        self.musicinfo
            .as_ref()
            .and_then(|info| info.tags.as_ref())
            .map_or_else(Vec::new, |tags| catalog_lookup::fields(&tags.genres))
    }
}

fn lookup(
    req: Request,
    mut fetch: impl FnMut(Kind, &Request) -> Result<(Vec<u8>, Duration)>,
    cooldown: &ProviderCooldown,
    output: impl Write,
) -> Result<()> {
    let mut rows = Vec::new();
    for kind in [Kind::AlbumTrack, Kind::Single] {
        let (bytes, retry_after) = fetch(kind, &req)?;
        let page: Page =
            serde_json::from_slice(&bytes).map_err(|_| anyhow!("Invalid Jamendo response"))?;
        let headers = page.headers;
        if headers.code == 6 {
            return Err(cooldown.pause(retry_after).into());
        }
        if matches!(headers.code, 5 | 11 | 12 | 13 | 101) {
            return Err(crate::CatalogAccessDenied.into());
        }
        ensure!(
            headers.code == 0 && headers.status == "success",
            "Jamendo API error {}",
            headers.code
        );
        ensure!(
            headers.warnings.trim().is_empty(),
            "Jamendo did not fully accept the search"
        );
        let count = headers
            .results_count
            .as_ref()
            .and_then(number)
            .context("Missing Jamendo result count")?;
        let total = headers
            .results_fullcount
            .as_ref()
            .and_then(number)
            .context("Missing Jamendo full result count")?;
        let tracks: Vec<Track> =
            serde_json::from_value(page.results.context("Missing Jamendo results")?)
                .map_err(|_| anyhow!("Invalid Jamendo track results"))?;
        ensure!(
            count == tracks.len() as u64 && count <= total && count <= LIMIT as u64,
            "Inconsistent Jamendo page"
        );
        if count < total {
            return catalog_lookup::write(output, "Jamendo", "ambiguous", vec![]);
        }
        rows.extend(tracks.into_iter().map(|track| (kind, track)));
    }
    let artist = identity(&req.artist);
    let title = identity(&req.title);
    let Some((kind, found)) = rows.iter().find(|(_, row)| row.matches(&artist, &title)) else {
        return catalog_lookup::write(output, "Jamendo", "no_match", vec![]);
    };
    let Some(ids) = found.ids(*kind) else {
        return catalog_lookup::write(output, "Jamendo", "ambiguous", vec![]);
    };
    let genres = found.genres();
    for (kind, row) in &rows {
        let exact = row.matches(&artist, &title);
        if (exact && row.ids(*kind) != Some(ids))
            || (number(&row.id) == Some(ids.0) && (!exact || row.genres() != genres))
        {
            return catalog_lookup::write(output, "Jamendo", "ambiguous", vec![]);
        }
    }
    let candidate = Candidate {
        track_id: ids.0.to_string(),
        track_slug: String::new(),
        release_id: ids.2.map(|id| id.to_string()).unwrap_or_default(),
        artist: found.artist_name.trim().to_owned(),
        title: found.name.trim().to_owned(),
        genres,
        genre_scope: "track",
        styles: Vec::new(),
        label: String::new(),
        track_position: String::new(),
    };
    catalog_lookup::write(output, "Jamendo", "matched", vec![candidate])
}

fn query<'a>(
    client_id: &'a str,
    kind: Kind,
    req: &'a Request,
    limit: &'a str,
) -> [(&'static str, &'a str); 8] {
    [
        ("client_id", client_id),
        ("format", "json"),
        ("name", req.title.trim()),
        ("artist_name", req.artist.trim()),
        ("type", kind.parameter()),
        ("fullcount", "true"),
        ("limit", limit),
        ("include", "musicinfo"),
    ]
}

pub fn run(input: impl Read, output: impl Write) -> Result<()> {
    let req = catalog_lookup::request(input)?;
    let id = std::env::var(CLIENT_ID_ENV).ok();
    let id = id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Set ONETAGGER_JAMENDO_CLIENT_ID to your Jamendo developer application ID")?;
    ensure!(
        id.len() <= 256 && id.bytes().all(|b| b.is_ascii_graphic()),
        "Invalid Jamendo application ID"
    );
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("OneTagger/lookup (+https://github.com/fantuz/onetagger)")
        .timeout(Duration::from_secs(10))
        .build()?;
    // A fresh CLI process cannot see the previous invocation's request budget.
    std::thread::sleep(REQUEST_INTERVAL);
    let limit = LIMIT.to_string();
    lookup(
        req,
        |kind, req| {
            COOLDOWN.check()?;
            PACER.wait(REQUEST_INTERVAL);
            COOLDOWN.check()?;
            let response = client
                .get(API)
                .query(&query(id, kind, req, &limit))
                .send()
                .map_err(reqwest::Error::without_url)?;
            let delay = retry_delay(
                response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|h| h.to_str().ok()),
                Duration::from_secs(60),
            );
            if matches!(response.status().as_u16(), 401 | 403) {
                return Err(crate::CatalogAccessDenied.into());
            }
            COOLDOWN.check_response(&response, delay)?;
            ensure!(
                response.status().is_success(),
                "Jamendo returned HTTP {}",
                response.status()
            );
            let body = catalog_lookup::read_response(response)
                .map_err(|_| anyhow!("Could not read the bounded Jamendo response"))?;
            Ok((body, delay))
        },
        &COOLDOWN,
        output,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request() -> Request {
        Request {
            artist: "Fixture Artist".into(),
            title: "Piece (Copper Dub)".into(),
        }
    }

    fn album_track() -> Value {
        json!({
            "id":"189", "name":"Piece (Copper Dub)", "artist_id":"35", "artist_name":"Fixture Artist",
            "album_id":"81", "album_name":"Releases",
            "musicinfo":{"tags":{"genres":["ambient","Ambient","electronic","bad\nvalue"],
                "instruments":["piano"], "vartags":["relaxing"]}},
            "audio":"https://invalid.test/audio", "image":"https://invalid.test/art"
        })
    }

    fn page(rows: Vec<Value>) -> Value {
        json!({"headers":{"status":"success","code":0,"warnings":"",
            "results_count":rows.len(),"results_fullcount":rows.len().to_string()},"results":rows})
    }

    fn fixture(albums: Value, singles: Value) -> Result<Value> {
        let mut output = vec![];
        lookup(
            request(),
            |kind, _| {
                let source = match kind {
                    Kind::AlbumTrack => &albums,
                    Kind::Single => &singles,
                };
                Ok((serde_json::to_vec(source)?, Duration::from_secs(95)))
            },
            &ProviderCooldown::new(),
            &mut output,
        )?;
        Ok(serde_json::from_slice(&output)?)
    }

    #[test]
    fn one_verified_album_track_returns_catalog_genres_only() {
        let report = fixture(page(vec![album_track(), album_track()]), page(vec![])).unwrap();
        assert_eq!(report["schema"], 2);
        assert_eq!(report["provider"], "Jamendo");
        assert_eq!(report["status"], "matched");
        assert_eq!(
            report["candidates"][0],
            json!({"track_id":"189","release_id":"81",
            "artist":"Fixture Artist","title":"Piece (Copper Dub)","genres":["ambient","electronic"],
            "genre_scope":"track","label":""})
        );
        assert!(!report.to_string().contains("invalid.test"));
    }

    #[test]
    fn only_confirmed_singles_can_carry_no_release_and_genres_may_be_empty() {
        let mut single = album_track();
        single["album_id"] = json!("");
        single["album_name"] = json!("");
        single["musicinfo"] = Value::Null;
        let matched = fixture(page(vec![]), page(vec![single.clone()])).unwrap();
        assert_eq!(matched["status"], "matched");
        assert_eq!(matched["candidates"][0]["release_id"], "");
        assert_eq!(matched["candidates"][0]["genres"], json!([]));
        assert_eq!(
            fixture(page(vec![single.clone()]), page(vec![])).unwrap()["status"],
            "ambiguous"
        );
        single["album_name"] = json!("Release without a usable ID");
        assert_eq!(
            fixture(page(vec![]), page(vec![single])).unwrap()["status"],
            "ambiguous"
        );
    }

    #[test]
    fn incomplete_and_conflicting_results_do_not_identify_an_edition() {
        let mut more = page(vec![album_track()]);
        more["headers"]["results_fullcount"] = json!(26);
        assert_eq!(fixture(more, page(vec![])).unwrap()["status"], "ambiguous");

        for (key, conflict) in [
            ("name", json!("Piece")),
            ("artist_name", json!("Another Artist")),
            ("id", json!("31")),
            ("id", Value::Null),
            ("id", json!("01")),
            ("artist_id", json!("94")),
            ("album_id", json!("25")),
        ] {
            let mut other = album_track();
            other[key] = conflict;
            assert_eq!(
                fixture(page(vec![album_track()]), page(vec![other])).unwrap()["status"],
                "ambiguous",
                "{key}"
            );
        }
        let mut other = album_track();
        other["name"] = json!("Piece (Radio Edit)");
        assert_eq!(
            fixture(page(vec![other]), page(vec![])).unwrap()["status"],
            "no_match"
        );
    }

    #[test]
    fn service_errors_are_distinct_from_empty_or_incomplete_responses_and_redact_provider_text() {
        for code in [5, 11, 12, 13, 101] {
            let error = fixture(
                json!({"headers":{"status":"failed","code":code,"error_message":"private"}}),
                page(vec![]),
            )
            .unwrap_err();
            assert!(error.is::<crate::CatalogAccessDenied>());
            assert!(!error.to_string().contains("private"));
        }
        let error = fixture(
            json!({"headers":{"status":"failed","code":6}}),
            page(vec![]),
        )
        .unwrap_err();
        assert_eq!(
            error
                .downcast_ref::<crate::ProviderRateLimited>()
                .unwrap()
                .retry_after_seconds(),
            95
        );
        let mut inconsistent = page(vec![]);
        inconsistent["headers"]["results_count"] = json!(3);
        assert!(fixture(inconsistent, page(vec![])).is_err());
        let mut missing = page(vec![]);
        missing.as_object_mut().unwrap().remove("results");
        assert!(fixture(missing, page(vec![])).is_err());
        let mut ignored = page(vec![]);
        ignored["headers"]["warnings"] = json!("unsupported parameter");
        assert!(fixture(ignored, page(vec![])).is_err());
    }

    #[test]
    fn query_contains_only_literal_artist_title_and_metadata_filters() {
        let req = request();
        let params = query("local-test-id", Kind::Single, &req, "25");
        assert_eq!(
            params,
            [
                ("client_id", "local-test-id"),
                ("format", "json"),
                ("name", "Piece (Copper Dub)"),
                ("artist_name", "Fixture Artist"),
                ("type", "single"),
                ("fullcount", "true"),
                ("limit", "25"),
                ("include", "musicinfo")
            ]
        );
    }
}
