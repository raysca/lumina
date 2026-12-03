# Website Redesign (site v2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the one-page product site in `site/` with the approved privacy-led design (Offline hero, then Privacy, Native speed, Photos, Video, Downloads, Files you own, Download, FAQ).

**Architecture:** Plain static HTML/CSS with one small script, assembled by `site/build.sh` (copies assets from the repo, fills in the release version) and deployed by `.github/workflows/pages.yml`. A shell check script verifies the built output; headless Chrome `--dump-dom` verifies the script's behaviour.

**Tech Stack:** HTML, CSS, vanilla JS (ES5 style, as the current `site.js`), POSIX sh, Google Chrome headless for checks.

**Spec:** `docs/superpowers/specs/2026-12-03-website-redesign-design.md`. Visual reference: `design/lumina-site-v2/home-offline.html` (hero) and `design/lumina-site-v2/page.html` (below the hero), `assets/v2.css` for tokens.

## Global Constraints

- No new dependencies, no npm, no CDN, no network fonts; the page requests only its own assets.
- Every claim traceable: speed numbers from `crates/lumina-core/tests/benchmark_test.rs` (25,000 items; < 1 ms seek, < 5 ms query, < 8 ms smart album); search example exactly `camera:Sony iso:>800 is:favorite`; footnote "Measured on every release against a 25,000-item library. The release fails if it's slower."; "120 Hz scrolling … on 120 Hz displays".
- Network ledger has exactly: Check for Updates (off by default), Import Video from URL (only when you use it), Everything else (never).
- macOS build is an unsigned preview; Linux is `.deb` (Ubuntu 24.04+), "Flatpak coming soon" at most.
- Forbidden in the built page: `GStreamer`, `ffmpeg`, `yt-dlp`, `curl`, `Homebrew`, `HLS`, `m3u8`, `source-available`, `notarised`, `releases/latest`, `{{VERSION}}`, and any claim about cookies/analytics on the site.
- Never link `/releases/latest`. File URLs: `https://github.com/raysca/lumina/releases/download/v{{VERSION}}/Lumina-v{{VERSION}}.dmg` and `…/Lumina-v{{VERSION}}-linux-amd64.deb`; fallback `https://github.com/raysca/lumina/releases`.
- All content visible with JavaScript off; motion only under `prefers-reduced-motion: no-preference`.
- Palette: `--bg #0A0A0C`, `--amber #E9A23B`, `--amber-hi #F6C46E`, `--amber-lo #D9822B`, `--amber-ink #1A1206`; fonts Inter, Inter Tight, JetBrains Mono (already copied by `build.sh`).
- Icons: Lucide masks via per-icon classes in `style.css` (`.ic-<name> { --src: url("icons/<name>.svg"); }`), as today; keep `build.sh`'s icon list in step with those classes.

## Review Focus

1. Phone/tablet user agents (iPhone/iPad UAs contain "Mac OS X"): must get "Download" → `/releases`, never a `.dmg`. Test in Task 5.
2. JavaScript disabled: every heading, paragraph and image visible; main button reads "Download" and links to `/releases`; ▾ hidden. Test in Task 5 (`--disable-javascript` dump) and Task 6 screenshot.
3. Version lookup fails or placeholder survives: build must fail, never ship `{{VERSION}}`. Test in Task 1.
4. ▾ menu with keyboard: Enter/Space opens, Escape closes and returns focus to ▾, outside click closes. Test in Task 5 (manual keyboard pass, recorded).
5. 390 px viewport: no horizontal scrolling (`document.documentElement.scrollWidth <= 390`). Test in Task 6.

---

### Task 1: Build pipeline and site check

**Files:**
- Modify: `site/build.sh`
- Modify: `.github/workflows/pages.yml` (paths list)
- Create: `site/check.sh`

