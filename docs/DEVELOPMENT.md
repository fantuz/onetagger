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

The Build workflow first runs `cargo metadata --locked --format-version 1` in the frontend job to catch inconsistent Rust lockfiles before starting native builds. It then runs the checks above on Ubuntu 24.04 x64, Windows Server 2022 x64, macOS 15 Intel, and macOS 26 ARM64. Browser UI tests run alongside the native matrix using the same frontend artifact. `Required checks` fails unless the frontend, browser UI tests, localized workflows, release assets and every platform pass. Configure that check as required in the repository ruleset before merging.

The ARM Build job also runs the production scheduler tests and benchmarks before the full Rust suite, retaining the same assertions and 30-day reports. Linux, Windows and Intel macOS keep their separate **Provider pipeline** jobs. This shares one free hosted ARM allocation between scheduler validation and packaging; it does not guarantee runner availability. ARM scheduler coverage moves from macOS 15 to the native Build job's macOS 26 image. See [provider scheduling validation](provider-pipeline.md#github-validation) for report locations.

Existing tests that call live Beatport, Beatsource, Bandcamp, and MusicBrainz services are explicitly ignored in normal regression runs. Run them deliberately with `cargo test -p onetagger-platforms --locked -- --ignored --test-threads=1`; external outages and rate limits must not determine ordinary PR validation. New safety and matching tests are deterministic and run without provider accounts.

Clippy runs across the workspace. Existing style warnings are visible but are not promoted wholesale to errors; compilation and Clippy errors still fail the job.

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

### Release from a protected version tag

1. Write release notes under `## Unreleased (fantuz fork)` in `CHANGELOG.md`. Run `python3 ci/release_tools.py bump X.Y.Z` with a higher stable version, then `python3 ci/release_tools.py check`. This updates the application, CLI, shared crate, bundle metadata, matching lockfile entries and dated changelog. Leave the formula on its last published source.
2. Review and merge the PR after all gates pass. Wait for the latest **Build** on the resulting `master` commit and check its artifacts. Hold unrelated merges through publication. Branch pushes alone cannot start signing.
3. Before creating the tag, protect the exact release ref (for example `refs/tags/v2.6.10`) against updates and deletion. Limit the reviewer-protected `apple-signing` environment to that exact tag. Remove the old branch permission. Verify the tag does not exist and create it at the tested commit. Never move an existing tag.
4. A tag push starts **Release validated version**. Confirm the protected tag, current `master`, checked-out commit, version, latest successful Build and four artifact IDs agree before approving. OneTagger validates them again before importing keys. The publisher verifies the draft and all uploads before making it public. Keep the tag fixed if a job fails.

### Manual draft, publication and recovery

Dispatch **Release validated version** with the protected tag as the selected ref. For example, use `gh workflow run release.yml --repo fantuz/onetagger --ref v2.6.10 -f build_run_id=RUN_ID -f publish=false` with the real Build ID. A manual run defaults to a draft. A blank ID selects the latest successful Build on current `master`. A manual Build can replace expired build inputs only on the same reviewed commit and before signing. Publishing requires the matching release version and dated notes. An older or conflicting version is rejected.

Rerun only failed test jobs after signing. To resume a draft, pass the original Build ID, `signed_artifact_id` and `publish=true` on the same protected tag. The ID belongs to the artifact named `onetagger-signed-<Build ID>-<attempt>`. Recovery checks its producing workflow and source, skips signing and repeats qualification. Preserve existing assets if uploads are incomplete. The publisher refuses unexpected or different files, and cannot create, move or repair the tag. Inspect manually if the signed artifact expires.

### macOS package qualification

The Mac Build jobs compile the app and CLI natively on macOS 15 Intel and macOS 26 Apple Silicon. Even-numbered Apple Silicon Build attempts use macOS 15. The macOS 15 compatibility job remains pinned and opens the native Apple Silicon packages. Both native jobs check system-only linking and the per-CPU deployment targets. The compatibility job also joins the actual native inputs and checks both universal executables with ad hoc signatures.

The universal join compares the native property lists, icon and package metadata. Only the minimum OS may differ. It preserves macOS 10.12 for Intel and 11.0 for Apple Silicon using per-architecture metadata. These are deployment targets. Hosted tests run on macOS 15 and 26. After `lipo -create`, each extracted executable slice must be byte-identical to its tested input. A separate Mach-O reader checks both slices before signing and verifies the two signed architectures during Linux publication.

### Developer ID and notarization

Build and Homebrew use ad hoc signatures. Only the protected release handles credentials, in a single signing step after the native integrity checks and universal join.

A [Developer ID Application certificate](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/) belongs to the team. The team can sign several bundle identifiers with one identity. OneTagger uses its own key pair to isolate replacement and revocation. Authentication to Apple's notary service uses a separate App Store Connect API key.

The certificate used by v2.6.9 belongs to team `Z5RR42UDV5` and has SHA-256 fingerprint `67BDBEEB9D4F54DE5A4380FDE86F5FDDF6C24E4BD730F35CD2F7F4683B3971A8`. It expires on 23 January 2028. Before signing a new release after expiry, replace `APPLE_CERTIFICATE_P12`, `APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGN_ID` together. [Apple explains the effect of expiry and revocation](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/). Apple allows up to five Developer ID Application certificates per team. Keep the previous identity valid for existing releases unless it has been compromised.

