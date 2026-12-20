# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

- **Primary users:** Enthusiast and professional photographers and video creators managing large local photo and video libraries across internal folders and external drives (macOS and Linux).
- **Core job:** Browse, cull, rate, compare, organize, search, and play mixed photo and video libraries at desktop speed without handing originals to a cloud service or locking metadata into a proprietary catalog.
- **Secondary users (implied by workflows, not separately targeted):** Privacy-conscious individuals moving away from cloud photo apps who want their files to remain in ordinary folders.

## Product Purpose

Lumina is a local-first photo and video manager for macOS and Linux (with a companion static product website at `site/index.html`) that turns ordinary folders on local or external drives into a fast, searchable, keyboard-driven library. Success means a user can point Lumina at tens or hundreds of thousands of photos and videos, cull and tag them rapidly with the keyboard, play and bookmark videos natively, import videos from URLs when desired, and still move, back up, or open any original file and `.xmp` sidecar outside Lumina with zero lock-in.

## Positioning

A native Rust + GPUI desktop media manager that combines zero-cloud privacy (your files stay untouched in ordinary folders with standard Lightroom/darktable-compatible `.xmp` sidecars), 120 Hz large-library browsing, keyboard-first culling (`P`/`X`/`0`–`5`/`C`/`⌘K`), native hardware-accelerated video playback with Picture-in-Picture and bookmarks, and built-in URL video import—without accounts, subscriptions, cloud sync, or telemetry.

## Operating Context

- **Desktop environments:** macOS 12+ (Apple Silicon and Intel, primary) and Linux `x86_64` (Ubuntu 24.04+ `.deb` and Flatpak draft). Windows is a planned target, not yet supported.
- **File workflows:** Existing folder trees on local disks and external SSDs/drives; files may be renamed, moved, or edited externally (e.g., Lightroom, darktable, external editors via `⌘E`), and Lumina watches the filesystem and recovers moved files without losing metadata.
- **Real-world sessions:** Rapid post-shoot culling (pick/reject, star ratings, color labels, 2–9 shot side-by-side compare with synchronized zoom, duplicate and burst stack review), structured local search (`camera:`, `iso:`, `city:`, `rating:`, `is:pick`, hierarchical keywords/aliases), offline Places map browsing, native video review/scrubbing/looping/PiP, and manual URL video downloads.
- **Distribution & companion site:** GitHub Releases (`.dmg`/`.zip` ad-hoc signed on macOS; signed `.deb` on Linux; signed `update.json` manifest for in-app updates) and the product website in `site/`.

## Capabilities and Constraints

- **Confirmed core capabilities:**
  - SQLite FTS5 catalog with offline reverse geocoding (~150 cities) and bundled Natural Earth map outline.
  - Virtualized Grid and justified Mosaic browsing (Years / Months / Days) with timeline rail scrubber and pointer-anchored zoom.
  - Keyboard-first culling (`P`, `X`, `U`, `0`–`5`, `C` compare, `⌥⌘S` slideshow, `⌘K` command palette) with undo/redo (`⌘Z`).
  - Curated albums, rule-based Smart Albums with live counts and JSON import/export, hierarchical keywords with aliases, and exact-duplicate / similar-shot stack review.
  - Native video playback (AVFoundation on macOS, GStreamer on Linux) with real-frame scrubbing, frame stepping, loop ranges, chapters, audio tracks, named timestamps/bookmarks, custom video poster frames, and floating Picture-in-Picture (`⌥P`).
  - Non-destructive quick edits (rotate, exposure, auto enhance, aspect-ratio crop), external editor handoff (`⌘E`), privacy-safe JPEG export (EXIF/GPS stripped), and standard `.xmp` sidecar read/write.
  - User-initiated URL video import (`⌥⌘U`) with metadata preview, duplicate check, and managed concurrent download queue.
  - Signed self-update check (manual or opt-in daily check; off by default).
