# Development and GitHub validation

The application remains a Rust workspace with a Vue/Quasar frontend. Python is used for small portable CI utilities; the tagging engine is not being rewritten.

## Reproducible dependencies

- Rust is pinned by `rust-toolchain.toml` (1.100.0).
- Native builds use CMake to compile bundled libopus.
- The frontend uses Node.js 24 and pnpm 10.11.0 (`client/package.json`).
- Commit `Cargo.lock` and `client/pnpm-lock.yaml` whenever dependency declarations change.
- Normal builds use `cargo ... --locked` and `pnpm install --frozen-lockfile`. CI never runs `cargo update` or an unlocked frontend installation as part of validation.

Resolve intentional dependency changes separately, review the resulting lockfile diff, then run the complete matrix. GitHub Actions are pinned to reviewed commit SHAs; Dependabot tracks future action and package updates.

Dependabot groups routine minor/patch version updates for Actions and the frontend, and patch updates for Cargo. Cargo minor updates remain separate because a `0.x` minor change can break Rust APIs; major upgrades also remain separate for compatibility review. Security-update PRs may arrive separately. Grouping reduces duplicate builds but does not establish compatibility: review every manifest and lockfile diff, including changes beyond the dependency named in a PR title.

## Build and checks

Build the frontend first because the Rust UI crate embeds `client/dist`:

```sh
pnpm --dir client install --frozen-lockfile
pnpm --dir client run build
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked
cargo build --workspace --release --locked
```

The Build workflow first runs `cargo metadata --locked --format-version 1` in the frontend job to catch inconsistent Rust lockfiles before starting native builds. It then runs the checks above on Ubuntu 24.04 x64, Windows Server 2022 x64, macOS 15 Intel, and macOS 26 ARM64. Browser UI tests run alongside the native matrix using the same frontend artifact. `Required checks` fails unless the frontend, browser UI tests, localized workflows, release assets and every platform pass. Draft pull requests run only the Linux and Windows parts, as described below. Configure that check as required in the repository ruleset before merging.

The ARM Build job also runs the production scheduler tests and benchmarks before the full Rust suite, retaining the same assertions and 30-day reports. Linux, Windows and Intel macOS keep their separate **Provider pipeline** jobs. This shares one free hosted ARM allocation between scheduler validation and packaging; it does not guarantee runner availability. ARM scheduler coverage moves from macOS 15 to the native Build job's macOS 26 image. See [provider scheduling validation](provider-pipeline.md#github-validation) for report locations.

Existing tests that call live Beatport, Beatsource, Bandcamp, and MusicBrainz services are explicitly ignored in normal regression runs. Run them deliberately with `cargo test -p onetagger-platforms --locked -- --ignored --test-threads=1`; external outages and rate limits must not determine ordinary PR validation. New safety and matching tests are deterministic and run without provider accounts.

Clippy runs across the workspace. Existing style warnings are visible but are not promoted wholesale to errors; compilation and Clippy errors still fail the job.

### Draft pull requests

Draft pull requests run on Linux and Windows x86-64 hosted runners only. They never request a macOS runner or an ARM runner or target.

- **Build** runs the frontend, browser UI tests, localized workflows and the Linux x64 and Windows x64 native jobs. The frontend job passes the native matrix through `ci/draft_platforms.py`, which leaves out macOS Intel and macOS ARM64 for a draft. **Open the Apple Silicon release on macOS 15** and **Validate release assets**, which needs all four native artifacts, are skipped. `Required checks` passes only when every Linux and Windows job passed and those two were skipped. Its summary notes the missing platforms.
- **Provider pipeline** selects its scheduler platforms in a small Linux job the same way, so a draft runs Linux and Windows without the macOS 15 Intel job.
- **Homebrew** builds only on an Intel Mac, so its job is skipped for a draft.
- **Dependency security** and **Engineering guidance** run on Linux and behave as before.

Marking the pull request **Ready for review** reruns Build, Provider pipeline and Homebrew with every platform, as do later pushes to a ready pull request. Pushes to `master`, manual runs and the release workflow always use every platform. Converting a ready pull request back to draft does not cancel a run already in progress.

