# Contributing to OneTagger

Start with the [engineering agreement](docs/development-practices.md) for tag
fidelity, provider ordering and recoverable file operations. Coding agents also
read [AGENTS.md](AGENTS.md).

Review [safety rules](docs/SAFETY.md) and [build guidance](docs/DEVELOPMENT.md).
Use copies of generated audio. Keep one writer per file, respect provider order
and preserve the original on failed saves.

Test cancellation and read-back before reporting success. Keep provider
credentials private, live calls opt-in and moves limited to the approved
selection. Check the Workbench exchange on both sides.

Use a branch targeting `master`. Run the focused [project
checks](docs/development-practices.md#checks-for-this-project) and fill in the
[pull request template](.github/pull_request_template.md). Give the exact
revision, relevant tests, results and unverified cases. Keep sensitive material
private.

Draft pull requests start no GitHub Actions jobs. Mark the pull request
**Ready for review** to run CI. Later pushes to a ready pull request run it
again. See [draft pull requests](docs/DEVELOPMENT.md#draft-pull-requests).

Read [SECURITY.md](SECURITY.md) for private reporting.