| Protected value | Format and purpose |
| --- | --- |
| `APPLE_CERTIFICATE_P12` | Base64 of the binary password-protected PKCS#12 export containing the Developer ID certificate and private key |
| `APPLE_CERTIFICATE_PASSWORD` | Password for that export |
| `APPLE_SIGN_ID` | 40 hexadecimal characters identifying the certificate in the temporary keychain |
| `APPLE_TEAM_ID` | Ten-character Apple signing team identifier |
| `APPLE_API_KEY_P8` | The original PKCS#8 PEM text, or Base64 of the entire `.p8` file including the delimiters |
| `APPLE_API_KEY_ID`, `APPLE_API_ISSUER` | App Store Connect key ID and issuer UUID for that file |

Keep the existing Base64 secrets. For a replacement API key, either paste its complete PEM text into the protected environment or Base64-encode the file once. The signing step checks both formats and parses the key with OpenSSL before connecting to Apple or creating a keychain. Invalid, swapped or double-encoded values stop the run without logging them.

The encrypted P12 is imported from a private temporary directory. The temporary keychain comes first in the search list so the intermediate certificate can be found. On success, error or handled interruption the script restores the list, then removes its keychain. `ci/test_apple_keychain.py` tests the whole step with disposable inputs and exercises the real macOS helpers on a hosted Mac.

The Apple tool requires a regular input file. The workflow creates a private, randomly encrypted disk image and verifies its mount before writing the decoded API key there. After the keychain import it removes the file, detaches the volume and discards the image. Mac builds exercise the same path offline with a disposable key and `--no-validate`. The protected run requires actual Apple validation. Signing tools also receive the explicit keychain path. Never put keys, passwords or the keychain in the repository, artifacts, logs or caches.

The signing runner needs OpenSSL with `pkey -check`. Some versions of macOS put LibreSSL first on `PATH` and report `Unknown cipher check`. The rehearsal and signing step inspect the available commands' help output before choosing a checker, including the preinstalled OpenSSL on both hosted Mac architectures. If no command supports the check, or the selected command rejects the key, signing stops before import into the notary profile. This requirement applies only to release tooling. The downloaded app and CLI need no Homebrew setup.

Before expiry, prepare a replacement identity and check its team, validity and fingerprint. Update the protected P12, password and fingerprint together while releases are paused. Rotate API credentials independently as a matching key, ID and issuer. Run the offline tests with synthetic data first. For a planned rotation, verify a reviewed release with the replacement and check the published fingerprint before retiring the old identity. For suspected compromise, stop releases immediately, revoke the affected API key or contact Apple about [Developer ID revocation](https://developer.apple.com/developer-id/), assess affected downloads and replace credentials before resuming. Keep previous public receipts for comparison.

The signer verifies the exact keychain identity, signs the universal CLI and app with hardened runtime and timestamping, and verifies both architectures against the selected certificate and team. There are no nested helpers. The ZIP inventory rejects extra binaries, links, duplicate paths and oversized entries. Any future helper must be signed before the outer bundle. Recursive checks are for verification only.

The app and CLI travel in one Apple submission. After acceptance, the signer staples the app, creates the download ZIP and reopens it for signature and ticket checks. The standalone CLI uses an online ticket. It builds the DMG from the reopened app, submits the signed DMG separately and staples the accepted image. Each submission has a 45-minute limit. See [Apple's notarization guide](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).

Without credentials, three qualification jobs on Intel macOS 15 and Apple Silicon macOS 15 and 26 verify the same universal downloads. They check both signatures, Gatekeeper and stapled tickets, compare the mounted app with the app ZIP and test Finder launch and CLI operation. The signing job never executes downloaded code.

The public schema 5 Mac manifest records the two Build manifests and input hashes, tested executable hashes, signed slice hashes and CDHashes, the public certificate fingerprint, two distinct accepted submission IDs, and final checksums. Linux rechecks the original Builds, universal executable headers, resource contents, bundle version and DMG binding. The publisher verifies all 14 uploads. Stored credentials remain private.

## Repository references

Downloads, build badges, update checks, and support links point to `fantuz/onetagger`. The original project website is labeled as upstream documentation. Original author credits and donation destinations remain intact. SongRec dependencies and the custom-platform catalog still point to their upstream repositories intentionally.

### Homebrew packaging

The repository is also a Homebrew tap. The formula builds the frontend and both executables from a published tag and its full Git commit. A version bump leaves the formula on the previous public source until the new release is available. The installed app lives at `$(brew --prefix fantuz/onetagger/onetagger)/libexec/OneTagger.app`. Homebrew signs and verifies it after installation.

On packaging changes, the Homebrew workflow builds the checkout on macOS 15 Intel. The Apple Silicon build also installs the published source formula using the runner already allocated for the release ZIP. Both checks exercise the installed command paths and open the app through a Finder symlink. The macOS 15 Apple Silicon job exercises the native Apple Silicon release ZIP independently.

The Intel job also accepts the published source on manual runs. In both modes, `ci/test_homebrew_macos.sh` installs the core tap on the disposable hosted runner and checks out a fixed revision with Intel bottles. When refreshing this pin, check both source modes. Apple Silicon continues to use Homebrew's current API. The test pin does not change the public formula.

After a public release, **Pin Homebrew to the published release** checks the release, Git tag and source commit before preparing a formula-only pull request. Review and merge it to update the tap. To retry, run that workflow on `master`. If repository policy prevents GitHub Actions from opening the pull request, the run summary provides a comparison link for opening it manually. Draft releases leave the public pin in place.
