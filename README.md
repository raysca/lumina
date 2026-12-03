<!-- Designed images come from scripts/readme-assets/ (edit assets.html, run render.sh). -->

<p align="center">
  <a href="https://raysca.github.io/lumina/">
    <img src="docs/assets/readme/hero.jpg" width="100%" alt="Lumina: your photos and videos, yours alone. A fast, private library for macOS and Linux. No account, no cloud, no telemetry.">
  </a>
</p>

<p align="center">
  <strong>A fast, private photo &amp; video library for macOS and Linux.</strong><br />
  Your files stay in ordinary folders on your own drive. Lumina adds a 120&nbsp;Hz library, a proper video player<br />with bookmarks and Picture-in-Picture, and a built-in video downloader. It never phones home.
</p>

<p align="center">
  <a href="https://github.com/raysca/lumina/releases"><img src="docs/assets/readme/btn-mac.png" height="48" alt="Download for macOS"></a>
  <a href="https://github.com/raysca/lumina/releases"><img src="docs/assets/readme/btn-linux.png" height="48" alt="Download for Linux"></a>
  <a href="https://raysca.github.io/lumina/"><img src="docs/assets/readme/btn-site.png" height="48" alt="Visit the website"></a>
</p>

<p align="center">
  <sub>macOS 12+ (Apple silicon &amp; Intel) and Linux (x86_64 .deb; Flatpak coming soon). Free and open source.<br />Preview: macOS builds are not signed yet; see <a href="#install">Install</a>.</sub>
</p>

<p align="center">
  <a href="https://github.com/raysca/lumina/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/raysca/lumina?include_prereleases&style=flat-square&labelColor=0a0a0c&color=E9A23B&label=release"></a>
  <a href="https://github.com/raysca/lumina/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/raysca/lumina?style=flat-square&labelColor=0a0a0c&color=E9A23B&logo=github"></a>
  <a href="https://github.com/raysca/lumina/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/raysca/lumina/ci.yml?branch=main&style=flat-square&labelColor=0a0a0c&label=ci"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-E9A23B?style=flat-square&labelColor=0a0a0c"></a>
  <img alt="Telemetry: none" src="https://img.shields.io/badge/telemetry-none-E9A23B?style=flat-square&labelColor=0a0a0c">
  <img alt="Built with Rust and GPUI" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-E9A23B?style=flat-square&labelColor=0a0a0c">
</p>

<table>
  <tr>
    <td width="50%" valign="top"><a href="#private"><picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/card-private-dark.png">
      <img src="docs/assets/readme/card-private.png" width="100%" alt="Private by design: no account, no cloud, no telemetry. Maps work offline.">
    </picture></a></td>
    <td width="50%" valign="top"><a href="#video"><picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/card-video-dark.png">
      <img src="docs/assets/readme/card-video.png" width="100%" alt="Videos, done properly: bookmarks, Picture-in-Picture, loops and real-frame scrubbing.">
    </picture></a></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><a href="#downloads"><picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/card-download-dark.png">
      <img src="docs/assets/readme/card-download.png" width="100%" alt="Built-in downloader: YouTube, Vimeo and HLS links, straight into your library.">
    </picture></a></td>
    <td width="50%" valign="top"><a href="#files"><picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/card-files-dark.png">
      <img src="docs/assets/readme/card-files.png" width="100%" alt="Zero lock-in: plain folders and standard XMP sidecars. Originals never touched.">
    </picture></a></td>
  </tr>
</table>

<br />

<h2 id="private" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-private-dark.png">
  <img src="docs/assets/readme/h-private.png" width="600" alt="Private: turn off your Wi-Fi. It still works.">
</picture></h2>

<p align="center">No account, no cloud library, no telemetry, no analytics, no crash uploads.<br />The world map is drawn from a bundled outline and place names are looked up on your machine,<br />so no server ever learns where your photos were taken.</p>

