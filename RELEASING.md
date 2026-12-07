# Releasing Lumina

## Supported platforms

| Platform | Status | Current artifacts |
| --- | --- | --- |
| macOS 12+ (arm64 + x86_64) | **Supported** (ad-hoc signed; not notarized yet) | Universal `Lumina.app`, `.zip`, `.dmg` |
| Windows (x86_64; arm64 later) | **Planned, not supported yet** | None today |
| Linux (x86_64; arm64 later) | **Supported** (manual desktop pass not yet recorded) | Signed Ubuntu 24.04 amd64 `.deb` (glibc 2.39+) with `SHA256SUMS-linux.txt`; Flatpak via Flathub (draft) |

macOS and Linux are supported. Linux plays video through GStreamer, uses
ffmpeg for video previews, and has native CI build/test, X11/Wayland smoke and
package jobs; a release's signed `.deb` is one of its core publish gates. The
manual desktop pass in [`docs/linux-release-qa.md`](docs/linux-release-qa.md)
has not been recorded yet: until it is, real-session behavior (dialogs,
drag and drop, audio output, removable drives) is checked only by the
automated smokes. HEIC/HEIF and RAW previews are not available on Linux.
Windows remains planned.

## Version bump

Use `make release-prep BUMP=<part>` (below) rather than editing by hand: it
rewrites every source below and `Cargo.lock` in one step. They must stay in sync
(a release build fails on mismatch):

1. `crates/*/Cargo.toml` `version`
2. `resources/Info.plist` `CFBundleShortVersionString` / `CFBundleVersion`
3. `Makefile` `VERSION`
4. `packaging/arch/PKGBUILD` `pkgver`

`./scripts/version.sh check` verifies them and names every mismatch.

## Local unsigned build

```bash
make bundle                      # Lumina.app (universal if both rustup targets are installed)
make release                     # .zip + .dmg + SHA256SUMS
rustup target add aarch64-apple-darwin x86_64-apple-darwin   # enable universal locally
```

Artifacts land in `target/release/bundle/osx/`. If the session cannot create
disk images (some sandboxes/headless CI), set `LUMINA_SKIP_DMG=1` to still
produce the zip and checksums; DMG creation is expected to work on a normal Mac
and in the release workflow.

## Signed build

```bash
LUMINA_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" make release
```

The scripts sign the executable and bundle with the hardened runtime and
`resources/Lumina.entitlements`, then verify with `codesign --verify --deep --strict`.

### Ad-hoc release (no Developer ID)

Until the project has an Apple Developer account, the macOS build is signed
ad-hoc:

```bash
make release        # no LUMINA_SIGN_IDENTITY: the scripts sign ad-hoc
```

A pushed tag publishes it as a **normal release, marked latest**, like any
other tag that passes the core gates: macOS signing does not decide whether a
release publishes, only what its notes say. `scripts/release_notes.sh` adds
the first-launch steps while the build is not notarized.

What users get:

- **First launch:** macOS cannot verify the developer, so the notes carry the
  **System Settings › Privacy & Security › Open Anyway** steps (macOS 12–14:
  Control-click Lumina › Open).
- **No identity to inspect:** `codesign -dv` shows `Signature=adhoc`; there is
  no Developer ID to verify, and `spctl` rejects it by design.
- **Updates come from the signed manifest.** An ad-hoc build verifies the
  update key like any other, so once a later release carries `update.json`
  About offers it. Stable builds and Linux ask `releases/latest`; a build with
  no Developer ID to pin reads the whole release list. Both find a published
  tag. The update key is the only authorship proof for these installs, so it
  belongs in the secret store, not the repository.
- **The channels still cannot cross:** a future Developer ID build refuses an
  ad-hoc update at install time (it must meet the running app's designated
  requirement and be notarized), whatever `releases/latest` offered it.

Do not describe an ad-hoc build as signed or notarized; its updates are
verified by the project key, not by Apple. v0.2.1 is the first normal
release. If `releases/latest` ever answers 404, Lumina reads that as "no
published release yet", not as a failed connection.

### Signed without notarization

