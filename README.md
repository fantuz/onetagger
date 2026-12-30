<p align='center'>
    <img alt='Logo' src='assets/onetagger-logo-github.png'>
</p>
<h1 align='center'>The ultimate cross-platform tagger for DJs</h1>

<h3 align='center'><b>
<a href='#installing'>Downloads</a> · <a href='CHANGELOG.md'>Release notes</a> · <a href='#building'>Build from source</a> · <a href='https://fantuz.github.io/onetagger/'>Guide</a> · <a href='https://onetagger.github.io/'>Upstream tutorials</a> · <a href='#support'>Support</a>
</b></h3>

<!-- project-badges:start -->
<p align="center">
  <!-- Build and release availability -->
  <a href="https://github.com/fantuz/onetagger/actions/workflows/build.yml?query=branch%3Amaster"><img src="https://github.com/fantuz/onetagger/actions/workflows/build.yml/badge.svg?branch=master" alt="Tests and packages" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/actions/workflows/github-code-scanning/codeql?query=branch%3Amaster"><img src="https://github.com/fantuz/onetagger/actions/workflows/github-code-scanning/codeql/badge.svg?branch=master" alt="CodeQL analysis workflow" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/releases/latest"><img src="https://img.shields.io/github/v/release/fantuz/onetagger?label=release" alt="Latest stable release" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/releases"><img src="https://img.shields.io/github/downloads/fantuz/onetagger/total?label=downloads" alt="GitHub release downloads" height="20"></a>
  <br>
  <!-- Checks on master -->
  <a href="https://github.com/fantuz/onetagger/actions/workflows/dependency-security.yml?query=branch%3Amaster"><img src="https://github.com/fantuz/onetagger/actions/workflows/dependency-security.yml/badge.svg?branch=master" alt="Dependency security checks on master" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/actions/workflows/provider-pipeline.yml?query=branch%3Amaster"><img src="https://github.com/fantuz/onetagger/actions/workflows/provider-pipeline.yml/badge.svg?branch=master" alt="Provider pipeline tests on master" height="20"></a>
  <br>
  <!-- License and repository activity -->
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fantuz/onetagger" alt="GNU GPL v3 license" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/stargazers"><img src="https://img.shields.io/github/stars/fantuz/onetagger?style=flat" alt="GitHub stars" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/forks"><img src="https://img.shields.io/github/forks/fantuz/onetagger?style=flat" alt="GitHub forks" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/commits/master"><img src="https://img.shields.io/github/last-commit/fantuz/onetagger/master" alt="Last commit on master" height="20"></a>
  <br>
  <!-- Release package architectures -->
  <a href="#installing"><img src="https://img.shields.io/badge/Windows-x64-0078d4" alt="Windows x64 packages" height="20"></a>
  <a href="#installing"><img src="https://img.shields.io/badge/macOS-Apple%20Silicon%20ARM64%20%7C%20Intel%20x86--64-333333" alt="macOS packages for Apple Silicon ARM64 and Intel x86-64" height="20"></a>
  <a href="#installing"><img src="https://img.shields.io/badge/Linux-x86--64-6e5719" alt="Linux x86-64 packages" height="20"></a>
  <a href="#first-launch-on-macos"><img src="https://img.shields.io/badge/macOS%20release-Developer%20ID%20%2B%20notarized-333333?logo=apple" alt="The macOS release app and CLI are Developer ID signed and notarized by Apple" height="20"></a>
  <a href="#macos-intel-or-apple-silicon"><img src="https://img.shields.io/badge/Homebrew-source%20install-FBB040?logo=homebrew" alt="Install the macOS app and CLI with Homebrew" height="20"></a>
  <br>
  <!-- Application components and integration -->
  <a href="docs/DEVELOPMENT.md"><img src="https://img.shields.io/badge/core-Rust-555555?logo=rust" alt="Rust application core" height="20"></a>
  <a href="client/package.json"><img src="https://img.shields.io/badge/interface-Vue%20%2B%20Quasar-176d5e" alt="Vue and Quasar interface" height="20"></a>
  <a href="#installing"><img src="https://img.shields.io/badge/packages-desktop%20%2B%20CLI-2e7d32" alt="Desktop application and command-line packages" height="20"></a>
  <a href="docs/ONETAGGER-RESULTS.md"><img src="https://img.shields.io/badge/Library%20Workbench-bridge-365aa2" alt="Library Workbench selection and results bridge" height="20"></a>
  <a href="#read-only-catalog-lookup"><img src="https://img.shields.io/badge/catalog%20lookup-JSON%20CLI-365aa2" alt="Look up catalog metadata by artist and title using the CLI" height="20"></a>
  <br>
  <!-- Contributions and support -->
  <a href="https://github.com/fantuz/onetagger/pulls"><img src="https://img.shields.io/github/issues-pr/fantuz/onetagger?label=pull%20requests" alt="Open pull requests" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/issues"><img src="https://img.shields.io/github/issues/fantuz/onetagger?label=issues" alt="Open issues" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/discussions"><img src="https://img.shields.io/badge/discussions-community-507269" alt="Community discussions" height="20"></a>
  <a href="SECURITY.md"><img src="https://img.shields.io/badge/security-policy-507269" alt="Security policy and vulnerability reporting" height="20"></a>
  <br>
  <!-- Formats, languages and safety -->
  <a href="docs/SAFETY.md#tag-writes"><img src="https://img.shields.io/badge/formats-MP3_%7C_AIFF_%7C_WAV_%7C_FLAC_%7C_M4A_%7C_Ogg-365aa2" alt="Tag formats: MP3, AIFF, WAV, FLAC, M4A and Ogg" height="20"></a>
  <a href="docs/localization.md"><img src="https://img.shields.io/badge/interface_languages-14-365aa2" alt="Interface in 14 languages" height="20"></a>
  <a href="docs/SAFETY.md#tag-writes"><img src="https://img.shields.io/badge/tag_writes-staged_copy,_then_replace-2e7d32" alt="Tag writes go to a temporary copy that then replaces the file" height="20"></a>
  <a href="docs/provider-api-capabilities.md"><img src="https://img.shields.io/badge/providers-request_capabilities-507269" alt="What each metadata provider offers" height="20"></a>
  <br>
  <!-- Toolchain and maintenance -->
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Ffantuz%2Fonetagger%2Fmaster%2Frust-toolchain.toml&amp;query=%24.toolchain.channel&amp;label=Rust%20toolchain&amp;color=555555&amp;logo=rust&amp;logoColor=white" alt="Pinned Rust toolchain" height="20"></a>
  <a href="client/package.json"><img src="https://img.shields.io/github/package-json/dependency-version/fantuz/onetagger/dev/typescript?filename=client%2Fpackage.json&amp;logo=typescript&amp;logoColor=white&amp;label=TypeScript&amp;color=3178C6" alt="TypeScript version of the client" height="20"></a>
  <a href=".github/dependabot.yml"><img src="https://img.shields.io/badge/Dependabot-weekly-025E8C?logo=dependabot&amp;logoColor=white" alt="Weekly Dependabot updates" height="20"></a>
  <a href="https://github.com/fantuz/onetagger/graphs/commit-activity"><img src="https://img.shields.io/github/commit-activity/m/fantuz/onetagger" alt="Commit activity" height="20"></a>
  <a href="https://fantuz.github.io/onetagger/"><img src="https://img.shields.io/website?url=https%3A%2F%2Ffantuz.github.io%2Fonetagger%2F&amp;label=website&amp;logo=github&amp;logoColor=white" alt="Project website" height="20"></a>
  <a href="https://github.com/Marekkon5/onetagger"><img src="https://img.shields.io/badge/fork_of-Marekkon5%2Fonetagger-6e7781" alt="Fork of Marekkon5/onetagger" height="20"></a>
