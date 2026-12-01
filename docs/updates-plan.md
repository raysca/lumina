# Update feature: review and remediation plan

Status: **approved, revised after independent review. Commit 1 landed;
commits 2 and 3 not started.**
Scope: the self-update feature (`crates/lumina-core/src/update/`,
`crates/lumina-ui-gpui/src/app/updates.rs`) and its user-facing docs.
Method: read-only review of the update path, the release workflow, and the
published release, with the GitHub API, `openssl`, `codesign` and `ditto`
checked against the live release where it was safe to do so. An independent
reviewer then checked every claim in this document against the source; the
corrections it produced are folded in and noted below.

This plan is the working document for the three commits described in §5. It
does not change the feature's contract: the signed manifest stays the trust
anchor, pre-releases stay out of the update channel, and nothing goes online
unless the user asks (AGENTS.md §5.4).

### What the independent review changed

The first draft was reviewed against the source by an independent agent, which
confirmed 18 of 20 factual claims and found four defects that would have
broken the implementation. All are fixed above:

| Was | Now |
|---|---|
| Deleting `updates.relaunch` with nothing to carry the "Restart to Update" intent across the downloads prompt | §4.6: a `DownloadsConfirm::RestartToUpdate` variant, with a test |
| The install ran on the UI thread in a live session, freezing the window | §4.6: the install runs on commit 2's worker thread; `cx.restart()` on the result |
| The headline test "404 → `NoRelease`" had no offline seam — the classification lived inside the curl call | §4.1: a pure `release_error(status)` classifier, tested beside `split_status` |
| Cancel was placed in a toast action, which is not keyboard-reachable | §4.5: Cancel is in the About Tab walk only; the toast gap is recorded in §1.3 |

It also corrected the plan's stated reasoning about the ad-hoc signature
(the rejection is guarded twice over, not once), the `curl` exit code on a
404 (56, not 22), the claim that `hls.rs` uses the progress types (it does
not), and the rule that a cancelled attempt must not count as a check (the
check had already succeeded — only the download is cancelled).

The plain "Restart Lumina" command was dropped: AGENTS.md §12 asks whether a
change is *needed*, not whether it is cheap, and it serves none of the goals
in §2.

---

## 1. What is broken

### 1.1 The check always reports a connection error (the reported symptom)

`update::fetch_latest` (`crates/lumina-core/src/update/mod.rs:81`) asks GitHub
for `https://api.github.com/repos/raysca/lumina/releases/latest`. That
endpoint returns **the latest published, non-draft, non-pre-release** release.
The project's only release, `v0.2.0`, is a **pre-release**
(`"prerelease":true`), so the endpoint answers **404**:

```
$ curl -sS -f -L --proto =https -H 'Accept: application/vnd.github+json' \
    -A Lumina -- https://api.github.com/repos/raysca/lumina/releases/latest
curl: (56) The requested URL returned error: 404
{"message":"Not Found", ... ,"status":"404"}
```

`curl -f` fails, so `fetch_latest` returns `Err(CHECK_FAILED)` and About shows
*"Lumina couldn't check for updates. Check your connection and try again."* on
**every** check. The connection is fine; there is no full release to find.

This is by design on GitHub's side (`RELEASING.md:59` says the updater asks
`releases/latest`, "which skips pre-releases"), but the app cannot tell a 404
from a dead network, so it misreports the cause and offers no way forward.

The release notes already promise the right behaviour — `RELEASING.md:83`:
*"**Updates:** this preview cannot update itself. Download future versions
from the releases page"* — so pointing the user at the releases page when
there is no full release is what the project says it does. The app just does
not do it yet.

The published release's `update.json.sig` **does** verify against the
compiled-in `UPDATE_PUBLIC_KEY` (`update/manifest.rs:33`), confirmed with
`openssl pkeyutl -verify -rawin` against the key derived from that constant.
The manifest, the signature and the platform keys are all correct. The macOS
install machinery is likewise sound: `ditto -x -k` creates the destination
directory, and `codesign --verify --deep --strict` survives the zip round-trip.

**Nothing has ever been installed by this feature**: the only release is
`v0.2.0` and the running version is `0.2.0`, so there is nothing newer even
once the 404 is handled.

### 1.2 Secondary findings