**Interfaces:**
- Produces: `site/build.sh [OUT]` writes the site to `OUT` (default `_site`), with `{{VERSION}}` replaced by `scripts/version.sh current`, screenshots `*.webp` and `*.jpg` in `assets/screenshots/`, and `docs/assets/readme/icon-*.png` + `files-dark.png` in `assets/readme/`. Fails (non-zero) if the version is empty or `{{VERSION}}` remains.
- Produces: `site/check.sh OUT` exits 0 only if: every local `src`/`href` in `OUT/index.html` (not starting with `http`, `#`, `mailto:`) exists under `OUT`; no forbidden string from Global Constraints appears in `OUT/index.html`; no `<img`/`<link`/`<script` points at an `http` URL. Prints one line per failure.
- `build.sh` must not copy `check.sh` into the output (it already drops `build.sh`).

- [ ] **Step 1: Write `site/check.sh`** (POSIX sh, `set -eu`, collects failures and exits 1 if any). Run it via `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site`.
- [ ] **Step 2: Run against the current site; expect FAIL** listing at least `source-available`, `notarised` and `releases/latest`.
- [ ] **Step 3: Extend `build.sh`:** `version=$(sh "$root/scripts/version.sh" current)`; fail if empty; copy `docs/assets/screenshots/*.jpg`; `mkdir assets/readme` and copy `icon-*.png files-dark.png`; after copying, `sed` replace `{{VERSION}}` in `$out/index.html`; then `grep -q '{{VERSION}}'` → fail. Add `rm -f "$out/check.sh" "$out/test-download.sh"` (Task 5 adds the second script). Add `docs/assets/readme/**` and `scripts/version.sh` to `pages.yml` `paths`.
- [ ] **Step 4: Prove the version guard:** copy only what the build reads (`git ls-files site resources docs/assets scripts/version.sh Cargo.toml crates/*/Cargo.toml resources/Info.plist Makefile | cpio -pdm /tmp/lumina-buildtest`), stub `printf '#!/bin/sh\necho\n' > /tmp/lumina-buildtest/scripts/version.sh`, run `sh /tmp/lumina-buildtest/site/build.sh /tmp/x; echo $?` → expect non-zero and "could not read version". Then `rm -rf /tmp/lumina-buildtest /tmp/x`.
- [ ] **Step 5: Commit** `ci: site build fills in the release version and checks its output`.

### Task 2: Page skeleton, stylesheet and hero

**Files:**
- Replace: `site/index.html` (head, nav, hero, empty `<main>` sections with ids `privacy speed photos video downloads files download faq`, footer)
- Replace: `site/assets/style.css`
- Modify: `site/build.sh` icon list

**Interfaces:**
- Produces CSS used by later tasks: tokens above plus `--max: 1240px`, `--radius: 18px`; classes `.wrap`, `.ic` + `.ic-<name>`, `.eyebrow`, `.chapter`, `.chapter h2` (with `em` amber), `.lede`, `.center`, `.card` / `.card .body` / `.card h3` / `.card p`, `.tile` (40 px icon-tile `<img>`), `.window` (screenshot frame), `.split` (split button: `.split-main`, `.split-more`), `.ghost`, `.fine`, `.dots`, `kbd`, `.sep`.
- Produces markup hooks for Task 5: `<a class="split-main" data-download href="https://github.com/raysca/lumina/releases"><i class="ic ic-download"></i><span data-download-label>Download</span></a>` and `<button class="split-more" type="button" aria-expanded="false" aria-controls="platform-menu" aria-label="Other downloads" hidden>`; `<ul id="platform-menu" role="menu" hidden>` with three `<a role="menuitem">`: macOS (.dmg), Linux (.deb), All releases. Same pattern reused in the Download section with ids suffixed `-2`.
- Hero copy (exact): `<h1>Turn off your Wi-Fi. <span class="sel"><em>It still works.</em><span class="tag">private by design</span></span></h1>`; sub: "Your photos and videos stay in your own folders. Lumina browses, plays, maps and searches them on your computer, and never phones home."; fine print: "Free and open source (MIT). macOS 12+ and Linux."; Wi-Fi panel: "Wi-Fi" / "Not connected · Lumina keeps playing" (decorative, `aria-hidden="true"`); hero image `assets/screenshots/pip.jpg`, alt "Picture-in-Picture playing a clip over the photo grid".
- Nav: brand, links Privacy, Speed, Photos, Video, Download (anchors), GitHub icon link with `aria-label="Lumina on GitHub"`.
- Head: keep title/OG structure; replace "source-available" with "open source", remove "HLS" from descriptions.