</p>
<!-- project-badges:end -->

<hr>

This is the maintained [fantuz/onetagger](https://github.com/fantuz/onetagger) fork of
[Marekkon5/onetagger](https://github.com/Marekkon5/onetagger), with the original authors and license preserved.

OneTagger helps DJs enrich and organize the metadata in their own music files. AutoTagger can fetch metadata from providers including Beatport, Traxsource, Juno Download, Discogs, MusicBrainz and Spotify. The manual tag editor, keyboard-driven Quick Tag editor, and renamer support reviewing and organizing your collection.

<!-- platform-downloads:start -->
<p align="center">
  <a href="https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-windows-setup.exe"><img src="https://img.shields.io/badge/Download%20for%20Windows-x64%20installer-0078D4?style=for-the-badge" alt="Download OneTagger for Windows — x64 installer" height="28"></a>
</p>
<p align="center">
  <a href="https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-arm64.zip"><img src="https://img.shields.io/badge/Download%20for%20macOS-Apple%20Silicon%20ARM64-222222?style=for-the-badge" alt="Download OneTagger for macOS — Apple Silicon ARM64 application ZIP" height="28"></a>
</p>
<p align="center">
  <a href="https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-intel.zip"><img src="https://img.shields.io/badge/Download%20for%20macOS-Intel%20x86--64-555555?style=for-the-badge" alt="Download OneTagger for macOS — Intel x86-64 application ZIP" height="28"></a>
</p>
<p align="center">
  <a href="https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-linux-x64.tar.gz"><img src="https://img.shields.io/badge/Download%20for%20Linux-x86--64%20tar.gz-2e7d32?style=for-the-badge" alt="Download OneTagger for Linux — x86-64 application tar.gz" height="28"></a>
</p>
<!-- platform-downloads:end -->

<p align="center">
  <a href="#installing">Portable Windows EXE, CLI downloads and checksums</a> · <a href="https://github.com/fantuz/onetagger/releases/latest">Latest release notes</a> · <a href="https://github.com/fantuz/onetagger/releases">All releases</a>
</p>

The buttons download the desktop application from the latest stable release. Choose the package matching your operating system and processor; see [installation details](#installing) below.

Tag edits write to your audio files; retain backups and try a small selection before processing a collection. Online tagging contacts the selected providers, whose availability, accounts and rate limits may affect results. The inherited Spotify Audio Features page is currently unavailable; Spotify metadata tagging is a separate feature.

MP3, AIFF, WAV, FLAC, M4A (AAC, ALAC), and supported Ogg-family formats are handled by the tagging backend.

Edit Tags displays the ID3 version saved in each MP3, WAV or AIFF file. Change
the version and save to convert the tag. ID3v2.4 artist and genre values can be
edited individually. Auto Tag can embed plain lyrics in ID3, FLAC, Ogg and M4A.
Timed lyrics can be embedded in ID3 and exported as an optional LRC file.
See [playback formats and libopus terms](docs/library-performance.md#audio-playback-and-seeking).

## Installing

Download the [latest release](https://github.com/fantuz/onetagger/releases/latest) for your computer. Published packages and checksums are available without signing in to GitHub and do not expire like workflow artifacts.

| Your computer | Desktop application | Command-line tool | SHA-256 |
| --- | --- | --- | --- |
| Windows x64 | [Installer](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-windows-setup.exe) · [Portable EXE](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-windows.exe) | [CLI EXE](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-windows-cli.exe) | [Checksums](https://github.com/fantuz/onetagger/releases/latest/download/SHA256SUMS-windows-x64.txt) |
| macOS Apple Silicon (ARM64) | [Application ZIP](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-arm64.zip) | [CLI ZIP](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-arm64-cli.zip) | [Checksums](https://github.com/fantuz/onetagger/releases/latest/download/SHA256SUMS-macos-arm64.txt) |
| macOS Intel (x86-64) | [Application ZIP](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-intel.zip) | [CLI ZIP](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-macos-intel-cli.zip) | [Checksums](https://github.com/fantuz/onetagger/releases/latest/download/SHA256SUMS-macos-intel.txt) |
| Linux x64 (x86-64) | [Application tar.gz](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-linux-x64.tar.gz) | [CLI tar.gz](https://github.com/fantuz/onetagger/releases/latest/download/OneTagger-linux-x64-cli.tar.gz) | [Checksums](https://github.com/fantuz/onetagger/releases/latest/download/SHA256SUMS-linux-x64.txt) |

Extract ZIP/tar.gz packages before use. Each release includes a `SHA256SUMS-*.txt` file for each platform. Verify the downloaded asset against that file before running it. Windows packages are unsigned. Linux packages are built on Ubuntu 24.04 and require compatible glibc and ALSA runtimes. The Linux desktop executable also requires WebKitGTK 4.1; the separate CLI does not embed that webview.

The Windows installer checks for the Microsoft Edge WebView2 Runtime and runs
the bootstrapper when it is missing. The portable Windows desktop executable
needs WebView2 installed on the system. The standalone CLI does not use the
native webview; its `server --browser` command opens your system browser.

Windows may show a [Microsoft Defender SmartScreen reputation warning](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)
for unsigned downloads. A G DATA detection or quarantine is a separate event.
Don't override an antivirus detection. Verify that the download came from
[GitHub Releases](https://github.com/fantuz/onetagger/releases/latest), compare
its SHA-256 with `SHA256SUMS-windows-x64.txt`, and record the exact detection
name and affected file path from the security log. If you believe it is a false
positive, [submit the exact file to G DATA for review](https://www.gdata.de/help-en/general/GeneralInformation/submitFileAppURL/).

### First launch on macOS

Choose Apple Silicon ARM64 or Intel x86-64 from the
[official release](https://github.com/fantuz/onetagger/releases/latest).
Compare the download's SHA-256 digest with its entry in the matching checksum file.

- **Disk image**. If the release lists `OneTagger-macos-arm64.dmg` or
  `OneTagger-macos-intel.dmg`, open the image for your Mac. Drag
  **OneTagger.app** to the **Applications** shortcut, eject the disk image
  and open OneTagger from Applications. The image has its own Developer ID
  signature and stapled notarization ticket.
- **Application ZIP**. Extract it in Finder and move **OneTagger.app** to
  **Applications**. Both formats contain the same app. The CLI is a separate ZIP.

Starting with v2.6.8, the release app and CLI use Developer ID signatures and
undergo Apple notarization. The app includes a stapled ticket. macOS may need
internet access to check the standalone CLI on first use. Earlier release apps
and development builds use ad-hoc signatures.

To check the installed release app, run

```sh
codesign --verify --deep --strict --verbose=2 /Applications/OneTagger.app
spctl --assess --type execute --verbose=2 /Applications/OneTagger.app
```

If macOS rejects the app, check a fresh official download and its checksum
before proceeding. See [Apple's guidance on opening apps safely](https://support.apple.com/en-us/102445).

The signed release uses Apple's hardened runtime. Native custom platforms
must be signed by the same team or by Apple. See
[plugin safety](SECURITY.md#files-providers-and-plugins) before installing them.

For releases with an **App signing identity** link, download the manifest from
the same row as your download. To compare the installed app's CDHash with the Apple
Silicon manifest in Downloads, run the following command. For an Intel download,
use `release-manifest-macos-intel.json`. A match prints the manifest's CDHash.

```sh
cdhash=$(codesign -d --verbose=4 /Applications/OneTagger.app 2>&1 | sed -n 's/^CDHash=//p')
grep -F "\"cdhash\": \"$cdhash\"" ~/Downloads/release-manifest-macos-arm64.json
```

### Linux desktop

If the Linux native window freezes, launch `./onetagger --server --browser` to use the same local backend in your browser. From the separately extracted CLI archive, use `./onetagger-cli server --browser` instead. This avoids the native WebKitGTK display path. Include your distribution, WebKitGTK version, GPU and Wayland/X11 session when reporting a native-window issue; browser success alone does not identify its exact cause.

### Development downloads

For newer development builds, use the [Build workflow on master](https://github.com/fantuz/onetagger/actions/workflows/build.yml?query=branch%3Amaster+event%3Apush): choose a successful run and open its **Artifacts** section. Download the `onetagger-` artifact matching your platform and extract its outer ZIP to access the packages and checksums. GitHub requires sign-in for workflow artifacts, which are retained for 14 days. The `frontend` artifact is an intermediate build output, not an installable application.

Reviewed version-bump PRs trigger publication after the full GitHub build passes. Maintainers can also prepare a draft or retry publication through the [release workflow](https://github.com/fantuz/onetagger/actions/workflows/release.yml); see [release preparation and recovery](docs/DEVELOPMENT.md#artifacts-and-releases).

See [development and validation](docs/DEVELOPMENT.md) for the GitHub Actions pipeline, [safe file operations and browser sessions](docs/SAFETY.md) for file-handling details, and the [security policy](SECURITY.md) for trust boundaries and vulnerability reporting.

## Identify and check a local audio file

OneTagger CLI 2.6.0 reads the embedded artist, title, mix or version, ISRC, BPM and key. Give it one absolute path on standard input. The default operation runs locally and leaves the file untouched.

```sh
printf '%s\n' '{"path":"/music/Example Artist - Sample.flac"}' | onetagger-cli inspect-file --json
```

Add `--check-audio` to decode the selected audio stream through its end. The report counts decoded frames and reports whether a native audio checksum verified. Add `--recognize` to send an acoustic fingerprint of up to twelve seconds to Shazam. Either option can run independently. A fingerprint match is reported alongside the embedded tags so you can compare editions before a catalog lookup. [File inspection protocol](docs/provider-api-capabilities.md#local-file-inspection)

## Read-only catalog lookup

OneTagger CLI can look up an artist and full track title, including the mix name, without opening an audio file. To see which providers your CLI supports and which are configured, run this offline command.

```sh
onetagger-cli lookup-providers --json
```

For example, this query searches the UK iTunes catalog from a macOS or Linux shell.

```sh
printf '%s\n' '{"artist":"Kraftwerk","title":"Numbers"}' | onetagger-cli lookup --json --provider itunes-gb
```

Version 2.6.1 supports these catalogs. The JSON result distinguishes a match, a complete search with no match and an ambiguous edition.

| Provider ID | Evidence on a match | Configuration |
| --- | --- | --- |
| `musicbrainz` | Recording ID and voted recording genres | No account |
| `itunes`, `itunes-gb` | Song and collection IDs, primary song genre in the US or UK storefront | No account |
| `deezer` | Track and album IDs, release genres and label | No account |
| `discogs` | Release ID and track position, release genres, styles and label | `ONETAGGER_DISCOGS_TOKEN` |
| `beatport` | Track and release IDs, track genre, subgenre and release label | `ONETAGGER_BEATPORT_TOKEN`, a provider-issued catalog access token |
| `jamendo` | Jamendo track ID, album ID when present and track genres across its independent music catalog | `ONETAGGER_JAMENDO_CLIENT_ID`, your developer application ID |
| `spotify` | Spotify US track and album IDs for the exact recording credit and edition | `ONETAGGER_SPOTIFY_CLIENT_ID` and `ONETAGGER_SPOTIFY_CLIENT_SECRET`, from your authorized developer application |

Set the chosen provider’s variables in the calling application's environment. Use `lookup-providers --json` to check which adapters the installed CLI offers before making a request. recordbox uses these results as catalog evidence alongside local tags. [Protocol, service limits and source fields](docs/provider-api-capabilities.md#recording-metadata-for-related-track-software) · [recordbox](https://github.com/fantuz/recordbox)

For an explicit Beatport track, replace `123456` with the track ID from its Beatport page.

```sh
printf '%s\n' '{"track_id":"123456"}' | onetagger-cli lookup --json --provider beatport
```

You can also pass a Beatport track URL as `url`. Supply `artist` or the full edition `title` to check those fields against the catalog. A release ID or release URL requires both fields to identify a specific mix. A track-only ID confirms the catalog item. Review that evidence against the local file before applying tags. [Beatport ID lookup protocol](docs/provider-api-capabilities.md#beatport-id-and-url-lookup)

## Related projects

[rekordbox Migration Helper · Library Workbench](https://github.com/fantuz/rekordbox-migration-helper) complements OneTagger with library inspection, duplicate review and migration preparation for rekordbox collections.

Its [OneTagger bridge](https://github.com/fantuz/rekordbox-migration-helper/blob/main/docs/AUDIO-MATCHING-AND-ONETAGGER.md#onetagger-handoff) exports a JSON selection manifest or M3U of local music files. Load the manifest in **Auto tag → Input & Tags** to save a results JSON with before/after tags and provider evidence, then import it into the same Helper selection for review. The Helper independently verifies the files and stages only the fields you select. [Bridge instructions and report format](docs/ONETAGGER-RESULTS.md).

For an M3U with relative audio paths, open the playlist by its path on the OneTagger host so paths resolve relative to the playlist folder. When uploading a playlist from a browser, use absolute audio paths accessible to OneTagger, or use the folder button next to the uploaded playlist to set its base directory on the OneTagger host. Relative entries are never resolved against the server’s working directory.

Run both tools on the same computer. OneTagger writes the audio-file tags; the bridge stages approved fields in Workbench while preserving personal stars, cues and original file references. The original tag-rescan workflow remains available.

## Preview and tutorials

https://user-images.githubusercontent.com/15169286/193469224-cbf3af71-f6d7-4ecd-bdbf-5a1dca2d99c8.mp4

The [OneTagger guide](https://fantuz.github.io/onetagger/) for this fork covers finding the right remix, identifying an unfamiliar track, choosing a catalogue, adding personal tags and bringing the results into rekordbox Migration Helper. It is a static page: tag edits happen in the installed application.

Visit the [upstream website](https://onetagger.github.io/) for tutorials and feature guides. The video shows the upstream interface; use this fork's release links above for maintained downloads.


## Credits

- Marekkon5 created the original OneTagger application. [Upstream OneTagger](https://github.com/Marekkon5/onetagger)
- Bas Curtiz contributed the original idea, UI and project support.
- [Massimiliano Fantuzzi](https://github.com/fantuz) leads this fork’s development and extensive testing, security auditing, and release packaging.
- SongRec provides Shazam fingerprint generation and recognition. OneTagger uses Marekkon5’s SongRec fork. [SongRec](https://github.com/marin-m/SongRec) · [OneTagger dependency](https://github.com/Marekkon5/SongRec)
- Symphonia supplies the demuxers, audio decoders and native FLAC verification used by file inspection. Ogg Opus decoding uses libopus through the Symphonia adapter. The container check follows the Xiph Ogg page format. [Symphonia](https://github.com/pdeljanov/Symphonia) · [Opus](https://opus-codec.org/) · [Ogg framing](https://xiph.org/ogg/doc/framing.html)
- Samik081’s beets-beatport4 fixtures helped validate Beatport catalog response fields. [Pinned fixtures](https://github.com/Samik081/beets-beatport4/tree/2b4cd07d478336c4bbbba76b97ed525f71a00829/tests/fixtures)
- Read-only catalog results identify the service that supplied each recording or release. [MusicBrainz](https://musicbrainz.org/doc/MusicBrainz_API) · [Apple iTunes Search](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/) · [Deezer](https://developers.deezer.com/api) · [Discogs](https://www.discogs.com/developers/) · [Beatport](https://api.beatport.com/v4/docs/) · [Jamendo](https://developer.jamendo.com/v3.0/tracks) · [Spotify](https://developer.spotify.com/documentation/web-api/reference/search)

## Support
Report non-sensitive bugs in this fork's [Issues](https://github.com/fantuz/onetagger/issues) and use [Discussions](https://github.com/fantuz/onetagger/discussions) for questions and ideas. Include the build commit, operating system and a minimal reproduction. For suspected vulnerabilities, follow [SECURITY.md](SECURITY.md) and keep details private.

You can support the original upstream developers by donating on [PayPal](https://paypal.me/marekkon5) or [Patreon](https://www.patreon.com/onetagger)

## Building

On every platform, use the Rust toolchain pinned in `rust-toolchain.toml`, Node.js **24**, and pnpm **10.11.0**. Install CMake for the bundled libopus build and make it available on your PATH. Keep both lockfiles unchanged for a normal build. See [localization](docs/localization.md) for language coverage and catalog checks.

### Linux

If the desktop window goes blank, try `./onetagger --software-rendering`. On desktops with X11 or XWayland, `GDK_BACKEND=x11 ./onetagger` lets you compare GTK backends. The startup log identifies the backend in use.

Install dependencies: [rustup](https://rustup.rs), [node](https://nodejs.org/en/download/package-manager/), [pnpm](https://pnpm.io/installation)

**Install remaining dependencies**
```
sudo apt install -y cmake lld autogen libasound2-dev pkg-config make libssl-dev gcc g++ curl wget git libwebkit2gtk-4.1-dev
```

**Compile UI**
```
cd client
pnpm install --frozen-lockfile
pnpm run build
cd ..
```

**Compile**
```
cargo build --workspace --release --locked
```
Output will be in: `target/release/onetagger`


### Windows
You need to install dependencies: [rustup](https://rustup.rs), [nodejs](https://nodejs.org/en/download/), [Visual Studio 2022 Build Tools](https://aka.ms/vs/17/release/vs_buildtools.exe), [pnpm](https://pnpm.io/installation)

**Compile UI:**
```
cd client
pnpm install --frozen-lockfile
pnpm run build
cd ..
```

**Compile OneTagger:**
```
cargo build --workspace --release --locked
```

Output will be inside `target\release` folder.


### macOS (Intel or Apple Silicon)

With [Homebrew](https://brew.sh/) and the Xcode Command Line Tools, install the
macOS desktop app and CLI from source. The first build downloads dependencies
and compiles OneTagger on your Mac.

```sh
brew tap fantuz/onetagger https://github.com/fantuz/onetagger
brew install fantuz/onetagger/onetagger
open "$(brew --prefix fantuz/onetagger/onetagger)/libexec/OneTagger.app"
```

Upgrading an existing installation uses `brew upgrade fantuz/onetagger/onetagger`.
The `onetagger` command also opens the desktop window. Use `onetagger-cli --help` for the command-line interface.

The source formula can lag GitHub Releases while its own checks and pin update are pending. Run `brew info fantuz/onetagger/onetagger` to see the version the tap offers and `onetagger-cli --version` to see the installed CLI version. Use the [published ZIP](https://github.com/fantuz/onetagger/releases/latest) for the latest stable desktop release.

To keep OneTagger in your Finder Applications folder across Homebrew upgrades, run this once:

```sh
mkdir -p "$HOME/Applications"
ln -s "$(brew --prefix fantuz/onetagger/onetagger)/libexec/OneTagger.app" "$HOME/Applications/OneTagger.app"
```

Install Rust with rustup, Node.js 24, pnpm 10.11.0, and Xcode Command Line Tools.
Build on the architecture you intend to run; liblzma is compiled from its locked crate source:

```sh
pnpm --dir client install --frozen-lockfile
pnpm --dir client run build
cargo build --workspace --release --locked
```

### Library responsiveness and playback

OneTagger 2.2.0 adds a local SQLite metadata index, progressive Quick Tag loading,
recycled track rows and acknowledged saves. Browser playback streams original
files with byte-range seeking; native playback uses seekable decoders. Language
catalogs load on demand. See [library loading and playback](docs/library-performance.md)
for cache behavior, codec support and GitHub performance evidence.

### Browser and server mode

The desktop window and `--browser` establish their session automatically. For a headless server:

```sh
onetagger-cli server --browser
```

Without `--browser`, open the session URL printed on the terminal. Each application restart creates a new session; stale browser tabs must use the new link. Do not publish that link. The default listener remains loopback-only. See [session security](docs/SAFETY.md#browser-sessions) before using `--expose`.
