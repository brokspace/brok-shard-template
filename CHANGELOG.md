# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- CI pins brokspace/brok-shard-check to its first release, v0.2.0 (`bd8575d`), instead of a staging commit (brokspace/brok-shard-check#16).

### Added

- `.github/workflows/shard-check.yml` runs brok-shard-check on pull requests and pushes to `main`: read-only token, no secrets, never `pull_request_target`, the action pinned to a commit, a report only (nothing is signed; certification belongs to a tag release). The README explains it ([brok#93](https://github.com/brokspace/brok/issues/93)).
- Python, TypeScript and Java variants in `variants/`: a hello shard each, with standard library only, tests, and a checker (`variants/check.py`) that installs them on a real brok. The README says how to pick a language. They run on Linux and macOS ([#24](https://github.com/brokspace/brok-shard-template/issues/24)).

### Changed

- License: now MIT only (a single `LICENSE` file, `license = "MIT"` in the manifests, including the variants); no release was published under MIT OR Apache-2.0. The README says that the license of a shard built from the template is the author's choice ([#46](https://github.com/brokspace/brok-shard-template/issues/46)).
- The pull request template asks for `Closes #<issue-number>` and for an approved issue (`ready-for-agent`, `ready-for-human`, `help wanted` or `good first issue`) within [SCOPE.md](https://github.com/brokspace/brok/blob/main/SCOPE.md); see [Pull requests start with an issue](https://github.com/brokspace/.github/blob/main/CONTRIBUTING.md#pull-requests-start-with-an-issue).
- The release workflow is the trusted one of brok-shard-check ([#36](https://github.com/brokspace/brok-shard-template/issues/36)): on a version tag it builds every platform with a read-only token, checks the package with brok-shard-check, and signs SLSA provenance, the checker's statement and the SBOM with GitHub Artifact Attestations before publishing the release with the binaries and checksums. It refuses a tag that differs from `shard.json`'s `version`, and still prints the `releases` block. The README explains it and how to verify a download.
- The README documents the `runtime` field of `shard.json`, including the command list that lets a script shard run on Windows (brok 0.25).
- The README asks for a meaningful `description` (required later, [brok#417](https://github.com/brokspace/brok/issues/417)).
- The docs and CI find a shard's log where brok 0.19 keeps it (`~/.brokspace/workspaces/<id>/logs/`), and still where older versions did.
- The README is a verified step-by-step guide with troubleshooting, and CI installs the shard on the latest brok release and waits for its event.
- A `file:changed` event is processed one file at a time, publishing each file's markers before reading the next, so a large batch no longer keeps every result in memory.
- CI: the `Issue first` check (`issue / check`, not required) and its report. A pull request from a fork without a linked, approved issue fails the check, gets the `needs-issue` label and one comment; bots, release automation and maintainers are not checked ([brokspace/.github#41](https://github.com/brokspace/.github/issues/41)).
- Code owners: `.github/CODEOWNERS` now lists the `@brokspace/maintainers` team next to `@paulowdev`, with explicit rules for the sensitive paths. Advisory only: no ruleset requires code owner review ([brokspace/brok-shard-template#40](https://github.com/brokspace/brok-shard-template/issues/40)).

### Fixed

- The scaffold installs on current brok: `shard.json` accepts brok 0.8 up to 1.0 (it required brok below 0.2, so `brok shard new` produced a shard that could not be installed), and uses `brok-sdk` 0.3.

### Security

- The scanner read a changed file through symbolic links, so a link committed by a repository (or a folder turned into one) made the shard publish the TODO, FIXME and HACK lines of a file outside the workspace in a `todo:found` event. A file is now read only when neither it nor a folder on the way to it is a link, and only a regular file is opened. Shards made from the template before this change need the same one (GHSA-98wq-jg72-vqf7).


## [0.1.0] - Unreleased

### Added

- Example shard that subscribes to `file:changed` and publishes `todo:found` for every TODO, FIXME and
  HACK marker found in changed files.
- Minimal-permission `shard.json`, CI and release workflows that print the `releases` block for the manifest.