- **Non-negotiable product & technical constraints:**
  - **Strict local-first privacy:** No user accounts, no cloud photo integrations (no iCloud, Google Photos, Dropbox, OneDrive, or Google Drive sync), no telemetry, analytics, or crash uploaders. Network access is strictly limited to user-initiated Update Checks and URL Video Imports (plus future opt-in client-side-encrypted S3-compatible backup to user-owned storage only).
  - **Zero silent data loss:** Originals are never modified in place; catalog and config write errors must never be swallowed and must revert optimistic UI state and surface clearly.
  - **Platform honesty:** Do not claim Windows support, Apple Developer ID notarization, HEIC/RAW previews on Linux, semantic/AI search, or verified VoiceOver support until actually shipped and verified.
  - **UI copy constraint:** Never name underlying native/CLI tools (`ffmpeg`, `yt-dlp`, `GStreamer`, `curl`) in user-facing UI messages; explain what happened and what the user can do in plain words.
  - **Platform terminology:** macOS copy uses macOS terms (Finder, Trash); Linux wording lives beside it via `i18n::platform`.
- **Explicitly undecided / open product items:**
  - Apple Developer ID signing and notarization timeline (currently ad-hoc signed on macOS; Gatekeeper first-launch steps remain required in release notes and site copy).
  - Manual Linux desktop QA pass (`docs/linux-release-qa.md`) and Flathub publication status.
  - Windows release scope and timeline (`ROADMAP.md`).
  - Optional encrypted S3-compatible user-owned backup feature.

## Brand Commitments

- **Name:** Lumina (`io.github.raysca.Lumina`).
- **Voice:** Plain, direct, honest, and tool-focused—describes actions, causes, and recovery steps without marketing fluff, hype, or exposing internal plumbing.
- **Existing brand assets:** App icon (`resources/app_icon.png`, `resources/Lumina.icns`), bundled Lucide icon set (`resources/icons/`), product screenshots (`docs/assets/screenshots/`), and product website (`site/index.html`, `site/assets/`).

## Evidence on Hand

- **Product documentation:** `README.md`, `AGENTS.md`, `RELEASING.md`, `ROADMAP.md`, `docs/features.md`, `docs/search.md`, `docs/accessibility.md`, `docs/network-import.md`, `docs/updates.md`, `docs/linux.md`.
- **Real screenshots & assets:** `docs/assets/screenshots/` (`hero.webp`, `pip.jpg`, `search.webp`, `map.webp`, `compare.webp`, `video.webp`, `smart-album.webp`, `downloads.jpg`, `grid.webp`), `resources/app_icon.png`, `site/assets/`.
- **Automated proof:** Workspace unit/integration tests (`crates/lumina-core`, `crates/lumina-ui-gpui`), serialized performance gates (`make bench`), macOS/Linux live UI smoke scripts (`scripts/live_ui_smoke.sh`), and signed GitHub Releases (`v0.3.0`).
- **Absences not to fabricate:** No user testimonials, press quotes, customer logos, paid pricing tiers, App Store badges, notarization badges, or unmeasured performance claims.

## Product Principles

1. **Private and offline by default** — Everything works with Wi-Fi off; the network is touched only when the user explicitly asks to check for updates or import a video URL.
2. **Your files stay yours** — Originals live untouched in ordinary folders and metadata round-trips through standard `.xmp` sidecars so leaving Lumina is always lossless.
3. **Speed and keyboard fluency over ceremony** — Every core browsing, culling, search, and playback workflow is fast on large libraries and reachable without leaving the keyboard.
4. **Honest, plain-spoken craft** — Surface real failures and platform limits plainly; never hide errors, never expose internal tool names, and never overclaim unshipped capabilities.
5. **Media first, chrome second** — Interface chrome exists to help users judge, cull, and navigate photos and videos accurately without distracting from the work itself.

## Accessibility & Inclusion

- **Keyboard-first parity:** Every user-visible action must have a keyboard path (global commands in `⌘K`, native menu bar, shortcut sheet, visible focus and selection states, scroll-into-view navigation, and modal key absorption). No mouse-only controls; icon-only controls carry tooltips and accessible labels.
- **Contrast & platform preferences:** Respect OS `Reduce Motion` and `Increase Contrast` preferences; maintain readable text and control contrast across all appearances and accents.
- **Screen-reader status (honest baseline):** GPUI exposes AccessKit roles/labels on text fields and many controls, but coverage is partial and the tree has not yet been audited end-to-end with VoiceOver (`docs/accessibility.md`). New controls must still include roles and labels.
- **Localization:** User-facing strings route through `crates/lumina-ui-gpui/src/i18n/` (`en-US` is the only shipped locale today).