<p align="center"><img src="docs/assets/screenshots/map.webp" width="100%" alt="The offline Places map with clustered pins for where photos were taken"></p>

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-unplug.png" width="32" alt=""><br /><strong>Nothing in the background.</strong><br />Lumina only goes online when you ask it to: <b>Check for Updates…</b>, or a link you paste into <b>Import Video from URL…</b></td>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-shield-check.png" width="32" alt=""><br /><strong>Check it yourself.</strong><br />Run Little Snitch, LuLu, or OpenSnitch and watch nothing happen. <a href="#network">What Lumina sends</a></td>
  </tr>
</table>

<br />

<h2 id="video" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-video-dark.png">
  <img src="docs/assets/readme/h-video.png" width="600" alt="Video: a real player, not an afterthought.">
</picture></h2>

<p align="center">Videos share the timeline, albums, and searches with your photos.<br />Playback is native: AVFoundation on macOS, GStreamer on Linux.</p>

<p align="center"><img src="docs/assets/screenshots/pip.jpg" width="100%" alt="Picture-in-Picture: a coastal clip keeps playing in a floating window above the photo grid while the library is browsed"></p>
<p align="center"><sub>Picture-in-Picture: the clip keeps playing while you browse the rest of your library.</sub></p>

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-bookmark.png" width="32" alt=""><br /><strong>Bookmarks.</strong><br />Press <kbd>B</kbd> to save a moment, name it, and jump between marks with <kbd>[</kbd> and <kbd>]</kbd>. They're listed in the info panel, and if a file moves, they move with it.</td>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-picture-in-picture-2.png" width="32" alt=""><br /><strong>Picture-in-Picture.</strong><br /><kbd>⌥</kbd><kbd>P</kbd> (<kbd>Alt</kbd><kbd>P</kbd> on Linux) pops the video into its own window, so it keeps playing while you browse and cull the rest of your library.</td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/assets/readme/icon-film.png" width="32" alt=""><br /><strong>Real-frame scrubbing.</strong><br />Hover or drag the scrubber to see actual frames, step frame by frame, and jump between chapters.</td>
    <td valign="top"><img src="docs/assets/readme/icon-repeat.png" width="32" alt=""><br /><strong>Loops, speed, audio tracks.</strong><br />Set a loop range with <kbd>⌥</kbd><kbd>I</kbd> / <kbd>⌥</kbd><kbd>O</kbd>, play at 0.25× to 4× (remembered between launches), and switch audio tracks.</td>
  </tr>
</table>

<p align="center"><img src="docs/assets/screenshots/video.webp" width="100%" alt="The built-in video player with scrub bar, playback speed, loop and full-screen controls"></p>

<br />

<h2 id="downloads" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-download-dark.png">
  <img src="docs/assets/readme/h-download.png" width="600" alt="Downloads: paste a link. Keep the video.">
</picture></h2>

<p align="center">Paste a <b>YouTube</b>, <b>Vimeo</b>, <b>HLS (<code>.m3u8</code>)</b>, or direct video link, and Lumina saves it straight into your library.<br />Downloads wait in a queue you can pause and resume, and duplicates are caught automatically.<br />Only the site in your link is contacted, and nothing runs in the background. <a href="docs/network-import.md">How it works</a></p>

<p align="center"><img src="docs/assets/screenshots/downloads.jpg" width="100%" alt="The Downloads screen: a 1.1 GB film downloading at 78 percent with live speed and an activity graph, and three finished downloads added to the library"></p>

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/import-url.jpg" width="100%" alt="The Import Video from URL dialog previewing a linked video file: name, site, format and size before it joins the downloads"></td>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-search.png" width="32" alt=""><br /><strong>See it before you download.</strong><br />Lumina checks the link first and shows the title, site, format and size, and tells you if the video is already in your library.<br /><br /><img src="docs/assets/readme/icon-folder-sync.png" width="32" alt=""><br /><strong>A real queue.</strong><br />Up to three downloads at once, the rest wait their turn. Pause, resume, retry, and see each finished video in your library.</td>
  </tr>