| # | Severity | Where | Finding |
|---|---|---|---|
| 1 | Medium | `update/mod.rs:81` | A 404 ("no full release") is reported as a connection failure. |
| 2 | Medium | `app/updates.rs:156` | A failed **check** sets `page_url: None`, so About offers no "Open Release Page" escape hatch. Only a failed *download* offers one. |
| 3 | Medium | `app/updates.rs:179` | On Linux the package-manager advice is gated on the signed manifest. Linux installs nothing, so a release built without `UPDATE_SIGNING_KEY` hides "update via apt/Flathub" behind an error that gates nothing. |
| 4 | Low | `update/mod.rs` | The network path has no coverage: `fetch_latest` and `fetch_manifest` are only exercised over static JSON. That is how finding 1 survived. |
| 5 | Low | `app/updates.rs:234` | The download holds a shared executor worker for its whole length (flagged in a `ponytail:` comment). An 80 MB download can starve thumbnail work. |
| 6 | Low | `app/updates.rs:288` | `install_update_on_quit` takes the phase **before** installing, so a failed install discards the staged update and the user re-downloads ~80 MB to retry. |
| 7 | Low | `app/updates.rs:288` | `install_update_on_quit` runs from both `request_quit` and `on_app_quit`; the second call is a no-op only because the phase is `take`n. |
| 8 | Low | `app/updates.rs:148` | `last_update_check_secs` is set before the config is saved; a failed save leaves the daily check retrying every launch. |
| 9 | Low | `update/install.rs:100` | `designated_requirement` rejects ad-hoc builds **twice over** — the requirement is printed as a comment (`# designated => cdhash …`) *and* the filter requires `anchor apple generic` and `subject.OU`, which a cdhash requirement has neither of. Both guards are undocumented, so a future edit could remove one and not notice that the other was carrying the load. |

### 1.3 Not in scope (recorded, not fixed here)

- The 30-minute zip download has no resume and no per-byte cancellation
  (cancellation kills the transfer; it does not resume it).
- The staging folder is created inside `/Applications` — a system folder that
  must be writable by the user.
- GitHub's unauthenticated API allows 60 requests per hour per IP; a shared IP
  can be rate-limited (403), which the app would report as a connection error.
- The install at quit runs `codesign --verify --deep --strict` inside the
  `on_app_quit` callback. GPUI's `SHUTDOWN_TIMEOUT` (200 ms,
  `gpui-pre-0.3.11/src/app.rs:80`) bounds the *futures* an observer returns,
  not its synchronous body, so this is not a timeout risk today. Commit 3
  removes the install from that path for the restart flow; the plain-quit
  path still installs there.
- The toast's action button is **not keyboard-reachable**: it is a `div`
  with `.role(Role::Button)` and an `aria_label`, but no `.focusable(true)`
  (`views/toast.rs:290-301`; GPUI's `focusable()` is an explicit opt-in,
  `gpui-pre-0.3.11/src/elements/div.rs:1562`). The existing *Undo* and
  *Restart to Update* toast actions are already mouse-only. A pre-existing
  accessibility gap, recorded in `BUGS.md`; commit 2 therefore puts **Cancel
  in the About page only**, where it is in the Tab walk.

---

## 2. Goals and non-goals

**Goals**

1. The check reports the truth: "no published release" is not "no connection".
2. A failed check always leaves the user a manual way to the release page.
3. The download shows progress and can be cancelled.
4. "Restart to Update" uses the platform's own restart and installs the update
   off the UI thread, before the app goes away.
5. A failed install keeps the staged update so it can be retried.

**Non-goals**

- Offering pre-releases to installed apps (`RELEASING.md:59` keeps them out).
- Publishing a normal (non-pre-release) release; that is a release-process
  decision, and today it is additionally blocked by the signing policy
  (`RELEASING.md:233-238`): a normal release needs Developer ID signing and
  notarization, which the project does not have.
- Changing the manifest format, the signing key, or the trust model.
- Any network feature that is not user-initiated.
- A plain "Restart Lumina" command with no update. It serves none of the five
  goals, and AGENTS.md §12 asks whether a change is *needed*, not whether it
  is cheap. It is a separate, small change if it is ever wanted.

---

## 3. Decisions

| Decision | Answer |
|---|---|
| Linux manifest | **Drop the manifest fetch from the Linux path.** Linux never installs anything, so the manifest gates nothing. `UpdateBackend.manifest` and its test fake are removed. The Linux path then shows a version string that the project's own key has not signed; it comes from GitHub's API over TLS, and nothing is installed from it. |
| Pre-releases | **Keep the current policy.** Only `releases/latest` is consulted; a pre-release is never offered. The 404 becomes a state, not an error. |
| Restart scope | Commit 3 as written: the platform's own restart, the install off the UI thread, the staged update kept on failure. **No plain restart command.** |
| Cancel placement | The **About page only.** The toast action button is not keyboard-reachable (§1.3), so a toast Cancel would be mouse-only. |
| Commit split | Three commits (§5), each independently reviewable and revertable. |

---

## 4. Design

### 4.1 The check tells "no release" from "no connection"

`crates/lumina-core/src/update/mod.rs`

```rust
/// The project's releases page, offered when there is nothing to install.
pub const RELEASES_URL: &str = "https://github.com/raysca/lumina/releases";

/// Shown when the project has published no full release yet.
pub const NO_RELEASE: &str = "There's no published Lumina release to update to yet.";

/// The error `fetch_latest` returns when GitHub has no full release.
/// GitHub answers 404 for `releases/latest` when every release is a
/// pre-release or a draft, which is not a connection problem. The UI
/// matches this type, never the message text.
#[derive(Debug)]
pub struct NoRelease;

impl std::fmt::Display for NoRelease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(NO_RELEASE)
    }
}

impl std::error::Error for NoRelease {}
```

`NO_RELEASE` follows the existing core-string convention (`CHECK_FAILED`,
`NO_DOWNLOAD` are hard-coded English constants in `lumina-core`, not i18n
keys); the UI shows the text, it does not translate it.

