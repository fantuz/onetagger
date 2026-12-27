## Unreleased (fantuz fork)

## 2.6.10 — 2026-12-27

One download now runs natively on both Apple Silicon and Intel Macs. There is no need to choose a processor, install Homebrew or use Rosetta.

### Install OneTagger

- **Most Mac users** can open `OneTagger-macos-universal.dmg`, drag **OneTagger.app** to **Applications** and eject the disk image. The universal app ZIP contains the same stapled app.
- **Command-line users** can download `OneTagger-macos-universal-cli.zip`. The first launch may need internet access to check Apple's ticket.
- **Updating a script?** Replace `macos-arm64` or `macos-intel` with `macos-universal` in the asset name. Check the downloaded file against `SHA256SUMS-macos-universal.txt`. Earlier releases retain their original files.

### What changed behind the download

- Each Mac architecture is built and tested natively. The release verifies all four original executable slices before signing. One app and CLI submission plus one DMG submission replace four Apple submissions.
- The **App signing identity** link shows the public certificate fingerprint, hashes for both tested inputs and the finished downloads, and Apple's submission results. Signing requires a protected release tag and reviewer approval.
- Windows and Linux packaging, tag editing, audio support and library formats are unchanged.

## 2.6.9 — 2026-12-24

OneTagger 2.6.9 adds an easier Mac installation and improves how the editor handles Ogg files with existing artwork and custom DJ tags.

### Install on macOS