A Developer ID signature without an Apple notarization ticket is supported:

```bash
LUMINA_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" make release
# No LUMINA_NOTARIZE and no notary credentials.
```

Two consequences are user-visible and must be in the release notes:

- **Gatekeeper blocks the download on first launch.** The zip and DMG carry
  the quarantine flag, so macOS reports that it cannot check the app for
  malware. The user opens **System Settings › Privacy & Security**, clicks
  **Open Anyway** (on macOS 12–14: right-click the app › **Open**), and
  confirms. A signed-only build is not a double-click install.
- **The updater installs it through the signed manifest.** Apple notarization
  is not required for a signed-only install to update. A Developer ID install
  (one whose running app has a team) still requires a notarized new app, so a
  signed-only release cannot update those.

`spctl --assess` is a notarization check: on a signed-only build it reports
"rejected" by design and that is not a packaging failure. Verify the signature
instead.

Put this at the top of the release notes (adapt the version):

> **First launch:** Lumina is signed but not notarized by Apple yet. If macOS
> says it cannot verify the app, open **System Settings › Privacy & Security**,
> click **Open Anyway**, and confirm. On macOS 12–14, right-click Lumina and
> choose **Open**.
>
> **Updates:** Check for Updates downloads the release but cannot install it
> automatically until a notarized build ships; use **Open Release Page** and
> install the new version by hand.
>
> The zip's `SHA256SUMS.txt` is beside it if you want to verify the download.

## Notarization

Notarization is what makes a download open without the Gatekeeper prompt, and a
notarized new app is still required when updating a Developer ID install. The
updater itself trusts the signed manifest, so a signed-only or ad-hoc build can
update without it.

Store credentials once (recommended):

```bash
xcrun notarytool store-credentials LuminaNotary \
  --apple-id "you@example.com" --team-id "TEAMID" --password "app-specific-password"
```

Then:

```bash
LUMINA_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
LUMINA_NOTARY_PROFILE=LuminaNotary \
make notarize
```

Alternatively set `APPLE_ID`, `APPLE_TEAM_ID`, and
`APPLE_APP_SPECIFIC_PASSWORD`. The app is submitted with `notarytool --wait`,
stapled, and validated. Packaging happens **after** notarization so the zip and
DMG contain the stapled app.

## Verification

### Signed and notarized

```bash
codesign --verify --deep --strict --verbose=2 target/release/bundle/osx/Lumina.app
spctl --assess --type execute --verbose=2 target/release/bundle/osx/Lumina.app
xcrun stapler validate target/release/bundle/osx/Lumina.app
hdiutil verify target/release/bundle/osx/Lumina-v*.dmg
cd target/release/bundle/osx && shasum -a 256 -c SHA256SUMS.txt
```

### Signed only

```bash
codesign --verify --deep --strict --verbose=2 target/release/bundle/osx/Lumina.app
codesign -dv --verbose=4 target/release/bundle/osx/Lumina.app 2>&1 | grep -E "Authority|TeamIdentifier"
hdiutil verify target/release/bundle/osx/Lumina-v*.dmg
cd target/release/bundle/osx && shasum -a 256 -c SHA256SUMS.txt
```

`spctl --assess` and `xcrun stapler validate` belong to the notarized lane;
they fail on a signed-only build and that is expected.

## Cutting a release

A release is a version bump, a merge to `main`, and a tag. The workflow does the
rest: it builds macOS and Linux, runs the gates, and publishes a normal
release marked latest — or leaves a draft when a core gate fails.

### 1. Bump the version

```bash
make release-dry-run              # current/next version, and what a bump changes
make release-prep BUMP=patch      # or BUMP=minor / BUMP=major; default patch
```

`release-prep` rewrites every version source (`crates/*/Cargo.toml`,
`resources/Info.plist` both keys, `Makefile` `VERSION`,
`packaging/arch/PKGBUILD` `pkgver`) and `Cargo.lock` in one go, and refuses a dirty tree. It prints the commit and PR to open:

```bash
git checkout -b release/v0.2.1
git commit -am 'chore(release): v0.2.1'
git push -u origin release/v0.2.1
```

Open the PR to `main` and merge it. Never push the bump straight to `main`.

### 2. Tag the merged commit

After the PR merges, from an up-to-date `main`:

```bash
make release-tag
```

This creates the annotated tag `Lumina v0.2.1` on `HEAD` (refusing if `HEAD` is
not on `origin/main`, the version files disagree, or the tag exists) and pushes
it. **Pushing the tag starts the release.**

### 3. What the workflow does

`.github/workflows/release.yml` runs these jobs:

1. **preflight** — the gates. It fails the whole release (before anything is
   built) if any of these does not hold:
   - the tag is plain `vMAJOR.MINOR.PATCH` (the updater ignores other tags);
   - the tag matches the version in every file;
   - the commit is on `main`;
   - **`ci.yml` is green for that commit** (the whole workflow, every job);
   - no release exists for the tag yet (an existing *draft* is reused).
2. **macos** and **linux** — build in parallel. macOS is universal and
   signed/notarized when the Apple secrets are set; Linux builds, installs,
   launches and removes the `.deb`, and signs the checksums when the Linux key
   is set.
3. **manifest** — builds and signs `update.json` from the real artifacts.
4. **publish** — the only job that creates a release. It applies
   `scripts/publish_policy.sh`:
   - **publish** (a normal release, marked latest) when the core gates pass:
     the preflight gates above, a signed Linux package, and a signed
     manifest. A pushed tag means the build is tested and ready, so macOS
     signing does not decide this; it only shapes the notes. This is what
     ships to installed apps.
   - **draft** when a core gate failed or is missing (or on a dry run).

   The notes come from `scripts/release_notes.sh`: a direct link to every
   file, the macOS first-launch steps while the build is not notarized, and
   the Linux install and verify steps when a `.deb` is attached.

A macOS failure fails the run and creates no release, so a partial draft never
appears. Each job writes a summary (gate table, signing state, skipped gates) to
the run page.

### Manual paths

```bash
gh workflow run release.yml -f dry_run=true -f ref=<branch>   # build + gates, no tag or release
```

The dry run uploads a `release-dry-run` artifact with the gate results and the
release notes it would write. Use it on a branch before tagging.

### Recovering from a failed or withdrawn release

- **A gate failed before building**: fix the cause (bump CI, move the tag with
  `git tag -f` and force-push it, or correct the version) and re-run the tag.
- **The build failed**: re-run the failed job on the run page, or push a fixed
  tag.
- **A tag left a draft**: a core gate failed (the publish job's summary says
  which). Fix the cause and re-run the tag; a draft for the tag is reused.
  Do not publish the draft by hand: a draft without a signed manifest is
  something no installed copy can install.
- **A published release is wrong**: never force-move a published tag to ship
  different bits — the `tag_is_new` gate refuses it. Cut a new patch version
  instead.

### Repository secrets