**Two pure functions, so the network path gets its first real coverage** (finding 4):

```rust
/// The status curl reported, and the body it wrote before it.
fn split_status(stdout: &[u8]) -> (&str, Option<u16>);

/// The error a failed check reports. A 404 means GitHub has no full
/// release — every release is a pre-release or a draft — which is not a
/// connection problem. Everything else is.
fn release_error(status: Option<u16>) -> anyhow::Error;
```

`fetch_latest` becomes a thin shell around them:

- The curl call gains `-w '\nLUMINA_HTTP_STATUS:%{http_code}'`. Verified:
  `curl -f` still writes the status to stdout on a 404 (and still exits
  non-zero — 56 on curl 8.7.1 — but the exit code is irrelevant here,
  because the status is what the code reads).
- `split_status` splits the marker from the body. The body may contain
  newlines, so the split is on the marker, not on the first line.
- Non-2xx: `release_error(status)` → 404 gives `NoRelease`, everything else
  gives `CHECK_FAILED`. The real status goes to `log::warn!` either way, so
  the log keeps the detail the user never sees.

**The asset size comes with the progress bar** (commit 2). `GhAsset` and
`Asset` (`update/mod.rs:60-78`) gain `size: u64`, with `#[serde(default)]` so
the existing `RELEASE` test fixture (`update/mod.rs:308`) still parses.
GitHub's release API already returns it. The **manifest format does not
change**: it carries the SHA-256, which is the trust anchor. The size is a
progress-bar hint and is clamped to 100 % if it disagrees with the transfer.
It is deliberately *not* added in commit 1: nothing there reads it, and
AGENTS.md §5.1 asks for no unused fields.

### 4.2 The UI states the truth

`crates/lumina-ui-gpui/src/app/updates.rs`

- New variant `UpdatePhase::NoRelease { page_url: String }`:
  - `busy()` → false (it is not busy, there is simply nothing to install).
  - `update_status()` → `NO_RELEASE`.
  - `open_release_page()` needs a new match arm (`app/updates.rs:329`).
- **Two buttons, not one.** The About page's update row shows the *primary*
  action and, when there is a manual way out, a second button beside it:
  - `update_button()` → the primary: `Ready` → "Restart to Update";
    `NoRelease` and `Managed` → "Open Release Page"; everything else →
    "Check for Updates".
  - `update_page_button()` → `Option<SettingsButton>`: `Some(ReleasePage)`
    when the phase is `Failed` with a page URL, so a **failed check keeps the
    retry** ("Check for Updates") and offers the release page beside it. A
    connection error is exactly when the user wants to try again, so making
    "Open Release Page" the primary there would take the retry away.
  - The About view (`views/preferences/about.rs`) renders the second button
    when there is one, and `settings_buttons()`
    (`app/preferences.rs:428-430`) includes it in the Tab walk.
  - `set_update_phase` (`app/updates.rs:342`) already re-points the Tab focus
    for `CheckUpdates | RestartToUpdate | ReleasePage`, so the new variant
    needs no change there: the focus follows `update_button()` to the Release
    Page button.
- `finish_check` (`app/updates.rs:145`):
  - `Err` that downcasts to `NoRelease` → `NoRelease` phase. Quiet: no error
    banner, no toast (the daily check stays quiet; a manual check shows the
    sentence on About).
  - Any other `Err` → `Failed { message, page_url: Some(RELEASES_URL) }` —
    finding 2 fixed: a failed check always offers the release page.
- The app menu and ⌘K "Check for Updates" stay available in every state, so a
  retry is always one keystroke away. The About page offers the release page
  in this state because there is nothing to retry *for* until a release
  exists.

### 4.3 Linux no longer needs the manifest

`app/updates.rs:179` — `managed_update` fetches the manifest only to prove the
release is genuine, then throws the result away and shows the package-manager
message. Linux never installs anything, so the manifest gates nothing:
the version comes from GitHub's own API over TLS.

Drop the fetch. `UpdateBackend.manifest` (`app/updates.rs:59`) and its test
fake (`tests/updates.rs:56`) go away, along with two network round-trips and
a whole failure mode. The `Managed` phase, `managed_message`
(`update/mod.rs:273`) and `package_kind` (`update/mod.rs:253`) are unchanged.

### 4.4 Progress

**Core — one shared progress vocabulary**

New `crates/lumina-core/src/progress.rs` holds `DownloadPhase`,
`NetworkDownloadProgress` and `ProgressCallback`, moved out of
`net_import/mod.rs:175-219`. `net_import` re-exports them
(`pub use crate::progress::{...}`, the pattern it already uses at
`net_import/mod.rs:15`), so its two call sites — `net_import/direct.rs:12-13`
and `net_import/helper.rs:11-12` — and the UI's import
(`app/downloads/job.rs:6`) are untouched. `update` then imports
`crate::progress`.

The types are not renamed: `NetworkDownloadProgress` already describes "a
download over the network", which an update download is.

**Core — the update download reports progress**

`update::download` (`update/mod.rs:203`) becomes:

