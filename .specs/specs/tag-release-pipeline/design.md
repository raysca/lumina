# Design Document

## Overview

This design turns the existing tag-triggered `release.yml` into a **tag-and-release
system**: a release command that creates a consistent version bump and tag, and a
release workflow with explicit, ordered gates that decides whether a build may be
published.

Findings that shape the design (verified against the live repo on 2026-11-27):

- `main` is **not branch-protected** and `ci.yml` is **red** on the current head
  (`quality`/`cargo audit`). Per the chosen gate policy, the release workflow
  requires a green `ci.yml` run for the tagged commit, so releases are blocked
  until that job is fixed or made non-blocking. The gate key is configurable so
  `RELEASING.md` can document the exact job set without editing code.
- `v0.2.0` exists and is a published **pre-release** with the full artifact set
  (macOS zip/dmg/checksums, Linux deb/checksums/`.asc`/public key, signed
  manifest). The design must not break that artifact contract.
- The version lives in five places already checked by `package_linux.sh` and
  partially by `build_release.sh`: `crates/*/Cargo.toml`, `Info.plist` (two
  keys), `Makefile` `VERSION`. The bump must update all of them plus `Cargo.lock`.
- Everything real happens in shell (`scripts/*.sh`); workflows are thin. The
  design keeps that split so every gate is runnable locally.

Scope: CI tooling and shell scripts only. No application behavior changes; the
in-app updater (`docs/updates.md`) keeps its signed-manifest contract.

## Architecture

Three layers, unchanged in principle from today but formalized:

```mermaid
flowchart LR
  subgraph Dev["Maintainer"]
    C["make release-prep\n(bump + PR)"]
    T["make release-tag\n(tag + push)"]
    D["make release-dry-run"]
  end
  subgraph Repo["Repository state"]
    V["version files\n(Cargo, plist, Makefile)"]
    L["Cargo.lock"]
    G["git tag vX.Y.Z"]
  end
  subgraph GHA["GitHub Actions"]
    Pre["preflight\n(gates: version, ancestry, ci, tag unique)"]
    Mac["macos\n(sign, notarize, package)"]
    Lin["linux\n(build, check, sign)"]
    Man["manifest\n(update.json + sig)"]
    Pub["publish\n(policy decision)"]
  end
  C --> V & L
  C --> T
  T --> G
  G -->|push tag| Pre
  D -->|dry-run| Pre
  Pre --> Mac & Lin
  Mac & Lin --> Man
  Pre & Mac & Lin & Man --> Pub
  Pub -->|publish or draft| R["GitHub Release"]
```

- **Maintainer layer**: shell wrappers around a single version script, run
  locally (or via `workflow_dispatch`), so the procedure is testable and
  reproducible.
- **Repository state**: the single source of truth is the version files; the
  tag is derived from them and verified back.
- **Workflow layer**: a `preflight` job computes gate results and writes them
  to a machine-readable artifact (`release-gates.json`); downstream jobs read it;
  `publish` applies the policy. Gates are data, not scattered `if:` conditions.

### Pipeline stages

```mermaid
flowchart TD
  A[tag push or dispatch] --> B[preflight]
  B -->|version != tag| X[fail: version mismatch]
  B -->|tag not ancestor of main| X
  B -->|ci.yml not green| X
  B -->|tag has suffix| X
  B -->|release exists| X
  B -->|ok| M[macOS build]
  B -->|ok| L[linux build]
  M --> S{sign+notarize?}
  L --> T{linux key?}
  S --> Man[manifest]
  T --> Man
  Man --> P{publish policy}
  P -->|all green, fully signed| Pub[auto-publish]
  P -->|degraded| Draft[leave draft/pre-release]
```

- macOS and Linux run **in parallel** (today Linux `needs: release`; this is
  removed). Each can be re-run independently.
- The manifest job needs both artifact jobs. The publish job needs all of them.
- A macOS failure stops the release: the Linux job may still produce workflow
  artifacts, but no draft release is created because releases are created by
  the single `publish` job at the end (today three jobs each create/attach to a
  draft, which is what allows a partial draft).

## Components and Interfaces

### 1. `scripts/version.sh` (new) — the version authority

Single implementation used by the bump, the tag, the dry-run and every workflow
gate. Subcommands, all deterministic and side-effect-free except `bump`:

```
version.sh current            # print the version from crates/lumina-ui-gpui/Cargo.toml
version.sh check              # exit 1 + print every mismatch across the 5 sources
version.sh next <major|minor|patch>
version.sh bump <major|minor|patch>   # rewrite all sources + Cargo.lock
version.sh tag <version>      # create annotated tag "Lumina v<version>"
```

