# OneTagger engineering practices

This agreement applies to contributors, maintainers and coding agents. Use it for
planning and review. Record any exception, its reason, the risk and how to verify
the alternative in the PR.

## Project profile

This fork of OneTagger edits audio in place. Its Rust workspace supplies the
CLI and the Vue/Quasar interface used in desktop and browser sessions.
Treat a match, a successful write, a verified read-back and a completed
move as separate outcomes. A user needs to know exactly what changed after
a partial batch.

- **Protect the only copy.** In `onetagger-tag`, stage a private sibling
  copy, check write and flush errors, sync it and replace the original.
  Keep the original intact and remove staging files on pre-publication
  failure. Distinguish missing ID3 from corrupt input. Decode new artwork
  before removing existing covers. In the editor, clear pending edits only
  on a matching request and file acknowledgement.
- **Respect the selection.** Keep album passes within the submitted files.
  In `onetagger-renamer`, check the whole plan for collisions and destinations
  that are also sources, even with overwrite enabled. Preserve the
  [different link semantics for writes and moves](SAFETY.md). Report failed
  moves separately and retain actual paths in result playlists.
- **Preserve provider order.** Keep one writer per file. Respect field-level
  overwrite permissions, partial saves and retry delays. Deferred files
  must remain in place. Exercise Stop during lookup and ensure a late
  response cannot start a write. Use deterministic providers for routine
  tests. Keep credentialed live-service checks opt-in.
- **Maintain the [Workbench exchange](ONETAGGER-RESULTS.md).** A selection
  manifest replaces directory input and excludes moves. Tag each file once
  and report every selected library ID. Preserve selection identity and
  mapping revision, read back stored values, and negotiate version 1 when
  the manifest omits `results_version`. Keep version 2 label and composer
  fields optional. Update shared fixtures and exercise both sides of a
  protocol change.

## Checks for this project

Use the [pinned toolchains and native prerequisites](DEVELOPMENT.md), including
CMake for libopus, Node.js 24 and the pnpm version in `client/package.json`.
On Linux, check the [Build workflow](../.github/workflows/build.yml) for
ALSA, OpenSSL and WebKitGTK development packages. From the repository root,
select the relevant checks. Build the frontend
before testing the UI crate or workspace because Rust embeds `client/dist`.

```sh
cargo test --locked -p onetagger-tag -p onetagger-renamer
cargo test --locked -p onetagger-autotag
cargo test --locked -p onetagger-player
pnpm --dir client install --frozen-lockfile
node --experimental-strip-types --test ci/*.test.ts
node ci/i18n_compile.mjs
pnpm --dir client run build
```

Keep both lockfiles synchronized. Preserve loopback defaults, session
capabilities, Host and Origin checks. Exercise a disconnected save, stale
acknowledgement and rejected session. Preserve
[Windows file-lock tests](windows-tag-saves.md) with the native decoder open.
Verify byte equality on failure and tag
read-back after retry. Cover playback without readable display tags and
keep decoder support claims separate from tag-writing support.

## Evidence and delivery

Track [provider scheduling](provider-pipeline.md) by time to first completed
track, p95 completion, peak concurrency and Stop-to-drain latency. Compare direct,
cold-index and warm-index [library reads](library-performance.md). Test
cache invalidation after edits and fallback on a locked index.

Review **Required checks**, provider results, the pinned Workbench importer
round trip and native package tests. For an authorized release, use
`python3 ci/release_tools.py bump` with the intended stable version and run
`python3 ci/release_tools.py check`. Verify the dated fork changelog,
successful `master` Build, manifests, CLI and GUI digests and separate
Homebrew pin PR. Record the OS and architecture for Windows installer
checks and macOS builds. Label ad-hoc Mac checks as rehearsals. For a
[Developer ID release](DEVELOPMENT.md#developer-id-and-notarization),
verify the protected release tag and both native inputs. Check that the
joined app and CLI match the tested slices before signing. Verify the app
and CLI submission and the separate DMG submission. On each CPU check
the app and image tickets and compare the mounted app with the ZIP.

## From a request to a review

1. Check the existing issue, open PRs, local changes and current `master`.
   Name the affected boundary, expected result and recovery plan. Protect
   unfinished edits. Reproduce a defect with the smallest shareable fixture
   and keep a regression that fails on the previous behavior.
2. Use one focused branch and PR per requested change in this repository.
   Keep an integrated request in reviewable commits. Reuse an existing PR
   when asked. Preserve history and never push directly to `master`.
3. Run the focused tests, relevant lint and `git diff --check`. When remote
   work is authorized, commit and push the first coherent tested change
   and open a draft PR. Save the branch, URL and exact head SHA. If blocked,
   retain a local patch or bundle and explain what prevented the push.
4. Keep related issues current within the agreed scope. Record what is fixed,
   outstanding criteria and a follow-up owner or issue. Close only after
   merge and verified acceptance, with authorization. Keep a partial fix open
   or link the explicitly agreed narrower follow-up.

## Safe changes and useful measurements

- Follow [the security policy](../SECURITY.md). Keep unresolved exploit details,
  reproductions, credentials, private inputs and identifying logs out of
  public reports. Use synthetic or approved fixtures, record provenance
   and review license terms before redistribution. Add a boundary regression
   for security fixes and keep sensitive reproductions private.
- Bound individual inputs and total queued or concurrent work. Reserve
  capacity before allocating. Test the limit and one over, a timeout,
  cancellation and failure. Confirm resources return to baseline, including
  workers, file handles, temporary files and reservations.
- Compare a retained release or commit on the same fixture, toolchain and
  hardware. Record workload, duration, warm-up, median and tail or range,
  failures and correctness alongside speed. Use small local probes and
  reproducible CI runs for broad comparisons. Retain sanitized raw results.
- Keep user-facing defaults, examples, errors, recovery and support claims
  aligned with the behavior. For interface changes check keyboard access,
  narrow layouts and unavailable or stale state. Update the [changelog](../CHANGELOG.md) for changes users will notice.

## Review and release gates

- Use GitHub Actions for the broader matrix. Check that each required job
  covers the current head or its current proposed merge with the target.
  After a branch update, recheck the revision, results and review threads.
  Require passing results before merge. Explain missing, skipped or blocked
  checks. Diagnose failures before retrying only affected jobs. Keep the
  original failure and the retest. Batch related changes before expensive
  platform builds, especially on scarce macOS runners.
- For guidance-only edits, check links, examples, entry points and the PR
  template. The [guidance check](../.github/workflows/practice-links.yml)
  checks those files for structure and local references. Reviewers verify
  the substance. An editorial change grants no new product qualification.
- Review the complete diff against the current base. Resolve unexpected
  deletions, dependency changes and conflicts. Preserve both histories
  when supported. After an authorized merge compare the landed tree and
  intended changes against the reviewed revision and any intervening work.
- Merge, version, tag and publish only within the request and after the
  applicable gates pass. Check automatic release triggers first. Use
  least-privilege jobs and immutable action revisions. Tie verified artifacts
  to the tag commit, check published hashes and install or upgrade on the
  claimed targets. Preserve existing published bytes and report gaps.

## Evidence to leave behind

Record the tested SHA, environment, command or fixture, expected result,
actual result and remaining limits. Distinguish review, automated tests,
replay, packaged execution and real operation. A sustained-load claim
needs a duration, workload and failure criteria. Mark unrun checks
**NOT RUN** with a reason. Link the issue, CI result or sanitized record.

### Example acceptance test

Reject a write while another process holds the file. Record byte identity and
pending UI edits before retry, then the stored fields and actual path after
success.
