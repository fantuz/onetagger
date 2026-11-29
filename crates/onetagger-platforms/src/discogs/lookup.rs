//! Exact track identification on a bounded number of Discogs releases.
use super::Discogs;
use crate::catalog_lookup::{
    identity, read_response, request, valid_text, write, Candidate, Request,
};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::io::{Read, Write};
use std::time::Duration;

const MAX_RELEASES: usize = 3;
const API: &str = "https://api.discogs.com";

#[derive(Deserialize)]
struct Search {
    pagination: Pagination,
    results: Vec<Item>,
}
#[derive(Deserialize)]
struct Pagination {
    page: usize,
    pages: usize,
    items: usize,
}
#[derive(Deserialize)]
struct Item {
    id: u64,
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Deserialize)]
struct Credit {
    id: u64,
    name: String,
    #[serde(default)]
    join: String,
}
#[derive(Deserialize)]
struct Entry {
    type_: String,
    title: String,
    position: String,
    #[serde(default)]
    artists: Vec<Credit>,
    #[serde(default)]
    sub_tracks: Vec<Entry>,
}
#[derive(Deserialize)]
struct Release {
    id: u64,
    artists: Vec<Credit>,
    tracklist: Vec<Entry>,
    genres: Vec<String>,
    #[serde(default)]
    styles: Vec<String>,
    #[serde(default)]
    labels: Vec<Credit>,
}

fn credited_name(credits: &[Credit]) -> Option<String> {
    if credits.is_empty() {
        return None;
    }
    let mut name = String::new();
    for (i, c) in credits.iter().enumerate() {
        if c.id == 0
            || c.id == 194
            || c.id == 355
            || !valid_text(&c.name)
            || matches!(
                identity(&c.name).as_str(),
                "various" | "various artists" | "unknown artist"
            )
        {
            return None;
        }
        name.push_str(c.name.trim());
        if i + 1 < credits.len() {
            let join = c.join.trim();
            if !valid_text(join) {
                return None;
            }
            if join != "," {
                name.push(' ');
            }
            name.push_str(join);
            name.push(' ');
        }
    }
    valid_text(&name).then_some(name)
}

fn fields(values: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for value in values
        .iter()
        .filter(|s| valid_text(s) && s.trim().len() <= 128)
    {
        let value = value.trim();
        if !result
            .iter()
            .any(|s: &String| identity(s) == identity(value))
        {
            result.push(value.to_owned());
            if result.len() == 16 {
                break;
            }
        }
    }
    result
}

struct Match {
    artist: String,
    title: String,
    position: String,
}

fn collect(
    entries: &[Entry],
    inherited: &[Credit],
    artist: &str,
    title: &str,
    hits: &mut Vec<Match>,
) -> bool {
    for entry in entries {
        let credits = if entry.artists.is_empty() {
            inherited
        } else {
            &entry.artists
        };
        if entry.type_ == "track" && identity(&entry.title) == title {
            let Some(credit) = credited_name(credits) else {
                return false;
            };
            if identity(&credit) == artist {
                if !valid_text(&entry.title)
                    || !valid_text(&entry.position)
                    || entry.position.len() > 32
                {
                    return false;
                }
                hits.push(Match {
                    artist: credit,
                    title: entry.title.trim().to_owned(),
                    position: entry.position.trim().to_owned(),
                });
                if hits.len() > 1 {
                    return false;
                }
            }
        }
        if !collect(&entry.sub_tracks, credits, artist, title, hits) {
            return false;
        }
    }
    true
}

fn position_count(entries: &[Entry], position: &str) -> usize {
    entries
        .iter()
        .map(|e| {
            usize::from(e.type_ == "track" && e.position.trim().eq_ignore_ascii_case(position))
                + position_count(&e.sub_tracks, position)
        })
        .sum()
}

fn lookup(
    req: Request,
    search: Search,
    mut fetch: impl FnMut(u64) -> Result<Release>,
    out: impl Write,
) -> Result<()> {
    if search.pagination.page != 1
        || search.pagination.pages > 1
        || search.pagination.items != search.results.len()
        || (search.pagination.pages == 0 && !search.results.is_empty())
        || search.results.len() > MAX_RELEASES
    {
        return write(out, "Discogs", "ambiguous", vec![]);
    }
    let artist = identity(&req.artist);
    let title = identity(&req.title);
    let mut result = None;
    let mut seen = Vec::new();
    for item in search.results {
        ensure!(
            item.kind == "release" && item.id > 0,
            "Invalid Discogs release search result"
        );
        if seen.contains(&item.id) {
            continue;
        }
        seen.push(item.id);
        let release = fetch(item.id)?;
        ensure!(
            release.id == item.id,
            "Discogs returned a different release"
        );
        let mut matches = Vec::new();
        if !collect(
            &release.tracklist,
            &release.artists,
            &artist,
            &title,
            &mut matches,
        ) {
            return write(out, "Discogs", "ambiguous", vec![]);
        }
        if let Some(hit) = matches.pop() {
            if result.is_some() || position_count(&release.tracklist, &hit.position) != 1 {
                return write(out, "Discogs", "ambiguous", vec![]);
            }
            let label = match release.labels.as_slice() {
                [l] if l.id > 0
                    && valid_text(&l.name)
                    && l.name.len() <= 128
                    && !l.name.eq_ignore_ascii_case("Not On Label") =>
                {
                    l.name.trim().to_owned()
                }
                _ => String::new(),
            };
            result = Some(Candidate {
                artist: hit.artist,
                title: hit.title,
                track_id: String::new(),
                track_position: hit.position,
                release_id: item.id.to_string(),
                label,
                genre_scope: "release",
                genres: fields(&release.genres),
                styles: fields(&release.styles),
            });
        }
    }
    match result {
        Some(hit) => write(out, "Discogs", "matched", vec![hit]),
        None => write(out, "Discogs", "no_match", vec![]),
    }
}

