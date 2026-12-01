//! Downloading, verifying and installing an update on macOS.
//!
//! Trust comes from the release's signed manifest (`update.json`): its
//! Ed25519 signature must verify against the key compiled into the app, and
//! the downloaded zip's SHA-256 must match the manifest. Apple code signing
//! is added on top when this Mac runs a Developer ID build: the new app must
//! then meet the same team and bundle id and be notarized. An ad-hoc or
//! source build has no Developer ID to pin, so the manifest is its anchor —
//! which is what lets a preview build update at all.
//!
//! Everything is staged in a hidden `.Lumina-update-<nanos>` folder beside
//! the app, so the final swap is two renames on one volume.

use anyhow::{anyhow, bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::manifest;
use super::{Asset, Release, NO_DOWNLOAD};
use crate::net_import::run_captured;
use crate::progress::ProgressCallback;

/// Name prefix of staging folders; `remove_stale` deletes leftovers.
const STAGING_PREFIX: &str = ".Lumina-update-";
/// Name prefix of the current app while it is swapped aside; never removed
/// by `remove_stale`.
const PREVIOUS_PREFIX: &str = ".Lumina-previous-";
/// Longest the zip download may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Longest any other step (small download, unzip, signature check) may take.
const STEP_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// User-facing refusals. They name no tool; details go to the log.
pub const NOT_IN_APP: &str =
    "Only the Lumina app can update itself. Download the new version from the release page.";
pub const TRANSLOCATED: &str = "Move Lumina to your Applications folder, then check again.";
pub const NOT_WRITABLE: &str =
    "Lumina can't replace itself in this folder. Download the new version from the release page.";
pub const UNSIGNED: &str =
    "This copy of Lumina can't update itself. Download the new version from the release page.";
pub const BAD_DOWNLOAD: &str = "The update didn't download correctly. Try again later.";
pub const UNTRUSTED: &str = "The update couldn't be verified, so it wasn't installed.";
pub const INSTALL_FAILED: &str =
    "Lumina couldn't install the update. Your current version is unchanged.";

/// A downloaded, verified update waiting to be swapped in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedUpdate {
    pub version: String,
    /// The staging folder; removed after the swap.
    dir: PathBuf,
    /// The verified `Lumina.app` inside it.
    app: PathBuf,
    /// The running app's Developer ID requirement, when it has one: the
    /// staged copy is checked against it again at install. `None` for an
    /// ad-hoc build, whose trust is the signed manifest.
    requirement: Option<String>,
}

impl StagedUpdate {
    /// A staged update for UI tests, which never install it for real.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_tests(version: &str) -> Self {
        Self {
            version: version.to_string(),
            dir: PathBuf::new(),
            app: PathBuf::new(),
            requirement: None,
        }
    }
}

/// The running app's bundle, or why it can't update itself.
pub fn running_bundle() -> Result<PathBuf> {
    let exe = std::env::current_exe()
        .and_then(fs::canonicalize)
        .context(NOT_IN_APP)?;
    bundle_of(&exe)
}

/// `X.app` from `X.app/Contents/MacOS/<binary>`.
fn bundle_of(exe: &Path) -> Result<PathBuf> {
    let bundle = exe
        .ancestors()
        .nth(3)
        .filter(|b| b.extension().is_some_and(|e| e == "app"))
        .ok_or_else(|| anyhow!(NOT_IN_APP))?;
    // Gatekeeper runs a never-moved download from a read-only random path.
    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        bail!(TRANSLOCATED);
    }
    Ok(bundle.to_path_buf())
}

