# Implementation Plan

- [x] 1. Build the version authority script
  - Create `scripts/version.sh` with subcommands `current`, `check`, `next`,
    `bump`, `tag`, sourcing `scripts/lib/common.sh` for `crate_version` and
    `plist_version`.
  - `check` reads the version from `crates/lumina-ui-gpui/Cargo.toml` and exits 1
    listing every mismatch across `crates/lumina-core/Cargo.toml`,
    `resources/Info.plist` (`CFBundleShortVersionString`, `CFBundleVersion`) and
    the `Makefile` `VERSION`.
  - `next <major|minor|patch>` computes the target version from the current one
    and rejects a non-plain-semver result.
  - `bump` rewrites all five sources and refreshes `Cargo.lock`, using
    PlistBuddy on macOS and an in-place `<string>` replacement on Linux;
    refuses when the tree is dirty.
  - `tag` refuses unless `check` passes and the tag does not already exist, then
    creates the annotated tag `Lumina v<version>`.
  - _Requirements: 2.1, 3.1, 3.2, 3.3, 3.5_

- [x] 2. Test the version script
  - Create `scripts/tests/version_test.sh` building temporary Cargo/plist/Make
    fixtures in a temp dir.
  - Assert `check` passes on an in-sync tree and lists each mismatched file on an
    out-of-sync one; assert `next` for major/minor/patch; assert `bump` updates
    every source and leaves no mismatch; assert `tag` refuses a dirty tree or an
    existing tag.
  - _Requirements: 2.1, 3.1, 3.3_

- [x] 3. Add the release entry points to the Makefile
  - Add `release-prep BUMP=patch`, `release-tag` and `release-dry-run` targets
    that call `scripts/version.sh` and print the next manual step (push the
    bump branch and open the PR; after merge, run `release-tag`).
  - Keep the existing `release`, `notarize` and `bundle` targets unchanged.
  - _Requirements: 3.1, 3.4, 3.5, 8.1_

- [x] 4. Implement the release gate evaluator
  - Create `scripts/release_gates.sh` that takes the tag (or current commit for a
    dry run) and writes `release-gates.json` with `version`, `tag`, `commit`,
    `gates` and `skipped`.
  - Implement blocking gates: version match (via `version.sh check`), plain
    semver tag, tag ancestor of `origin/main`, `ci.yml` conclusion `success` for
    the commit via `gh`, and tag/release uniqueness (404 from `gh release view`,
    reusing an existing draft with the same tag).
  - Fail on the first false blocking gate naming the gate and its evidence;
    record signing gates as data for the publish policy.
  - _Requirements: 1.4, 2.1, 2.2, 2.3, 2.5, 7.4_

- [x] 5. Test the gate evaluator and publish policy
  - Create `scripts/tests/release_gates_test.sh` using temp git repos and a
    stubbed `gh`/`git` on `PATH` to cover each gate's pass and fail path, and to
    assert the fail message names the gate.
  - Add a publish-policy test feeding representative `release-gates.json` values
    and asserting `publishable` for the safe case and for each degraded case.
  - _Requirements: 2.2, 2.3, 2.5, 6.1, 6.2, 6.3_

- [x] 6. Expose explicit signing verification helpers
  - Add `scripts/verify_macos_release.sh` that runs `codesign --verify`,
    `spctl --assess` and `stapler validate` as separate checks and fails when the
    notarized lane fails `spctl`/`stapler`, rather than swallowing it.
  - Add `scripts/record_gate.sh <name> <true|false> <reason>` to merge a signing
    result into `release-gates.json` from a job (used by macOS, Linux, manifest).
  - _Requirements: 4.1, 4.2, 4.4, 7.2, 7.3_

- [x] 7. Split the release workflow into preflight and build jobs
  - In `.github/workflows/release.yml`, add a `preflight` job that checks out with
    full history, runs `scripts/release_gates.sh`, fails on any blocking gate, and
    uploads `release-gates.json`.
  - Rename the `release` job to `macos`, remove its release-creation step, keep
    certificate import and `package_release.sh`, add
    `scripts/verify_macos_release.sh` and `scripts/record_gate.sh`, and upload
    `release-gates.json` — gated on `preflight`.
  - _Requirements: 1.1, 1.2, 1.5, 1.6, 4.1, 4.3, 4.5_

- [x] 8. Make the Linux job independent and attach nothing
  - Remove `needs: release` and the "attach to draft release" step from the Linux
    job; keep build, `check_linux_package.sh`, checksum assembly and signing.
  - Gate on `preflight` and record `linux_signed` via `scripts/record_gate.sh`,
    keeping the `.deb` a workflow artifact when the key is absent.
  - _Requirements: 1.3, 1.5, 5.1, 5.2, 5.3, 5.4_

- [x] 9. Rework the manifest job
  - Set `needs: [macos, linux]`, keep the existing manifest build and signing,
    record `manifest_signed` via `scripts/record_gate.sh`, and stop attaching to
    a draft itself.
  - _Requirements: 4.5, 5.4, 6.4_

- [x] 10. Implement the single publish job
  - Add a `publish` job `needs: [preflight, macos, linux, manifest]` that
    downloads all artifacts and `release-gates.json` and applies the policy: when
    `publishable`, create a non-draft, non-pre-release release with the artifact
    set and notes naming version + commit SHA; otherwise create/keep a draft and
    set `prerelease: true` when the macOS build is ad-hoc or signed-only.
  - Support `workflow_dispatch` `publish_unsupported_preview: true` to publish a
    non-notarized draft as a **pre-release only** (behind the `release-override`
    environment), and `dry_run: true` to upload a summary artifact and stop.
  - Merge the macOS and Linux gate artifacts (`scripts/merge_gates.sh`) before
    the verdict, so no platform's signing result is lost.
  - _Requirements: 1.6, 4.2, 5.3, 6.1, 6.2, 6.3, 6.4, 6.5, 7.1_

- [x] 11. Add job summaries and the dry-run path
  - Add a summary step to each job listing version, tag, commit, artifacts,
    signing state and passed/skipped gates with reasons; wire the `dry_run`
    input so no tag or release is created.
  - _Requirements: 6.2, 7.1, 7.2, 7.3, 7.4_

- [x] 12. Add the CI check for release scripts
  - Extend `.github/workflows/ci.yml` with a `release-scripts` job that runs
    `shellcheck scripts/*.sh` and `scripts/tests/*.sh` on `ubuntu-24.04`, so the
    gate/version logic is covered without macOS.
  - _Requirements: 8.4_

- [x] 13. Update the release documentation
  - Rewrite `RELEASING.md` to describe `release-prep` → merge → `release-tag`,
    the gate list (including the `ci.yml` green requirement), the publish policy
    and draft/pre-release fallback, recovery from a failed or withdrawn release,
    and the required-secrets table additions.
  - Update `AGENTS.md` §8/§13 with the entry points and auto-publish policy.
  - _Requirements: 8.1, 8.2, 8.3_

- [x] 14. Validate the end-to-end path on a dry run
  - Locally: `make release-dry-run` prints the plan; all three `scripts/tests/*`
    suites pass; both workflows parse. The dry-run path (target resolution, gate
    skipping, `publish_policy` forcing `draft`) was simulated against a green
    commit.
  - **Not run:** the real `workflow_dispatch` dry run on GitHub and a real
    notarized build — they need a remote branch push and Apple credentials,
    which are external to this change.