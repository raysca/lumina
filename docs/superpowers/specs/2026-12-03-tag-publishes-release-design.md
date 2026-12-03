# A pushed tag publishes the release (design)

Date: 2026-12-03. Status: awaiting approval. Size: small change.

## Intent

Releasing by hand is tedious. Pushing a `v*` tag is the maintainer saying "this
is tested and ready", so the release workflow should publish it with no further
click: a normal GitHub release, marked latest, whose notes link straight to the
files to download. Installed copies then find it as an update.

## Goals

- A tag that passes the core release gates publishes a **normal release**
  (not draft, not pre-release), so GitHub's "latest release" points at it.
- The notes link each downloadable file directly (macOS `.dmg`, macOS update
  zip, Linux `.deb`, checksums, Linux signature and key).
- The update checker finds it with no app change: stable builds and Linux ask
  for "latest release", preview builds read the release list; both now see it.

## Non-goals

- No change to the update trust model: an update still installs only with an
  `update.json` signed by the project key and a matching SHA-256; a Developer ID
  build still refuses an un-notarized update at install time.
- No app (Rust) changes, no website changes (it already builds from the newest
  published release).
- No retroactive edits to v0.2.0 or the two leftover `untagged-…` drafts (offered
  separately; publishing/deleting them is the maintainer's call).

## Anti-goals

- A release that no installed copy could install (manifest unsigned) going out
  as published.
- A release published with a failed core gate (version mismatch, not on main, CI
  red, tag reused, Linux unsigned, manifest unsigned).
- Notes that claim notarization or automatic updates the build doesn't have.

## Approaches (decided with the maintainer)

- **A. Publish as a normal release, marked latest (chosen).** Matches "a tag
  means ready"; makes `/releases/latest` and the stable update channel work.
  Cost: macOS visitors meet the Gatekeeper prompt while builds are ad-hoc, and
  the AGENTS.md rule against publishing un-notarized normal releases changes.
- B. Auto-publish as a pre-release. Keeps the preview label but leaves "latest"
  empty and needs the checker to read the list on every channel. Rejected: a
  ready tag would read as "pre-release".

## Design

- `scripts/publish_policy.sh`: core gates all true → `publish`; otherwise
  `draft`; dry run → `draft`. The `draft-prerelease` verdict goes away; macOS
  signing/notarization no longer decides publish vs draft, only the notes.
- `release.yml` publish job: drop the `publish_unsupported_preview` dispatch
  input and its `release-override` environment (nothing left for it to lift:
  the only remaining draft cause is a failed core gate, which it refused
  anyway). `prerelease: false`, `make_latest: true` on publish.
- Release notes (`release.yml` "Write the release notes"): a **Download**
  section with one direct link per file
  (`https://github.com/raysca/lumina/releases/download/<tag>/<file>`), labelled
  by platform; the Gatekeeper "Open Anyway" block while macOS is not notarized;
  correct the stale lines ("cannot install a downloaded release automatically"
  is false for an ad-hoc build, which trusts the signed manifest; the garbled
  Linux sentence becomes the `apt install` + manual-update note).
- Tests: `scripts/tests/release_gates_test.sh` and `merge_gates_test.sh` policy
  cases updated (ad-hoc + core gates → publish; any core gate false → draft;
  dropped macOS gates → publish but never "notarized" in the notes).
- Docs: AGENTS.md §8, §13, §15; RELEASING.md (ad-hoc preview section, "What
  the workflow does", recovery); docs/updates.md (the "only pre-releases"
  wording).

## Constraints and dependencies

- The preflight gate requires a green `ci.yml` on the tagged commit, so `main`
  must be fixed first (branch `fix/main-ci`) before any tag can publish.
- Verification is the release-script tests plus a `release.yml` dry run
  (`gh workflow run release.yml -f dry_run=true`), which never publishes.
