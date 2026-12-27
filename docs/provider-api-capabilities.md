# Provider request capabilities

Reviewed against OneTagger 2.2.0 and provider documentation on 2026-11-24.
This inventory covers all twelve built-in AutoTag providers. Custom plugins
have independent contracts; the current plugin interface accepts one track per
match/enrichment call.

A **bulk lookup** accepts several independent, already known identifiers in one
HTTP request. A **release lookup** returns several related tracks belonging to
one identified release. Neither means a list of unrelated title/artist searches
can be submitted together. A search returning fifty candidates still answers
only one query. Endpoint pagination must be completed before treating a release
as a complete tracklist.

## Inventory

The worker column records the adapter limit in 2.2.0, before the shared global
thread limit is applied. `Global` means no additional adapter cap. A worker cap
is not an HTTP quota, and one song lookup can make several HTTP requests.

| Provider | Independent song requests in one call | Related data that can be shared | Workers | Current adapter and practical action |
| --- | --- | --- | ---: | --- |
| Beatport | No verified public cross-song search/bulk-ID contract available for this adapter. | Release detail and release-tracklist endpoints already used by the adapter. | Global | Searches the website, then fetches track details. Reuse release metadata across workers; keep individual searches and exact selected release IDs. Album tagging already uses a release tracklist. |
| Beatsource | No verified public bulk-song contract for the search API used here. | Search candidates already include substantial track/release metadata. | Global | One catalog query per song; enrichment is a no-op. More search results are not a batch of separate song requests. |
| Discogs | No verified API for batching unrelated database searches. | A release/master response contains its tracklist. | 1 | Already has a per-source release cache. Keep master and release namespaces separate, bound cache lifetime/size, and pace from request starts rather than response completion. Do not replace a new song's search with a fuzzy search of arbitrary cached releases. |
| Traxsource | No verified public metadata batch API for this adapter. | Tracks on the same release share a release HTML page. | 1 | Reads search, track, and sometimes release pages. Reusing a release page can reduce repeated requests; expanding concurrency needs separate evidence of service limits. |
| MusicBrainz | No general batch of independent title/artist queries verified. | A release lookup can include recordings, artists, labels and genres; browse endpoints are paginated. | 4 | Each selected release can be fetched once for several songs. Share one proactive request budget across workers; the public service allows one call per second per client/IP. Four workers must not imply four calls per second. |
| Juno Download | No verified public batch metadata contract for this adapter. | The search page already contains release tracklists. | 4 | Parses one website query per song, including related tracks. An OR search is not an equivalent replacement: truncation and changed candidate ordering can change matches. |
| Bandcamp | No verified public cross-song catalog batch contract. | Album pages expose related tracks; current adapter retrieves a selected track page. | 4 | Uses public search and page metadata. The documented OAuth API serves label/merchandise account operations, not general catalog bulk matching. |
| Spotify | **Yes for eligible applications with known Spotify IDs:** `GET /tracks?ids=...`, at most 50 IDs. Deprecated and unavailable to newer restricted Development Mode apps. | Album and artist metadata can be reused. OneTagger uses pages of ten for title search and manual ISRC choices. Automatic ISRC matching requests one result. | 1 | Search already returns full track objects. Spotify supplies catalogue metadata. Musical key requires a provider with audio analysis access. |
| iTunes | **Documented ID-based multi-entity lookup**, including comma-separated AMG IDs; not a list of arbitrary song-name searches. | Album/UPC lookup with `entity=song` returns album tracks. | 1 | Current adapter only searches, and needs no detail enrichment. Known release IDs could support a separate album lookup; the Apple Music API is a different authenticated service. |
| Deezer | No verified bulk contract for the **public REST API used by OneTagger**. | `/album/{id}` supplies shared release metadata. | 2 | Reuse album metadata with language/configuration isolation. Third-party paid wrappers and private gateway/GraphQL APIs do not establish support in this adapter. |
| BPM Supreme | No verified public bulk-enrichment contract for its authenticated catalog endpoint. | Existing album search returns several track versions. | 1 | One query per song and no detail enrichment. Several versions in one album response do not represent several independent searches. |
| Musixmatch | No verified public cross-song batch contract in the official SDK's API schema. | One song's lyric/subtitle operations are already combined by the adapter's macro request. | 1 | `macro.subtitles.get` combines several operations for **one** song. The public SDK documents per-track matcher/lyric APIs and album-track listing; its API-key contract differs from this desktop adapter. |

