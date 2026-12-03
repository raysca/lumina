<p align="center">
  <img src="resources/brand/lumina-icon.svg" width="128" height="128" alt="Lumina app icon: an amber aperture on graphite">
</p>

<h1 align="center">Lumina</h1>

<p align="center">
  <strong>Your photos and videos, on your computer, and nowhere else.</strong><br>
  A fast, private photo and video library for macOS and Linux. 120&nbsp;Hz scrolling across thousands of files, integrated YouTube, Vimeo &amp; HLS downloads, zero telemetry, and no cloud lock-in.
</p>

<p align="center">
  <a href="#download"><strong>Download</strong></a> ·
  <a href="https://raysca.github.io/lumina/">Website</a> ·
  <a href="docs/features.md">All features</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

<p align="center">
  <a href="https://github.com/raysca/lumina/actions/workflows/ci.yml"><img src="https://github.com/raysca/lumina/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux-2A2A2C" alt="Platforms: macOS and Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-E9A23B" alt="MIT licence"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-2A2A2C" alt="Built with Rust and GPUI">
</p>

> [!WARNING]
> **Unsigned macOS preview build:** Lumina is not signed with an Apple Developer ID yet, so macOS Gatekeeper will block the first launch. After moving `Lumina.app` to Applications, open **System Settings › Privacy &amp; Security** and click **Open Anyway** (on macOS 12–14: Control-click `Lumina.app` › **Open**), then confirm.

<p align="center">
  <img src="docs/assets/screenshots/hero.webp" width="900" alt="The Lumina library: a mosaic of photos sorted by rating, with the inspector open on a five-star photo">
</p>

---

## Why Lumina

Most photo apps force a trade-off: pay forever for cloud storage, trap your edits in a proprietary catalogue, or put up with sluggish web-wrapper performance. Lumina keeps your files in ordinary folders on your own drive, writes portable Adobe-compatible XMP sidecars next to them, and never phones home.

### 🔒 Private by design — turn off your Wi-Fi

No account, no cloud library, no telemetry, no analytics, and no crash uploads. Places, maps, and reverse geocoding all work offline: the world map is drawn from a bundled outline and the place-name lookup is built in, so no server ever learns where your photos were taken.

<img src="docs/assets/screenshots/map.webp" alt="The offline Places map with clustered pins for where photos were taken">

### ⚡ 120 Hz scrolling across thousands of files

