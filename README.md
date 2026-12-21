<div align="center">
  <a href="https://raysca.github.io/lumina/">
    <img src="resources/app_icon.png" width="88" height="88" alt="Lumina website">
  </a>
  <h1>Lumina</h1>
  <p>
    <strong>Turn off your Wi-Fi and Lumina still works.</strong><br>
    A fast photo and video library for macOS and Linux. Your files stay in ordinary folders on your own drive: no account, no cloud, no telemetry.
  </p>
  <p>
    <a href="#get-started">Get started</a> •
    <a href="#features">Features</a> •
    <a href="#privacy-and-network">Privacy</a> •
    <a href="https://raysca.github.io/lumina/">Website</a>
  </p>
  <p>
    <a href="https://github.com/raysca/lumina/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/raysca/lumina?style=flat-square&amp;labelColor=0a0a0c&amp;color=E9A23B&amp;label=release"></a>
    <a href="https://github.com/raysca/lumina/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/raysca/lumina/ci.yml?branch=main&amp;style=flat-square&amp;labelColor=0a0a0c&amp;label=ci"></a>
    <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-E9A23B?style=flat-square&amp;labelColor=0a0a0c"></a>
  </p>
</div>

<p align="center">
  <img src="docs/assets/screenshots/hero.webp" width="100%" alt="The Lumina window: folders in the sidebar, a grid of photos, and the photo details panel">
</p>

## Get started