```rust
pub(crate) fn download(
    url: &str,
    target: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
    expected_bytes: Option<u64>,
    progress: &ProgressCallback,
) -> Result<()>;
```

It **must not use `run_captured`**: that helper passes a no-op tick to
`wait_child` (`net_import/mod.rs:327`), so there would be nothing to poll
from. It uses `spawn_group` + `wait_child` directly, exactly as
`net_import/direct.rs:184-202` does, and polls the growing file's size in
the tick. That is the same shape, and it is already proven in production.

`fetch_latest` and `fetch_manifest` report `Connecting` and `Finalizing`, so
the status line says what is happening rather than sitting on "Downloading".

**UI — a dedicated thread and a progress bar**

- The worker is a named thread, and the progress callback is built the way
  `app/downloads/job.rs:61-63` and `:99-101` build one: a `Box<dyn Fn(..) +
  Send + Sync>` that forwards to an `async_channel` sender.
- The channel is drained on the UI thread with the coalescing loop of
  `app/downloads/mod.rs:397-449` — a named thread per job, an
  `async_channel::unbounded` of events, and a `cx.spawn` loop that applies a
  batch per turn. This retires the `ponytail:` at `app/updates.rs:234`.
- `UpdateState` (`app/updates.rs:78`) gains
  `progress: Option<NetworkDownloadProgress>`.
- About shows `Downloading Lumina 0.3.0… 42% · 34 MB of 80 MB` under the
  status line, with the existing `progress_bar` helper
  (`views/import_dialog.rs:282`).
- `row_button` takes a `&'static str` label (`views/preferences/rows.rs:165`),
  so the percentage lives in the status text, not in the button.

### 4.5 Cancel

**Core** — no new machinery. `wait_child` (`net_import/mod.rs:362`) already
polls the flag every 50 ms and calls `live_children::stop_group`
(`decoder.rs:322`: SIGTERM, 2 s, then SIGKILL). `fetch_latest`,
`fetch_manifest`, `stage` and `download` **already take `&AtomicBool`** — the
UI just hands them a throwaway `AtomicBool::new(false)` every time
(`app/updates.rs:137`, `:185`, `:237`).

**UI**

- `UpdateState` gains `cancel: Arc<AtomicBool>`, cloned into the worker.
- `UpdateBackend.check` / `UpdateBackend.stage` gain `&Arc<AtomicBool>`.
- A **Cancel** button beside the progress in About:
  `SettingsButton::CancelUpdate`, id `preferences-cancel-update`
  (`app/preferences.rs:34`). It needs an arm in `SettingsButton::id` and
  `SettingsButton::press` (`app/preferences.rs:61`, `:93`).
- **It must be in the Tab walk**: the About tab's button list is built by
  `settings_buttons()` (`app/preferences.rs:428-430`), which today returns
  `vec![License, Acknowledgements, self.update_button(), AutoUpdates]`. The
  new button is appended there, and the About-tab walk test
  (`tests/updates.rs:389`) is updated for the new order.
- **How a cancel is recognised**: `update::download` wraps its failure with
  `.context(NO_DOWNLOAD)` (`update/mod.rs:229`), so the error text alone
  would say "This update can't be installed automatically". The UI therefore
  checks the flag after the error, the pattern `app/downloads/job.rs:71-79`
  uses: if `cancel.load(Ordering::Relaxed)` is set, the phase is
  `Cancelled`; otherwise it is `Failed`. The cancelled state says
  *"The update download was cancelled."*
- On cancel the staging folder is removed by the existing error path
  (`update/install.rs:144`), and the button returns to "Check for Updates".
- The **check** timestamp is unaffected: the check succeeded, and the cancel
  happens later, during the download. `last_update_check_secs` stays as
  `finish_check` set it (`app/updates.rs:148`), exactly as the existing test
  asserts for a failed attempt (`tests/updates.rs:303-309`). Only the
  download is cancelled.

### 4.6 Restart to update

**Use the platform's restart.** GPUI 0.3.11 has a native restart API
(`App::restart`, `App::set_restart_path`, `Context::on_app_restart`), and its
macOS implementation (`gpui-pre-macos-0.3.11/src/platform.rs:596`) already
does exactly what Lumina hand-rolled in `install::relaunch_after_exit`
(`update/install.rs:298`): it resolves the path with
`[NSBundle mainBundle] bundlePath`, spawns a shell that waits for this
process to exit and then runs `open "$app_path"`, and quits the app.

Because the path is the **bundle path** and the swap replaces the bundle
*in place* (`update/install.rs:280`), the restart opens the **new** app.

**The new flow**

`restart_to_update` (`app/updates.rs:274`):

1. If downloads are running, ask (`ask_before_leaving`) — and **carry the
   intent across the prompt** (see below).
2. Stop the video player, save the config.
3. **Install the staged update on the worker thread**, not on the UI thread.
   `install()` blocks: it runs `codesign --verify --deep --strict` over a
   universal bundle (tens of MB) plus `plutil`, then two `fs::rename`s. In
   the quit path that stall is invisible; in a live session it would freeze
   the window (AGENTS.md §1: "the UI never blocks on IO"). The install
   therefore reuses commit 2's dedicated thread, reports its result back
   through the same channel, and the UI calls `cx.restart()` when the
   install has succeeded.