- Choose the **Apple Silicon** or **Intel** disk image. Open it, drag **OneTagger.app** to **Applications**, then eject the image. The app and disk image each have their own Developer ID signature and stapled Apple ticket.
- The application ZIP contains the same app. For automation, download the separate CLI ZIP. macOS may need an internet connection to verify the CLI on first use.
- The [installation guide](https://github.com/fantuz/onetagger/blob/v2.6.9/README.md#installing) covers checksum verification and the signing requirements for native plugins.

### Browser playback and Ogg editing

- Clicking **Play** twice while the browser buffers a track now keeps the original request active. If the browser cannot decode the track, OneTagger can still switch to its WAV preview. Pause and track changes still cancel the pending request.

- OneTagger checks the stream header to tell Vorbis, Opus and Speex apart when files share an Ogg extension. The editor keeps native comments, including repeated custom fields and ratings, across edits.
- Fixed an inverted check for existing cover art. An unreadable replacement image leaves the previous cover in place. Saving also checks that the destination is still an Ogg file.

### Maintenance

Updated the Rust audio, desktop and plugin libraries, the Vue interface, and the tools used for browser tests and automated builds. The new Ogg regression tests cover repeated edits, artwork removal and file size.

The [engineering guide](https://github.com/fantuz/onetagger/blob/v2.6.9/docs/development-practices.md) documents how contributors verify file recovery, provider order and tag read-back. CI checks the guide’s local links and contributor entry points.

[All changes since v2.6.8](https://github.com/fantuz/onetagger/compare/v2.6.8...v2.6.9)

## 2.6.8 — 2026-12-24

OneTagger 2.6.8 brings Apple notarization to both the Mac app and the standalone command-line tool. It also makes French and Italian provider messages more consistent.

### Choosing a Mac download

- **For the desktop app**, choose the Apple Silicon (`arm64`) or Intel ZIP. The Developer ID signature and stapled ticket let macOS check the app offline.
- **For scripts**, choose the matching `-cli.zip`. The standalone executable is signed and notarized. Keep the Mac online for its first check.
- **If you use native plugins**, check them before replacing your current installation. Library validation is enabled. Unsigned plugins and plugins signed by a different team may require a local source build.

### Language and installation help

- French and Italian messages use consistent terms for providers and tracks. The underlying tagging rules are unchanged.
- The [installation guide](https://github.com/fantuz/onetagger/blob/v2.6.8/README.md#installing) explains the desktop and CLI downloads, platform requirements and how the Homebrew source package differs from the release ZIP.

The release checks cover Intel and Apple Silicon, including the same Apple Silicon package on macOS 15 and 26. Each Mac download has a checksum and a release manifest.

[All changes since v2.6.7](https://github.com/fantuz/onetagger/compare/v2.6.7...v2.6.8)

## 2.6.7 — 2026-12-06

### Playback and Windows installation

- Native playback can retry the default audio output when you deliberately load another track after the first output failure. No idle retries run; a bad track does not reset healthy output. [Audio recovery](https://github.com/fantuz/onetagger/issues/118)
- WAV and MP4/M4A playback can read timing from the selected audio decoder when the tag reader cannot supply it. Playback no longer rejects a track solely because its display tags cannot be loaded. Regression fixtures cover 24-bit and 32-bit float WAV, AAC/ALAC, and MP4 with video before the audio track. This changes neither tag-write support nor browser codec capabilities. [Playback formats](https://github.com/fantuz/onetagger/issues/119)
- Windows package CI checks that the Start Menu shortcut targets the installed executable, opens its native window, and is removed during uninstall. This covers a disposable Windows Server 2022 runner, not the Windows 11 and G DATA compatibility report. Setup and the standalone binaries remain unsigned. [Windows qualification](https://github.com/fantuz/onetagger/issues/117)

### Installation and verification

- On Windows x64, choose Setup for Start Menu integration, the desktop EXE for portable use, or the CLI EXE for automation.
- Choose the ZIP for your Mac’s processor, or the Linux x64 archive. The versioned download table and checksum manifests are generated from the same asset list checked by the publication workflow.

The macOS apps are signed ad hoc, not notarized. See [installation and first-launch guidance](https://github.com/fantuz/onetagger/blob/v2.6.7/README.md#installing). Homebrew moves to the new tag separately after the tap’s source pin passes.

[Changes since v2.6.6](https://github.com/fantuz/onetagger/compare/v2.6.6...v2.6.7)

## 2.6.6 — 2026-12-05

- Windows Setup no longer force-closes OneTagger. If Windows will not let Setup replace the executable, Setup stops and asks you to close the app and retry. Windows packaging checks that the bundled WebView2 bootstrapper has a valid Microsoft signature.
- Windows CI checks silent install, a locked executable during upgrade, retry after the lock is released, and uninstall with unrelated files preserved. OneTagger's own Windows binaries remain unsigned; G DATA compatibility has not been verified.
- Update playback to Rodio 0.23.0 and decoding to Symphonia 0.6.1, including the matching Opus adapter. The player and Shazam fingerprint input now use the new playback source API; WAV previews remain 16-bit PCM.
- Uploaded M3U playlists can use an explicitly selected folder on the OneTagger host. Without one, a playlist with relative audio paths stops with instructions instead of guessing from the server’s working directory. Opening a host-local playlist still uses its own folder.
- Quick Tag checks whether a rating or genre changed on disk before saving that field. Conflicting edits are kept pending for review, and a rejected playlist import no longer clears the current list.
- Expand the README credit for Massimiliano Fantuzzi's development, testing, security auditing and release packaging.

[Changes since v2.6.5](https://github.com/fantuz/onetagger/compare/v2.6.5...v2.6.6)

## 2.6.5 — 2026-12-03

- Homebrew installs `OneTagger.app` alongside `onetagger` and `onetagger-cli`. You can link the app into your Applications folder to open it from Finder across Homebrew upgrades. The tap moves to v2.6.5 once the formula update for the published tag and its exact commit is merged.
- On Intel and Apple Silicon, the macOS release checks open the app from the extracted ZIP, confirm its window appears and its web interface connects, and run the extracted CLI. The same Apple Silicon ZIP is checked on macOS 26 and macOS 15.
- The macOS apps are signed ad hoc and ship without Apple notarization. Each Mac release manifest now records the signing identifier, CDHash and SHA-256 of the signed executable. [First launch and signature verification](https://github.com/fantuz/onetagger/blob/v2.6.5/README.md#first-launch-on-macos)
- On older Intel Macs, the optional restart in browser mode handles app paths that contain spaces and keeps the desktop window available if Terminal access is denied.

[Changes since v2.6.4](https://github.com/fantuz/onetagger/compare/v2.6.4...v2.6.5)

## 2.6.4 — 2026-11-30

- A matched `inspect-file --recognize` result can include Shazam’s primary genre and a validated link to the recognized recording alongside artist, title and ISRC. These fields come from the same recognition response and are optional in the existing inspection schema. [File inspection protocol](https://github.com/fantuz/onetagger/blob/v2.6.4/docs/provider-api-capabilities.md#local-file-inspection)
- Update the frontend, Windows disk listing, SQLite and audio decoding dependencies. Patch the Rust `rand` advisory on the 0.8 dependency line.

[Changes since v2.6.3](https://github.com/fantuz/onetagger/compare/v2.6.3...v2.6.4)

## 2.6.3 — 2026-11-30

- `lookup-providers --json` exposes the existing minimum wait before the first request for Apple US, Apple UK, MusicBrainz and Deezer through an optional `lookup_delay_ms` field. Applications can account for that wait when scheduling catalog lookups and preserve each service's request limits.
- `inspect-file --json --recognize --check-audio` can run the full audio check alongside Shazam recognition on systems with more than one available CPU. The report still includes both results and verifies that the file stayed unchanged during inspection.

[Changes since v2.6.2](https://github.com/fantuz/onetagger/compare/v2.6.2...v2.6.3)

## 2.6.2 — 2026-11-30

- OneTagger opens the Tag Editor, Renamer, settings and illustrated help on demand. The home background stays still, route changes respect reduced motion, and the Renamer draws its cursor only while editing.
- The waveform draws its 180 bars as one text run and updates during playback and pointer movement. The seek control supports keyboard navigation and announces the elapsed time to screen readers. Browser playback follows the audio element. Native playback stops polling when playback stops.
- Closing Quick Tag releases the right-hand controls. Reopening settings restores the selected tab.
- Quick Tag computes sort keys for new tracks as batches arrive and reuses search fields while typing. Track rows fit the scroll area without measuring on each scroll. Changing the sort preserves unsaved edits.
- Large Quick Tag folders render just the visible entries. Filtered tagging results page through indexed outcomes. The status clock stops when the run and its retry countdown finish. Developer Tools reuses the parsed log as filters change and handles empty or multiline logs.

## 2.6.1 — 2026-11-30

- Look up Beatport metadata by explicit track ID, release ID, or public track or release URL. Keep the returned catalog identity available for review when local tags are missing. Release lookup checks the credited artist and mix within the requested release.
- CLI discovery advertises `beatport_id_lookup: 1`. Existing artist/title requests and schema 2 responses continue to work.

[Beatport ID lookup protocol](https://github.com/fantuz/onetagger/blob/v2.6.1/docs/provider-api-capabilities.md#beatport-id-and-url-lookup) · [Changes since v2.6.0](https://github.com/fantuz/onetagger/compare/v2.6.0...v2.6.1)

## 2.6.0 — 2026-11-29

### Read-only file identification and audio checks

- Run `onetagger-cli inspect-file --json` with an absolute path to read embedded artist, title, edition, ISRC, BPM and key. The default is local. FLAC and Ogg inspection recognizes both VERSION and SUBTITLE and flags competing editions for review.
- Add `--recognize` to send a short acoustic fingerprint to Shazam. The JSON report keeps the provider's artist, title and ISRC separate from the file's tags, and distinguishes a completed search with no hits from an unavailable service.
- Add `--check-audio` to decode the selected stream and check its frame and container boundaries. The report includes the PCM frame count, sample rate, channels and whether a native decoded-audio checksum matched. No audio device is required.
- Applications can discover schema 1 file inspection with `lookup-providers --json`. Inspection leaves the source file untouched and rejects a detected file change during reading.

### Additional catalog coverage

- Beatport lookup checks the exact credited artists and mix edition and returns the track genre, subgenre and linked release label where available. Use a provider-issued catalog token.
- Jamendo searches both album tracks and standalone singles. It returns a verified catalog track ID and the track’s own genre tags using a developer application ID.
- Spotify US identifies a recording by track and album IDs using an authorized developer application. Callers can retain this identity even when no genre or label is supplied.
- Discovery reports which of the eight catalog selectors are locally configured. Temporary throttling, explicit Spotify quota exhaustion and rejected catalog access have distinct CLI exit codes.

[File inspection protocol](https://github.com/fantuz/onetagger/blob/v2.6.0/docs/provider-api-capabilities.md#local-file-inspection) · [Catalog protocol](https://github.com/fantuz/onetagger/blob/v2.6.0/docs/provider-api-capabilities.md#beatport-jamendo-and-spotify-us) · [Changes since v2.5.0](https://github.com/fantuz/onetagger/compare/v2.5.0...v2.6.0)

## 2.5.0 — 2026-11-29

### Catalog lookup for DJ libraries

- Applications can run `onetagger-cli lookup-providers --json` to discover which services the installed CLI supports and whether a Discogs token is configured. Discovery runs offline.
- Choose `--provider itunes-gb` for UK song genres. The existing `itunes` selector uses the US storefront. Results identify the storefront, song and release.
- Choose `--provider discogs` for release genres, styles and label. Set `ONETAGGER_DISCOGS_TOKEN` before launching the calling application. OneTagger checks the credited artist, full mix title and track position. Multiple plausible editions are reported as ambiguous.
- Catalog HTTPS requests can verify managed networks through the operating system’s trusted certificate authorities. On Linux, the packaged recordbox review and the new CLI retrieved a UK song genre and saved its source separately from the library’s own genre.

[Catalog lookup guide](https://github.com/fantuz/onetagger/blob/v2.5.0/docs/provider-api-capabilities.md) · [Changes since v2.4.0](https://github.com/fantuz/onetagger/compare/v2.4.0...v2.5.0)

## 2.4.0 — 2026-11-28

### Read-only catalog lookup

- Library tools such as recordbox can look up one recording with `onetagger-cli lookup --json`. Pass the catalog artist and full track title, including the mix or edition, on standard input. The command requires no provider account and runs without opening audio files, editing tags, or initializing a OneTagger profile.
- MusicBrainz is the default and returns voted recording genres with a recording ID in schema 1. Choose `--provider itunes` for the US storefront’s primary song genre, or `--provider deezer` for genres and the label of the verified release. Both return source track and release IDs in schema 2.
- The CLI reports ambiguous or missing matches separately from service failures. It checks edition names and refuses incomplete result sets. Clients can handle provider throttling using exit code 3. Transport errors include the underlying cause and omit the lookup URL.

[Lookup protocol and examples](https://github.com/fantuz/onetagger/blob/v2.4.0/docs/provider-api-capabilities.md) · [Full changes since v2.3.0](https://github.com/fantuz/onetagger/compare/v2.3.0...v2.4.0)

## 2.3.0 — 2026-11-28

### WAV and Edit Tags

- Save WAV tags without flattening cue labels, associated data or wave lists. Preserve audio and other RIFF chunks, and write INFO metadata inside the WAVE container.
- Read WAV comments as structured ID3 comments, so a legacy RIFF comment can be saved in ID3v2.3 or ID3v2.4. The version switch follows the selected file. Change it and save to convert an MP3, WAV or AIFF tag.
- Edit native ID3v2.4 artists, genres and other text lists one value at a time. Commas within a value stay part of that value.
- Read valid year, month and full-date tags from supported formats. Carry the available date precision into ID3 upgrades and preserve compatible legacy date fields when converting to ID3v2.3.
- Keep each date from its first selected Manual Tag match. Use the available month when sorting provider results by release date.

### Lyrics, playback and providers

- Fill or replace plain lyrics in FLAC, Ogg and M4A according to the overwrite setting. Timed and plain ID3 lyrics have separate controls. Optional LRC exports preserve existing sidecar files.
- Play mono and stereo Ogg Opus, seek within tracks, and generate waveforms and browser previews. Speex remains available for tag editing.
- Distinguish an exhausted Spotify developer quota from temporary throttling. Spotify catalogue tagging retains partial release dates, checks the duration of ISRC matches when enabled, and shows the fields its adapter can supply.
- Verify the selection and results exchange against the current Library Workbench bridge. Existing report versions remain supported.

[Full changes since v2.2.3](https://github.com/fantuz/onetagger/compare/v2.2.3...v2.3.0)

## 2.2.3 — 2026-11-26

### Tags and artwork

- Overwriting a user-defined ID3 text field now replaces duplicate values with the same description across text encodings. Reopening the file shows the replacement.
- ID3v2.3 release dates retain their month and day after saving and reopening, including leap days. Overwriting with a year clears the previous day and month.
- Embedding artwork creates or replaces a separate cover file only when **Save cover** is enabled. With the option off, existing folder artwork is preserved.

### Music providers

- Spotify Development Mode searches request at most ten tracks per page and still consider up to twenty for artist/title matching. A missing popularity value produces no popularity tag. A reported zero remains zero. Available genre and label metadata can still be used.
- Shazam recognition reuses successful matches for identical audio fingerprints across provider attempts. Concurrent lookups for the same fingerprint share a request. Errors and unmatched fingerprints remain eligible for retry.
- Beatport surfaces rate limits and search errors and retains matches already found before a later failure. A successful search with no candidates still shows **No match**.
- Beatsource catalog searches now request the intended 100 results and report HTTP errors before trying to decode the response.

[Full changes since v2.2.2](https://github.com/fantuz/onetagger/compare/v2.2.2...v2.2.3)

## 2.2.2 — 2026-11-25

- Consolidate the eight open Dependabot updates: Wry 0.55.1, webbrowser 1.2.7, clap 4.6.9, minify-html 0.16.5, id3 1.17.4, regex 1.13.2, Vite 8.3.8, Vue 3.5.46, Quasar 2.35.5, vue-i18n 11.4.23 and setup-python 7.1.0. Regenerate both lockfiles on GitHub and retain the existing browser target when upgrading Vite. Compare RustSec and npm advisory reports against the base commit in CI.
- Add an adjustable provider slowdown (1–10×, default 2×) to Advanced settings and `--provider-slowdown` to the CLI. Apply it to shared request budgets for all twelve built-in providers and to worker limits, including existing profiles and album tagging. Default MusicBrainz requests start at least two seconds apart. Discogs custom rates can lower, but cannot disable, the authenticated/anonymous ceilings.
- Back off further after repeated 429/503 responses, respect longer Retry-After delays, and stop recursive Musixmatch token requests after a challenge. Refresh status clocks once per second and explain that matching pace includes cache hits and is not an HTTP request counter.
- Require custom provider compatibility 46 after extending the Rust configuration layout; reject older plugin binaries before passing configuration to them. Custom providers need rebuilding against this source.
- Address audit findings with cookie 0.18.3, crossbeam-epoch 0.9.20, quinn-udp 0.5.16, rkyv 0.7.46, url 2.5.9, webpki-roots 1.0.10 and rusqlite 0.41.0 / bundled SQLite 3.54.1. The unsupported rkyv 0.7 archive-validation advisory remains transitive through the HTML minifier; see the dependency security assessment.
- Test repeated QuickTag and Edit Tags saves with open decoders on Linux, Windows and both macOS architectures for MP3, WAV, AIFF, FLAC, Ogg Vorbis, AAC and ALAC. Verify persisted ratings/genres, unchanged decoded audio, Unicode paths and cleanup of staging files.
- Fix the AIFF decoder reading eight bytes beyond its sound payload, which could play tag headers as four extra samples or lose the final packet without a trailing tag. Correct the pinned demuxer's input length in a read-only view; leave the file and tag writer unchanged.
- Build the frontend once for packaging, browser and localization checks. Keep localized workflows parallel with native jobs and include them in the Build success gate used for releases. Retain compiled Rust dependencies after failed tests or packaging; keep workspace outputs outside that cache.

- Ad-hoc sign macOS app bundles and verify each final ZIP after extraction. Install the desktop and CLI executables directly from source using the OneTagger Homebrew formula.

[Full changes since v2.2.1](https://github.com/fantuz/onetagger/compare/v2.2.1...v2.2.2)

## 2.2.1 — 2026-11-24

- Fix Windows tag saves while an audio decoder has the original file open, including tracks selected before playback starts. Close the staging writer and use the pinned Rust toolchain's Windows rename fallback for atomic replacement; retain the original on genuine access/sharing failures and retry short sharing locks within a bounded interval.
- Show and log the complete Quick Tag save error, including the Windows error and file path. Keep failed edits pending and confirm success only after the saved tags are available.
- Share successful release-detail requests across Beatport, MusicBrainz, Deezer and Traxsource workers, and reuse Spotify album/artist details within the authenticated source. Concurrent requests for the same data share one fetch; different releases can progress independently. Each response cache is bounded to 256 entries with a ten-minute lifetime. Failed or incorrectly identified responses are not reused.
- Keep Discogs master IDs separate from release IDs and bound its existing release cache. Pace Discogs and iTunes from request starts, allowing network time to count toward the interval. Share MusicBrainz's one-request-per-second budget across workers and sessions, including retry cooldowns.
- Preserve provider order, candidate selection, matching thresholds and per-file write ordering. Document all twelve built-in providers' bulk-lookup support and limitations, including Spotify app eligibility and the difference between multiple results and multiple independent requests.
- Validate request coalescing, unchanged metadata and actual HTTP request counts with a loopback fixture on GitHub. Benchmark figures describe synthetic release enrichment and do not predict live whole-library speed or change match accuracy.

[Full changes since v2.2.0](https://github.com/fantuz/onetagger/compare/v2.2.0...v2.2.1)

## 2.2.0 — 2026-11-24

- Cache Quick Tag metadata in an incremental, local SQLite index. Re-read changed files, retain existing separator behavior, and fall back to direct reads if the disposable cache is unavailable.
- Show Quick Tag results progressively with cancellable loading and recycled rows in detailed and compact views. Stop traversal at the normal 500-file cap. Treat search text literally and avoid repeated sorting for each fast batch.
- Acknowledge Quick Tag writes by request and file. Retain unconfirmed edits after errors or disconnections, and wait for confirmed saves before autosave navigation or exit.
- Stream original audio to the browser with HTTP byte-range support, using server-issued IDs for validated tracks. Use a bounded disk WAV preview when its codec is unsupported, and avoid opening the server's audio device for browser playback.
- Use streaming, seekable native decoders, including AIFF and ALAC. Cache RMS waveform summaries, cancel obsolete waveform work, follow actual playback position and accept zero volume.
- Load the selected language and English fallback at startup; fetch other catalogs and Quasar language packs on selection. Keep all 14 interface languages in packaged builds.
- Stop repeated singleton access from creating extra player instances and timers. Move filesystem, decoder, renaming and manual-result work off network workers with bounded admission.
- Add synthetic codec, index, save-failure, large-library and language-loading regressions plus GitHub metadata-cache measurements. See [library loading and playback](https://github.com/fantuz/onetagger/blob/master/docs/library-performance.md) for behavior and limits.

[Full changes since v2.1.5](https://github.com/fantuz/onetagger/compare/v2.1.5...v2.2.0)

## 2.1.5 — 2026-11-20

- On Linux, OneTagger waits for its local listener before opening the desktop window. Launch with `./onetagger --software-rendering` to use software rendering from the first frame. If WebKit's page process exits, it reopens the session with software rendering. A second failure within a minute presents native controls to reopen the view or continue in a browser.
- The interface reconnects after a dropped WebSocket and can recover the current run summary. Settings, tagging and stop requests can run without opening an audio device.
- In Auto Tag results, **Retry unfinished lookups** reruns only partial and deferred files. The queue retains outstanding fields and Library Workbench track IDs. A countdown shows when a rate-limited provider can be tried again.
- In Auto Tag advanced settings, **Rotate first provider between tracks** lets different tracks start at different providers. Each track then follows the configured order around the list. Ordered matching remains the default. iTunes now honors HTTP 429 retry delays.

[Full changes since v2.1.4](https://github.com/fantuz/onetagger/compare/v2.1.4...v2.1.5)

## 2.1.4 — 2026-11-20

### Library integrity

- Album tagging checks each selected file against the release using recording identity or an unambiguous title match, available artist evidence, and the configured duration and confidence limits. Track and album passes count each file once in progress.
- Quick Tag preserves other players’ ID3 ratings and play counters. Clearing stars also clears the Windows Media Player compatibility rating.
- M3U imports preserve literal filenames and decode local file URIs once. Large Quick Tag playlist exports append paths in one pass. The CLI accepts a single audio file as well as a playlist or directory.

### Providers and status

- AutoTagger distinguishes partial writes and deferred lookups. Ordered fallbacks can supply outstanding fields, and a rate limit alone no longer sends a file to the failed-files folder. Workbench reports retain their compatible status fields and add retry evidence.
- MusicBrainz enriches the selected release edition. Manual Tag groups duplicate results while retaining distinct editions. Oldest and Newest prioritize dated releases.
- The live status screen counts each track incrementally, displays the newest results without shifting the entire list, and offers a filter for partial or deferred tracks.

[Full changes since v2.1.3](https://github.com/fantuz/onetagger/compare/v2.1.3...v2.1.4)

## 2.1.3 — 2026-11-19

Maintenance release updating the application, CLI, Windows installer and macOS bundle versions. This repackages [v2.1.2](https://github.com/fantuz/onetagger/releases/tag/v2.1.2) without application or third-party dependency changes.

[Full changes since v2.1.2](https://github.com/fantuz/onetagger/compare/v2.1.2...v2.1.3)

## 2.1.2 — 2026-11-19

### AutoTagger

- Continue searching with the next enabled provider when a provider is rate limited.
- Initialize providers independently so a slow startup does not delay other providers.
- Show each provider’s observed lookup pace and count of deferred lookups. The pace includes completed attempts that found no match.

### Build validation

- Share one Apple Silicon runner between scheduler tests, benchmarks and native packaging, retaining all native platforms and benchmark reports. Allow 60 minutes for the combined job, with the scheduler step bounded to 10 minutes.

[Full changes since v2.1.1](https://github.com/fantuz/onetagger/compare/v2.1.1...v2.1.2)

## 2.1.1 — 2026-11-19

### AutoTagger

- Use the displayed order of enabled provider cards for each track's search priority. Drag cards to change priority. Re-enabling a provider uses its current position.
- Apply **Skip tagged** using the marker first read for each file. Multiplatform and album tagging can continue after the current run writes its own marker. Files with an existing AutoTagger marker are skipped before forced Shazam recognition.

### Windows

- Reduce the installer download by about 64% in GitHub builds by removing the bundled Visual C++ Redistributable. Reuse an installed WebView2 Runtime and run the bootstrapper when needed.
- Verify executable versions and exercise silent installation and uninstallation in GitHub CI.

### Dependencies

- Update the locked Tokio version to 1.54.1.

[Full changes since v2.1.0](https://github.com/fantuz/onetagger/compare/v2.1.0...v2.1.1)

## 2.1.0 — 2026-11-19

OneTagger now offers 14 interface languages in the desktop app and browser mode.

### Interface languages

- Add Portuguese for Portugal and Brazil, Czech, Polish, Japanese, and Arabic. The Portuguese options use region-specific wording and plural rules.
- Revise Greek navigation, tagging messages, file operation prompts, and in-app help.
- Mirror the interface in Arabic. File paths, renamer templates, and the playback waveform retain their left-to-right order.
- Bundle the catalogs and Quasar control translations for offline use. Language choice is saved per client.

### Dependencies

- Update Tokio to the 1.51.6 LTS patch release. Terminal styling remains available on Windows with Crossterm's event support disabled.
- Update the Vue Router, Quasar extras, ID3, Clap, Muda, and convert_case dependencies included since v2.0.0.

[Full changes since v2.0.0](https://github.com/fantuz/onetagger/compare/v2.0.0...v2.1.0)

## 2.0.0 — 2026-11-19

OneTagger 2.0.0 brings seven new interface languages to the desktop app and browser mode, along with a faster way to handle provider fallbacks in AutoTagger.

### Interface languages

- Use Italian, French, Dutch, German, Spanish, Greek, or Russian alongside English. OneTagger remembers your language choice. The translations cover navigation, settings, in-app help, and common tagging messages, and are bundled for offline use.
- Long translated navigation labels remain reachable with scroll controls. English is available as the fallback for unsupported locales and missing messages.

### AutoTagger

- When a provider returns no match, a track can move to the next provider immediately while other tracks are still being processed. Each track keeps the configured provider order and first-match behavior, and requests respect the provider and global concurrency limits.
- Album tagging retains its grouped processing. Tagging results, report formats, and the reviewed rekordbox Migration Helper import workflow remain compatible.

### Release and validation

- GitHub validates the application and CLI packages for Windows x64, Linux x64, Intel macOS, and Apple Silicon. CI covers the localized workflows in Chromium, Firefox, and WebKit, the Linux native WebView, and provider scheduling tests and benchmarks on all four build platforms.
- A successful build of `master` can now publish a pending version even if a later commit introduced a CI fix. The publisher verifies artifacts and their checksums before publishing.

**Full changelog** [v1.7.4…v2.0.0](https://github.com/fantuz/onetagger/compare/v1.7.4...v2.0.0)

## 1.7.4 — 2026-11-18

- Let Autotagger steps fit their content instead of reserving a fixed viewport-sized panel, so short settings pages and hidden options release unused space.
- Reset scrolling when switching Autotagger steps or presentation modes, and prevent outgoing and incoming pages from stacking during navigation.
- Keep the step navigation bar fixed while preserving access to Start and CLI controls.
- Remove redundant per-update scroll-style timers and animated step-height transitions.
- Give advanced toggles accessible names and align the native minimum window width with the frontend's 1200-pixel requirement.
- Expand layout regression coverage for scrolling, conditional fields, route navigation and window resizing across Chromium, Firefox and WebKit on Linux, plus Chromium on Windows.
- Extend the real Linux executable's UI checks with resized navigation, layout assertions and system/WebKit diagnostics.

The separate Linux native-window freeze investigation is deferred; this release does not claim to resolve it. Browser mode (`onetagger --server --browser`) remains available.

## 1.7.3 — 2026-11-17

- Add opt-in tagging-results JSON in AutoTagger and the CLI, recording actual before/after tags, provider attempts and file identity for reviewed imports into rekordbox Migration Helper.
- Accept Helper selection manifests to keep tagging within the selected files and preserve the selection identity in the report.
- Extend negotiated version-2 reports with stored label and composer metadata. Older selection manifests retain the original five-field version-1 report; this does not add automatic composer lookup by providers.
- Acknowledge Stop requests, show stopping/stopped states, preserve partial progress and ignore updates after completion. Keep blocking progress reception off the async runtime and prevent overlapping browser runs from resetting cancellation.
- Recheck cancellation after provider lookups and before tag writes, and skip queued album work after Stop. Already-running requests and writes may need to finish.
- Filter successful paths once per provider batch, reducing repeated scans while preserving provider fallback and multiplatform behavior.
- Use stable provider IDs for draggable cards and keep checkbox clicks out of drag gestures.
- Verify the real producer-to-importer round trip on GitHub, including MP3/M4A, duplicate selected IDs, provider fallback, legacy reports, cancellation and stale-file rejection. Keep the Helper importer revision pinned.
- Expand browser regression coverage to 60 test executions across Chromium, Firefox and WebKit, including mouse/keyboard controls and cancellation. Exercise the actual Linux executable through WebKitGTK with three navigation cycles and 48 checkbox toggles; stabilize the native test's scrolling around page transitions and fixed navigation.
- Add the README credit: Build pipelines and security audit by Massimiliano Fantuzzi.

Native Linux CI uses a virtual display and does not establish a fix for every Wayland/GPU-specific freeze. Results reports support reviewed Helper imports; they do not directly update a live rekordbox database.

## 1.7.2 — 2026-11-17

- Keep album tagging within the selected playlist/file set, including when neighbouring tracks share the same folder.
- Keep final success/failure results disjoint across provider fallbacks, preventing successful tracks from entering failed-file moves or playlists.
- Preserve existing MP4/M4A artwork when a replacement download is unavailable or invalid; validate downloaded images before replacing covers.
- Retain editor changes until the matching save acknowledgement, preserve failed edits for retry, and wait for successful autosave before switching tracks or pages.
- Allow first-time ID3 saves in the tag editor while continuing to reject corrupt tags and I/O errors.
- Add backend file-integrity regressions and 45 browser test executions across Chromium, Firefox and WebKit, covering session handling, editing, failed/delayed saves, retries, disconnects and navigation.
- Refresh locked Rust/frontend dependencies, including Wry, scraper, Quasar and vue-tsc; adopt TypeScript 6 with bundler module resolution and compatible editor payload types.
- Reuse pnpm and Python package caches and automatically remove Rust caches belonging to closed pull requests.
- Refresh README badges and platform download links, document the rekordbox Migration Helper handoff, and update build/security audit credits.

## 1.7.1 — 2026-11-16

First published release of the maintained fantuz fork, based on upstream OneTagger 1.7.0. Original authorship and the GPL-3.0 license are preserved.

### Tagging and file handling

- Fix Beatport token refresh deadlocking after expiry; concurrent workers share one refresh and failed refreshes remain retryable.
- Enforce duration filtering in fuzzy matching as well as exact matching.
- Stage tag updates beside the original and publish only after successful writes and synchronization.
- Preserve malformed-tag and I/O errors instead of replacing unreadable ID3 metadata with an empty tag.
- Preflight renamer collisions, preserve source paths on failed moves, and show per-file outcomes in the UI/CLI.
- Preserve unrelated files in the Windows installation folder during installation and removal.

### Credentials and browser sessions

- Remove provider authentication payloads from debug logs, redact credential-bearing debug output, and strip Musixmatch token URLs from request errors. Logs from older builds are not scrubbed.
- Authenticate browser, WebSocket and media access with per-process sessions and same-origin checks; redact command payloads from error logs.
- Escape renamer template previews and display release-note text without interpreting HTML.

### Builds and downloads

- Publish desktop and CLI packages for Linux x64, Windows x64, macOS Intel and macOS Apple Silicon, plus a Windows installer, platform checksums and source manifests.
- Automate releases after validated version-bump PRs. Publication verifies artifacts from the exact successful master build and supports resuming an incomplete draft.
- Synchronize VERSION, application/CLI versions, the macOS bundle and Cargo lockfile; derive the Windows installer version from the application.
- Refresh Quasar, its Vite plugin, Vue Router and the Rust time dependency with reviewed lockfiles. Pin Rust and both dependency lockfiles; run tests, Clippy, frontend typechecks and native release builds on GitHub.
- Validate release tooling and package manifests in CI, and group routine Dependabot updates by ecosystem.
- Update download badges and installation links, document release recovery and security reporting, and retain upstream attribution and provider-repository links.

### Usage notes

- Keep library backups and try a small selection before bulk editing. See the documented file-operation guarantees and limitations.
- A valid application session retains filesystem access with the server account's permissions; this release does not add a per-user or library-folder sandbox.
- Online provider availability is not covered by offline CI. The inherited Spotify Audio Features page remains unavailable; Spotify metadata tagging is a separate feature.

# 1.7.0
**(03.08.2023)**

### Auto Tag:
- Updated Beatport to support the new site
- Improved match rates
- Selectable overwrite
- Internal refactor to how tags work
- Explicit tag
- BPMSupreme > Latino

### Quick Tag:
- **Multiple files mode**
- Thin view mode
- External player support

### Renamer:
- Fixed input updating
- BPM in MP4

### Other:
- Various bug fixes and improvements in all sections


# 1.6.0
**(14.04.2023)**

### OneTagger:
- Support for WAV (ID3) and OGG files

### Auto Tag:
- **Android version**
- Added Bandcamp
- Added Musixmatch
- Added Deezer
- Lyrics support
- Logging in custom platforms
- Stop button
- Better platform info (supported tags, whether auth is required)
- Profiles (multiple configurations)

### Other
- Many bug fixes in all sections
- Dropped dependency on libsndfile, so compilling 1T should be less painful and more portable


# 1.5.1
**(31.10.2022)**

### OneTagger:
- Older MacOS warning and server version restart

### Auto Tag:
- HOTFIX: Make sure the Move files feature is more safe


# 1.5.0
**(14.10.2022)**

### OneTagger:
- **Rewrite entire frontend to Vue3 + Typescript**

### Auto Tag:
- Only write year
- Track/disc number/total tags
- BPMSupreme, iTunes improvements
- Tag each track using multiple platforms
- Merging styles and genres fixes
- Regex title cleanup
- Move failed/successful files

### Audio Features:
- Spofiy rate limits
- Bug fixes

### Quick Tag:
- List of failed files with reasons


# 1.4.0
**(20.04.2022)**

### OneTagger:
- Added Auto Rename tab (rename your files by to your tags)
- CLI version

### Auto Tag:
- Internal platform system redesign
- Custom platforms support (https://github.com/Marekkon5/onetagger-platform-template/)
- Update Spotify implementation
- Improved match rates, less skipped files
- Various minor platform fixes
- Added reason of failure into status list

### Quick Tag:
- Redesign
- Sorting
- Multiple genres
- File browser
- Subgenres


### Other:
- Windows install to registry
- New logging system
- Split to bunch of different crates
- Minor improvements and bug fixes


# 1.3.0:
**(18.11.2021)**

### Auto Tag:
 - Match by exact ID for Discogs, Beatport
 - Filename template fixes
 - Duration tag
 - `VINYLTRACK` Tag for Discogs
 - Discogs now faster for smaller batches
 - Album artist tag
 - iTunes, Musicbrainz, Beatsource and Spotify support
 - Beatport subgenres, more tags
 - Meta tag
 - Remixer tag
 - Track number tag
 - ISRC tag
 - Shazam to find songs without tag and filename parsing
 - Filter in status page

### Audio Features:
 - Added popularity tag
 - Renamed danceability value to `dance-high, dance-med, dance-low`

### Quick Tag:
 - Internal rewrite, cleaner code, more stable
 - Search and filter

### Tag Editor:
 - CTRL + S
 - Filtering
 - Refactored some code

### Other:
 - General UI improvements
 - Windows: Replace CEF with webview2 - smaller install sizes, more portable.
 - `--expose` command line option to make the server listen on 0.0.0.0
 - Updated dependencies
 - Bug fixes
 - .mp4 Extension support


# 1.2.1:
**(03.07.2021)**

### Auto Tagger
- Fixed bug in 1.2.0 causing Beatport and Traxsource having low match rate

### Other
- Added more info to logs for debugging
- Fixed path pickers not opening with bad path


# 1.2.0
**(02.07.2021)**

### Shared:
- Added M3U playlist support with drag and drop

### Auto Tag:
- Added catalog number, track ID, release ID, version, URL tags
- Added duration matching (WARNING: strict, should be used only in specific situations)
- Tag files without metadata (using filename with custom templates)
- Single page design changes
- Improved matching rates, bug fixes

### Quick Tag:
- Option to load recursively

### Tag Editor:
- Minor design changes

### Other
- Benchmark mode (for testing / debugging purproses, can be ran with `--benchmark` command line argument)
- If you specify path as command line argument, it will be automatically prefilled.



# 1.1.0
**(31.05.2021)**

### Shared:
- Added MP4/M4A support

### Auto Tag:
- Redesign
- Better status page
- Single page setup (enable in settings)
- Camelot key notation
- Juno Download is single thread now
- Bug fixes and improvements related to matching

### Audio Features:
- Fix searching in some edge cases
- Cache Spotify token

### Quick Tag:
- Player UI improvements
- Autosave, Autoplay (can be enabled in settings)
- Bug fixes

## **WARNING: Due to many breaking changes, SETTINGS WILL BE RESET TO DEFAULT. This will hopefully not happen in future again. Sorry for the inconvenience.**



# 1.0.0
**(13.05.2021)**

First public release

