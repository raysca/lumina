# Website redesign (site v2): design

Date: 2026-12-03. Status: approved approach (A); builder check done; awaits approval.

## Intent

The product site (`site/`, deployed to https://raysca.github.io/lumina/) should get
people interested in Lumina and land its core proposition: **your photos and videos
stay on your computer, private by design**, and choosing that costs nothing in speed,
photo tools or video. Inspiration: kalka.design (huge display headlines, a piece of
product UI used as decoration, halftone texture, glass nav, platform-aware split
download button, real product visuals in every section).

The approved mockups are the Paseo canvas design `design/lumina-site-v2/`:
`home-offline.html` (chosen hero) and `page.html` (everything below the hero). They are
desktop-only (1440 px) and are the visual reference for this work.

## Goals

- Lead with privacy. Hero: "Turn off your Wi-Fi. It still works." with the amber
  selection ring around "It still works." and a `private by design` tag, a Wi-Fi
  "Not connected" panel, and the PiP-over-grid screenshot.
- Below the hero, in this order: Privacy (network ledger, three promise tiles, offline
  map) → Native speed (four benchmarked numbers + grid screenshot) → Photos (search,
  smart albums, culling, nested keywords, ⌘K) → Video (player + four features) →
  Downloads (downloads screen + import dialog + two notes) → Files you own (sidecar
  diagram) → Download (platform cards, split button) → FAQ → footer.
- Every claim on the page is true today and traceable (see Constraints).
- Fully readable with JavaScript off; JavaScript only enhances.
- Works on phones and tablets (mockups are desktop only; see Responsive).

## Non-goals

- No new pages (docs, changelog, compare pages, translations). One page, as today.
- No site generator, bundler, npm or CDN. No web fonts from the network.
- No live/embedded app demo, no video autoplay hero (we have no hosted clip; a later
  change can add one).
- No light theme for the site.

## Anti-goals (failure even if it "works")

- Any untrue or unverifiable claim: e.g. "signed and notarised" (it is an unsigned
  preview), "source-available" (it is MIT open source), audio-file support (none),
  statements about the host's cookies/analytics (we don't control GitHub Pages).
- Content hidden until JS runs or until scrolled (the current hero is invisible in a
  headless render because of reveal-on-scroll).
- Any network request from the page other than the page's own assets.
- Naming GStreamer, ffmpeg, yt-dlp, curl or Homebrew in visitor-facing copy.

## Constraints

- **Claims and sources.**
  - Speed numbers come from the release gates in
    `crates/lumina-core/tests/benchmark_test.rs` (25,000-item library; timeline seek
    < 1 ms, structured query < 5 ms, smart album < 8 ms). The search example must be a
    query that benchmark runs: `camera:Sony iso:>800 is:favorite`. The footnote says:
    "Measured on every release against a 25,000-item library. The release fails if it's
    slower." 120 Hz scrolling is the existing README claim; say "on 120 Hz displays".
  - Network ledger: exactly the two rows in README "What Lumina sends over the
    network" (Check for Updates, off by default; Import Video from URL, only when
    used) plus "Everything else … never".
  - macOS download is an **unsigned preview**; the platform card says so and links to
    the Gatekeeper steps in the FAQ (text from README Install section).
  - Download features: from `docs/network-import.md` (preview before download, already-
    in-library notice, up to 3 at once by default, pause/resume/retry). Say
    "streaming links", not HLS or m3u8.
  - Linux ships as a `.deb` (Ubuntu 24.04+); Flatpak is a draft
    (`docs/linux.md`). Say ".deb", and "Flatpak coming soon" at most (user decision).
    The README's "Flatpak or .deb" wording is corrected the same way.
- **Assets come from the repo, not copies in `site/`.** `site/build.sh` already copies
  fonts, brand, icons, `docs/assets/screenshots/*.webp` and library photos. It must
  also copy `docs/assets/screenshots/*.jpg` (pip, downloads, import-url) and the README
  icon tiles and diagram from `docs/assets/readme/` (`icon-*.png`, `files-dark.png`).
  `.github/workflows/pages.yml` must add `docs/assets/readme/**` to its paths.
- Lucide icons are drawn as CSS masks. Gotcha found in the mockups: a `url()` inside a
  custom property resolves relative to the stylesheet that uses it, so either keep the
  icon rules in the stylesheet (per-icon classes, as the current site does) or make the
  paths relative to `assets/style.css`. Keep `build.sh`'s icon list in sync.