- Reuses `scripts/lib/common.sh` (`crate_version`, `plist_version`).
- `check` is the single definition of "versions agree"; workflows call it
  instead of re-implementing sed/plist comparisons.
- `bump` edits `Info.plist` with PlistBuddy on macOS and a deterministic
  in-place `<string>` replacement on Linux (so the bump is testable in the
  Linux CI job), then runs `cargo update -w`/`cargo check -q --workspace` to
  refresh `Cargo.lock`.
- `bump` refuses when the working tree is dirty or the current branch is not
  the intended base; `tag` refuses when `check` fails or the tag exists.

### 2. `make` targets (Makefile)

| Target | Effect |
| --- | --- |
| `release-prep BUMP=patch` | `version.sh bump`, then prints the commit/branch to push and the PR to open |
| `release-tag` | `version.sh check` + `version.sh tag` + `git push origin vX.Y.Z` |
| `release-dry-run` | prints current/next version, files that would change, and the gate result for the current commit |

`release-prep` stays local because pushing a release branch requires the
maintainer's git identity; `release-tag` is run after the bump PR merges.

### 3. Release gates (`scripts/release_gates.sh`, new) — `preflight` job core

Takes the tag name (or the current commit for a dry run) and writes
`release-gates.json`, a small object:

```json
{
  "version": "0.3.0",
  "tag": "v0.3.0",
  "commit": "<sha>",
  "gates": {
    "version_match": true,
    "tag_plain_semver": true,
    "on_main": true,
    "ci_green": true,
    "tag_is_new": true,
    "macos_signed": true,      // filled later by the macos job
    "macos_notarized": true,
    "linux_signed": true,
    "manifest_signed": true
  },
  "skipped": { "linux_signing": "LINUX_SIGNING_KEY not set" }
}
```

Each gate is a function with a one-line pass/fail reason. The job fails on the
first false gate that blocks (version, semver, ancestry, CI, uniqueness) with a
message naming the failed gate. The optional signing gates are recorded, not
failed, and are consumed by the publish policy.

- `on_main`: `git merge-base --is-ancestor "$GITHUB_SHA" origin/main`.
- `ci_green`: selects the **latest** `ci.yml` **push** run on the base branch
  (`main`) for the commit, and requires `status == completed` and
  `conclusion == success`. A later failing push therefore cannot be masked by
  an earlier success, and a pull-request run (a different check) is never a
  substitute. The job set that must pass is defined in `RELEASING.md`; the
  script treats the whole workflow run as the signal (the chosen policy), and
  records each job's conclusion in the summary so a skipped smoke job is visible
  rather than inferred.
- `tag_is_new`: `gh release view "$TAG"` returns 404 for untagged/draft-free
  tags; a published release fails the gate. A draft left by a failed attempt is
  reused only when its tag matches and it is still a draft.

### 4. `macos` job (renamed from `release`)

Same steps as today's `release` job (universal build, certificate import,
`package_release.sh`, verification, warnings), with three changes:

- No longer creates the GitHub release; it only uploads artifacts and writes
  `macos_signed` / `macos_notarized` into `release-gates.json` (merged into
  the shared artifact).
- Verification is explicit: after packaging, run `codesign --verify`,
  `spctl --assess` and `stapler validate` when notarized; treat `spctl`
  rejection as a failure **only** in the notarized lane (today `spctl ... || true`
  in `notarize_release.sh` hides it).
- If notarization is configured but fails, the script exits non-zero (today
  `notarize_release.sh` already does; the workflow must not swallow it).

### 5. `linux` job (independent)

Same build/check/sign steps as today, minus `needs: release` and minus
"attach to draft" (publish is centralized). Writes `linux_signed` and the
`linux-<arch>-deb` manifest entry candidate.

### 6. `manifest` job

Unchanged logic (build `update.json` from real artifact hashes, sign with
`UPDATE_SIGNING_KEY`), now `needs: [macos, linux]`, and it fails the release
when the key is missing **only in the auto-publish lane**; otherwise it records
`manifest_signed: false` for the policy.

### 7. `publish` job

The only job that creates or publishes a GitHub release. It reads
`release-gates-final` and applies:

```
publishable = on_main && ci_green && version_match && tag_plain_semver && tag_is_new
           && macos_signed && macos_notarized && linux_signed && manifest_signed
```

- `publishable` → create the release (not draft, not pre-release) with the
  artifact set, release notes including version + commit SHA.