/// The bundle's Developer ID designated requirement, if it has one.
///
/// Two independent guards keep an ad-hoc build out, and both are needed:
///
/// - `codesign` prints an ad-hoc signature's requirement as a **comment**,
///   `# designated => cdhash H"…" or cdhash …`. A cdhash pins one exact
///   build, so no other build can meet it: there is no Developer ID to pin.
/// - The requirement of a real Developer ID build names `anchor apple
///   generic` and a `subject.OU`; a cdhash requirement has neither.
///
/// So an ad-hoc build has no requirement to check against, and the signed
/// manifest is its trust anchor instead.
fn designated_requirement(bundle: &Path) -> Option<String> {
    let output = run_tool(Command::new("codesign").arg("-d").arg("-r-").arg(bundle)).ok()?;
    // The requirement is on stdout; older systems print it on stderr.
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    text.lines().find_map(|line| {
        let line = line.trim();
        // The ad-hoc comment form: a cdhash requirement, and no team to pin.
        if line.starts_with('#') {
            return None;
        }
        let requirement = line.strip_prefix("designated => ")?;
        (requirement.contains("anchor apple generic") && requirement.contains("subject.OU"))
            .then(|| requirement.to_string())
    })
}

/// Which releases this build may be offered.
///
/// A build with a Developer ID to pin stays on the stable channel: it must
/// not be handed an ad-hoc build. A preview — one with no Developer ID, so
/// no requirement to check an update against — also sees the pre-releases,
/// because until the project is signed a pre-release is the only kind of
/// release there is, and a preview that can never update itself is a dead
/// end.
///
/// The choice is this build's own, so it is made from its signature rather
/// than from a setting the user could change.
pub fn channel() -> super::Channel {
    // A build that is not in a bundle (a source build) cannot install
    // anything, so it stays on the stable channel.
    let Ok(bundle) = running_bundle() else {
        return super::Channel::Stable;
    };
    match designated_requirement(&bundle) {
        Some(_) => super::Channel::Stable,
        None => super::Channel::Preview,
    }
}

/// Downloads `release` beside `bundle`, checks it, and unpacks it. Leaves
/// nothing behind on failure.
pub fn stage(
    release: &Release,
    bundle: &Path,
    cancel: &AtomicBool,
    progress: &ProgressCallback,
) -> Result<StagedUpdate> {
    // The manifest is the trust anchor: verify it before downloading anything.
    let manifest = super::fetch_manifest(release, cancel, progress)?;
    let artifact = super::macos_artifact(&manifest, std::env::consts::ARCH)
        .ok_or_else(|| anyhow!(NO_DOWNLOAD))?;
    let asset = release
        .asset(&artifact.name)
        .ok_or_else(|| anyhow!(NO_DOWNLOAD))?;
    let requirement = designated_requirement(bundle);
    let parent = bundle.parent().ok_or_else(|| anyhow!(NOT_WRITABLE))?;
    remove_stale(parent);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = parent.join(format!("{STAGING_PREFIX}{nanos}"));
    fs::create_dir(&dir).map_err(|err| {
        log::warn!("update: can't create {dir:?}: {err}");
        anyhow!(NOT_WRITABLE)
    })?;
    let staged = stage_in(
        &dir,
        &manifest,
        artifact,
        asset,
        requirement.as_deref(),
        cancel,
        progress,
    );
    if staged.is_err() {
        remove(&dir);
    }
    staged
}

#[allow(clippy::too_many_arguments)]
fn stage_in(
    dir: &Path,
    manifest: &manifest::UpdateManifest,
    artifact: &manifest::UpdateArtifact,
    asset: &Asset,
    requirement: Option<&str>,
    cancel: &AtomicBool,
    progress: &ProgressCallback,
) -> Result<StagedUpdate> {
    let zip_path = dir.join("update.zip");
    super::download::download(
        &asset.url,
        &zip_path,
        cancel,
        DOWNLOAD_TIMEOUT,
        Some(asset.size),
        progress,
    )?;
    // The hash is the trust check: the manifest says what the file must be.
    verify_sha256(&zip_path, &artifact.sha256)?;

    let staged = unpack_and_verify(&zip_path, dir, requirement, &manifest.version)?;
    // The zip isn't needed once unpacked; keep the staging folder small.
    if let Err(err) = fs::remove_file(&zip_path) {
        log::warn!("update: can't remove {zip_path:?}: {err}");
    }
    Ok(StagedUpdate {
        version: manifest.version.clone(),
        dir: dir.to_path_buf(),
        app: staged,
        requirement: requirement.map(str::to_string),
    })
}