4. `cx.restart()`.

**Carrying the intent across the downloads prompt** — the trap this design
has to avoid. Today `restart_to_update` sets `updates.relaunch = true` and
calls `request_quit`, and that flag is what survives the prompt:
`request_quit` → `ask_before_leaving` returns early → the prompt's *Quit*
branch → `confirm_downloads_prompt` → `DownloadsConfirm::Quit` →
`request_quit` again. Deleting the flag without a replacement would
silently downgrade an explicit "Restart to Update" to "install at quit, do
not reopen".

The replacement is a new `DownloadsConfirm::RestartToUpdate` variant
(`app/downloads/lifecycle.rs:53`) whose confirm handler calls
`restart_to_update` instead of `request_quit`
(`app/downloads/lifecycle.rs:104`). `dismiss_downloads_prompt` then has
nothing to clear, and the `updates.relaunch` flag, the
`UpdateBackend::relaunch` field and its test fake (`tests/updates.rs:48-51`)
all go.

**The phase is taken only on success** (finding 6). `install_update_on_quit`
today does `std::mem::take(&mut self.updates.phase)` *before* installing, so
a failed install throws the staged update away. The rule becomes: take the
phase only once the install has succeeded; on failure the phase stays `Ready`,
the staging folder stays in place, and the user can retry without
re-downloading. This applies to **both** paths — the restart flow and the
plain-quit flow — because they share `install_update_on_quit`.

**The failed-install UI**, stated once so both paths agree:

| | Phase afterwards | Banner | Button |
|---|---|---|---|
| Restart to Update, install failed | `Ready` (still staged) | the install error | "Restart to Update" |
| Plain quit, install failed | `Ready` (still staged) | none — the quit proceeds, as today | "Restart to Update" |

A plain quit still quits when the install fails (today's behaviour:
`install_update_on_quit` returns `true` and the failure is logged); a
Restart to Update does not (today's behaviour: it returns `false`, the quit
is aborted and the banner explains). Only the *phase* handling changes.

**What this removes**

- `install::relaunch_after_exit` (`update/install.rs:298-312`).
- The `updates.relaunch` flag (`app/updates.rs:85`), the
  `UpdateBackend::relaunch` field, and the `dismiss_downloads_prompt` line
  that clears it (`app/downloads/lifecycle.rs:120`).

**What this keeps**

- "It installs when you quit" for the *Later* path: `request_quit`
  (`app/downloads/lifecycle.rs:68`) installs, then `cx.quit()`. The Dock,
  logout and shutdown path still goes through `on_app_quit`
  (`app/state.rs:979`).

**The quit chain, verified**

The double-install hazard is real, and the chain that causes it is:

```
cx.restart()                                    App::restart, gpui-pre-0.3.11/src/app.rs:2076
  → restart_observers (none registered by Lumina)
  → platform.restart(...)                        gpui-pre-macos-0.3.11/src/platform.rs:596
      → app_path() = [NSBundle mainBundle] bundlePath
      → spawn the shell, then Platform::quit()
  → [NSApplication terminate:]                  gpui-pre-macos-0.3.11/src/platform.rs:576
  → applicationWillTerminate:                   gpui-pre-macos-0.3.11/src/platform.rs:1389
  → cx.shutdown()                               gpui-pre-0.3.11/src/app.rs:1204, 1275
  → the quit observers                           gpui-pre-0.3.11/src/app.rs:1291
  → Lumina's on_app_quit                        app/state.rs:979
```

So `on_app_quit` **does** run during `cx.restart()`'s own quit, which is why
the phase must be cleared after a successful install. `Platform::quit()` is
asynchronous (`DispatchQueue::main().exec_async_f`), so the terminate happens
on the next main-queue turn.

**If the restart cannot spawn its shell**, GPUI logs the error and does **not**
quit (`gpui-pre-macos-0.3.11/src/platform.rs:638-641`). The app would then be
running the old binary with the new bundle installed and the phase cleared.
The plan's answer: the install succeeded, so the new bundle is in place and
the next launch is the new version. The user sees nothing wrong, and the
next launch picks up the update — which is the same outcome as the old
`relaunch_after_exit` path had.

**Discoverability**

- A **"Restart to Update"** item in the app menu next to "Check for Updates…"
  (`menus.rs:11-19`), `disabled(!ready)` — `MenuItem::disabled` exists in
  gpui-pre 0.3.11 (`platform/app_menu.rs:198`) and is honoured on macOS
  (`gpui-pre-macos-0.3.11/src/platform.rs:430`). `build_menus` gains an
  `update_ready` flag, which changes its signature at **five** call sites:
  `src/main.rs:57`, `src/app/preferences.rs:315`, `src/app/panels.rs:55`,
  and the two in `menus.rs`'s own tests (`:95`, `:147`).
- The menus are rebuilt when the phase changes: `set_update_phase`
  (`app/updates.rs:342`) gains a `cx: &mut Context<Self>` parameter and calls
  `cx.set_menus(...)`, the way `app/panels.rs:55` does. Every call site of
  `set_update_phase` changes with it.