A draft's `Required checks` success covers Linux and Windows only, and GitHub does not merge a draft. After marking a pull request ready, wait for the new run's `Required checks` result before merging: until that run reports, the draft run's result may still be the latest for the commit. `ci/test_workflow_drafts.py` checks that no workflow with a `pull_request` trigger can request a macOS or ARM runner for a draft, that ready pull requests keep every platform and how the gate treats the skipped jobs.

### Compilation caches and timing

See [build reuse and checkpoints](build-performance.md) for the shared frontend and release artifact flow.

Native jobs use a commit-pinned `Swatinem/rust-cache` action to retain compiled dependencies and Cargo downloads. Before saving, it removes workspace build outputs, incremental artifacts, unpacked registry sources and unused dependency artifacts. It does not cache installed Cargo binaries. Application packages and timing reports are uploaded before this post-job cleanup.

Cache keys separate runner images/architectures, the virtual workspace manifest, toolchain and Cargo configuration. The action additionally hashes compiler versions, Cargo/Rust environment settings, member manifests and dependency versions. There is no commit-SHA suffix, so source-only changes can reuse an exact cache without uploading another copy. Dependency changes can fall back to a compatible prior cache; Cargo still checks fingerprints and every build remains locked. The new cache namespace starts cold and does not restore the previous full-target archives.

Native jobs save completed dependency work after failures as well as successes on PRs and `master`. A PR can restore a cache from its base branch, but its own cache is scoped to that PR's merge ref: it cannot seed `master` or another PR. Successful `master` native jobs populate the shared baseline. The **Clean closed PR Rust caches** workflow removes `v1-onetagger-deps-*` entries scoped to a closed PR, preserving open PR and default-branch caches. It executes only default-branch cleanup code, verifies PR state through GitHub, and never checks out PR code. Its narrow job receives `actions: write` for cache deletion; build jobs remain read-only. The manual action defaults to a dry run and can sweep already-closed PRs after reviewing its output. It does not enlarge the repository cache allowance or delete other cache families.

The frontend caches pnpm's package store by its lockfile and still installs with `--frozen-lockfile`. Browser test Python downloads are cached by their pinned requirements. Browser binaries are installed at their pinned Playwright revisions rather than added to the already large Rust caches. Native compiler keys, debug settings, all-platform checks and release optimization remain unchanged. Cache cleanup reduces storage contention; it is not a guarantee of a particular compilation speedup.

Only native CI jobs set `CARGO_PROFILE_DEV_DEBUG` and `CARGO_PROFILE_TEST_DEBUG` to `line-tables-only`, retaining filename/line information for backtraces without full variable/type debug data. They also disable incremental compilation because incremental files are not retained by the dependency cache. Debug assertions and overflow checks remain enabled in test builds; local development defaults and optimized release profiles are unchanged. Tests and Clippy still run on all four platforms.

Compare cold and warm runs using **Restore Rust dependency cache**, its post-job cleanup/save log (including compressed archive size), and the native job's step durations. The job summary identifies exact hits; a false result can also mean a partial restore, so check the restore log. Test and release compilation HTML reports are available in `cargo-timings-<platform>` artifacts for seven days. They are diagnostic artifacts, not release packages. Runner queue time is separate from compilation time and is not improved by caching. Validate warm-cache gains on GitHub before quoting a speedup.

## Library and audio validation

See [library loading and playback](library-performance.md) for the incremental
index, loading/save protocol, codec fixtures and the `library-performance`
artifact. The full native matrix tests real decoding and seeking from the same
committed synthetic fixtures. Fixture generation and intentional dependency
resolution run on GitHub; normal validation remains locked and read-only.

## Frontend development

Start the backend, then run `pnpm --dir client dev`. Vite proxies `/session`, `/ws`, `/audio`, `/thumb`, and `/spotify` to the loopback backend. Open the printed session link with its port changed to 8080, preserving the fragment. The frontend authenticates before mounting. Production and desktop builds use the same session flow.

## Artifacts and releases

### Automated browser UI regressions