A virtualised grid built in Rust on [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (the GPU-accelerated engine behind the Zed editor) with Mosaic and Years / Months / Days views, plus 1:1 pixel inspection in the viewer. Thumbnail decoding and search run in the background, so scrolling never waits on your disk.

<img src="docs/assets/screenshots/grid.webp" alt="Browsing the library by month, with a timeline scrubber on the right">

### 🎬 Video playback, bookmarks & Picture-in-Picture

Videos live right beside your photos in the same timeline, albums, and searches — with native AVFoundation (macOS) and GStreamer (Linux) playback.

- **Real-frame scrub previews & frame stepping** for finding the exact moment
- **Video bookmarks**: press `B` to save a moment, name it, and jump between marks with `[` and `]`
- **Picture-in-Picture** (`⌥P` / `Alt+P`): keep watching while you browse and cull the rest of your library
- **Playback speed** (`0.25×`–`4×`, remembered between launches), chapters, loop ranges, and alternative audio tracks

<img src="docs/assets/screenshots/video.webp" alt="The built-in video player with scrub bar, playback speed, loop and full-screen controls">

### 🌐 Integrated web video downloads (YouTube, Vimeo & HLS)

Paste a link from **YouTube**, **Vimeo**, an **HLS (`.m3u8`) stream**, or a direct video URL and Lumina fetches it straight into your local library — with a built-in download queue, pause and resume, and automatic duplicate checks. Nothing runs in the background, and only the URL you paste is contacted. See [Import Video from URL](docs/network-import.md).

### 🎯 Cull a shoot without touching the mouse

`P` pick, `X` reject, `0`–`5` rate, and move on. Compare 2 to 9 shots side by side with one shared zoom, review RAW + JPEG pairs and bursts as similar-shot stacks, then clear the rejects in one step. Every action is in the `⌘K` (`Ctrl+K`) command palette, and almost everything can be undone.

<img src="docs/assets/screenshots/compare.webp" alt="Comparing two shots side by side: one marked Pick with five stars, the other Reject">

<img src="docs/assets/screenshots/palette.webp" alt="The command palette for keyboard-first navigation and actions">

### 🔎 Instant local search & smart albums

Search across filenames, folders, places, cameras, lenses, tags, and captions, or stack filters:

```text
camera:Sony iso:>800 city:Kyoto rating:>=4 is:pick
```

Build smart albums from rules with a live count and preview, and organise keywords into hierarchies (`places/japan/kyoto`) with aliases.

<img src="docs/assets/screenshots/search.webp" alt="A search for photos tagged places/europe rated 4 stars or more, shown as filter chips with 21 results">

<img src="docs/assets/screenshots/smart-album.webp" alt="The smart album builder with live rules and matching item preview">

### 📦 Standard XMP sidecars, zero lock-in

Lumina never modifies your original files. Ratings, colour labels, keywords, captions, and IPTC rights travel in standard Adobe-compatible XMP sidecars (compatible with Lightroom and darktable). You can also:

- **Apply non-destructive quick edits & crop** (rotate, exposure, auto enhance, aspect-ratio crop) or open any shot in your external editor (`⌘E` / `Ctrl+E`)
- **Export privacy-safe JPEGs** with your edits applied and all EXIF/GPS metadata stripped
- **Stamp metadata templates** across a whole shoot in one undoable step
- **Recover moved files** automatically while keeping their tags, ratings, and bookmarks

---

## Download

Get the latest build from the **[GitHub Releases page](https://github.com/raysca/lumina/releases)** (current version: `v0.2.0`; verify downloads against `SHA256SUMS.txt`).

| Platform | Package | Notes |
| --- | --- | --- |
| **macOS 12+** (Apple silicon & Intel) | [`.dmg` / `.zip`](https://github.com/raysca/lumina/releases/latest) | Currently an **unsigned preview build** — see the Gatekeeper notice at the top |
| **Linux** (`x86_64`, Ubuntu 24.04+) | [Flatpak (`io.github.raysca.Lumina`) or `.deb`](https://github.com/raysca/lumina/releases/latest) | HEIC and RAW preview decoding are macOS-only for now |
| **Windows** | Planned | Follow progress in [ROADMAP.md](ROADMAP.md) |

Supported formats: JPEG, PNG, WebP, HEIC, TIFF, and common camera RAW files (macOS), plus MP4, MOV, M4V, AVI, and MKV video. See the [format table](docs/features.md#supported-formats) for details.

---

## Technical Details & Contributing

### What Lumina sends over the network

Nothing, unless you ask. These are the only features that ever make a network request:

| When | What happens | Off by default? |
| --- | --- | --- |
| You choose **Check for Updates…**, or enable **Check Daily** | Fetches the release manifest and the update you approve (signature-checked). [Details](docs/updates.md) | Yes |
| You use **Import Video from URL…** | Downloads only the link you pasted (YouTube, Vimeo, HLS, or direct video). [Details](docs/network-import.md) | Only runs when you use it |

There are no accounts, cloud libraries, analytics, or crash reporters. You can verify this with Little Snitch, LuLu, or OpenSnitch.

### Architecture

- **`lumina-core`**: UI-free Rust core (SQLite catalog with FTS5, incremental scanner, EXIF/XMP sidecar engine, thumbnail disk cache, offline geocoder, filesystem watcher, and URL importer).
- **`lumina-ui-gpui`**: Native desktop interface built on [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) with AVFoundation (macOS) and GStreamer (Linux) video backends and in-process UI automation tests.

### Build from source

```bash
git clone https://github.com/raysca/lumina
cd lumina
cargo run -p lumina-ui-gpui     # or: make dev
```

Requires Rust `1.95` or newer, Xcode Command Line Tools on macOS, or the dependencies in [docs/linux.md](docs/linux.md) on Linux. On first launch, **Explore a Sample Library** lets you test everything immediately.

### Documentation

- [Feature reference](docs/features.md)
- [Search syntax](docs/search.md)
- [Import Video from URL](docs/network-import.md) & [Updates](docs/updates.md)
- [Linux notes](docs/linux.md) & [Accessibility](docs/accessibility.md)
- [Developing Lumina](docs/development.md) & [Releasing](RELEASING.md)
- [Roadmap](ROADMAP.md) & [Known issues](BUGS.md)

### Contributing

Contributions are welcome! See **[CONTRIBUTING.md](CONTRIBUTING.md)** for setup, test/lint commands, and PR guidelines, and **[AGENTS.md](AGENTS.md)** for our engineering and data-safety standards.

### Licence

Lumina is released under the [MIT License](LICENSE). Copyright © 2026 Lumina contributors.

Inter, Inter Tight, and JetBrains Mono fonts (SIL OFL 1.1), Lucide icons (ISC), and the Natural Earth 1:110m land outline (public domain, for the offline map) are bundled; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
