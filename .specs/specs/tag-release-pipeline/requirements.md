# Requirements Document

## Introduction

Lumina already has most of the pieces of a release: `.github/workflows/release.yml`
triggers on `v*` tags, builds a universal macOS app, and attaches a draft GitHub
release with the `.deb`, checksums and a signed `update.json` when the signing
secrets are configured. What is missing is the system around it:

- **Merges do not produce a release.** Nothing in the repository decides a
  version, creates the tag, or records what was released. A tag is made by
  hand, and nothing verifies it points at a green build of `main`.
- **A tag can be wrong and only fail late.** The version lives in three places
  (Cargo, `Info.plist`, `Makefile`) and is only compared inside the release
  job, so a mis-tagged or mis-bumped commit fails after the build, or ships
  artifacts whose names disagree with the tag.
- **The pipeline is macOS-first.** The Linux package is an add-on job that is
  allowed to fail silently, is never attached without a GPG key, and does not
  block the release.
- **Publishing is manual and undocumented as a procedure.** The draft must be
  published by a human; there is no checklist, no dry run, and no record of
  which commit a published release came from.

This feature builds a **tag-and-release system**: a controlled way to turn a
merge to `main` into a version bump, a tag, a verified multi-platform build
(macOS + Linux), and a published GitHub release — with the safety rails that
keep an unsigned, unnotarized, mis-versioned or red build from ever being
published.

This is a CI/release-tooling feature. It changes workflows and shell scripts,
not the application's user-facing behavior. The in-app updater
(`docs/updates.md`), its signed manifest, and the existing signing/notarization
model are the contract it must keep satisfying.

## Requirements

### Requirement 1: Tag-driven, multi-platform release build

**User Story:** As a maintainer, I want a version tag to produce a complete
macOS and Linux release build, so that one tag yields everything a release
needs without platform-specific manual work.

#### Acceptance Criteria

1. WHEN a tag matching `v<major>.<minor>.<patch>` is pushed THEN the release
   workflow SHALL build both a macOS artifact set and a Linux artifact set for
   that tag.
2. WHEN the release workflow builds macOS THEN it SHALL produce a universal
   (`arm64` + `x86_64`) `Lumina.app`, a `.zip`, a `.dmg`, and `SHA256SUMS.txt`
   named `Lumina-v<version>-macos-universal.zip` / `Lumina-v<version>.dmg`.
3. WHEN the release workflow builds Linux THEN it SHALL produce
   `Lumina-v<version>-linux-<arch>.deb` and `SHA256SUMS-linux.txt` from the
   `.deb` produced by `scripts/package_linux.sh`.
4. WHEN the tag contains a pre-release suffix (for example `v0.3.0-rc.1`) THEN
   the workflow SHALL reject it with a clear message, because the in-app
   updater only understands `major.minor.patch`.
5. WHEN the macOS and Linux jobs run THEN they SHALL run in parallel and each
   SHALL be independently retryable without rerunning the other.
6. IF the macOS build fails THEN the workflow SHALL NOT create or publish any
   release, and SHALL leave no partial draft containing only Linux artifacts.

### Requirement 2: Tag integrity and version consistency

**User Story:** As a maintainer, I want a tag that cannot disagree with the
code, so that a release is always internally consistent and traceable to a
commit.

#### Acceptance Criteria

1. WHEN the release workflow starts THEN it SHALL verify the tag equals
   `v` + the version in `crates/lumina-ui-gpui/Cargo.toml`,
   `crates/lumina-core/Cargo.toml`, `resources/Info.plist` and the `Makefile`
   `VERSION`, and SHALL fail before building on any mismatch.
2. WHEN a tag is pushed THEN the workflow SHALL verify that the tagged commit is
   contained in `main` (an ancestor of `origin/main`), and SHALL fail the
   release if it is not.
3. WHEN a tag is pushed THEN the workflow SHALL verify the CI workflow
   (`ci.yml`) passed for the tagged commit, and SHALL fail the release if the
   commit has no successful CI run.
4. WHEN the release workflow creates a GitHub release THEN it SHALL record the
   tagged commit SHA and the version in the release notes body.
5. IF the same tag is pushed again (for example after force-moving it) THEN the
   workflow SHALL NOT silently overwrite an already-published release, and
   SHALL fail with a message that names the existing release.

### Requirement 3: Release creation from a merge to main

**User Story:** As a maintainer, I want a repeatable way to turn a merge to
`main` into a versioned tag, so that releasing does not depend on remembering
a sequence of manual steps.

#### Acceptance Criteria

1. WHEN a maintainer requests a release THEN the system SHALL provide a single
   documented command (a `make` target and/or a `workflow_dispatch` input) that
   computes the next version from the latest release tag and the chosen bump
   (`major`, `minor`, `patch`).
2. WHEN the release command runs THEN it SHALL bump the version in
   `crates/*/Cargo.toml`, `resources/Info.plist` (`CFBundleShortVersionString`
   and `CFBundleVersion`) and the `Makefile` `VERSION` in one commit.
3. WHEN the version is bumped THEN the command SHALL update `Cargo.lock` in the
   same commit so the tagged tree builds without an implicit lockfile change.
4. WHEN the version commit is created THEN it SHALL be committed to `main`
   through the normal branch/PR flow, not pushed directly to `main`, and SHALL
   be prefixed `chore(release):`.
5. WHEN the version commit is merged to `main` THEN the tag SHALL be created
   from that commit (annotated, message `Lumina v<version>`), either
   automatically by a workflow watching `main` or by the release command after
   the merge, per a single documented choice.