| Secret | Purpose |
| --- | --- |
| `APPLE_CERTIFICATE_P12` | base64 Developer ID Application certificate (.p12) |
| `APPLE_CERTIFICATE_PASSWORD` | .p12 password |
| `KEYCHAIN_PASSWORD` | temporary CI keychain password |
| `APPLE_SIGN_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `LUMINA_NOTARY_PROFILE` | notarytool keychain profile name (or use the three below) |
| `APPLE_ID` | Apple ID for notarization |
| `APPLE_TEAM_ID` | Apple Developer Team ID |
| `APPLE_APP_SPECIFIC_PASSWORD` | app-specific password for notarization |
| `UPDATE_SIGNING_KEY` | base64 of the update key's PEM; signs `update.json` for every platform |

Missing a signing secret does not fail the build. Without the Apple secrets
the macOS app is ad-hoc signed and the release still publishes, with the
first-launch steps in its notes. Without the Linux release key or
`UPDATE_SIGNING_KEY` a core gate fails, so the release stays a draft and the
summary says which gate is missing.

Generate the update key once with `scripts/update_keygen.sh`; it prints the
public key to embed in `crates/lumina-core/src/update/manifest.rs` and leaves
the private half in a file only you can read. The secret is that file,
base64-encoded:

```bash
base64 < ~/.config/lumina-release/update-key.pem
```

Without it the release has no `update.json` and installed copies cannot update.

Linux release signing (optional; without it the `.deb` is not published):

| Secret | Purpose |
| --- | --- |
| `LINUX_GPG_PRIVATE_KEY` | base64 of the ASCII-armored private signing key |
| `LINUX_SIGNING_KEY` | fingerprint of that key (what `gpg --local-user` uses) |
| `LINUX_GPG_PASSPHRASE` | optional passphrase for the key |

Create a dedicated key with `scripts/linux_keygen.sh` (it prints the
fingerprint and writes the private and public halves), or by hand:

```bash
gpg --quick-gen-key "Lumina Linux Releases <you@example.com>" ed25519 sign 5y
gpg --armor --export-secret-keys <fingerprint> > linux-signing-key.asc
gpg --armor --export <fingerprint> > lumina-linux-signing-key.asc
```

Add the secrets, with the private key base64-encoded **on one line**:

```bash
openssl base64 -A -in linux-signing-key.asc | gh secret set LINUX_GPG_PRIVATE_KEY
gh secret set LINUX_SIGNING_KEY --body <fingerprint>
```

The release workflow exports `lumina-linux-signing-key.asc` beside the
package, so the public half always travels with the checksums it signs.

Without the Apple secrets the workflow builds an ad-hoc macOS app and, when
the core gates pass, publishes it as a normal release with the Gatekeeper
steps in its notes (see the ad-hoc release section above).

With a signing certificate but no notary credentials the app is Developer ID
signed and not notarized. The workflow warns and still publishes, with the
Gatekeeper steps in the notes; installs of such a build update by hand,
because a Developer ID build's updater requires notarization.

## Windows planned; Linux release checks

Windows is planned and has no release path. Linux ships with every release;
the open Linux items below are verification still owed, not blockers to
publishing.
### CI build artifacts

CI builds Lumina for macOS and Linux on pushes to main and on pull requests,
and keeps two internal build artifacts for 14 days:

- `package-linux`: an unsigned amd64 `.deb`, built, installed, launched and
  removed by `scripts/check_linux_package.sh`, then uploaded as
  `lumina-linux-amd64-unsigned`.
- `bundle-macos`: an ad-hoc signed arm64 `Lumina.app` zip, uploaded as
  `lumina-macos-arm64-adhoc`.

The release workflow builds and checks the package too. With the Linux release
key set it attaches the signed `.deb`, its checksums and the public key to the
release; without it, the files stay a 30-day workflow artifact. An
unsigned Linux artifact is never attached to a release: it is not a
distributable package. The ad-hoc
macOS app on CI is likewise not Developer ID signed or notarized.

### Open Windows/Linux work

- **UI platform integration** — Linux now uses its native GPUI titlebar, but its
  menus, keyboard modifiers, file dialogs, drag/drop and window behavior still
  need real-session validation.
- **Media decoding** — Linux currently decodes JPEG/PNG/WebP in process and
  uses ffmpeg for video posters and scrub previews. HEIC/HEIF and RAW previews
  are unavailable there. Those errors and the supported media matrix need
  user-facing docs and real-library validation.
- **Video playback** — Linux now has a GStreamer player. Playback, audio output,
  frame timing, scrubbing, resume, looping, PiP and track-selection behavior
  still need parity testing. Windows needs a Media Foundation backend.
- **Packaging and signing** — the release scripts use `codesign`,
  `notarytool`, `hdiutil`, `lipo` and `ditto`. Each platform needs its own
  build/package/sign pipeline and CI runner. The Linux `.deb` is now versioned,
  checksummed and covered by a detached GPG signature on the checksums when the
  release key is configured; in-package signing is not used (`debsigs`
  0.01.19 implements signing but not verification), so a signed apt repository
  is still the next step for `apt`-based delivery.
- **Live UI tests** — Linux now has Xvfb smokes for X11 and nested Weston
  Wayland. The X11 check launches the app, scans an isolated H.264 video,
  displays its viewer frame and loads the GStreamer player; the Wayland check
  verifies the app creates a Wayland window. The workflow runs both on Ubuntu,
  and they pass in the hosted native x86_64 CI job, as does `package-linux`.
  Dialogs,
  drag/drop, audio output and other real-session interactions still need desktop
  validation (the pass is recorded with
  [`docs/linux-release-qa.md`](docs/linux-release-qa.md)). The separate
  CoreGraphics/Swift window probe remains macOS-only.
- **Metadata and paths** — Linux uses XDG paths. Startup migration and broader
  package upgrade/uninstall testing still need coverage.

### Porting workstreams

1. **Compile/test matrix**: Linux has native Ubuntu build/test/clippy CI, and
   it passes on GitHub along with the package job; keep both and the macOS job
   green. Windows still needs its own matrix.
2. **Core portability**: isolate OS backends behind traits; add portable decode
   fallbacks and document which formats are unsupported per platform.
3. **UI portability**: Linux now has a native titlebar, platform shortcut
   labels, an executable picker and a fixture-library/viewer smoke path. Verify
   file dialogs, drag/drop, keyboard focus and window behavior in real desktop
   sessions; keep macOS behavior green.
4. **Player backends**: run the viewer/video suite against Linux GStreamer and
   implement Media Foundation (Windows).
5. **Packaging and signing**:
   - Windows: build x86_64 (arm64 later), add icon/version resources, install as
     MSIX (or signed NSIS/MSI), sign with Authenticode and timestamping; plan
     SmartScreen reputation.
   - Linux: verify the current x86_64 `.deb` install/uninstall and desktop
     entry, document required GStreamer plugins and glibc support, and check the
     signed release checksums end to end; a signed apt repository and the
     Flathub submission are the next delivery steps. arm64 and other
     package formats remain future work.
6. **CI/release matrix**: one job per platform, native tests, platform archive
   verification, per-platform checksums, and a single draft release containing
   macOS + Windows + Linux artifacts.
7. **QA and docs**: feature-parity matrix, support policy, installation and
   uninstall instructions, crash/log locations, and honest limitations.

### Target artifacts (not produced yet)

| Platform | Target formats | Signing |
| --- | --- | --- |
| Windows x86_64 | `Lumina-vX.Y.Z-windows-x64.msix` (or NSIS/MSI fallback), zip | Authenticode |
| Linux x86_64 | `Lumina-vX.Y.Z-linux-amd64.deb`, `SHA256SUMS-linux.txt` (produced today) | Detached GPG signature on the checksums (`.asc`) |
| macOS universal | `Lumina-vX.Y.Z-macos-universal.zip`, `.dmg` | Developer ID + notarization |

### Acceptance criteria for a platform

Windows must meet all of these before it is called supported. Linux is
supported; its unchecked items are the verification still owed.

- [ ] Native CI job passes formatting, clippy, core/UI tests and produces a launchable artifact.
      (Linux: passes on GitHub with a `.deb` that installs and launches;
      Windows: no job yet.)
- [ ] Window smoke test opens, scans a fixture library, opens media in the viewer and quits cleanly.
- [ ] Core catalog, search, smart albums, metadata editing, undo and XMP sidecars
      pass the existing test suite on that platform.
- [ ] Unsupported media formats fail gracefully and are documented.
- [ ] Installer/package installs and uninstalls without leftovers, including user data handling.
- [ ] Artifacts are signed and verified with the platform tooling; checksums are
      published (a release whose core gates fail stays a draft; see §13 of
      `AGENTS.md`).
- [ ] The manual desktop pass in [`docs/linux-release-qa.md`](docs/linux-release-qa.md)
      is recorded for the release (install, media, URL import, desktop
      integration, removable drive, Flatpak).
- [ ] README, support policy and `RELEASING.md` no longer say macOS-only.

CI keeps the unsigned Linux package (and the ad-hoc macOS app) as short-lived
internal workflow artifacts for testing; never attach them to a release.