- The i18n key `command.restart_to_update` already exists
  (`i18n/en_us.rs:32`).
- The About button, the toast action and the ⌘K command stay.

### 4.7 A noted limitation: the old bundle is deleted while the process runs from it

`install()` deletes the previous bundle immediately after the swap
(`update/install.rs:273`, `remove(&backup)`). The running process is still
executing from that bundle: macOS keeps the mapped image alive, but the
bundle's *files* are gone, so anything the app reads lazily afterwards —
`About › MIT License` and `About › Acknowledgements` open
`Contents/Resources/LICENSE` and `THIRD_PARTY_NOTICES.md` — fails.

This is **pre-existing**: `request_quit` installs, deletes the old bundle, and
only then calls `cx.quit()` (`app/downloads/lifecycle.rs:81`). Commit 3 does
not widen the window — both `cx.quit()` and `cx.restart()` terminate
asynchronously (`Platform::quit` uses
`DispatchQueue::main().exec_async_f`, `gpui-pre-macos-0.3.11/src/platform.rs:576`),
so the app runs for the same short interval either way.

**Not fixed in these three commits.** The fix is a behaviour change with its
own costs: the previous bundle would have to survive until the next launch
(a startup sweep, ~80 MB of clutter in `/Applications` in the meantime) and
`docs/updates.md` §5 would have to change ("the old one deleted"). That is a
feature decision — a retained rollback copy — rather than a fix for the
reported bug, so it is recorded in `BUGS.md` as a follow-up instead. The
sweep must never remove the copy left by a **failed rollback**, which is the
only copy of the app (`update/install.rs:264`).

### 4.8 The UI module grows past its limit

`app/updates.rs` is 381 lines today. Commits 2 and 3 add progress state,
cancel plumbing, a worker thread, the `Cancelled` phase, the install result
and the new restart flow. AGENTS.md §5.1 says to split a module that grows
past roughly 500 lines.

The split keeps every existing path working, because Rust resolves
`mod updates;` to either `updates.rs` or `updates/mod.rs`:

```
crates/lumina-ui-gpui/src/app/updates/mod.rs      the phases, the state, the actions
crates/lumina-ui-gpui/src/app/updates/download.rs  the worker thread, the events, the progress
```

`crate::app::updates::…` is referenced from `app/preferences.rs`,
`app/command_palette/rows.rs`, `app/render/mod.rs` and `views/preferences/about.rs`;
none of those paths change.

---

## 5. The three commits

### Commit 1 — `fix: report a missing release instead of a connection error`

| File | Change |
|---|---|
| `crates/lumina-core/src/update/mod.rs` | `RELEASES_URL`, `NO_RELEASE`, `NoRelease`; the pure `split_status` and `release_error`; `fetch_latest` classifies the failure. |
| `crates/lumina-core/src/update/install.rs` | `designated_requirement`: detect the ad-hoc comment form explicitly and say in a comment that it is the *second* guard, so neither is removed by accident. |
| `crates/lumina-ui-gpui/src/app/updates.rs` | `UpdatePhase::NoRelease`; `finish_check` maps `NoRelease` and gives every failure a release page; `open_release_page` handles the new variant; `update_button` / `update_page_button` split the primary action from the manual way out; the Linux path drops the manifest fetch; `UpdateBackend.manifest` removed. |
| `crates/lumina-ui-gpui/src/views/preferences/about.rs` | The extra "Release Page" button beside the primary one. |
| `crates/lumina-ui-gpui/src/app/preferences.rs` | The About tab's `settings_buttons()` list includes the extra button (`app/preferences.rs:428-430`). |
| `crates/lumina-ui-gpui/src/tests/updates.rs` | New and updated cases (below). |
| `docs/updates.md`, `RELEASING.md`, `AGENTS.md`, `BUGS.md` | The no-release case, the release-page fallback, the Linux behaviour, the stale "no release tagged yet" line (`RELEASING.md:7`), an honest line in AGENTS.md §15. |

Tests:

- Core: `split_status` splits a body and a status, and copes with a body
  that contains newlines; `release_error(404)` is a `NoRelease` and
  `release_error(500)` is `CHECK_FAILED`. **Both fail on the current code**,
  which is what makes them regression tests (AGENTS.md §6.2).
- Core: extend the existing `ad_hoc_signed_apps_cannot_update`
  (`update/install.rs:465`) to assert the explicit comment-form rejection,
  rather than adding a new test for the same thing.
- UI: a `NoRelease` check shows `NO_RELEASE` (not `CHECK_FAILED`), the About
  button is `preferences-release-page`, and `open_release_page` opens the URL.
- UI: a generic failed check shows `CHECK_FAILED`, still offers
  `preferences-release-page` **beside** `preferences-check-updates`, and the
  Tab walk reaches it — this changes the existing
  `check_reports_up_to_date_offline_and_uninstallable` case
  (`tests/updates.rs:234`).
- UI: the Linux phase no longer depends on a manifest (the fake is gone).

### Commit 2 — `feat: show update download progress and allow cancelling it`