- [ ] **Step 1: Write the skeleton and stylesheet** to match `home-offline.html` at 1440 px (desktop only in this task).
- [ ] **Step 2: Build and check:** `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site` → PASS.
- [ ] **Step 3: Screenshot** 1440×900 (`"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --hide-scrollbars --window-size=1440,900 --screenshot=/tmp/s.png http://127.0.0.1:8770/` with `python3 -m http.server 8770 -d /tmp/site`) and compare with the mockup; icons visible.
- [ ] **Step 4: Commit** `feat(site): new hero, nav and stylesheet`.

### Task 3: Privacy, Native speed and Photos sections

**Files:** Modify `site/index.html`, `site/assets/style.css`, `site/build.sh` (icon list if new icons).

**Interfaces:** Consumes Task 2 classes. Copy and structure from `design/lumina-site-v2/page.html` sections `#privacy`, `#speed`, `#photos`, with these exact values: ledger rows per Global Constraints; promise tiles "No account. No cloud.", "Zero telemetry", "Maps that work offline"; stats `120 Hz` / `<1 ms` / `<5 ms` / `<8 ms` with texts "Scrolling through the whole library, on 120 Hz displays.", "To jump anywhere on the timeline, from 2010 to today.", "For a search like `camera:Sony iso:>800 is:favorite`.", "To fill a smart album from its rules."; the benchmark footnote verbatim; Photos chips `camera:Sony iso:>800 city:Kyoto rating:>=4 is:pick is:video`. Images: `map.webp`, `grid.webp`, `search.webp`, `smart-album.webp`, `compare.webp`, `palette.webp`, tiles from `assets/readme/icon-*.png`. Each screenshot has descriptive `alt`; tiles `alt=""`.

- [ ] **Step 1: Add the three sections.**
- [ ] **Step 2:** `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site` → PASS.
- [ ] **Step 3:** `grep -c '25,000-item library' /tmp/site/index.html` → `1`; `grep -c 'camera:Sony iso:&gt;800 is:favorite' /tmp/site/index.html` → `1`.
- [ ] **Step 4: Commit** `feat(site): privacy, speed and photos sections`.

### Task 4: Video, Downloads and Files sections

**Files:** Modify `site/index.html`, `site/assets/style.css`.

**Interfaces:** Consumes Task 2 classes. From `page.html` `#video`, `#downloads`, `#files`. Downloads lede (exact): "YouTube, Vimeo, other video sites, streaming links or a direct file, saved straight into your library. Nothing runs in the background." Notes: "See it before you download" / "Title, site, format and size, and a heads-up if it's already in your library."; "A real queue" / "Three at a time, pause and resume, retry, then find it in your library." Images `video.webp`, `downloads.jpg`, `import-url.jpg`, `assets/readme/files-dark.png`. Video features: Bookmarks (`B`, `[` `]`), Picture-in-Picture (`⌥P`, with `data-linux-key="Alt+P"`), Real-frame scrubbing, Loops & speed.

- [ ] **Step 1: Add the sections.**
- [ ] **Step 2:** `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site` → PASS (catches any HLS wording).
- [ ] **Step 3: Commit** `feat(site): video, downloads and files sections`.

### Task 5: Download section, FAQ, footer and site.js

**Files:** Modify `site/index.html`; replace `site/assets/site.js`; create `site/test-download.sh`.