</table>

<br />

<h2 id="fast" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-fast-dark.png">
  <img src="docs/assets/readme/h-fast.png" width="600" alt="Fast: 120 Hz across thousands of files.">
</picture></h2>

<p align="center">A virtualised grid written in Rust on <a href="https://github.com/zed-industries/zed/tree/main/crates/gpui">GPUI</a>, the GPU engine behind the Zed editor.<br />Thumbnails and search run in the background, so scrolling never waits on your disk.</p>

<p align="center"><img src="docs/assets/screenshots/grid.webp" width="100%" alt="Browsing the library by month, with a timeline scrubber on the right"></p>

<br />

<h2 id="cull" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-cull-dark.png">
  <img src="docs/assets/readme/h-cull.png" width="600" alt="Culling: cull a shoot without the mouse.">
</picture></h2>

<p align="center"><kbd>P</kbd> pick · <kbd>X</kbd> reject · <kbd>0</kbd>–<kbd>5</kbd> rate · <kbd>⌘</kbd><kbd>K</kbd> everything else. Almost every action can be undone.</p>

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/compare.webp" width="100%" alt="Comparing two shots side by side: one marked Pick with five stars, the other Reject"></td>
    <td width="50%"><img src="docs/assets/screenshots/palette.webp" width="100%" alt="The command palette for keyboard-first navigation and actions"></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/assets/readme/icon-git-compare-arrows.png" width="32" alt=""><br /><strong>Compare 2 to 9 shots</strong> side by side with one shared zoom. RAW + JPEG pairs and bursts are grouped into stacks.</td>
    <td valign="top"><img src="docs/assets/readme/icon-layout-dashboard.png" width="32" alt=""><br /><strong>The command palette</strong> holds every action, so nothing depends on the mouse.</td>
  </tr>
</table>

<br />

<h2 id="search" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-search-dark.png">
  <img src="docs/assets/readme/h-search.png" width="600" alt="Search: find anything, instantly.">
</picture></h2>

<p align="center">Filenames, folders, places, cameras, lenses, tags, and captions, all searched on your machine.</p>

```text
camera:Sony iso:>800 city:Kyoto rating:>=4 is:pick
```

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/search.webp" width="100%" alt="A search for photos tagged places/europe rated 4 stars or more, shown as filter chips with 21 results"></td>
    <td width="50%"><img src="docs/assets/screenshots/smart-album.webp" width="100%" alt="The smart album builder with live rules and matching item preview"></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/assets/readme/icon-search.png" width="32" alt=""><br /><strong>Filters as chips.</strong> Combine them freely. <a href="docs/search.md">Search syntax</a></td>
    <td valign="top"><img src="docs/assets/readme/icon-sparkles.png" width="32" alt=""><br /><strong>Smart albums</strong> built from rules, with a live count and preview. Keywords nest (<code>places/japan/kyoto</code>).</td>
  </tr>
</table>

<br />

<h2 id="files" align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/h-files-dark.png">
  <img src="docs/assets/readme/h-files.png" width="600" alt="No lock-in: files you own.">
</picture></h2>

<p align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/files-dark.png">
  <img src="docs/assets/readme/files.png" width="100%" alt="A folder of photos with an XMP sidecar next to each original: the original is never modified, and the sidecar holds rating, keywords and caption, readable by Lightroom and darktable">
</picture></p>

<p align="center">Lumina never modifies your originals. Ratings, labels, keywords, captions, and IPTC rights<br />are saved in standard XMP sidecars that sit next to each file.</p>

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-sliders-horizontal.png" width="32" alt=""><br /><strong>Quick edits &amp; crop.</strong><br />Rotate, exposure, auto enhance, and aspect-ratio crop, all non-destructive. Or open the file in your own editor with <kbd>⌘</kbd><kbd>E</kbd>.</td>
    <td width="50%" valign="top"><img src="docs/assets/readme/icon-share-2.png" width="32" alt=""><br /><strong>Privacy-safe export.</strong><br />Export JPEGs with your edits applied and all EXIF and GPS data removed.</td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/assets/readme/icon-layers.png" width="32" alt=""><br /><strong>Metadata templates.</strong><br />Apply credits and rights to a whole shoot in one step you can undo.</td>
    <td valign="top"><img src="docs/assets/readme/icon-folder-sync.png" width="32" alt=""><br /><strong>Moved files found.</strong><br />Rename or move folders outside Lumina; tags, ratings, and bookmarks follow.</td>
  </tr>
