<div align="center">
  <a href="https://raysca.github.io/lumina/">
    <img src="resources/app_icon.png" width="88" height="88" alt="Lumina app icon">
  </a>
  <h1>Lumina</h1>
  <p>
    <strong>A fast, local-first photo and video library for macOS and Linux.</strong><br>
    Your files stay in ordinary folders on your own drive — no account, no cloud, no telemetry.
  </p>
  <p>
    <a href="https://raysca.github.io/lumina/">Website</a> •
    <a href="#install">Download &amp; Install</a> •
    <a href="#features">Features</a> •
    <a href="#privacy-and-network">Privacy</a> •
    <a href="#build-from-source">Build from Source</a>
  </p>
  <p>
    <a href="https://github.com/raysca/lumina/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/raysca/lumina?include_prereleases&style=flat-square&labelColor=0a0a0c&color=E9A23B&label=release"></a>
    <a href="https://github.com/raysca/lumina/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/raysca/lumina/ci.yml?branch=main&style=flat-square&labelColor=0a0a0c&label=ci"></a>
    <a href="https://github.com/raysca/lumina/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/raysca/lumina?style=flat-square&labelColor=0a0a0c&color=E9A23B&logo=github"></a>
    <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-E9A23B?style=flat-square&labelColor=0a0a0c"></a>
    <img alt="Telemetry: none" src="https://img.shields.io/badge/telemetry-none-E9A23B?style=flat-square&labelColor=0a0a0c">
    <img alt="Built with Rust + GPUI" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-E9A23B?style=flat-square&labelColor=0a0a0c">
  </p>
</div>

<p align="center">
  <img src="docs/assets/screenshots/hero.webp" width="100%" alt="Lumina main window showing the sidebar, virtualized photo mosaic with ratings and labels, and the EXIF/tag inspector">
</p>

