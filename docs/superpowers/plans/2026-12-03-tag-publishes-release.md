# Tag Publishes the Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A pushed `v*` tag that passes the core release gates publishes a normal GitHub release, marked latest, whose notes link every downloadable file.

**Architecture:** `scripts/publish_policy.sh` stops treating macOS signing as a reason to draft; `release.yml`'s publish job loses the manual pre-release override and publishes with `make_latest`. The release notes move out of inline YAML into `scripts/release_notes.sh` so they can be tested. The update checker needs no change (stable/Linux read `releases/latest`, preview builds read the list).

**Tech Stack:** bash, jq, GitHub Actions (`softprops/action-gh-release@v2`), the existing `scripts/tests/*_test.sh` harness (pass/fail helpers, run by CI's `release scripts` job).

**Spec:** `docs/superpowers/specs/2026-12-03-tag-publishes-release-design.md`

## Global Constraints

- Core gates (all must be true to publish): `version_match`, `tag_plain_semver`, `on_main`, `ci_green`, `tag_is_new`, `linux_signed`, `manifest_signed`. Any false → `draft`. `dry_run: true` → `draft`, always.
- Verdicts are exactly `publish` and `draft`; `draft-prerelease` and `publish-prerelease` no longer exist anywhere.
- A published release is `draft: false`, `prerelease: false`, `make_latest: true`.
- Download links: `https://github.com/raysca/lumina/releases/download/<tag>/<file>`.
- No change to the update trust model, the Rust code, or the website.
- Notes must not say "notarized" for a build whose `gates.macos_notarized` is not `true`, and must not say an ad-hoc build cannot update itself (it trusts the signed manifest).
- New scripts pass `shellcheck -S warning` and are added to CI's shellcheck list and test steps.

## Review Focus

1. A gates file where a core gate is missing (key absent, not `false`): must draft, not publish. Test in Task 1 (`policy drafts when a core gate is absent`).
2. A release directory without a `.dmg` (the dmg step is optional in the workflow): notes still link the zip and omit the dmg line, no broken link. Test in Task 2.
3. A Linux-unsigned build: the workflow strips Linux files; notes must then show no Linux section or links. Test in Task 2.
4. A tag of a notarized build: notes carry no Gatekeeper block. Test in Task 2.
5. Re-running the publish job for a tag whose release already exists: `tag_is_new` false → draft, never a second published release. Covered by the policy test for a false core gate (Task 1); no extra test.

---

### Task 1: Publish policy publishes every build that passes the core gates

**Files:**
- Modify: `scripts/publish_policy.sh`
- Modify: `scripts/tests/release_gates_test.sh:232-268` (policy cases)
- Modify: `scripts/tests/merge_gates_test.sh` (header comment, lost-copy guard at ~70-89, flag mapping at ~104-135)
- Modify: `.github/workflows/release.yml` (dispatch input `publish_unsupported_preview` lines 12-15; publish job `environment:` and its comment ~470-475; "Decide the verdict" override branch ~525-538 and `case` ~547; "Publish (or draft)" `draft:`/`prerelease:` ~630-635; the publish-job header comment ~459-463)

**Interfaces:**
- Produces: `publish_policy.sh <gates.json>` prints `publish` (exit 0) or `draft` (exit 1); exit 2 on bad input (unchanged).

- [ ] **Step 1: Change the policy tests to the new rule** in `release_gates_test.sh`:
  - `adhoc` → expect `publish`, name `policy publishes an ad-hoc build that passes the core gates`
  - `signed_only` → expect `publish`, name `policy publishes a signed-only build that passes the core gates`
  - add `policy drafts when a core gate is absent`: `{"dry_run":false,"gates":{<core minus "ci_green">,"macos_signed":false,"macos_notarized":false}}` → `draft`
  - add `policy drafts an ad-hoc build with a failed core gate`: core with `"on_main":false`, ad-hoc → `draft`
  - keep the fully signed, no-manifest, no-Linux and dry-run cases as they are.
  In `merge_gates_test.sh`: the lost-macOS-copy case now asserts the verdict is `publish` **and** `jq -r '.gates.macos_notarized' lost_final.json` is not `true` (name: `dropping the macOS copy never records it as notarized (regression guard)`); the flag mapping becomes `draft → draft=true prerelease=false`, `publish → draft=false prerelease=false`, with no prerelease verdicts; update the header comment to match.
- [ ] **Step 2: Run, expect FAIL**: `./scripts/tests/release_gates_test.sh` → the two ad-hoc/signed-only cases fail (`draft-prerelease` printed).
- [ ] **Step 3: Implement** in `publish_policy.sh`: verdict is `publish` iff the seven core gates are all `true` and not a dry run, else `draft`; rewrite the header comment (two verdicts; macOS signing only shapes the notes).
- [ ] **Step 4: Update `release.yml`**: remove the `publish_unsupported_preview` input, the publish job's `environment:` line and its comment, the override branch in "Decide the verdict", and `draft-prerelease` from the `case`; "Publish (or draft)" gets `draft: ${{ steps.verdict.outputs.verdict == 'draft' }}`, `prerelease: false`, `make_latest: ${{ steps.verdict.outputs.verdict == 'publish' }}`; rewrite the job header comment ("a tag that passes the core gates publishes a normal release marked latest; a failed core gate leaves a draft").
- [ ] **Step 5: Run, expect PASS**: `./scripts/tests/release_gates_test.sh && ./scripts/tests/merge_gates_test.sh`; `grep -rn 'draft-prerelease\|publish-prerelease\|publish_unsupported_preview\|release-override' .github scripts` → no output; `ruby -ryaml -e 'YAML.load_file(".github/workflows/release.yml")'` succeeds.
- [ ] **Step 6: Commit** `feat: a tag that passes the core gates publishes a normal release`.

### Task 2: Release notes with a direct link to every file

**Files:**
- Create: `scripts/release_notes.sh`
- Create: `scripts/tests/release_notes_test.sh`
- Modify: `.github/workflows/release.yml` ("Write the release notes" step ~590-620 becomes `./scripts/release_notes.sh release-gates.json release > release-notes.md` then `cat release-notes.md`)
- Modify: `.github/workflows/ci.yml` (shellcheck list ~233-243 gains both new files; new step `release notes tests` running `./scripts/tests/release_notes_test.sh` after `merge and verdict tests`)

**Interfaces:**
- Produces: `release_notes.sh <release-gates.json> <release-dir>` writes Markdown to stdout; reads `.version`, `.tag`, `.commit`, `.gates.macos_notarized` from the gates file and the file names in `<release-dir>`. Exit 2 with a message on a missing argument/file.

Notes content, in order (exact copy where quoted):
1. `# Lumina v<version>`
2. `## Download`, one bullet per present file, `- [<label>](https://github.com/raysca/lumina/releases/download/<tag>/<file>)`, in this order and with these labels; files not matched are listed last by name; `update.json` and `update.json.sig` are not listed (they are for the updater, still attached):
   - `*.dmg` → `macOS 12+ (Apple silicon and Intel): disk image`
   - `*-macos-universal.zip` → `macOS app as a zip (what in-app updates install)`
   - `*-linux-amd64.deb` → `Linux x86_64 (Ubuntu 24.04+): .deb package`
   - `SHA256SUMS.txt` → `macOS checksums`
   - `SHA256SUMS-linux.txt` → `Linux checksums`
   - `SHA256SUMS-linux.txt.asc` → `Linux checksums signature`
   - `lumina-linux-signing-key.asc` → `Linux signing key`
3. When `macos_notarized` is not `true`: `## First launch on macOS` with "This build is not notarized by Apple yet, so macOS asks you to approve it the first time: open **System Settings › Privacy & Security**, click **Open Anyway**, and confirm (on macOS 12–14: Control-click Lumina › **Open**). Check for Updates installs later releases after verifying them against Lumina's signed update manifest."
4. When a `.deb` is present: `## Linux` with `sudo apt install ./<deb file>`, the three verify commands (`gpg --import lumina-linux-signing-key.asc`, `gpg --verify SHA256SUMS-linux.txt.asc SHA256SUMS-linux.txt`, `sha256sum --check SHA256SUMS-linux.txt`) in a code block, and "Updates on Linux are manual: Lumina tells you when a new version is out."
5. `Commit: \`<commit>\``

- [ ] **Step 1: Write `release_notes_test.sh`** (same pass/fail harness as `version_test.sh`; fixtures in a `mktemp -d` dir with empty files named like real assets, gates JSON with `"version":"0.3.0","tag":"v0.3.0","commit":"abc1234"`). Cases:
  - `links every downloadable file`: dir with dmg, zip, deb, both SHA256SUMS, `.asc`, key, update.json(.sig) → notes contain `](https://github.com/raysca/lumina/releases/download/v0.3.0/Lumina-v0.3.0.dmg)` and the same for each of the other six; contain no `update.json`
  - `omits the dmg line when there is no dmg`: no dmg → no `.dmg)` link; zip link present
  - `no Linux section without a Linux package`: no deb/linux files → no `## Linux`, no `-linux-` link
  - `ad-hoc build gets the first-launch steps`: `macos_notarized:false` → contains `Open Anyway`; does not contain `notarized by Apple.`-style claim of notarization (`grep -c 'is notarized'` = 0) and not `cannot install`
  - `notarized build gets no first-launch steps`: `macos_notarized:true` → no `Open Anyway`
  - `refuses a missing gates file`: exit code 2
- [ ] **Step 2: Run, expect FAIL**: `./scripts/tests/release_notes_test.sh` → fails (script missing).
- [ ] **Step 3: Implement `scripts/release_notes.sh`** (bash, `set -euo pipefail`, jq; iterate the label table in order over `ls` of the dir).
- [ ] **Step 4: Wire it in**: release.yml notes step and ci.yml shellcheck list + test step as above.
- [ ] **Step 5: Run, expect PASS**: `./scripts/tests/release_notes_test.sh`; `shellcheck -S warning scripts/release_notes.sh scripts/tests/release_notes_test.sh` if shellcheck is installed (else note it is checked in CI); YAML of both workflows loads.
- [ ] **Step 6: Commit** `feat: release notes link every downloadable file`.

### Task 3: Docs match the new release rule

**Files:** Modify `AGENTS.md` (§8 lines ~295-305, §13 ~414-418, §15 ~440-446, §15 ~450-451), `RELEASING.md` ("Ad-hoc preview release" section, "3. What the workflow does", "Manual paths" line 263, "Recovering" ~277-279), `docs/updates.md` (lines ~33-37, ~130-134, ~153-154).

Content to say (no other rewording):
- A pushed `v*` tag publishes a normal release, marked latest, when the core gates pass (list them); a failed core gate leaves a draft. macOS signing/notarization no longer decides; while macOS is ad-hoc the notes carry the Gatekeeper steps.
- AGENTS.md §13 replaces "Never publish an unsigned or unnotarized build as a normal release" with: never publish a release whose update manifest is unsigned or whose core gates failed; the update trust rules in §5.4 are unchanged.
- AGENTS.md §15 updater limitation: the next tagged release is found by every channel; the stable channel's notarization half still needs Developer ID.
- RELEASING.md: delete the `publish_unsupported_preview` manual path and its recovery text; the ad-hoc preview section says ad-hoc builds now publish as normal releases.
- docs/updates.md: "No release to update to yet" applies only until the first full release; drop "every release is a pre-release" framing.

- [ ] **Step 1: Write the check**: `grep -n -E 'publish_unsupported_preview|release-override|draft-prerelease|pre-release when macOS|Never publish an unsigned or unnotarized|publishes only a fully signed' AGENTS.md RELEASING.md docs/updates.md` → today prints matches (FAIL).
- [ ] **Step 2: Edit the three files** as above.
- [ ] **Step 3: Run the check again** → no output; read each changed paragraph once for accuracy against Tasks 1-2.
- [ ] **Step 4: Commit** `docs: a pushed tag publishes the release`.

### Task 4: Verify end to end

- [ ] **Step 1**: run all release-script tests: `for t in scripts/tests/*_test.sh; do bash "$t" | tail -1; done` → each prints its "all … passed" line.
- [ ] **Step 2**: with the maintainer's go-ahead to push the branch, run the dry run on it: `gh workflow run release.yml --ref <branch> -f dry_run=true`, then read the `release-dry-run` artifact's `release-notes.md` (links and sections as in Task 2) and the publish job log (`policy verdict: draft (dry run)`). Without the go-ahead, record that the dry run was not run.
