use super::*;
use crate::ProviderRateLimited;
use serde_json::{json, Value};

const TRACK: &str = "3n3Ppam7vgaVa1iaRUc9Lp";
const ALBUM: &str = "2up3OPMp9Tb4dAKM2erWXQ";

fn row() -> Value {
    json!({"type":"track", "id":TRACK, "name":"Late Night (Club Remix)",
        "artists":[{"name":"Áster", "genres":["Artist-level tag"]}, {"name":"B & C"}],
        "album":{"type":"album", "id":ALBUM, "genres":["Album tag"], "label":"Album label"},
        "is_local":false, "is_playable":true,
        "external_urls":{"spotify":format!("https://open.spotify.com/track/{TRACK}")}})
}

fn page(items: Vec<Value>) -> Value {
    json!({"tracks":{"items":items,"offset":0,"limit":10,"next":null,"total":items.len()}})
}

fn result(page: Value, artist: &str, title: &str) -> Result<Value> {
    let req = Request {
        artist: artist.into(),
        title: title.into(),
    };
    let mut out = Vec::new();
    report(&req, &serde_json::to_vec(&page)?, &mut out)?;
    Ok(serde_json::from_slice(&out)?)
}

#[test]
fn request_uses_the_application_grant_and_searches_only_us_tracks() -> Result<()> {
    let client = Client::builder().build()?;
    let grant = token_request(&client, "client", "secret").build()?;
    assert_eq!(grant.method(), reqwest::Method::POST);
    assert_eq!(
        grant.url().as_str(),
        "https://accounts.spotify.com/api/token"
    );
    assert_eq!(
        grant.headers()[reqwest::header::AUTHORIZATION],
        "Basic Y2xpZW50OnNlY3JldA=="
    );
    assert_eq!(
        grant.body().unwrap().as_bytes().unwrap(),
        b"grant_type=client_credentials"
    );
    let req = Request {
        artist: "Áster, B & C".into(),
        title: "Late Night (Club Remix)".into(),
    };
    let search = search_request(&client, "fixture-token", &req).build()?;
    assert_eq!(search.method(), reqwest::Method::GET);
    assert_eq!(search.url().host_str(), Some("api.spotify.com"));
    assert_eq!(search.url().path(), "/v1/search");
    let params: std::collections::BTreeMap<_, _> = search.url().query_pairs().collect();
    assert_eq!(params.len(), 5);
    assert_eq!(
        params["q"],
        "track:Late Night (Club Remix) artist:Áster, B & C"
    );
    assert_eq!(
        (params["market"].as_ref(), params["type"].as_ref()),
        ("US", "track")
    );
    assert_eq!(
        (params["limit"].as_ref(), params["offset"].as_ref()),
        ("10", "0")
    );
    assert_eq!(
        search.headers()[reqwest::header::AUTHORIZATION],
        "Bearer fixture-token"
    );
    Ok(())
}

#[test]
fn exact_credit_and_full_title_yield_only_track_and_album_identity() -> Result<()> {
    let search = page(vec![row(), row()]);
    let report = result(search.clone(), "ÁSTER,  B & C", "Late Night (Club Remix)")?;
    assert_eq!(report["provider"], "Spotify US");
    assert_eq!(report["status"], "matched");
    assert_eq!(
        report["candidates"],
        json!([{
            "track_id":TRACK, "release_id":ALBUM, "artist":"Áster, B & C",
            "title":"Late Night (Club Remix)", "genre_scope":"none", "genres":[], "label":""
        }])
    );
    for (artist, title) in [
        ("Áster", "Late Night (Club Remix)"),
        ("B & C, Áster", "Late Night (Club Remix)"),
        ("Áster, B & C", "Late Night"),
        ("Áster, B & C", "Late Night (Extended Remix)"),
    ] {
        let report = result(search.clone(), artist, title)?;
        assert_eq!(report["status"], "no_match");
        assert_eq!(report["candidates"], json!([]));
    }
    Ok(())
}

#[test]
fn unreviewed_pages_and_conflicting_or_unverified_editions_are_ambiguous() -> Result<()> {
    let check = |page: Value| -> Result<()> {
        let reply = result(page, "Áster, B & C", "Late Night (Club Remix)")?;
        assert_eq!(reply["status"], "ambiguous");
        assert_eq!(reply["candidates"], json!([]));
        Ok(())
    };
    for (key, value) in [
        ("offset", json!(10)),
        ("limit", json!(5)),
        ("total", json!(2)),
        ("next", json!("https://example.invalid/arbitrary-next")),
    ] {
        let mut search = page(vec![row()]);
        search["tracks"][key] = value;
        check(search)?;
    }
    check(page(vec![row(); 11]))?;
    for (key, value) in [
        ("id", json!("0TnOYISbd1XYRBk9myaseg")),
        ("id", json!("bad")),
        ("id", Value::Null),
        ("id", json!("3n3Ppam7vgaVa1iaRUc9L-")),
        ("album", json!({"type":"album","id":"short"})),
        ("album", json!({"type":"album","id":TRACK})),
        ("album", Value::Null),
        ("name", json!("Late Night")),
        ("artists", json!([{"name":"Another Artist"}])),
        ("linked_from", json!({"id":TRACK})),
        ("is_local", json!(true)),
        ("is_playable", json!(false)),
        ("restrictions", json!({"reason":"market"})),
    ] {
        let mut alternate = row();
        alternate[key] = value;
        check(page(vec![alternate.clone(), row()]))?;
        check(page(vec![row(), alternate]))?;
    }
    let mut incomplete = page(vec![row()]);
    incomplete["tracks"]
        .as_object_mut()
        .unwrap()
        .remove("total");
    assert!(result(incomplete, "Áster, B & C", "Late Night (Club Remix)").is_err());
    Ok(())
}

#[test]
fn response_separates_access_denial_developer_quota_and_temporary_throttling() -> Result<()> {
    let delay = Duration::from_secs(37);
    for status in [
        StatusCode::TOO_MANY_REQUESTS,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        let cooldown = ProviderCooldown::new();
        let err = response_body(status, delay, b"{}".as_slice(), &cooldown).unwrap_err();
        assert_eq!(
            err.downcast_ref::<ProviderRateLimited>()
                .unwrap()
                .retry_after_seconds(),
            37
        );
        assert!(cooldown.check().unwrap_err().deferred());
    }
    let cooldown = ProviderCooldown::new();
    let err = response_body(
        StatusCode::TOO_MANY_REQUESTS,
        delay,
        br#"{"error":{"reason":"QUOTA_EXCEEDED"}}"#.as_slice(),
        &cooldown,
    )
    .unwrap_err();
    assert!(err.is::<SpotifyQuotaExceeded>() && cooldown.check().is_ok());
    for status in [
        StatusCode::BAD_REQUEST,
        StatusCode::UNAUTHORIZED,
        StatusCode::FORBIDDEN,
    ] {
        let err = response_body(
            status,
            delay,
            br#"{"error":"invalid_client","error_description":"private details"}"#.as_slice(),
            &cooldown,
        )
        .unwrap_err();
        assert!(err.is::<CatalogAccessDenied>());
        assert!(!format!("{err:#}").contains("private"));
    }
    let err = response_body(
        StatusCode::BAD_REQUEST,
        delay,
        br#"{"error":"invalid_request","detail":"private"}"#.as_slice(),
        &cooldown,
    )
    .unwrap_err();
    assert!(!err.is::<CatalogAccessDenied>() && !format!("{err:#}").contains("private"));
    Ok(())
}