> [!NOTE]
> **macOS users:** macOS will warn on first launch because Lumina is not signed with a paid Apple Developer license key yet. See the [two-step workaround](#install) below.

---

## Why Lumina?

I wanted to build a cross-platform media manager that is private by default — an application that is actually useful and beautiful on both macOS and Linux.

- **Private & offline by default** — No accounts, no cloud sync, no analytics, and no crash uploads. Even the Places world map and reverse geocoding run locally on your machine.
- **Native speed in Rust & GPUI** — Built on [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (the GPU-accelerated UI engine behind Zed) with an SQLite FTS5 catalog and background thumbnail decoding for smooth 120 Hz scrolling across thousands of files.
- **A real video player** — Native AVFoundation (macOS) and GStreamer (Linux) playback with real-frame scrubbing, frame stepping, loop ranges, speed memory (`0.25×`–`4×`), audio track switching, named bookmarks, and floating Picture-in-Picture.
- **Built-in URL video downloader** — Paste a YouTube, Vimeo, HLS (`.m3u8`), or direct video link to preview metadata, detect duplicates, and queue downloads straight into your library.
- **Keyboard-first culling** — Pick (`P`), reject (`X`), rate (`0`–`5`), compare 2–9 shots side by side (`C`), group bursts and RAW+JPEG pairs, and trigger any action from the command palette (`⌘K`).
- **Zero lock-in** — Your originals are never modified. Ratings, keywords, captions, and IPTC rights are written to standard `.xmp` sidecars readable by Lightroom and darktable.

---

## Screenshots

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/pip.jpg" width="100%" alt="Floating Picture-in-Picture video player above the photo grid">
      <p align="center"><sub><strong>Picture-in-Picture (⌥P)</strong> — Keep a clip playing while you browse and cull the rest of your library.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/search.webp" width="100%" alt="Instant search with filter chips for tags and star ratings">
      <p align="center"><sub><strong>Instant Search &amp; Filter Chips</strong> — Query filenames, cameras, lenses, places, tags, and captions locally.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/map.webp" width="100%" alt="Offline Places world map with clustered photo pins">
      <p align="center"><sub><strong>Offline Places Map</strong> — Bundled world outline and local city lookup; no map tiles leave your device.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/compare.webp" width="100%" alt="Side-by-side photo comparison with Pick and Reject ratings">
      <p align="center"><sub><strong>Side-by-Side Compare (C)</strong> — Inspect 2–9 shots together with shared zoom, ratings, and pick/reject flags.</sub></p>
    </td>
  </tr>
</table>

<details>
<summary><strong>More screenshots</strong> — Video player, smart albums, downloads queue, and timeline grid</summary>
<br>
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/video.webp" width="100%" alt="Built-in video player with scrub bar, playback speed, loop, and fullscreen controls">
      <p align="center"><sub><strong>Video Player</strong> — Real-frame scrubbing, chapters, loop ranges, and bookmarks.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/smart-album.webp" width="100%" alt="Smart album rule builder with live matching count and preview">
      <p align="center"><sub><strong>Smart Albums</strong> — Rule builder with live counts and instant previews.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/downloads.jpg" width="100%" alt="Downloads queue showing active and completed video imports">
      <p align="center"><sub><strong>Downloads Queue</strong> — Concurrent queue with pause, resume, retry, and library integration.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/grid.webp" width="100%" alt="Library organized by month with a timeline scrubber">
      <p align="center"><sub><strong>Timeline Browsing</strong> — Years, Months, and Days buckets with a fast timeline scrubber.</sub></p>
    </td>
  </tr>
</table>
</details>

---

## Features

### Library, Search & Smart Albums
- **SQLite FTS5 catalog** — Instant local search across filenames, folders, cameras, lenses, places, tags, and captions (`camera:Sony iso:>800 city:Kyoto rating:>=4 is:pick`). See [Search syntax](docs/search.md).
- **Hierarchical keywords & aliases** — Organize nested tags like `places/japan/kyoto` and map quick aliases (e.g., `kyoto`) without cluttering the photo metadata.
- **Smart & curated albums** — 12 built-in system views plus a rule-based Smart Album builder with live counts, rule JSON export/import, and pinned albums.
- **Offline geocoding & map** — Built-in city database (~150 major cities) and bundled Natural Earth map outline.

### Culling & Keyboard Workflow
- **Fast shortcuts** — `P` pick, `X` reject, `U` clear flag, `0`–`5` rate, `C` compare 2–9 shots with synchronized zoom, `⌥⌘S` slideshow, and `⌘K` command palette.
- **Duplicates & similar shots** — Dedicated review tabs for exact duplicates and bursts / RAW+JPEG stacks with single-key keep/reject actions and full undo (`⌘Z`).
- **Moved-file recovery** — Rename or reorganize folders outside Lumina; tags, ratings, and video bookmarks follow automatically.

### Video & URL Import
- **Native playback** — Real-frame scrubbing, frame stepping, `⌥I` / `⌥O` loop ranges, chapter navigation, audio track switching, and detached Picture-in-Picture (`⌥P`).
- **Video bookmarks** — Press `B` to save and name timestamps, jump with `[` / `]`, and browse them from the info panel.
- **Import Video from URL (`⌥⌘U`)** — Preview title, format, and file size before downloading from YouTube, Vimeo, HLS (`.m3u8`), or direct video URLs into a managed download queue. See [URL import](docs/network-import.md).

### Non-Destructive Edits & Files
- **Standard XMP sidecars** — Originals stay untouched on disk:

```text
Pictures/2026 Kyoto/
├── IMG_0412.HEIC        # Original file — never modified
├── IMG_0412.xmp         # Rating, keywords, caption, IPTC rights (Lightroom / darktable compatible)
├── IMG_0413.JPG
└── IMG_0413.xmp
```

- **Quick edits & privacy-safe export** — Non-destructive rotate, exposure, auto enhance, and aspect-ratio crop, plus `⌘E` to open in an external editor. Export JPEGs with edits baked in and all EXIF/GPS metadata stripped.

For the complete reference, see [docs/features.md](docs/features.md).

---

## Privacy and Network

Turn off your Wi-Fi and Lumina still works. It makes **no background network connections** (verifiable with Little Snitch, LuLu, or OpenSnitch) and only goes online for two explicit user actions:

| Trigger | Network activity | Default |
| --- | --- | --- |
| **Check for Updates…** or **Check Daily** | Fetches the GitHub release manifest (`update.json`) and verifies signatures before staging any update. ([Details](docs/updates.md)) | Off |
| **Import Video from URL…** | Contacts only the URL you pasted and its media host/CDN to fetch metadata or download the video. ([Details](docs/network-import.md)) | Manual only |

---

## Install

Download the latest build from [GitHub Releases](https://github.com/raysca/lumina/releases) (or via the [website](https://raysca.github.io/lumina/)) and verify checksums against `SHA256SUMS.txt`.

| Platform | Status | Package | Notes |
| --- | --- | --- | --- |
| **macOS 12+** (Apple silicon & Intel) | Supported (preview builds) | `.dmg` / `.zip` | Ad-hoc signed; see Gatekeeper note below |
| **Linux** (`x86_64`, Ubuntu 24.04+) | Supported (preview builds) | `.deb` | HEIC and RAW previews are macOS-only for now ([Linux notes](docs/linux.md)) |
| **Windows** | Planned | — | Track progress in [ROADMAP.md](ROADMAP.md) |

> [!WARNING]
> **First launch on macOS:** macOS will complain on first launch because Lumina is not yet signed with a paid Apple Developer license key. Move `Lumina.app` to **Applications**, open it once, then go to **System Settings › Privacy & Security**, click **Open Anyway** (on macOS 12–14: Control-click `Lumina.app` › **Open**), and confirm.

On first launch, choose **Explore a Sample Library** to try every feature immediately on generated sample media before opening your own folders.

### Supported formats

| Media | macOS | Linux |
| --- | --- | --- |
| **Photos** | JPEG, PNG, WebP, HEIC/HEIF, TIFF | JPEG, PNG, WebP, TIFF |
| **Camera RAW** | ARW, CR2, CR3, NEF, DNG, RAF, RW2, ORF (via system decoder) | — |
| **Videos** | MP4, MOV, M4V, AVI, MKV (AVFoundation) | MP4, MOV, M4V, AVI, MKV (GStreamer + `ffmpeg` previews) |

See the full format test matrix and limits in [docs/features.md#supported-formats](docs/features.md#supported-formats).

---

## Build from Source

Requires **Rust `1.95` or newer**, plus Xcode Command Line Tools on macOS or the GStreamer/`ffmpeg` packages listed in [docs/linux.md](docs/linux.md) on Linux.

```bash
git clone https://github.com/raysca/lumina.git
cd lumina
make dev              # or: cargo run -p lumina-ui-gpui
```

Common development targets:

```bash
make test             # Run the full workspace test suite
make lint             # Clippy (--all-targets --all-features -D warnings)
make fmt              # Check rustfmt formatting
make bench            # Run opt-in performance benchmarks
```

### Architecture

- **`crates/lumina-core`** — UI-free Rust core: SQLite FTS5 catalog, incremental scanner, EXIF/XMP sidecar engine, disk/memory thumbnail cache, offline geocoder, filesystem watcher, smart-album SQL compiler, and URL importer.
- **`crates/lumina-ui-gpui`** — Native desktop app built with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui), AVFoundation (macOS) and GStreamer (Linux) video backends, and in-process UI automation tests.

---

## Documentation

| Document | Description |
| --- | --- |
| [Features](docs/features.md) | Complete feature reference and supported format matrix |
| [Search Syntax](docs/search.md) | Query operators, filters, and FTS5 behavior |
| [URL Video Import](docs/network-import.md) | How `yt-dlp` and `ffmpeg` are bundled and invoked |
| [Self-Updates](docs/updates.md) | Signed `update.json` manifest verification and rollback |
| [Linux Notes](docs/linux.md) | Linux build dependencies, packaging, and current status |
| [Accessibility](docs/accessibility.md) | Keyboard navigation, AccessKit coverage, and known gaps |
| [Development](docs/development.md) | Build targets, UI automation layers, and smoke tests |
| [Releasing](RELEASING.md) | Version bumping, signing, notarization, and release workflow |
| [Roadmap](ROADMAP.md) & [Known Issues](BUGS.md) | Planned milestones and open technical debt |

---

## Contributing & License

Contributions are welcome! Read [CONTRIBUTING.md](CONTRIBUTING.md) for local setup and PR checks, and [AGENTS.md](AGENTS.md) for the project's data-safety and engineering standards.

Released under the [MIT License](LICENSE). Copyright © 2026 Lumina contributors. Third-party fonts, icons, and map data attributions are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