- otherwise → create/keep a **draft**, and set `prerelease: true` when the
  macOS build is ad-hoc or signed-only, matching `RELEASING.md`'s preview rules.
- The manual override (`publish_unsupported_preview`) can only publish a
  **non-notarized** draft, and only as a **pre-release** — never as a stable
  release — behind the `release-override` environment's required reviewers. It
  refuses a notarized build (that publishes itself).

### 7a. Gate artifact merging

Each build job uploads its own gates copy (`release-gates-macos`,
`release-gates-linux`). `manifest` merges both with `scripts/merge_gates.sh`
before recording `manifest_signed`, and `publish` reads the merged
`release-gates-final`. Taking one platform's copy alone would drop the other
platform's signing result — a macOS notarization lost in favour of the Linux
copy would mis-classify a valid release as a draft, and an ad-hoc preview as an
ordinary draft. The merge keeps `true` for any gate and unions `skipped`.

### 8. Dry run

`workflow_dispatch` on a branch sets `dry_run: true`: `preflight` runs the
non-tag gates against the branch head, macOS and Linux build, and `publish`
uploads a `release-dry-run` summary artifact and stops. No tag, no release.

## Data Models

- **Version sources** (authoritative, in sync): `crates/lumina-core/Cargo.toml`,
  `crates/lumina-ui-gpui/Cargo.toml`, `resources/Info.plist`
  (`CFBundleShortVersionString`, `CFBundleVersion`), `Makefile` `VERSION`,
  `Cargo.lock` (derived).
- **`release-gates.json`**: version, tag, commit, `gates` (booleans),
  `skipped` (reason strings). Produced by `preflight`, extended by each job,
  consumed by `publish`. This file replaces scattered `if:` expressions as the
  decision input.
- **Release artifact set** (unchanged names, the updater depends on them):
  `Lumina-v<ver>-macos-universal.zip`, `Lumina-v<ver>.dmg`, `SHA256SUMS.txt`,
  `Lumina-v<ver>-linux-<arch>.deb`, `SHA256SUMS-linux.txt`,
  `SHA256SUMS-linux.txt.asc`, `lumina-linux-signing-key.asc`,
  `update.json`, `update.json.sig`.

## Error Handling

- **Version mismatch**: `version.sh check` lists every disagreeing file and
  exits 1 before any build; the GitHub summary names the gate.
- **Tag not on main / CI red / tag exists**: `preflight` fails with the gate
  name and the evidence (the ancestry command output, the CI run URL or the
  existing release URL).
- **Notarization failure**: macOS job fails; `publish` never runs, so no
  release is created. Existing drafts from prior attempts are left untouched.
- **Linux check failure**: Linux job fails; `publish` sees the job missing and
  does not create a release; no partial draft exists because publishing is
  centralized.
- **Missing secrets**: never a hard error in the ad-hoc lane; recorded as
  `skipped`, downgrades to draft/pre-release, and the summary says what is
  missing and what a user must do (Open Anyway; manual update).
- **Re-run after partial failure**: artifact jobs are idempotent (they overwrite
  their own files); `publish` reuses a still-draft release rather than creating
  a second one.

## Testing Strategy

- **`scripts/version.sh` unit tests**: a `scripts/tests/version_test.sh`
  creating temporary Cargo/plist/Makefile fixtures and asserting `check`,
  `next`, `bump`, and mismatch reporting (covers Requirements 2.1, 3.1–3.3).
  Runs in the Linux CI job so it is not macOS-only.
- **`release_gates.sh` tests**: fixtures for each gate (ancestry pass/fail,
  CI conclusion, tag exists) using `git` in temp repos and a stubbed `gh` on
  `PATH`; asserts the JSON and the fail message (Requirements 2.2–2.5, 6, 7.4).
- **Dry-run workflow**: a `workflow_dispatch` dry run on a PR branch is the
  end-to-end check; the job summary artifact is asserted to contain every gate
  key (Requirement 7.1–7.3).
- **Publish-policy test**: a shell test that feeds representative
  `release-gates.json` values and asserts `publishable` (Requirement 6).
- **Bash lint**: `shellcheck` over `scripts/*.sh` in CI (already useful given
  the volume of shell).
- **Manual, one-time**: the first real release after this lands is run as a
  draft and published by hand via `workflow_dispatch`, confirming the
  auto-publish path in `RELEASING.md` before it is trusted on a tag.
- **Out of scope for automated tests**: real notarization and App Store
  submission (need credentials); they are recorded as skipped in the summary.