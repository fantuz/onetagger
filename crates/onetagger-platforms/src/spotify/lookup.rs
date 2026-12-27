//! Exact Spotify track and album identification in the US market. This client uses
//! application credentials and only the public catalog search endpoint.
use super::{quota_exceeded, SpotifyQuotaExceeded, COOLDOWN, PACER, SEARCH_PAGE_SIZE};
use crate::catalog_lookup::{self, identity, valid_text, Candidate, Request};
use crate::cooldown::{retry_delay, ProviderCooldown};
use crate::CatalogAccessDenied;
use anyhow::{anyhow, bail, ensure, Context, Result};
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::StatusCode;
use serde::{de::IgnoredAny, Deserialize};
use std::io::{Read, Write};
use std::time::Duration;

const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SEARCH_URL: &str = "https://api.spotify.com/v1/search";
const PROVIDER: &str = "Spotify US";

fn credentials() -> Option<(String, String)> {
    let id = std::env::var("ONETAGGER_SPOTIFY_CLIENT_ID").ok()?;
    let secret = std::env::var("ONETAGGER_SPOTIFY_CLIENT_SECRET").ok()?;
    (!id.trim().is_empty() && !secret.trim().is_empty()).then_some((id, secret))
}

/// Discovery checks local configuration. Only Spotify can confirm the app's access.
pub fn configured() -> bool {
    credentials().is_some()
}

#[derive(Deserialize)]
struct Token {
    token_type: String,
    access_token: String,
}

fn token_request(client: &Client, id: &str, secret: &str) -> RequestBuilder {
    client
        .post(TOKEN_URL)
        .basic_auth(id, Some(secret))
        .form(&[("grant_type", "client_credentials")])
}

fn search_request(client: &Client, token: &str, req: &Request) -> RequestBuilder {
    let query = format!("track:{} artist:{}", req.title.trim(), req.artist.trim());
    client.get(SEARCH_URL).bearer_auth(token).query(&[
        ("q", query.as_str()),
        ("type", "track"),
        ("market", "US"),
        ("limit", &SEARCH_PAGE_SIZE.to_string()),
        ("offset", "0"),
    ])
}

fn response_body(
    status: StatusCode,
    delay: Duration,
    body: impl Read,
    cooldown: &ProviderCooldown,
) -> Result<Vec<u8>> {
    if status == StatusCode::TOO_MANY_REQUESTS {
        if quota_exceeded(body) {
            return Err(SpotifyQuotaExceeded { deferred: false }.into());
        }
        return Err(cooldown.pause(delay).into());
    }
    if status == StatusCode::SERVICE_UNAVAILABLE {
        return Err(cooldown.pause(delay).into());
    }
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(CatalogAccessDenied.into());
    }
    if status == StatusCode::BAD_REQUEST {
        #[derive(Deserialize)]
        struct OAuthError {
            error: String,
        }
        let denied =
            serde_json::from_reader::<_, OAuthError>(body.take(16 * 1024)).is_ok_and(|reply| {
                matches!(
                    reply.error.as_str(),
                    "invalid_client" | "unauthorized_client"
                )
            });
        if denied {
            return Err(CatalogAccessDenied.into());
        }
        bail!("Spotify returned HTTP {status}");
    }
    ensure!(status.is_success(), "Spotify returned HTTP {status}");
    cooldown.record_success();
    catalog_lookup::read_response(body)
        .map_err(|_| anyhow!("Could not read a bounded Spotify response"))
}

fn send(request: RequestBuilder) -> Result<Vec<u8>> {
    COOLDOWN.check()?;
    PACER.wait(Duration::from_millis(500));
    COOLDOWN.check()?;
    let response = request.send().map_err(reqwest::Error::without_url)?;
    let delay = retry_delay(
        response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok()),
        Duration::from_secs(15),
    );
    response_body(response.status(), delay, response, &COOLDOWN)
}

#[derive(Deserialize)]
struct Search {
    tracks: Page,
}
#[derive(Deserialize)]
struct Page {
    offset: u32,
    limit: u32,
    total: usize,
    next: serde_json::Value,
    items: Vec<Track>,
}
#[derive(Deserialize)]
struct Credit {
    name: String,
}
#[derive(Deserialize)]
struct Album {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    restrictions: Option<IgnoredAny>,
}
#[derive(Deserialize)]
struct Track {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    name: String,
    artists: Vec<Credit>,
    album: Option<Album>,
    #[serde(default)]
    is_local: bool,
    is_playable: Option<bool>,
    linked_from: Option<IgnoredAny>,
    restrictions: Option<IgnoredAny>,
}