/// Checks a downloaded file against the hash the manifest names.
fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = manifest::sha256_file(path).context(BAD_DOWNLOAD)?;
    if actual != expected {
        log::warn!("update: checksum mismatch ({actual} != {expected})");
        bail!(BAD_DOWNLOAD);
    }
    Ok(())
}

/// Unpacks a downloaded zip and checks the app inside it.
///
/// The zip must hold a `Lumina.app` at its root — the release workflow
/// builds it with `ditto --keepParent` — and that app must pass
/// [`verify`].
fn unpack_and_verify(
    zip_path: &Path,
    dir: &Path,
    requirement: Option<&str>,
    version: &str,
) -> Result<PathBuf> {
    let unpacked = dir.join("unpacked");
    let output = run_tool(
        Command::new("ditto")
            .args(["-x", "-k"])
            .arg(zip_path)
            .arg(&unpacked),
    )?;
    if !output.status.success() {
        log::warn!(
            "update: unzip failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        bail!(BAD_DOWNLOAD);
    }
    let app = unpacked.join("Lumina.app");
    verify(&app, requirement, version)?;
    Ok(app)
}

/// Refuses `app` unless it is a real folder, its code seal is intact, it is
/// the version the manifest names, and — when this Mac runs a Developer ID
/// build — it meets that requirement and is notarized.
fn verify(app: &Path, requirement: Option<&str>, version: &str) -> Result<()> {
    if !fs::symlink_metadata(app).is_ok_and(|m| m.is_dir()) {
        log::warn!("update: {app:?} is not a folder");
        bail!(UNTRUSTED);
    }
    // Always check the bundle's own seal. An ad-hoc build passes this.
    let output = run_tool(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
    )?;
    if !output.status.success() {
        log::warn!(
            "update: code signature check failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        bail!(UNTRUSTED);
    }
    if let Some(requirement) = requirement {
        // `notarized` in the requirement itself: a Gatekeeper assessment
        // passes everything when the user has turned Gatekeeper off.
        if !meets_requirement(app, &format!("({requirement}) and notarized"))? {
            bail!(UNTRUSTED);
        }
    }
    let output = run_tool(
        Command::new("plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw"])
            .arg(app.join("Contents/Info.plist")),
    )?;
    let found = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if found != version {
        log::warn!("update: release says {version}, app says {found:?}");
        bail!(UNTRUSTED);
    }
    Ok(())
}

/// Whether `app` is intact and satisfies `requirement` (requirement text,
/// as `codesign -d -r-` prints it after `designated => `).
fn meets_requirement(app: &Path, requirement: &str) -> Result<bool> {
    let output = run_tool(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(format!("-R={requirement}"))
            .arg(app),
    )?;
    if !output.status.success() {
        log::warn!(
            "update: signature check failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output.status.success())
}

/// Swaps the staged app in for `bundle`. On failure the current app is
/// put back and stays as it was.
pub fn install(staged: &StagedUpdate, bundle: &Path) -> Result<()> {
    // Checked again: the staged copy may have been changed since staging.
    verify(&staged.app, staged.requirement.as_deref(), &staged.version).context(INSTALL_FAILED)?;
    // A sibling of the bundle: same folder, so the rename needs no write
    // access inside the bundle. Not a staging name: `remove_stale` must
    // never delete it, since after a failed rollback it is the only copy.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let backup = bundle.with_file_name(format!("{PREVIOUS_PREFIX}{nanos}.app"));
    swap(&staged.app, bundle, &backup)?;
    // The old bundle is kept: it is the manual rollback, and the process
    // that is running right now is still executing it. Older copies are of
    // no use, and the folder would otherwise grow with every update.
    if let Some(parent) = bundle.parent() {
        remove_previous_copies(parent, &backup);
    }
    remove(&staged.dir);
    Ok(())
}

/// Removes the app copies earlier updates left behind, except `keep`.
///
/// The copy the running process is executing is never removed: after a
/// failed rollback it is the only copy of the app there is.
fn remove_previous_copies(parent: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(PREVIOUS_PREFIX) {
            continue;
        }
        let path = entry.path();
        if path == keep {
            continue;
        }
        remove(&path);
    }
}

/// `bundle` → `backup`, then `new_app` → `bundle`; undoes the first rename
/// when the second fails.
fn swap(new_app: &Path, bundle: &Path, backup: &Path) -> Result<()> {
    fs::rename(bundle, backup).map_err(|err| {
        log::error!("update: can't move {bundle:?} aside: {err}");
        anyhow!(INSTALL_FAILED)
    })?;
    if let Err(err) = fs::rename(new_app, bundle) {
        log::error!("update: can't move the new app into place: {err}");
        if let Err(err) = fs::rename(backup, bundle) {
            // ponytail: nothing more to try; the old app is at `backup`.
            log::error!("update: can't put {backup:?} back: {err}");
        }
        bail!(INSTALL_FAILED);
    }
    Ok(())
}

/// Removes staging folders and old copies a crash or failed swap left in `parent`.
// ponytail: runs when the next update is staged; a launch-time sweep if
// leftovers ever matter between updates.
fn remove_stale(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(STAGING_PREFIX)
        {
            remove(&entry.path());
        }
    }
}

fn remove(path: &Path) {
    if let Err(err) = fs::remove_dir_all(path) {
        log::warn!("update: can't remove {path:?}: {err}");
    }
}

/// Runs a system tool with the step timeout; a failure to start is an
/// untrusted update, never a pass.
fn run_tool(command: &mut Command) -> Result<crate::net_import::ToolOutput> {
    run_captured(command, &AtomicBool::new(false), STEP_TIMEOUT).context(UNTRUSTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lumina-update-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn fake_app(path: &Path, marker: &str) {
        fs::create_dir_all(path.join("Contents/MacOS")).expect("bundle dirs");
        fs::write(path.join("Contents/marker"), marker).expect("marker");
    }

    fn marker(path: &Path) -> String {
        fs::read_to_string(path.join("Contents/marker")).unwrap_or_default()
    }

    #[test]
    fn bundle_is_found_from_the_executable() {
        assert_eq!(
            bundle_of(Path::new("/Applications/Lumina.app/Contents/MacOS/Lumina"))
                .expect("an app executable has a bundle"),
            PathBuf::from("/Applications/Lumina.app")
        );
        let dev = bundle_of(Path::new("/src/lumina/target/debug/Lumina"));
        assert_eq!(
            dev.unwrap_err().to_string(),
            NOT_IN_APP,
            "a dev build can't update itself"
        );
        let moved = bundle_of(Path::new(
            "/private/var/folders/x/AppTranslocation/ABC/d/Lumina.app/Contents/MacOS/lumina",
        ));
        assert_eq!(
            moved.unwrap_err().to_string(),
            TRANSLOCATED,
            "an app Gatekeeper runs from a temporary copy must be moved first"
        );
    }

    #[test]
    fn swap_replaces_the_app() {
        let dir = temp_dir("swap");
        let bundle = dir.join("Lumina.app");
        let staged = dir.join(".Lumina-update-1");
        fake_app(&bundle, "old");
        fake_app(&staged.join("unpacked/Lumina.app"), "new");
        let update = StagedUpdate {
            version: "9.9.9".into(),
            dir: staged.clone(),
            app: staged.join("unpacked/Lumina.app"),
            requirement: None,
        };
        // The staged copy is checked again at install; an unsigned one
        // (changed after staging) never goes in.
        let err = install(&update, &bundle).expect_err("an unsigned staged app is refused");
        assert_eq!(err.to_string(), INSTALL_FAILED);
        assert_eq!(
            marker(&bundle),
            "old",
            "a refused update leaves the current app"
        );

        let backup = dir.join(".Lumina-previous-1.app");
        swap(&update.app, &bundle, &backup).expect("the swap succeeds");
        assert_eq!(marker(&bundle), "new", "the new app is installed in place");
        assert_eq!(
            marker(&backup),
            "old",
            "the old app is beside it until removed"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_swap_puts_the_old_app_back() {
        let dir = temp_dir("rollback");
        let bundle = dir.join("Lumina.app");
        fake_app(&bundle, "old");
        let backup = dir.join(".Lumina-previous-1.app");
        let missing = dir.join("gone/Lumina.app");
        let err = swap(&missing, &bundle, &backup).expect_err("a missing new app fails");
        assert_eq!(err.to_string(), INSTALL_FAILED);
        assert_eq!(
            marker(&bundle),
            "old",
            "the current app must be restored when the swap fails"
        );
        assert!(!backup.exists(), "nothing is left at the backup path");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_cleanup_touches_only_update_folders() {
        let dir = temp_dir("stale");
        fake_app(&dir.join("Lumina.app"), "keep");
        fake_app(&dir.join(".Lumina-previous-5.app"), "x");
        fs::create_dir(dir.join(".Lumina-update-6")).unwrap();
        fs::create_dir(dir.join("Other.app")).unwrap();
        remove_stale(&dir);
        let mut left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec![".Lumina-previous-5.app", "Lumina.app", "Other.app"],
            "only staging folders go; a copy left by a failed rollback is kept"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// A signed app bundle, zipped the way the release workflow builds it:
    /// `ditto -c -k --keepParent`, so the zip holds `Lumina.app` at its root.
    #[cfg(target_os = "macos")]
    fn zipped_app(dir: &Path, version: &str) -> (PathBuf, String) {
        let app = dir.join("Lumina.app");
        fs::create_dir_all(app.join("Contents/MacOS")).expect("bundle dirs");
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/Lumina")).expect("the binary");
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleExecutable</key><string>Lumina</string>\
                 <key>CFBundleIdentifier</key><string>test.lumina.update</string>\
                 <key>CFBundleShortVersionString</key><string>{version}</string>\
                 </dict></plist>"
            ),
        )
        .expect("the plist");
        let signed = Command::new("codesign")
            .args(["-s", "-", "--force"])
            .arg(&app)
            .output()
            .expect("codesign runs on macOS");
        assert!(signed.status.success(), "signing the fixture: {signed:?}");
        let zip = dir.join("app.zip");
        let packed = Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&app)
            .arg(&zip)
            .output()
            .expect("ditto runs on macOS");
        assert!(packed.status.success(), "zipping the fixture: {packed:?}");
        let hash = manifest::sha256_file(&zip).expect("the hash of the zip");
        (zip, hash)
    }

    /// The last steps of an update, with no network: the zip is unpacked,
    /// the app inside it is checked, and the staged update points at it.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_downloaded_zip_is_unpacked_and_checked() {
        let dir = temp_dir("unpack");
        let (zip, _hash) = zipped_app(&dir, "9.9.9");
        let app = unpack_and_verify(&zip, &dir, None, "9.9.9").expect("the zip holds a good app");
        assert!(app.is_dir(), "the staged app is a real folder");
        assert_eq!(
            app.file_name().and_then(|name| name.to_str()),
            Some("Lumina.app"),
            "the zip holds Lumina.app at its root"
        );
        // The version must be the one the manifest names.
        let err = unpack_and_verify(&zip, &dir, None, "0.0.1")
            .expect_err("a version that does not match is refused");
        assert_eq!(err.to_string(), UNTRUSTED);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The hash is the trust check: a file that is not the one the manifest
    /// names is refused.
    #[test]
    fn a_download_that_is_not_the_manifests_file_is_refused() {
        let dir = temp_dir("sha");
        let path = dir.join("update.zip");
        fs::write(&path, b"not the file the manifest names").expect("the file");
        let hash = manifest::sha256_file(&path).expect("the hash");
        verify_sha256(&path, &hash).expect("the right hash passes");
        let err = verify_sha256(&path, &"a".repeat(64)).expect_err("a different hash is refused");
        assert_eq!(err.to_string(), BAD_DOWNLOAD);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The rollback copy is kept, and only the older ones go.
    #[test]
    fn the_rollback_copy_is_kept_and_older_ones_go() {
        let dir = temp_dir("rollback_copies");
        fs::create_dir_all(&dir).unwrap();
        let keep = dir.join(".Lumina-previous-2.app");
        let older = dir.join(".Lumina-previous-1.app");
        let unrelated = dir.join("Other.app");
        for path in [&keep, &older, &unrelated] {
            fs::create_dir_all(path).unwrap();
        }
        remove_previous_copies(&dir, &keep);
        let mut left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec![".Lumina-previous-2.app", "Other.app"],
            "the copy that is kept and the unrelated app stay; the older copy goes"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn ad_hoc_signed_apps_cannot_update() {
        let dir = temp_dir("adhoc");
        let app = dir.join("Lumina.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/Lumina")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
             <key>CFBundleExecutable</key><string>Lumina</string>\
             <key>CFBundleIdentifier</key><string>test.lumina.adhoc</string>\
             </dict></plist>",
        )
        .unwrap();
        let signed = Command::new("codesign")
            .args(["-s", "-", "--force"])
            .arg(&app)
            .output()
            .expect("codesign runs on macOS");
        assert!(
            signed.status.success(),
            "ad-hoc signing the fixture: {signed:?}"
        );
        assert!(
            designated_requirement(&app).is_none(),
            "an ad-hoc signature has no Developer ID requirement"
        );

        // The check really evaluates requirements: the fixture meets its own...
        let own = Command::new("codesign")
            .arg("-d")
            .arg("-r-")
            .arg(&app)
            .output()
            .unwrap();
        let own_text = String::from_utf8_lossy(&own.stdout);
        // An ad-hoc signature prints its requirement as a comment, and it is
        // that comment form — not only the content filter — that keeps the
        // fixture out of `designated_requirement`.
        assert!(
            own_text
                .lines()
                .any(|l| l.trim_start().starts_with("# designated =>")),
            "an ad-hoc requirement is printed as a comment: {own_text}"
        );
        assert!(
            own_text.lines().all(|l| {
                let l = l.trim();
                !l.starts_with("designated => ") || !l.contains("anchor apple generic")
            }),
            "a cdhash requirement names neither a team nor an anchor"
        );
        let own = own_text
            .lines()
            // Ad-hoc signatures have an implicit requirement, printed as a comment.
            .find_map(|l| l.trim_start_matches("# ").strip_prefix("designated => "))
            .expect("codesign prints the designated requirement");
        assert!(
            meets_requirement(&app, own).expect("codesign runs"),
            "an app must satisfy its own designated requirement ({own})"
        );
        // ...but an ad-hoc app never passes as an update for a Developer ID one.
        let requirement = "anchor apple generic and identifier \"test.lumina.adhoc\" and \
                           certificate leaf[subject.OU] = \"ABCDE12345\"";
        assert!(
            !meets_requirement(&app, requirement).expect("codesign runs"),
            "an ad-hoc app must not satisfy another team's requirement"
        );
        let err = verify(&app, Some(requirement), "0.0.0").expect_err("verification fails");
        assert_eq!(err.to_string(), UNTRUSTED);
        // The manifest is the anchor for an ad-hoc build: integrity and the
        // version are enough when there is no Developer ID to pin.
        verify(&app, None, "").expect("an ad-hoc app passes the manifest-anchored check");
        // A Developer ID build still demands notarization.
        let err = verify(&app, Some(own), "").expect_err("notarization is still required");
        assert_eq!(
            err.to_string(),
            UNTRUSTED,
            "a Developer ID requirement still demands notarization"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