| File | Change |
|---|---|
| `crates/lumina-core/src/progress.rs` | **New.** `DownloadPhase`, `NetworkDownloadProgress`, `ProgressCallback`. |
| `crates/lumina-core/src/lib.rs` | `pub mod progress;` — every module is declared here (`lib.rs:8-35`). |
| `crates/lumina-core/src/net_import/mod.rs` | Re-export the moved types. |
| `crates/lumina-core/src/update/mod.rs` | `download` reports progress (via `spawn_group` + `wait_child`, not `run_captured`); `fetch_latest`/`fetch_manifest` report phases; `Asset`/`GhAsset` gain `size` (with `#[serde(default)]`) for the progress bar. |
| `crates/lumina-core/src/update/install.rs` | `stage`/`stage_in` pass the progress callback and the expected size. |
| `crates/lumina-ui-gpui/src/app/updates/mod.rs` | `UpdateState.progress` / `.cancel`; the `Cancelled` phase; the cancel detection after an error. |
| `crates/lumina-ui-gpui/src/app/updates/download.rs` | **New.** The worker thread, the event channel, the progress bridge. |
| `crates/lumina-ui-gpui/src/app/preferences.rs` | `SettingsButton::CancelUpdate` with `id` and `press` arms; the About tab's `settings_buttons()` list (`app/preferences.rs:428-430`). |
| `crates/lumina-ui-gpui/src/views/preferences/about.rs` | The progress line, the bar, the Cancel button. |
| `docs/updates.md` | Progress, cancel, and what a cancel does to the daily check. |

Tests:

- Core: the file-size → percent helper and the "34 MB of 80 MB" formatting.
- Core: `Asset.size` comes through from GitHub's JSON, and the `RELEASE`
  fixture still parses without a `size` (`#[serde(default)]`).
- UI: the About page shows the percentage while downloading; **Cancel** sets
  the flag and the phase becomes `Cancelled`; the check timestamp is
  unaffected by a cancel.
- UI: the About-tab Tab walk reaches Cancel — the existing
  `about_tab_walk_reaches_check_and_restart` case (`tests/updates.rs:389`) is
  updated for the new button and its position.

### Commit 3 — `feat: restart into the update with the platform's own restart`

| File | Change |
|---|---|
| `crates/lumina-core/src/update/install.rs` | Delete `relaunch_after_exit`. |
| `crates/lumina-ui-gpui/src/app/updates/mod.rs` | `restart_to_update` installs on the worker, then `cx.restart()`; the phase is cleared only on success, on both paths; the `updates.relaunch` flag and the `UpdateBackend::relaunch` field go. |
| `crates/lumina-ui-gpui/src/app/updates/download.rs` | The install runs on the same worker and reports its result. |
| `crates/lumina-ui-gpui/src/app/downloads/lifecycle.rs` | A `DownloadsConfirm::RestartToUpdate` variant and its confirm handler; `dismiss_downloads_prompt` no longer clears a flag that no longer exists. |
| `crates/lumina-ui-gpui/src/actions.rs` | A `RestartToUpdate` action for the menu. |
| `crates/lumina-ui-gpui/src/menus.rs` | The menu item; `build_menus` gains `update_ready`; the two `build_menus(false)` calls in its own tests. |
| `crates/lumina-ui-gpui/src/main.rs` | The `build_menus` call (`main.rs:57`). |
| `crates/lumina-ui-gpui/src/app/panels.rs` | The `build_menus` call (`app/panels.rs:55`). |
| `crates/lumina-ui-gpui/src/app/preferences.rs` | The `build_menus` call (`app/preferences.rs:315`). |
| `crates/lumina-ui-gpui/src/app/state.rs` | The `on_app_quit` observer keeps the "install at quit" path only. |
| `crates/lumina-ui-gpui/src/tests/updates.rs` | The restart cases (below). |
| `BUGS.md` | The recorded limitation from §4.7. |
| `docs/updates.md`, `RELEASING.md` | The restart flow. |

Tests — the existing update tests that change:

| Existing test | File:line | What changes |
|---|---|---|
| `check_downloads_the_update_and_restart_installs_and_relaunches` | `tests/updates.rs:106` | `cx.restart()` is a no-op in the visual-test platform (`gpui-pre-0.3.11/src/platform/visual_test.rs:90`), so `request_quit` is no longer called and `downloads.quit_requested` is never set. The case is rewritten around the install and the restart request. |
| `later_installs_at_the_next_quit_without_relaunching` | `tests/updates.rs:150` | The `RELAUNCHES` counter and the `relaunched()` fake go away. |
| `cancelled_restart_does_not_reopen_on_a_later_quit` | `tests/updates.rs:165` | Sets `app.updates.relaunch = true` — a field that no longer exists, so it is a compile error today. Rewritten around the new `DownloadsConfirm::RestartToUpdate`. |
| `any_quit_installs_the_waiting_update` | `tests/updates.rs:184` | Should still pass; the plan says so explicitly. |
| `check_and_restart_from_the_palette` | `tests/updates.rs:200` | Asserts `counts() == (1,1)`; the relaunch counter goes away. |
| `failed_install_on_restart_keeps_lumina_open` | `tests/updates.rs:364` | The phase stays `Ready` now, so the assertion on the phase changes; the banner and "no relaunch" assertions stay. |
| `about_tab_walk_reaches_check_and_restart` | `tests/updates.rs:389` | Asserts `counts() == (1,1)`. |

