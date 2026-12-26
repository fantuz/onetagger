# OneTagger instructions for coding agents

Before editing, read [the engineering agreement](docs/development-practices.md),
[CONTRIBUTING.md](CONTRIBUTING.md) and the specific guide for the code being
changed. Read [SECURITY.md](SECURITY.md) for private reporting. Check for local
instructions in the affected directory.

- Review [safety rules](docs/SAFETY.md) and [build guidance](docs/DEVELOPMENT.md).
  Use copies of generated audio. Keep one writer per file, respect provider order
  and preserve the original on failed saves.
- Test cancellation and read-back before reporting success. Keep provider
  credentials private, live calls opt-in and moves limited to the approved
  selection. Check the Workbench exchange on both sides.

## Working branch and verification

- Preserve user edits and data. Branch from the current `master` for new work.
  Reuse the requested PR and keep unrelated changes out.
- Once focused checks pass, checkpoint authorized repository work in a draft PR.
  Report branch, PR, head SHA and checks. Keep local-only or review-only work
  within the requested scope.
- Prove the failure case and recovery. Run focused tests and lint locally, follow
  CI for the current revision and distinguish blocked, skipped and verified
  results.
- Update documentation with behavior changes. Merge, publish, tag, bump versions,
  close issues or change repository settings only when authorized by the current
  request.