**Interfaces:**
- Download section: h2 "Take your library back.", lede "Free and open source. Point it at a folder, or try the sample library first."; cards: macOS 12+ ("Apple silicon and Intel. Preview build, not signed yet: see the FAQ for the first launch." link to `.dmg` URL), Linux ("x86_64, Ubuntu 24.04 or newer. `.deb` package; Flatpak coming soon." link to `.deb` URL), Windows ("Planned." link to ROADMAP); cards carry `data-os="mac|linux|windows"`; the build-from-source snippet from the current site; second split button (ids `-2`).
- FAQ: current six questions, edited: "open source" (not source-available), no "signed and notarised"; add `<details id="gatekeeper"><summary>macOS says Lumina can't be opened</summary>` with README Install steps (System Settings › Privacy & Security › Open Anyway; macOS 12–14: Control-click › Open).
- Footer: brand, "MIT licensed · Free and open source", links GitHub, MIT licence, Credits (`THIRD_PARTY_NOTICES.md`), Roadmap. No statement about cookies/analytics.
- `site.js` exposes nothing global. Behaviour: `detectOs(ua: string) -> "mac" | "linux" | null` where iPhone/iPad/iPod/Android → `null`, `/Macintosh|Mac OS X/` otherwise → `"mac"`, `/Linux|X11/` → `"linux"`. For each `[data-download]`: set label "Download for macOS"/"Download for Linux"/"Download" and `href` to the matching file URL read from the menu item `a[data-os-link="mac|linux"]` (so the version lives only in HTML); unhide `.split-more`. ▾: toggles its menu and `aria-expanded`; Escape closes and focuses ▾; click outside closes. Mark `.platform[data-os=os]` with class `mine` and a "Your platform" badge. Swap `[data-linux-key]` text on Linux. Solid nav after 24 px scroll. Delete tab, map-reveal and key-highlight code.

- [ ] **Step 1: Write `site/test-download.sh OUT`:** serves `OUT` on port 8771, then for each case runs `chrome --headless=new --dump-dom --user-agent="$UA" http://127.0.0.1:8771/` and greps the first `[data-download]`:
  - macOS UA `Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)` → label "Download for macOS", href ends `Lumina-v<version>.dmg`
  - Linux UA `Mozilla/5.0 (X11; Linux x86_64)` → "Download for Linux", href ends `-linux-amd64.deb`
  - iPhone UA `Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)` → "Download", href `https://github.com/raysca/lumina/releases`
  - Windows UA `Mozilla/5.0 (Windows NT 10.0; Win64; x64)` → "Download", `/releases`
  - `--disable-javascript` (mac UA) → "Download", `/releases`, and `split-more` still has `hidden`
  Stops the server on exit (trap). `<version>` from `scripts/version.sh current`.
- [ ] **Step 2: Run against the build before writing site.js; expect FAIL** on the macOS and Linux cases.
- [ ] **Step 3: Add the Download section, FAQ, footer; write `site.js`.**
- [ ] **Step 4:** `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site && sh site/test-download.sh /tmp/site` → all PASS.
- [ ] **Step 5: Keyboard pass** in a real browser (`python3 -m http.server 8770 -d /tmp/site`): Tab reaches nav links, GitHub, split main, ▾; Enter on ▾ opens the menu; Tab moves through its items; Escape closes and focus returns to ▾; click outside closes; FAQ `summary` toggles with Enter. Note the result in the commit body.
- [ ] **Step 6: Commit** `feat(site): download section, FAQ and platform-aware download button`.

### Task 6: Responsive layout and final verification

**Files:** Modify `site/assets/style.css`.

**Interfaces:** Breakpoints `@media (max-width: 1100px)` (hero stacks: copy, then screenshot with the Wi-Fi panel overlapping its top edge; stats 2×2; photos grid 2 columns; downloads stage stacks screenshot then dialog) and `@media (max-width: 720px)` (single column; `h1` ~56 px, `h2` ~44 px; nav shows brand, GitHub, Download only). Optional fade-up on `.chapter h2` only inside `@media (prefers-reduced-motion: no-preference)` and only when JS adds `html.js`; without it everything is visible.

- [ ] **Step 1: Add the breakpoints.**
- [ ] **Step 2: Screenshots** at 1440×900, 1024×1366 and 390×844 (top of page and the speed section), plus one 1440 render with `--disable-javascript`; compare against the mockups; all text and images visible in every one.
- [ ] **Step 3: No horizontal scroll at 390 px:** in a browser at 390 px width evaluate `document.documentElement.scrollWidth` → `390` (or less).
- [ ] **Step 4: Full checks:** `sh site/build.sh /tmp/site && sh site/check.sh /tmp/site && sh site/test-download.sh /tmp/site` → PASS. Stop any local servers.
- [ ] **Step 5: Commit** `feat(site): responsive layout for tablets and phones`.