6. WHEN a release is created THEN the system SHALL provide a dry-run mode that
   prints the computed version and the files it would change without writing,
   committing or tagging.

### Requirement 4: macOS signing and notarization gates

**User Story:** As a user, I want a published macOS build that opens without a
Gatekeeper workaround, so that downloading Lumina is a double-click install.

#### Acceptance Criteria

1. WHEN the required Apple secrets are configured THEN the macOS job SHALL
   Developer ID sign, notarize, and staple the app before packaging, and SHALL
   verify it with `codesign --verify --deep --strict`, `spctl --assess` and
   `xcrun stapler validate`.
2. WHEN the app is signed and notarized THEN the workflow SHALL publish the
   release (subject to Requirement 6), and its notes SHALL NOT contain
   Gatekeeper instructions.
3. IF the Apple signing or notarization secrets are missing THEN the workflow
   SHALL build an ad-hoc signed macOS app, SHALL mark the result as a
   pre-release draft, and SHALL add the documented "Open Anyway" and
   "cannot self-update" notes, matching `RELEASING.md`.
4. IF notarization is configured but fails THEN the workflow SHALL fail the
   release rather than publish a signed-but-unnotarized build as a normal
   release.
5. WHEN a Developer ID build is published THEN the bundled `yt-dlp` and
   `ffmpeg` SHALL be signed with the hardened runtime as `build_release.sh`
   does today, and the app's code seal SHALL verify after packaging.

### Requirement 5: Linux packaging and signing gates

**User Story:** As a Linux user, I want the same tag to produce a verifiable
Linux package, so that I can install and check it without trusting an
unversioned download.

#### Acceptance Criteria

1. WHEN the Linux job builds THEN it SHALL install, launch and remove the
   `.deb` via `scripts/check_linux_package.sh`, and SHALL fail the release if
   that check fails.
2. WHEN the Linux GPG release key is configured THEN the workflow SHALL sign
   `SHA256SUMS-linux.txt` (detached `.asc`), export
   `lumina-linux-signing-key.asc` beside it, and attach all three to the
   release.
3. WHEN the Linux GPG key is NOT configured THEN the workflow SHALL NOT attach
   the unsigned `.deb` to a published release, and SHALL keep it as a
   short-lived workflow artifact, matching `RELEASING.md`.
4. WHEN a Linux artifact is attached to a published release THEN it SHALL be
   listed in the signed `update.json` manifest under `linux-<arch>-deb`, as the
   current workflow does.
5. WHEN Linux is still unsupported per `RELEASING.md` THEN a release that
   includes Linux artifacts SHALL state in its notes that Linux is in
   development and not a supported release.

### Requirement 6: Publish policy

**User Story:** As a maintainer, I want a release to publish itself only when
it is safe, and otherwise wait for a human, so that no broken or unsigned build
reaches installed apps.

#### Acceptance Criteria

1. WHEN a tag build completes with all gates passing (version match, CI green,
   macOS signed and notarized, Linux checked) THEN the workflow SHALL publish
   the GitHub release automatically, and the in-app updater SHALL see it via
   `releases/latest`.
2. WHEN any gate yields a degraded build (ad-hoc, signed-only, no update
   manifest, or no Linux signing key) THEN the workflow SHALL leave the release
   as a draft or pre-release and SHALL NOT publish it automatically.
3. WHEN the update manifest cannot be signed (no `UPDATE_SIGNING_KEY`) THEN the
   workflow SHALL NOT auto-publish, because installed apps could not update
   from it.
4. WHEN a release is published THEN `update.json` and `update.json.sig` SHALL
   be attached and SHALL list exactly the artifacts on that release.
5. WHEN the workflow auto-publishes THEN it SHALL NOT override the manual
   `workflow_dispatch` path used to re-run or to publish a draft by hand.

### Requirement 7: Pipeline verification and reporting

**User Story:** As a maintainer, I want the release pipeline to prove itself
before a real tag, so that the first time it runs is not on a real release.

#### Acceptance Criteria

1. WHEN a maintainer triggers the release workflow with `workflow_dispatch` on
   a branch (not a tag) THEN it SHALL run the full build and all gates, upload
   artifacts, and stop before creating a tag or publishing a release.
2. WHEN any release job finishes THEN it SHALL write a job summary listing the
   version, the tagged commit, the artifacts produced, the signing state
   (signed/notarized/ad-hoc) and which gates passed or were skipped.
3. WHEN a gate is skipped (for example UI automation without Accessibility, or
   Linux signing without a key) THEN the summary SHALL state the reason, and
   the release SHALL be marked degraded rather than reported as fully signed.
4. WHEN the workflow fails THEN it SHALL fail on the first gate that does not
   hold, with a message that names the requirement it violated (version
   mismatch, tag not on main, CI red, notarization failed, package check
   failed).

### Requirement 8: Documentation and maintenance

**User Story:** As a contributor, I want one accurate description of how to cut
a release, so that I do not need to reverse-engineer the workflows.

#### Acceptance Criteria

1. WHEN this feature ships THEN `RELEASING.md` SHALL describe the single
   release procedure: bump, merge, tag, gates, publish, and how to recover from
   a failed or withdrawn release.
2. WHEN this feature ships THEN `AGENTS.md` §8/§13 SHALL describe the release
   entry points (tag push, release command, dry run) and the auto-publish
   policy.
3. WHEN a secret required by a gate is added or renamed THEN `RELEASING.md`
   SHALL list it in the repository-secrets table with its purpose.
4. WHEN the workflow changes THEN any local script it calls
   (`scripts/package_release.sh`, `scripts/package_linux.sh`, the checks) SHALL
   remain runnable locally so a maintainer can reproduce a failure.