- Accessibility: one `h1`; section `h2`s; images have real `alt` text (decorative tiles
  `alt=""`); visible focus; the ▾ platform menu is a real `<button>` with
  `aria-expanded`, opens with Enter/Space, closes with Escape and on outside click,
  and its items are links; `prefers-reduced-motion` disables any motion; colour
  contrast ≥ 4.5:1 for body text.
- Keep `<head>` metadata (title, description, Open Graph, icon), updating copy to match
  (open source, not source-available).

## Approaches considered

- **A. Rebuild `site/` in place as plain HTML/CSS (chosen).** Replace
  `site/index.html` and `site/assets/style.css`, trim `site/assets/site.js`; keep the
  `build.sh` + `pages.yml` pipeline. No dependencies, easy review, no-JS safe.
- B. Move to Astro/Eleventy. Useful only for many pages; adds a Node toolchain and a
  dependency for a one-page site. Rejected (YAGNI, AGENTS.md dependency rule).
- C. Restyle the current page section by section. The current structure (tabbed
  features, URL-import chapter) does not match the new order; we would rewrite it
  anyway, more slowly. Rejected.

## Design decisions (made with the user)

- Direction A: privacy leads; video/PiP is the proof it's no compromise.
- Hero: Offline variant, with the selection-ring tag "private by design" (no chip).
- Dedicated Native speed section with the benchmarked numbers, before Photos.
- Dedicated Photos section covering search and smart albums (plus culling, nested
  keywords, ⌘K).
- No footer statement about cookies/analytics. Footer: brand, "MIT licensed · Free and
  open source", links (GitHub, licence, credits, roadmap).
- Palette and type from the app/README assets: graphite `#0A0A0C`, amber `#E9A23B`
  (hi `#F6C46E`, lo `#D9822B`), Inter / Inter Tight / JetBrains Mono from
  `resources/fonts`.

## Builder's calls (decided here, may be adjusted while building)

- **Responsive.** Breakpoints at ~1100 px and ~720 px. Below 1100: hero stacks (copy
  above, screenshot below, Wi-Fi panel overlaps the screenshot's top edge); stats 2×2;
  photo grid 2 columns; downloads stage becomes screenshot then dialog stacked. Below
  720: single column, headline ~56 px, nav collapses to brand + GitHub + Download
  (section links hidden; no hamburger).
- **Download button.** Split button. The only published release (v0.2.0) is a
  pre-release, and GitHub's `/releases/latest` skips pre-releases, so links must not
  use it (user decision: direct files). `site/build.sh` reads the version with
  `scripts/version.sh current` and substitutes a `{{VERSION}}` placeholder in the
  built `index.html` (one `sed`), giving
  `https://github.com/raysca/lumina/releases/download/v{{VERSION}}/Lumina-v{{VERSION}}.dmg`
  (macOS) and `.../Lumina-v{{VERSION}}-linux-amd64.deb` (Linux). The main part is
  labelled and linked for the detected OS (reuse the current UA check: Mac / Linux;
  anything else gets "Download" linking to `https://github.com/raysca/lumina/releases`).
  ▾ opens a menu: macOS (.dmg), Linux (.deb), All releases (`/releases`). Without JS
  the main part reads "Download" and links to `/releases`; ▾ is hidden. Platform cards
  link to the same file URLs.
- **FAQ.** Keep the current six questions, restyled, after Download; correct the
  wording (open source; macOS preview is unsigned) and add one question: "macOS says
  Lumina can't be opened" with the Gatekeeper steps. Keep build-from-source snippet in
  the Download section.
- **Motion.** None required. Optional subtle fade-up on section headings only if it
  never hides content without JS (start visible; enhance with a class added by JS) and
  is off under reduced motion.
- **Nav.** Glass bar as in the mockup; links: Privacy, Speed, Photos, Video, Download;
  GitHub icon button. Keep the current "solid after scroll" behaviour.
- **Remove** the old tabs, map reveal and key-highlight scripts from `site.js` once their
  markup is gone.

## Verification

- `sh site/build.sh /tmp/site` succeeds; every referenced asset exists in the output
  (a link check over `src`/`href` in the built `index.html`).
- Screenshots at 1440, 1024 and 390 px wide match the mockup intent; render once with
  JavaScript disabled and confirm all text and images are visible.
- Keyboard pass: Tab through nav, buttons, the ▾ menu (Enter/Escape), FAQ `details`.
- Grep the built page for forbidden words (GStreamer, ffmpeg, yt-dlp, curl, Homebrew,
  "source-available", "notarised", "HLS", "m3u8") and for any `http` asset URL other than links.