1. Download the latest release from [GitHub Releases](https://github.com/raysca/lumina/releases): the `.dmg` on macOS, the `.deb` on Linux.
2. Install it: drag Lumina to **Applications**, or run `sudo apt install ./Lumina-*-linux-amd64.deb`.
3. Open it and pick your Pictures folder. Nothing is copied or uploaded; Lumina reads the folders where they are.

On macOS, the first launch needs one extra approval step; see [First launch on macOS](#first-launch-on-macos).

---

## What makes it different

- **Offline, all the way down.** No account, no sync, no analytics, no crash uploads. Even the Places map and the city lookup run from data bundled in the app.
- **Your folders, your files.** Originals are never modified. Ratings, keywords and captions go into standard `.xmp` sidecars beside each file, so they outlive Lumina.
- **Photos and video in one place.** A real video player sits next to a keyboard-first culling workflow, so you don't need a second app for clips.
- **Fast on large libraries.** Release builds are held to measured performance gates: jumping through the timeline in under 1 ms, search in under 5 ms.

---

## Screenshots

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/search.webp" width="100%" alt="Search results with filter chips for tags and star ratings">
      <p align="center"><sub><strong>Instant search</strong>: filenames, cameras, lenses, places, tags and captions, all searched on your Mac or PC.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/compare.webp" width="100%" alt="Two photos side by side with Pick and Reject flags">
      <p align="center"><sub><strong>Compare (C)</strong>: inspect 2–9 shots together with shared zoom, ratings and pick/reject flags.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/map.webp" width="100%" alt="World map with clustered photo pins">
      <p align="center"><sub><strong>Places</strong>: a bundled world map and city lookup; no map tiles are fetched.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/palette.webp" width="100%" alt="The command palette listing actions that match what was typed">
      <p align="center"><sub><strong>Command palette (⌘K)</strong>: every action, one keystroke away.</sub></p>
    </td>
  </tr>
</table>

<details>
<summary><strong>More screenshots</strong>: video player, Picture-in-Picture, smart albums, downloads and timeline</summary>
<br>
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/video.webp" width="100%" alt="Video player with scrub bar, speed, loop and fullscreen controls">
      <p align="center"><sub><strong>Video player</strong>: real-frame scrubbing, chapters, loop ranges and bookmarks.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/pip.jpg" width="100%" alt="A floating video window above the photo grid">
      <p align="center"><sub><strong>Picture-in-Picture (⌥P)</strong>: keep a clip playing while you cull the rest.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/smart-album.webp" width="100%" alt="Smart album rules with a live count of matching items">
      <p align="center"><sub><strong>Smart albums</strong>: rules with live counts and previews.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/downloads.jpg" width="100%" alt="Downloads list showing active and finished video imports">
      <p align="center"><sub><strong>Downloads</strong>: a queue with pause, resume and retry.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/screenshots/grid.webp" width="100%" alt="Library grouped by month with a timeline scrubber">
      <p align="center"><sub><strong>Timeline</strong>: years, months and days with a fast scrubber.</sub></p>
    </td>
    <td width="50%" valign="top"></td>
  </tr>
</table>
</details>

---

## Features

### Find anything
- **Search** across filenames, folders, cameras, lenses, places, tags and captions, with filters such as `camera:Sony iso:>800 city:Kyoto rating:>=4 is:pick`. See [Search syntax](docs/search.md).
- **Nested keywords** like `places/japan/kyoto`, with short aliases (`kyoto`).
- **Smart albums**: 12 built-in views plus your own rules, with live counts and pinning.
- **Places**: about 150 major cities and a world map, bundled in the app.

### Cull from the keyboard
- `P` pick, `X` reject, `U` clear, `0`–`5` rate, `C` compare 2–9 shots, `⌥⌘S` slideshow, `⌘K` for everything else.
- **Duplicates and similar shots**: review exact duplicates, bursts and RAW+JPEG pairs with single-key keep or reject, and undo (`⌘Z`).
- **Moved files**: move or rename files inside your library folder and their ratings, tags and bookmarks follow. Files moved elsewhere show as Missing; **Locate…** reconnects them.

### Watch and import video
- **Playback** with real-frame scrubbing, frame stepping, loop ranges (`⌥I` / `⌥O`), chapters, audio tracks, speeds from `0.25×` to `4×`, and Picture-in-Picture (`⌥P`).
- **Bookmarks**: press `B` to name a moment, jump between them with `[` and `]`.
- **Import Video from URL (`⌥⌘U`)**: paste a link, check the title and size, and download it into your library. Only download videos you have the right to keep. See [URL import](docs/network-import.md).

### Keep your files yours
- **XMP sidecars** beside each original, named the way darktable and digiKam name them:

  ```text
  Pictures/2026 Kyoto/
  ├── IMG_0412.HEIC        # never modified
  ├── IMG_0412.HEIC.xmp    # rating, keywords, caption, rights
  ├── IMG_0413.JPG
  └── IMG_0413.JPG.xmp
  ```

- **Quick edits**: non-destructive rotate, exposure, auto enhance and crop; `⌘E` opens a file in your own editor.
- **Private export**: JPEGs with your edits applied and all EXIF and GPS data removed.

### Keyboard and accessibility
Every action is reachable from the keyboard, through the menus and the command palette. Screen-reader support is partial and has not yet been checked with VoiceOver; see [Accessibility](docs/accessibility.md).

The complete reference is in [docs/features.md](docs/features.md).

---

## Privacy and Network

Lumina makes no network connections of its own unless you turn on **Check Daily** for updates (off by default). You can confirm this with Little Snitch, LuLu or OpenSnitch. It goes online only for:

| Trigger | What it contacts | Default |
| --- | --- | --- |
| **Check for Updates…** or **Check Daily** | GitHub's release list, to fetch a signed `update.json`; nothing is installed unless the signature checks out. ([Details](docs/updates.md)) | Off |
| **Import Video from URL…** | Only the site you pasted and the servers it sends the video from. ([Details](docs/network-import.md)) | Only when you use it |

---

## Install

| Platform | Status | Download | Notes |
| --- | --- | --- | --- |
| **macOS 12+** (Apple silicon and Intel) | Supported | `.dmg` (or `.zip` for scripted installs) | Not notarized yet; see [First launch](#first-launch-on-macos) |
| **Linux** (`x86_64`, Ubuntu 24.04+) | Supported | `.deb` | No HEIC or RAW previews yet; URL import of site pages needs `yt-dlp` (installed with the package's recommended dependencies). Flatpak is in progress. See [Linux notes](docs/linux.md). |
| **Windows** | Planned | — | See [ROADMAP.md](ROADMAP.md) |

### First launch on macOS

Lumina is signed but not yet notarized by Apple, so macOS says it can't check the app the first time you open it.

**macOS 15 and later**
1. Drag Lumina to **Applications** and open it once.
2. Open **System Settings › Privacy & Security** and click **Open Anyway**.
3. Confirm.

**macOS 12 to 14**
1. Drag Lumina to **Applications**.
2. Control-click Lumina and choose **Open**.
3. Confirm.

### Verify the download

- **macOS**: `shasum -a 256 -c SHA256SUMS.txt` in the folder with the download.
- **Linux**: the checksums are signed with the Linux release key:

  ```sh
  gpg --import lumina-linux-signing-key.asc
  gpg --verify SHA256SUMS-linux.txt.asc SHA256SUMS-linux.txt
  sha256sum --check SHA256SUMS-linux.txt
  ```

### Try it first

On the welcome screen, **Explore a Sample Library** opens 24 generated photos so you can try browsing, rating, keywords and search before pointing Lumina at your own folders.

### Supported formats

| Media | macOS | Linux |
| --- | --- | --- |
| **Photos** | JPEG, PNG, WebP, HEIC/HEIF, TIFF | JPEG, PNG, WebP, TIFF |
| **Camera RAW** | ARW, CR2, CR3, NEF, DNG, RAF, RW2, ORF¹ | — |
| **Videos** | MP4, MOV, M4V, AVI, MKV | MP4, MOV, M4V, AVI, MKV |

¹ RAW files show the camera's embedded preview or the system rendering, not a full RAW develop, and haven't yet been checked across real camera files.

Full limits are in [docs/features.md](docs/features.md#supported-formats).

---

## Build from Source

Requires **Rust 1.95 or newer**, plus the Xcode Command Line Tools on macOS. On Ubuntu, `./scripts/install_linux_deps.sh` installs the build dependencies.

```bash
git clone https://github.com/raysca/lumina.git
cd lumina
make dev              # or: cargo run -p lumina-ui-gpui
```

```bash
make test             # full test suite
make lint             # clippy, warnings as errors
make fmt              # rustfmt check
make bench            # opt-in performance gates
```

### Architecture

- **`crates/lumina-core`**: the UI-free core. SQLite catalog with FTS5 search, incremental scanner, EXIF and XMP sidecars, thumbnail cache, offline geocoder, filesystem watcher, smart-album SQL and the URL importer.
- **`crates/lumina-ui-gpui`**: the desktop app, built on [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (the UI engine behind Zed), with AVFoundation (macOS) and GStreamer (Linux) video playback and in-process UI automation tests.

---

## Documentation

| Document | What's in it |
| --- | --- |
| [Features](docs/features.md) | Full feature reference and format matrix |
| [Search Syntax](docs/search.md) | Query operators and filters |
| [URL Video Import](docs/network-import.md) | How URL import works and what it contacts |
| [Self-Updates](docs/updates.md) | Signed manifests, verification and rollback |
| [Linux Notes](docs/linux.md) | Build dependencies, packaging and status |
| [Accessibility](docs/accessibility.md) | Keyboard paths, screen-reader coverage and gaps |
| [Development](docs/development.md) | Build targets, UI automation and smoke tests |
| [Releasing](RELEASING.md) | Versioning, signing and the release workflow |
| [Roadmap](ROADMAP.md) and [Known Issues](BUGS.md) | Planned milestones and open issues |

---

## Contributing and License

Found a bug or have an idea? [Open an issue](https://github.com/raysca/lumina/issues). For code, read [CONTRIBUTING.md](CONTRIBUTING.md) for setup and PR checks, and [AGENTS.md](AGENTS.md) for the project's data-safety and engineering standards.

Released under the [MIT License](LICENSE). Copyright © 2026 Lumina contributors. Font, icon and map data attributions are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