</table>

<br />

## Install

Download the latest build with the buttons above, or from [Releases](https://github.com/raysca/lumina/releases). You can verify it against `SHA256SUMS.txt`.

| Platform | Package | Notes |
| --- | --- | --- |
| **macOS 12+** (Apple silicon &amp; Intel) | `.dmg` / `.zip` | Unsigned preview build; see below |
| **Linux** (`x86_64`, Ubuntu 24.04+) | `.deb` (Flatpak coming soon) | HEIC and RAW previews are macOS-only for now |
| **Windows** | Planned | Follow progress in [ROADMAP.md](ROADMAP.md) |

> [!WARNING]
> **macOS preview builds are not signed with an Apple Developer ID yet,** so Gatekeeper blocks the first launch. Move `Lumina.app` to Applications, open it once, then go to **System Settings › Privacy &amp; Security** and click **Open Anyway** (on macOS 12–14: Control-click `Lumina.app` › **Open**), and confirm.

**Formats:** JPEG, PNG, WebP, HEIC, TIFF, and common camera RAW files (macOS), plus MP4, MOV, M4V, AVI, and MKV video ([format table](docs/features.md#supported-formats)). On first launch, **Explore a Sample Library** lets you try everything right away.

<h2 id="network">What Lumina sends over the network</h2>

Nothing, unless you ask:

| When | What happens | Off by default? |
| --- | --- | --- |
| You choose **Check for Updates…**, or turn on **Check Daily** | Fetches the release manifest and the update you approve, which is signature-checked. [Details](docs/updates.md) | Yes |
| You use **Import Video from URL…** | Downloads only the link you pasted. [Details](docs/network-import.md) | Only runs when you use it |

## For developers

<details>
<summary><b>Build from source</b></summary>

```bash
git clone https://github.com/raysca/lumina
cd lumina
cargo run -p lumina-ui-gpui     # or: make dev
```

Requires Rust `1.95` or newer, plus Xcode Command Line Tools on macOS or the dependencies in [docs/linux.md](docs/linux.md) on Linux.

</details>

<details>
<summary><b>Architecture</b></summary>

- **`lumina-core`**: a UI-free Rust core with an SQLite catalogue (FTS5), incremental scanner, EXIF/XMP sidecar engine, thumbnail disk cache, offline geocoder, filesystem watcher, and URL importer.
- **`lumina-ui-gpui`**: the native desktop interface, built on [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui), with AVFoundation (macOS) and GStreamer (Linux) video backends and in-process UI automation tests.

</details>

<details>
<summary><b>Documentation</b></summary>

- [Feature reference](docs/features.md) · [Search syntax](docs/search.md)
- [Import Video from URL](docs/network-import.md) · [Updates](docs/updates.md)
- [Linux notes](docs/linux.md) · [Accessibility](docs/accessibility.md)
- [Developing Lumina](docs/development.md) · [Releasing](RELEASING.md)
- [Roadmap](ROADMAP.md) · [Known issues](BUGS.md)

</details>

**Contributing:** contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, tests, and PR guidelines, and [AGENTS.md](AGENTS.md) for our engineering and data-safety standards.

**Licence:** [MIT](LICENSE). Copyright © 2026 Lumina contributors. Bundled fonts (Inter, Inter Tight, JetBrains Mono: SIL OFL 1.1), Lucide icons (ISC), and the Natural Earth land outline (public domain) are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