pub fn run(input: impl Read, output: impl Write) -> Result<()> {
    let req = request(input)?;
    let token = std::env::var("ONETAGGER_DISCOGS_TOKEN").ok();
    let token = token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .context("Set ONETAGGER_DISCOGS_TOKEN to use the Discogs search API")?;
    ensure!(
        token.is_ascii() && !token.bytes().any(|b| b.is_ascii_control()),
        "Invalid Discogs token"
    );
    let client = reqwest::blocking::Client::builder()
        .user_agent("OneTagger/lookup (+https://github.com/fantuz/onetagger)")
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()?;
    let mut api = Discogs::with_client(client);
    api.set_auth_token(token);
    // Standalone invocations do not share the in-process request pacer.
    std::thread::sleep(Duration::from_secs(1));
    let limit = MAX_RELEASES.to_string();
    let response = api
        .get(
            &format!("{API}/database/search"),
            vec![
                ("type", "release"),
                ("artist", req.artist.trim()),
                ("track", req.title.trim()),
                ("page", "1"),
                ("per_page", &limit),
            ],
        )?
        .error_for_status()?;
    let search = serde_json::from_slice(&read_response(response)?)?;
    lookup(
        req,
        search,
        |id| {
            let response = api
                .get(&format!("{API}/releases/{id}"), vec![])?
                .error_for_status()?;
            Ok(serde_json::from_slice(&read_response(response)?)?)
        },
        output,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn release(id: u64) -> Value {
        json!({"id":id,"genres":["Electronic"],"styles":["Deep House","deep house","bad\nvalue"],
            "artists":[{"id":194,"name":"Various"}], "labels":[{"id":9,"name":"Test Label"}],
            "tracklist":[{"type_":"heading","title":"Side A","position":""},
                {"type_":"track","title":"Song (Dub)","position":"A1","artists":[{"id":12,"name":"Artist"}]}]})
    }
    fn run_fixture(releases: &[Value], total: usize) -> (Value, usize) {
        let hits: Vec<_> = releases
            .iter()
            .map(|r| json!({"type":"release","id":r["id"]}))
            .collect();
        let search = serde_json::from_value(
            json!({"results":hits,"pagination":{"page":1,"pages":1,"items":total}}),
        )
        .unwrap();
        let mut calls = 0;
        let mut output = vec![];
        lookup(
            Request {
                artist: "artist".into(),
                title: "Song (Dub)".into(),
            },
            search,
            |id| {
                calls += 1;
                Ok(serde_json::from_value(
                    releases.iter().find(|r| r["id"] == id).unwrap().clone(),
                )?)
            },
            &mut output,
        )
        .unwrap();
        (serde_json::from_slice(&output).unwrap(), calls)
    }
    #[test]
    fn a_verified_compilation_track_keeps_its_position_and_release_credits() {
        let (r, n) = run_fixture(&[release(31)], 1);
        assert_eq!(n, 1);
        assert_eq!(r["status"], "matched");
        let candidate = &r["candidates"][0];
        assert_eq!(candidate["release_id"], "31");
        assert_eq!(candidate["track_id"], "");
        assert_eq!(candidate["track_position"], "A1");
        assert_eq!(candidate["genre_scope"], "release");
        assert_eq!(candidate["genres"], json!(["Electronic"]));
        assert_eq!(candidate["styles"], json!(["Deep House"]));
        assert_eq!(candidate["label"], "Test Label");
    }
    #[test]
    fn exact_title_needs_an_identifiable_artist_and_unique_release_position() {
        let mut r = release(32);
        r["tracklist"][1]["artists"] = json!([]);
        assert_eq!(run_fixture(&[r.clone()], 1).0["status"], "ambiguous");
        r["artists"] = json!([{"id":12,"name":"Artist"}]);
        assert_eq!(run_fixture(&[r.clone()], 1).0["status"], "matched");
        let entry = r["tracklist"][1].clone();
        r["tracklist"].as_array_mut().unwrap().push(entry);
        assert_eq!(run_fixture(&[r], 1).0["status"], "ambiguous");
        assert_eq!(
            run_fixture(&[release(31), release(32)], 2).0["status"],
            "ambiguous"
        );
    }
    #[test]
    fn shared_track_position_cannot_identify_a_single_credit() {
        let mut r = release(33);
        r["tracklist"].as_array_mut().unwrap().push(json!({
            "type_":"track","title":"Another song","position":"A1"
        }));
        assert_eq!(run_fixture(&[r], 1).0["status"], "ambiguous");
    }

    #[test]
    fn incomplete_search_never_fetches_a_release_and_editions_do_not_cross_match() {
        let r = release(1);
        let (out, calls) = run_fixture(&[r.clone()], 10);
        assert_eq!((out["status"].as_str(), calls), (Some("ambiguous"), 0));
        let mut edit = r;
        edit["tracklist"][1]["title"] = json!("Song (Radio Edit)");
        assert_eq!(run_fixture(&[edit], 1).0["status"], "no_match");
    }
}