New cases:

- Restart to Update with a running download → the prompt → **Quit** → the
  update installs **and** the app restarts (the intent survives the prompt).
- A failed install keeps the phase `Ready` and the staging folder, on both
  the restart path and the plain-quit path.
- The bundle path is unchanged after a swap (the plan's risk table promises
  this test; `swap_replaces_the_app` (`update/install.rs:392`) asserts the
  marker, not the path).

---

## 6. Invariants

1. A failed swap never leaves Lumina without an app. `install::swap`
   (`update/install.rs:280`) keeps its rollback and its test
   (`update/install.rs:426`).
2. A failed install never discards a staged update: the phase is taken only
   on success, on **both** paths.
3. The manifest signature stays the trust anchor; the API's asset size is
   presentation only and never gates an install.
4. Nothing goes online without the user asking (Check for Updates or Check
   Daily). AGENTS.md §5.4.
5. New user-visible strings follow the convention of the surface they are on.
   The About page's button labels ("MIT License", "Check for Updates",
   "Check Daily") are hard-coded English, and `row_button` takes a
   `&'static str`, so the new "Release Page" label is hard-coded too.
   `i18n::t()` returns an owned `String` and is used for the *commands*
   (menu items, palette rows) and view copy, not for these buttons. The new
   core constant `NO_RELEASE` follows the existing core-string convention
   (`CHECK_FAILED`, `NO_DOWNLOAD`), which is hard-coded English in
   `lumina-core` and not translated.
6. Every new interactive control has a keyboard path and a `debug_selector`.
   Cancel lives in the About Tab walk for exactly this reason (§1.3).
7. No new work on the UI thread: the download and the install both run on the
   worker thread (AGENTS.md §1, §9, §10).

---

## 7. Verification

Per commit:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

**Baseline at the time of writing** (HEAD `1595ab3`, 2026-12-01), all green:

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |
| `cargo test --workspace` | ok — `lumina-ui-gpui` 1536 passed / 0 failed / 1 ignored, `frame_pump` 7 passed, doc-tests 0 |

Commit 3 additionally runs `make ui-smoke` (it changes the quit path) and
`make ui-e2e` (report SKIP when Accessibility permission is missing — never
a pass).

A manual end-to-end check needs a **full (non-pre-release) release**, because
`releases/latest` skips pre-releases — and publishing one is currently
blocked by the signing policy (`RELEASING.md:233-238`): a normal release
needs Developer ID signing and notarization, which the project does not have.
Until then the observable result is the new sentence and the release-page
button, not an installed update.

---

## 8. Risks

| Risk | Mitigation |
|---|---|
| The restart path is the most safety-critical part of the feature. | The install happens before the restart, on the worker thread; `swap` keeps its rollback; commit 3 adds a test that a failed install leaves both the current app and the staged update intact. |
| `cx.restart()` re-opens the bundle path. If the bundle moves during the swap, the restart would open nothing. | The swap renames the bundle *aside* and moves the new one *into the same path*; the path string never changes. A test asserts the bundle path is unchanged after the swap. |
| `cx.restart()`'s own quit re-enters `on_app_quit`, which would install a second time. | The chain is verified in §4.6; the phase is cleared after a successful install, and the observer finds nothing to install. |
| The "Restart to Update" intent is lost when the downloads prompt appears. | `DownloadsConfirm::RestartToUpdate` carries it across the prompt (§4.6), with a test. |
| The install blocks for seconds (`codesign --verify --deep --strict` over a universal bundle). | It runs on the worker thread, not the UI thread; the UI shows the state and restarts when the result arrives. |
| The old bundle is deleted while the process still runs from it, so a lazily read bundled document fails. | Pre-existing and not widened by commit 3 (§4.7); recorded in `BUGS.md` as a follow-up rather than changed here. |
| The 80 MB download on a shared executor starves thumbnails. | Commit 2 moves it to a dedicated thread, which is the `ponytail:` the code already names. |
| The progress total comes from the API, not the manifest. | It is clamped to 100 % and never gates an install; the SHA-256 remains the integrity check. |
| `NoRelease` becomes a second way for the check to "not fail". | It is a distinct typed error, matched by type, with its own UI state and its own test. |
| `app/updates.rs` grows past ~500 lines. | Split into `app/updates/mod.rs` and `app/updates/download.rs` in commit 2 (§4.8); every existing path keeps working. |

---

## 9. Open questions for the maintainer

1. Should a normal (non-pre-release) release be published so the update path
   can be exercised end to end? Today that is blocked by the signing policy
   (`RELEASING.md:233-238`), not only by a release-process decision.
2. Should the ad-hoc preview channel get its own updater that also reads
   `/releases`? That is a policy change and is explicitly out of scope here.
3. Should the old bundle be kept until the next launch, as a manual
   rollback (§4.7)? It is a behaviour change with a disk cost, so it needs
   a decision rather than a fix.