impl Track {
    fn credit(&self) -> Result<String> {
        ensure!(
            !self.artists.is_empty() && self.artists.iter().all(|a| valid_text(&a.name)),
            "Invalid Spotify track artist credits"
        );
        Ok(self
            .artists
            .iter()
            .map(|a| a.name.trim())
            .collect::<Vec<_>>()
            .join(", "))
    }

    fn edition(&self) -> Option<(&str, &str)> {
        let album = self.album.as_ref()?;
        if self.kind != "track"
            || album.kind != "album"
            || self.is_local
            || self.is_playable == Some(false)
            || self.restrictions.is_some()
            || self.linked_from.is_some()
            || album.restrictions.is_some()
        {
            return None;
        }
        let catalog_id =
            |id: &&str| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric());
        Some((
            self.id.as_deref().filter(catalog_id)?,
            album.id.as_deref().filter(catalog_id)?,
        ))
    }
}

fn report(req: &Request, bytes: &[u8], output: impl Write) -> Result<()> {
    let page: Search =
        serde_json::from_slice(bytes).map_err(|_| anyhow!("Invalid Spotify search response"))?;
    let page = page.tracks;
    if page.offset != 0
        || page.limit != SEARCH_PAGE_SIZE
        || !page.next.is_null()
        || page.total != page.items.len()
        || page.items.len() > SEARCH_PAGE_SIZE as usize
    {
        return catalog_lookup::write(output, PROVIDER, "ambiguous", vec![]);
    }
    let artist = identity(&req.artist);
    let title = identity(&req.title);
    let mut tracks = Vec::new();
    for item in &page.items {
        ensure!(
            item.kind == "track" && valid_text(&item.name),
            "Invalid Spotify track search item"
        );
        let credit = item.credit()?;
        let exact = identity(&credit) == artist && identity(&item.name) == title;
        tracks.push((item, credit, exact));
    }
    let Some((found, credit, _)) = tracks.iter().find(|(_, _, exact)| *exact) else {
        return catalog_lookup::write(output, PROVIDER, "no_match", vec![]);
    };
    let Some((track_id, release_id)) = found.edition() else {
        return catalog_lookup::write(output, PROVIDER, "ambiguous", vec![]);
    };
    // A duplicate ID with different metadata also invalidates the edition.
    if tracks.iter().any(|(item, _, exact)| {
        (*exact || item.id.as_deref() == Some(track_id))
            && (!*exact || item.edition() != Some((track_id, release_id)))
    }) {
        return catalog_lookup::write(output, PROVIDER, "ambiguous", vec![]);
    }
    catalog_lookup::write(
        output,
        PROVIDER,
        "matched",
        vec![Candidate {
            track_id: track_id.into(),
            release_id: release_id.into(),
            track_slug: String::new(),
            artist: credit.clone(),
            title: found.name.trim().into(),
            genre_scope: "none",
            genres: vec![],
            styles: vec![],
            track_position: String::new(),
            label: String::new(),
        }],
    )
}

pub fn run(input: impl Read, output: impl Write) -> Result<()> {
    let req = catalog_lookup::request(input)?;
    let (id, secret) = credentials()
        .context("Set ONETAGGER_SPOTIFY_CLIENT_ID and ONETAGGER_SPOTIFY_CLIENT_SECRET to use Spotify catalog search")?;
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(12))
        .build()?;
    let body = send(token_request(&client, id.trim(), secret.trim()))?;
    let token: Token = serde_json::from_slice(&body)
        .map_err(|_| anyhow!("Invalid Spotify application token response"))?;
    ensure!(
        token.token_type.eq_ignore_ascii_case("Bearer")
            && !token.access_token.is_empty()
            && token.access_token.len() <= 8192
            && token.access_token.bytes().all(|b| b.is_ascii_graphic()),
        "Invalid Spotify application token"
    );
    let bytes = send(search_request(&client, &token.access_token, &req))?;
    report(&req, &bytes, output)
}

#[cfg(test)]
mod tests;