“No verified” records an evidence limitation, not a claim that private partner
capabilities cannot exist. Private access would need provider documentation,
credentials and end-to-end validation before implementation. No endpoint/filter
is inferred solely from an HTTP 200 response: an ignored filter may return an
unrelated default page.

Spotify Development Mode quota is shared across the account's applications.
A `429` with `QUOTA_EXCEEDED` stops requests from that Spotify source for the
current run. Other throttling responses use the retry delay. Provider fallback
can continue when Spotify defers a track.
[Spotify quota documentation](https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates)

## Additional identification services

OneTagger's optional audio recognition uses Shazam through `songrec`, separately
from the twelve metadata adapters. When several providers need the same audio
signature, they can reuse a successful recognition for up to ten minutes. The app
keeps up to 256 entries in memory. Each file keeps its own path and duration.
Distinct signatures require separate lookups, and a failed lookup can be retried.

AcoustID is not a built-in adapter in this version. Its documentation does allow
batch fingerprint **submission** and batch MBID-to-AcoustID lookup. Those are not
batch identification of several unknown fingerprints and would not speed up the
current Shazam path. The public fingerprint lookup limit is three requests per
second.

Apple Music, also not a built-in adapter, documents multiple-song lookup by
known catalog IDs/ISRCs. Integrating it would require a separate authenticated
provider, matching rules and tests. It is not a switch on the existing iTunes
Search adapter.

## Accuracy and rate limits

Keep the user's provider order, candidate ordering, matching thresholds, edition
selection and per-file write ordering. A cached response is input to the existing
matcher, never permission to accept a different release. Cache only validated
successes, use exact provider/endpoint/identifier keys and isolate credentials or
response-affecting language/market options. Share concurrent identical lookups
and bound cache size/lifetime; never turn network errors or throttling into
cached “no match” results.

Packing several IDs into one HTTP request does not necessarily consume just one
quota unit. Use each provider's documented accounting and response headers.
Independent requests can overlap only within both the global worker limit and
the provider's shared budget; honor `Retry-After` rather than increasing threads
to bypass limits.

The scheduler already pipelines different songs. Providers remain ordered for
each song so a faster lower-priority provider cannot silently replace the user's
preferred result. Album mode retains its existing selection boundaries and
identity checks. Reordering providers may improve speed for a particular library,
but changes which provider wins and is a user choice.

## Primary references