`ci/ui/ui_smoke.py` uses Python's unittest and Playwright to exercise the **production-built** frontend in Chromium, Firefox and WebKit. The UI job downloads the existing frontend artifact; it does not rebuild Rust or the frontend. Its pinned dependencies are in `ci/ui/requirements.txt` and are tracked by Dependabot.

The suite checks session exchange and fragment removal, rejected/missing sessions before WebSocket startup, welcome credits, navigation and file filtering, title editing and the outgoing save command, artwork/comment/lyrics removal, and recovery from the minimum-window warning. Save regressions inject write errors, delayed/unrelated acknowledgements and disconnects, verify retries preserve the submitted changes, and cover autosave track/route navigation plus explicit discard. Rust tests separately exercise real tag commits and correlated success/error responses against temporary files, as well as album-selection boundaries, provider fallback outcomes and artwork replacement using a local HTTP fixture. Each test uses a fresh browser context, synthetic metadata and a mocked WebSocket protocol. Unexpected external requests, unsupported fixture commands and uncaught browser exceptions fail tests. No real music, provider credentials or writes to a user's library are involved.

The `ui-test-results` artifact contains screenshots for all tests, a JSON summary, and Playwright traces for failures, retained for seven days. Screenshots are review aids, not pixel-diff baselines. These tests do not certify native WebView integration, OS dialogs, actual tag writes, playback, or backend authentication; keep the Rust regression tests and native desktop smoke checks for those boundaries.

On a prepared environment, run:

```sh
python -m pip install --only-binary=:all: -r ci/ui/requirements.txt
python -m playwright install --with-deps chromium firefox webkit
python ci/ui/ui_smoke.py
```

`UI_BROWSERS=chromium` can narrow an interactive investigation; GitHub runs all three engines. For this project's workflow, perform dependency installation, browser execution and compilation on GitHub. To inspect a downloaded failure trace, use `python -m playwright show-trace path/to/trace.zip`.

### Packaged application artifacts

The Linux build also runs `ci/ui/native_linux.py` against the actual release executable through the system `WebKitWebDriver`, Xvfb and a virtual audio sink. The hidden `--webdriver` option explicitly opts into WebKit automation; ordinary launches keep it disabled. The test repeats provider/tag controls and navigation without provider requests. Its `native-linux-ui` artifact contains a screenshot, driver log and success summary. This software-rendered CI display does not reproduce every Wayland/GPU configuration.

Browser regression tests additionally exercise Helper manifest loading, cancelled completion, in-flight results, ignored late progress and retry after a rejected Stop request. Rust tests ensure cancellation during provider lookup/extension prevents the subsequent tag write and cancellation during album lookup prevents queued album processing.

Every successful PR or `master` build uploads application/CLI packages, per-platform SHA-256 checksum files and release manifests. The manifests record `VERSION`, the source commit, repository, build run and every package digest. The **Validate release assets** job downloads all four native artifacts and checks their contents and provenance before **Required checks** can pass. Frontend assets are built once and reused by all native jobs.

### Automatic release after a version PR

1. Add reviewed release notes under `## Unreleased (fantuz fork)` in `CHANGELOG.md`.
2. In a release PR, run `python3 ci/release_tools.py bump 1.7.1` (replace the example with the intended higher stable version). This synchronizes `VERSION`, the application/CLI/shared manifests, macOS bundle metadata and their existing Cargo lockfile entries. It moves the Unreleased notes into a dated release section. No dependency resolution or build runs locally; GitHub performs validation and packaging.
3. Review and merge that version PR. After **Build** passes on the resulting `master` commit, check the source and Build run before approving the protected signing job. **Release validated version** creates `vX.Y.Z` and publishes the release only after the signed downloads pass native tests. Release notes come from the dated changelog section and include download and checksum links and the source and Build references. The release reuses the original binaries without another native compilation.

The first automatic release requires a `VERSION` bump. For later releases, a successful `master` push build can publish a version newer than the latest published release even if a previous commit introduced the bump. This lets a later CI fix complete a pending release. Commits that keep the already-published version, PR builds and manually dispatched Build runs do not start a publication. Stable numeric `X.Y.Z` versions are supported. Prerelease suffixes require a separate packaging policy.