- [OneTagger 2.2.0 provider implementations](https://github.com/fantuz/onetagger/tree/v2.2.0/crates/onetagger-platforms/src) and [scheduler](https://github.com/fantuz/onetagger/blob/v2.2.0/crates/onetagger-autotag/src/scheduler.rs).
- [MusicBrainz API](https://musicbrainz.org/doc/MusicBrainz_API) and [rate limiting](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting).
- [Discogs developer documentation](https://www.discogs.com/developers/). This page returned HTTP 403 during the review; release/search behavior above is verified in the shipped adapter. Response quota headers remain authoritative.
- [Spotify Get Several Tracks](https://developer.spotify.com/documentation/web-api/reference/get-several-tracks), [2026 migration guide](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide), and [developer access update](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security). The March 9 update postponed endpoint-access changes for existing integrations; Extended Quota apps are unaffected by the migration guide. Eligibility must be checked per app.
- [Apple iTunes Lookup Examples](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/LookupExamples.html).
- [Apple Music multiple catalog songs](https://developer.apple.com/documentation/applemusicapi/get-multiple-catalog-songs-by-id).
- [Bandcamp developer API](https://bandcamp.com/developer).
- [Musixmatch official SDK schema](https://github.com/musixmatch/musixmatch-sdk/blob/master/swagger/swagger.json).
- [AcoustID web service](https://acoustid.org/webservice).

For Beatport, Beatsource, Traxsource, Juno Download, Deezer's current public REST
batch capabilities and BPM Supreme, no accessible primary bulk contract was
established during this review. The adapter source is evidence of what OneTagger
currently requests, not a guarantee about every API a provider operates.

## Recording metadata for related-track software

`onetagger-cli lookup --json` reads a single UTF-8 JSON object from standard input until EOF. Its default service is MusicBrainz. Choose a catalog with `--provider`. MusicBrainz, `itunes` (US), `itunes-gb` (UK) and `deezer` support lookups without an account. Discogs requires a personal API token. Each lookup runs without an audio file or OneTagger profile. For example, from a POSIX shell:

```sh
printf '%s\n' '{"artist":"Kraftwerk","title":"Numbers"}' | onetagger-cli lookup --json
```

A successful request prints one JSON object. MusicBrainz keeps the original schema and default invocation. An empty MusicBrainz search looks like this.

```json
{"schema":1,"provider":"MusicBrainz","status":"no_match","candidates":[]}
```

- For MusicBrainz, `matched` means the complete search page identified one distinct recording with the same artist credit and title, and the recording detail confirmed both. Case and whitespace are normalized. Edition and remix wording count. Each candidate carries `recording_id`, `artist`, `title`, `genres`, `styles` and `label`. Genres come from positive votes on the recording itself. They can be empty. MusicBrainz's release-specific labels need a release identifier. This operation leaves `label` and `styles` empty.
- `ambiguous` means more than one exact recording ID matched, or additional results existed beyond the retrieved page. A caller should skip enrichment in either case. The candidates list contains the exact IDs seen on this page. `no_match` means there was no exact match on a complete page, or the detail no longer agreed with the search index.
- Requests allow up to 8 KiB of JSON. Artist and title each allow up to 512 UTF-8 bytes and must contain visible text. One recording search retrieves up to 25 entries. Only a unique match triggers a second HTTP request.
- Submit lookups serially on the same network connection's public IP. The command waits before its first request and spaces its two GETs by at least one second. Concurrent clients share MusicBrainz's IP-wide quota. Exit status 3 signals a provider cooldown and prints the retry delay on stderr. Exit status 1 signals invalid input, a transport error or an invalid provider response. Exit status 2 denotes CLI usage errors. JSON results use exit status 0.

[MusicBrainz recording search fields](https://musicbrainz.org/doc/MusicBrainz_API/Search/RecordingSearch) · [MusicBrainz web service](https://musicbrainz.org/doc/MusicBrainz_API) · [Rate limits and identification](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting)

### Apple iTunes and Deezer

| CLI selector | Metadata returned on a unique match | Identity checks |
| --- | --- | --- |
| `--provider itunes` | The song’s primary genre in the US iTunes storefront | Distinct song and collection IDs, exact artist and full track title, fewer than 25 results on the page |
| `--provider deezer` | Genres and record label on the matched track’s release, where available | Complete search page, exact artist and edition, matching track and album IDs confirmed from the track and album detail endpoints |

These two services use schema 2. Each matched candidate carries the catalog’s own `track_id`, `release_id`, `artist`, `title`, `genres`, `genre_scope` and `label`. IDs are positive decimal strings. Apple uses `track` scope and an empty label. Deezer uses `release` scope. A release genre may describe a compilation more broadly than an individual track. Neither service supplies a style through this operation. An ambiguous search or an unconfirmed edition returns an empty candidates array. A successful identification can still have no usable tags.

Each invocation queries one service. Callers can retain evidence separately by catalog and continue with another selected service after exit code 3. Submit lookups serially and respect cooldowns. MusicBrainz's recording IDs and the numeric identifiers from the two stores belong to different catalogs. The command never opens audio, artwork or previews. Catalog HTTPS requests verify the server certificate using the bundled public roots and the operating system’s trusted certificate authorities. This supports managed networks whose issuer is installed in the system trust store. The terminal error includes the cause of a failed connection.

[Apple iTunes Search API](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/) · [Deezer API](https://developers.deezer.com/api)


### UK storefront and Discogs release evidence

Run `onetagger-cli lookup-providers --json` to list the installed lookup adapters. The offline schema 1 response has a `providers` array containing each CLI `id` and a local `configured` boolean. A configured credential still needs to be accepted by the provider.

Provider entries can also report an integer `lookup_delay_ms` for the minimum wait already enforced inside a one-shot CLI invocation before its first catalog request. Older CLIs and adapters without this capability omit the field. Provider limits and cooldowns still apply. For example, the US and UK iTunes storefronts share an Apple request budget.

Use `--provider itunes-gb` to search songs in the UK storefront. The schema 2 provider name is `iTunes GB`. The US storefront keeps the original `iTunes` name. Both storefronts use Apple's request allowance.

Use `--provider discogs` with a personal Discogs token in the `ONETAGGER_DISCOGS_TOKEN` environment variable. The CLI reads the token for this invocation and sends it in the authorization header to the Discogs API. The search sends the artist and full track title. It checks up to three release tracklists. A complete search and a single exact artist, edition title and track position are required. Compilations need a credited track artist. Broad searches and conflicting editions return `ambiguous` without tags.

A Discogs schema 2 match has `provider="Discogs"`, a numeric `release_id`, and a `track_position` such as `B2`. Discogs identifies the track by position on that release, so `track_id` is empty. Genres, styles and the single identifiable label describe the release. [Discogs API documentation](https://www.discogs.com/developers/#page:database)


### Beatport, Jamendo and Spotify US

These three opt-in services use schema 2 and need application credentials. Discovery reports a local `configured` boolean for each supported provider. Supply credentials in the environment of the calling process. Only the selected service receives its authentication material. Search requests send the artist and full title, including the edition. The lookup reads catalog metadata without fetching media URLs from the results.

| Selector and provider name | Credentials | Match and provenance |
| --- | --- | --- |
| `beatport` → `Beatport` | `ONETAGGER_BEATPORT_TOKEN`, a provider-issued catalog bearer token | Search one complete page of up to five tracks, then read at most five distinct ID-linked track details. A unique match lacking a nested release label can trigger one additional lookup of the linked release. The credited artists and full mix name must match exactly. A unique match supplies positive decimal track/release IDs, track genre, subgenre in `styles`, and the release label when present. The optional `track_slug` is a single catalog path segment for linking to the track. |
| `jamendo` → `Jamendo` | `ONETAGGER_JAMENDO_CLIENT_ID`, your Jamendo developer application ID | Search album tracks and standalone singles by artist name and full track name, with up to 25 rows of each type and the provider's full result count. A unique track supplies a positive decimal `track_id`, optional positive decimal album `release_id`, `genre_scope:"track"` and the genres in `musicinfo.tags.genres`. A confirmed single can have an empty release ID. Instruments and descriptive tags stay outside the genre list. |
| `spotify` → `Spotify US` | `ONETAGGER_SPOTIFY_CLIENT_ID` and `ONETAGGER_SPOTIFY_CLIENT_SECRET` for an authorized developer application | Use the official client-credentials grant and the US track catalog. Check one complete search page of at most ten tracks against the complete, ordered artist names joined by comma-space and the full title. A match supplies 22-character base62 track and album IDs with `genre_scope:"none"`, empty genres and an empty label. These IDs establish a recording reference for review. |

The service controls account eligibility and quotas. Jamendo receives its client ID in the HTTPS query as required by its API. Jamendo requests are spaced at least one second apart. Beatport uses an Authorization header. Spotify uses the app's client ID and secret at its token endpoint, then the returned access token for its US search. Spotify requires the owner of a Development Mode application to have an active Premium subscription. An empty or incomplete page, invalid identifier, wrong edition or multiple distinct exact tracks cannot supply catalog tags. A complete search with zero exact matches returns `no_match`. Incomplete or conflicting results can return `ambiguous`.

Exit status 3 asks callers to wait for the reported cooldown. Exit 4 means Spotify explicitly signaled that the developer application's quota is exhausted. Exit 5 means a new catalog explicitly rejected authentication or access. Stop using that provider until its quota or credentials have been addressed. Other selected catalogs can still run. Configuration and connection errors use exit 1. If an older CLI rejects `lookup-providers` with usage exit 2, `lookup --help` lists the selectors it supports. A lookup CLI without a `--provider` option supports the default MusicBrainz request. The schema 1 MusicBrainz result remains compatible.

Samik081’s beets-beatport4 integration provides public examples of the Beatport search, track and release payloads used to cross-check the adapter’s response fields. They are independent test fixtures. [Track search](https://github.com/Samik081/beets-beatport4/blob/2b4cd07d478336c4bbbba76b97ed525f71a00829/tests/fixtures/search_tracks.json) · [Track detail](https://github.com/Samik081/beets-beatport4/blob/2b4cd07d478336c4bbbba76b97ed525f71a00829/tests/fixtures/track_detail_3001.json) · [Release detail](https://github.com/Samik081/beets-beatport4/blob/2b4cd07d478336c4bbbba76b97ed525f71a00829/tests/fixtures/release_detail.json)

[Beatport API](https://api.beatport.com/v4/docs/) · [Jamendo tracks](https://developer.jamendo.com/v3.0/tracks) · [Jamendo response codes](https://developer.jamendo.com/v3.0/response-codes) · [Spotify client credentials](https://developer.spotify.com/documentation/web-api/tutorials/client-credentials-flow) · [Spotify search](https://developer.spotify.com/documentation/web-api/reference/search) · [Spotify quota modes](https://developer.spotify.com/documentation/web-api/concepts/quota-modes)

### Beatport ID and URL lookup

A CLI with Beatport ID lookup advertises `"beatport_id_lookup": 1` in the offline `lookup-providers --json` response. Use the same configured `ONETAGGER_BEATPORT_TOKEN` and `lookup --json --provider beatport` command. Add one of these selectors to the standard input JSON object.

| Selector | Example value | Other request fields |
| --- | --- | --- |
| `track_id` | `"123456"` | Optional `artist` and `title`. Each supplied field must match the track's complete ordered artist credit or full edition title. |
| `release_id` | `"234567"` | Required `artist` and `title` identify one specific edition among the release's tracks. |
| `url` | `"https://www.beatport.com/track/example/123456"` | A track URL follows track rules. A release URL follows release rules. |

IDs are positive decimal strings without leading zeroes. URLs accept HTTPS on `beatport.com` or `www.beatport.com` and use the public `/track/<slug>/<id>` or `/release/<slug>/<id>` path. The CLI extracts the ID and queries the configured catalog endpoint. Without a selector, Beatport retains the artist/title search.

On a track ID match without artist or title, the result identifies the catalog item and supplies its artist and full edition title as evidence for review. The caller should check the relationship to the local file before applying tags. For a release request, the CLI verifies the release ID and checks the complete first page of up to 12 distinct members. Every examined track detail must confirm its track ID and membership in the requested release. It never follows a pagination URL. The selected member's track genre and subgenre and the verified release's label retain their existing schema 2 fields.

A missing requested track or release, conflicting supplied metadata, or a complete release with no exact member returns `no_match`. Multiple exact members, incomplete credits for the edition, or a release whose completeness cannot be established returns `ambiguous`. Both statuses have an empty `candidates` array. Conflicting provider IDs are errors. Existing credential, cooldown and rate-limit handling applies to each request.

### Local file inspection

A CLI with file inspection advertises `"file_inspection": 1` in the offline `lookup-providers --json` response. To inspect a file, pass one UTF-8 JSON object to `inspect-file --json` on standard input and close the stream. The request accepts a single `path` containing the absolute path to a regular file, up to 64 KiB for the complete JSON request. The default reads embedded tags with the format's tag reader. WAV tag reading seeks across the audio chunk, including when the metadata follows a large recording.

```sh
printf '%s\n' '{"path":"/music/Sample.flac"}' | onetagger-cli inspect-file --json --check-audio
```

The result below shows an embedded edition and a two-second stereo stream with a matching FLAC MD5 digest.

```json
{
  "schema": 1,
  "embedded": {"status":"read","artist":"Example Artist","title":"Sample","version":"Dub Mix","isrc":"USAAA2600001","bpm":"128","key":"Am"},
  "recognition": {"status":"not_requested"},
  "audio": {"status":"decoded","frames":88200,"channels":2,"sample_rate":44100,"checksum_verified":true}
}
```

- `embedded.status` is `read` or `unreadable`. Optional tag values are strings. Treat a missing or null value as absent. Vorbis comments in FLAC and Ogg can use `VERSION` or `SUBTITLE`. Distinct edition values set `version_conflict: true`. Review those values before choosing a catalog title. A readable tag can contain only some of the fields.
- `--recognize` sends a fingerprint from up to twelve seconds near the middle of the file to Shazam. It uses the recording to obtain an artist, title and optional ISRC. A match can also include `primary_genre` and `track_url` from the same response. The genre is Shazam's broad category when available. The CLI builds the song link from the matched numeric track ID and a validated slug supplied in a Shazam URL. It removes any query or fragment. Both fields are omitted when their source is missing or invalid. Status is `matched`, `no_match` for a completed recognition with no hits, `unavailable` when a fingerprint or usable response could not be obtained, or `not_requested` by default. Compare this result with the file's tags and edition. The fingerprint request transmits the signature and its timing along with the provider client's request metadata. File contents, paths and embedded tags stay local.
- `--check-audio` decodes the selected stream locally. Status is `decoded`, `failed` with a short diagnostic when available, or `not_checked` by default. A successful check reports the native sample rate in Hz, channel count and decoded PCM frames per channel. The verifier checks declared audio lengths where available, Ogg page sequences and CRCs, MPEG Layer III frame coverage, and FLAC's decoded-audio MD5 when stored. `checksum_verified` is true only if a checksum of the decoded samples matched. Formats without an end-to-end audio checksum can contain altered but decodable samples. A stream with no declared length can end on a valid frame boundary after being shortened. Speex tags can be read, while its playback codec is unsupported.
- The three results are independent. File inspection writes a single JSON report on stdout with exit code 0, including when a component reports a failure. Invalid input, a missing file or a detected file change during inspection produces exit code 1 and a diagnostic on stderr. CLI usage errors use exit code 2. Inspection opens no application profile and writes no tags or sidecar files. Catalog lookup is a separate command.