The publisher uses the latest Build for the current `master` commit and requires it to pass. If a follow-up merge supersedes the original version bump, the release uses the follow-up commit's artifacts and changelog. Hold unrelated merges until publication when the release needs to contain only the changes already reviewed for it. A draft that has reserved a version remains tied to its original commit.

### Manual draft, publication and recovery

In **Actions → Release validated version → Run workflow**, select `master`. Leave **Build run ID** blank to select the latest Build of the current `master` commit automatically. That Build must have passed. Leave **publish** unchecked to prepare a draft, or check it to publish the verified release. An explicit Build run ID is optional and must match the same eligible Build. The source must have a valid dated changelog section and synchronized versions, and all artifacts must still be available. A manually dispatched Build on `master` can supply fresh artifacts when the previous ones have expired.

The workflow creates a draft first and verifies every uploaded asset before publishing. Rerunning with the same source and artifacts resumes missing uploads without replacing files. Existing published releases are left untouched, and a tag pointing elsewhere is rejected. A new release must be newer than the latest published version, including in manual mode. A draft with unexpected or changed files requires manual inspection and cleanup before retrying; the automation will not delete it or overwrite its assets. A draft-only run reserves its version tag, which the automation will not move, so reserve that version for the reviewed source.

The publishing job uses the repository's `GITHUB_TOKEN` after the read-only source checks. Repository policy must permit `contents: write` and creation of `v*` tags for publication. The publisher verifies downloaded packages as data. Native launch tests run in read-only build jobs.

The macOS packager and Windows installer obtain their versions from the application manifest. The installer rejects a missing version argument. `.cargo/config.toml` builds liblzma statically.

### macOS package qualification

The Intel and Apple Silicon downloads each contain a single native architecture. The build checks the GUI and CLI Mach-O deployment targets against the v2.6.4 baselines (10.12 for Intel and 11.0 for ARM64). It sets the app's minimum system version from the binary and checks that both programs link only system libraries. These targets describe the binaries. Native CI runs on macOS 15 Intel and macOS 26 Apple Silicon, with a second launch of the same Apple Silicon ZIPs on macOS 15.

### Developer ID and notarization

Build and Homebrew continue to sign the app ad hoc. The release workflow runs from the reviewed `master` commit before the tag is created. Configure the `apple-signing` environment for that branch only, with a required reviewer. Store the signing identity and notary credentials only in that environment. The seven secret names are `APPLE_CERTIFICATE_P12` (Base64 of the binary `.p12` file), `APPLE_API_KEY_P8` (Base64 of the `.p8` file, or its PEM text), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGN_ID` (certificate SHA-1 fingerprint), `APPLE_TEAM_ID`, `APPLE_API_ISSUER` and `APPLE_API_KEY_ID`.

`ci/apple-keychain.sh` checks both encodings before it creates a keychain or contacts any host: the `.p12` value must decode to a PKCS#12 file, and the `.p8` value must be, or decode to, a PEM private key that parses. A raw PEM key is never Base64-decoded, and a refusal names the secret, never a value. The step adds its temporary keychain in front of the keychain search list and restores the list when it ends, whether it succeeded or failed. `ci/test_apple_keychain.py` runs the step against stand-in tools, and its helpers against the real tools on the macOS 15 job.

The Developer ID Application certificate identifies the team, not this app. The one that signed v2.6.9 belongs to team `Z5RR42UDV5`, has SHA-256 `67BDBEEB9D4F54DE5A4380FDE86F5FDDF6C24E4BD730F35CD2F7F4683B3971A8` and is valid until 23 January 2028. Releases signed before then keep working. Signing after that date needs a new certificate, with `APPLE_CERTIFICATE_P12`, `APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGN_ID` updated. Do not revoke the old certificate as part of a renewal: Apple stops software signed with a revoked Developer ID certificate from being installed or launched. A team can hold five Developer ID Application certificates.

Verify the release workflow and Build have the same committed source and that the Build is the latest successful one on `master`. Approve only that revision. The protected job signs the app and CLI for each CPU using an isolated keychain, a trusted timestamp and hardened runtime. It submits each pair to Apple, requires acceptance and [staples the app](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow). The standalone CLI relies on an online ticket check.

For each CPU, the signer extracts the finished app ZIP and validates its ticket. It creates a compressed, read-only HFS+ [disk image](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution) containing that app and a shortcut to `/Applications`. It signs the DMG with Developer ID, submits the image itself to Apple, then staples and validates the image ticket. The four submissions run in sequence, with up to 45 minutes for each. Keep the signed artifact ID for recovery.

Build rehearses the disk layout using a temporary image and an ad-hoc app, without Apple credentials. The release qualification jobs independently assess each signed DMG with Gatekeeper and mount it read-only. They compare the mounted app's files and signing identity with the app ZIP, validate its ticket and check Gatekeeper before detaching. The existing LaunchServices, frontend session, signature and CLI checks run on macOS 15 Intel and on macOS 26 and 15 Apple Silicon.

Linux publication checks each schema 4 release manifest against the original Build manifest, including executable hashes, architecture, bundle metadata and final checksums. The `disk_image` record includes the image identity, Apple submission and hashes of the stapled DMG and corresponding app ZIP. All four Apple submission IDs must be distinct and use one signing team. Both ZIPs and the DMG appear in each Mac checksum file. The Build inventory remains unchanged.

For a failed qualification job, rerun just that job and its dependents to preserve the original signed bytes. To finish a draft or resume interrupted uploads, dispatch on the same `master` revision with the original **Build run ID** and **signed artifact ID** from the protected release run. The artifact name starts with `onetagger-signed-` followed by the Build run ID. Recovery verifies the producing workflow and source, skips signing, then rechecks the exact downloads. Do not substitute new timestamped signatures for assets already in a draft. If the signed artifact has expired, inspect the reserved tag and draft manually before proceeding.

Build artifact downloads require a GitHub login and expire after 14 days. Published release assets provide permanent downloads.

## Repository references

Downloads, build badges, update checks, and support links point to `fantuz/onetagger`. The original project website is labeled as upstream documentation. Original author credits and donation destinations remain intact. SongRec dependencies and the custom-platform catalog still point to their upstream repositories intentionally.

The [OneTagger guide](https://fantuz.github.io/onetagger/) is served by GitHub Pages from `index.html` on the `gh-pages` branch. Changes to `master` do not update it. It links to the README's `#installing` and `#identify-and-check-a-local-audio-file` headings, `docs/ONETAGGER-RESULTS.md`, `docs/SAFETY.md`, `docs/provider-api-capabilities.md` and the latest release page. `ci/test_readme_links.py` keeps those README headings and every local README link and badge target in place. When release packaging or the handoff format changes, review the guide on `gh-pages` too.

README badges must state only what the repository or its latest release backs. Workflow badges follow `master`. The **macOS release** badge says the latest release is Developer ID signed and notarized; keep it only while the published Mac downloads are.

### Homebrew packaging

The repository is also a Homebrew tap. The formula builds the frontend and both executables from a published tag and its full Git commit. A version bump leaves the formula on the previous public source until the new release is available. The installed app lives at `$(brew --prefix fantuz/onetagger/onetagger)/libexec/OneTagger.app`. Homebrew signs and verifies it after installation.

On packaging changes, the Homebrew workflow builds the checkout on macOS 15 Intel. The macOS 26 Apple Silicon build also installs the published source formula using the runner already allocated for the release ZIP. Both checks exercise the installed command paths and open the app through a Finder symlink. The macOS 15 Apple Silicon job exercises the macOS 26 release ZIP independently.

The Intel job also accepts the published source on manual runs. In both modes, `ci/test_homebrew_macos.sh` installs the core tap on the disposable hosted runner and checks out a fixed revision with Intel bottles. When refreshing this pin, check both source modes. Apple Silicon continues to use Homebrew's current API. The test pin does not change the public formula.

After a public release, **Pin Homebrew to the published release** checks the release, Git tag and source commit before preparing a formula-only pull request. Review and merge it to update the tap. To retry, run that workflow on `master`. If repository policy prevents GitHub Actions from opening the pull request, the run summary provides a comparison link for opening it manually. Draft releases leave the public pin in place.
