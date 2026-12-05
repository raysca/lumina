/* ==========================================================================
   Lumina prototype behaviour
   --------------------------------------------------------------------------
   Small, local-only interactions that make the prototype feel alive: the
   mosaic justifies itself from each photo's real aspect ratio, the command
   palette filters and moves with the keyboard, chips can be dismissed and
   segments toggle. No network, no libraries.
   ========================================================================== */

/* Justifies a mosaic: each tile gets the number of grid rows its photo's
   true aspect ratio asks for, so the layout packs like the app's own. */
export function justifyMosaic(mosaic) {
  const cols = +(mosaic.dataset.cols || 4);
  const styles = getComputedStyle(mosaic);
  const gap = parseFloat(styles.columnGap) || 0;
  const rowH = +(mosaic.dataset.row || 10);
  if (!mosaic.clientWidth) return;

  /* CSS sizes the tracks; the script sizes the rows. Both need the same
     column count, so the script owns it. */
  mosaic.style.setProperty("--cols", cols);

  const colW = (mosaic.clientWidth - gap * (cols - 1)) / cols;

  mosaic.querySelectorAll(".tile").forEach((tile) => {
    const img = tile.querySelector("img");
    if (!img || !img.naturalWidth) return;
    const span = +(tile.dataset.cols || 1);
    const w = span * colW + (span - 1) * gap;
    const h = w * (img.naturalHeight / img.naturalWidth);
    const rows = Math.max(1, Math.round((h + gap) / (rowH + gap)));
    tile.style.gridColumn = `span ${span}`;
    tile.style.gridRowEnd = `span ${rows}`;
  });
}

function wireMosaics() {
  const mosaics = Array.from(document.querySelectorAll(".mosaic"));
  if (!mosaics.length) return;

  const run = () => mosaics.forEach(justifyMosaic);

  mosaics.forEach((mosaic) => {
    mosaic.querySelectorAll("img").forEach((img) => {
      if (img.complete && img.naturalWidth) return;
      img.addEventListener("load", run, { once: true });
    });
  });

  run();
  let frame = 0;
  window.addEventListener("resize", () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(run);
  });
}

/* Segmented controls: one active segment. */
function wireSegments() {
  document.querySelectorAll(".segmented").forEach((group) => {
    group.addEventListener("click", (event) => {
      const button = event.target.closest("button");
      if (!button) return;
      group.querySelectorAll("button").forEach((b) => {
        b.setAttribute("aria-pressed", String(b === button));
      });
    });
  });
}

/* Dismissible chips. */
function wireChips() {
  document.addEventListener("click", (event) => {
    const close = event.target.closest(".chip__x");
    if (!close) return;
    const chip = close.closest(".chip");
    if (chip) chip.remove();
  });
}

/* The command palette: type to filter, arrows to move, Enter to run. */
function wirePalette() {
  const palette = document.querySelector(".palette");
  if (!palette) return;

  const input = palette.querySelector("input");
  const rows = Array.from(palette.querySelectorAll(".palette__row"));
  let cursor = 0;

  const paint = () => {
    rows.forEach((row, index) => {
      row.classList.toggle("palette__row--on", index === cursor);
    });
    const active = rows[cursor];
    if (active) active.scrollIntoView({ block: "nearest" });
  };

  const filter = () => {
    const query = input.value.trim().toLowerCase();
    let first = -1;
    rows.forEach((row, index) => {
      const hit = !query || row.textContent.toLowerCase().includes(query);
      row.style.display = hit ? "" : "none";
      if (hit && first === -1) first = index;
    });
    cursor = first === -1 ? 0 : first;
    paint();
  };

  input.addEventListener("input", filter);
  input.addEventListener("keydown", (event) => {
    const visible = rows.filter((row) => row.style.display !== "none");
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      const current = visible.indexOf(rows[cursor]);
      const next = (current + step + visible.length) % visible.length;
      cursor = visible.indexOf(visible[next]);
      paint();
    }
    if (event.key === "Enter") {
      event.preventDefault();
      rows[cursor].classList.add("palette__row--on");
    }
  });

  filter();
}

/* Stars: click a star to set the rating. */
function wireStars() {
  document.addEventListener("click", (event) => {
    const star = event.target.closest(".stars .ic");
    if (!star) return;
    const group = star.closest(".stars");
    const stars = Array.from(group.querySelectorAll(".ic"));
    const index = stars.indexOf(star);
    stars.forEach((s, i) => s.classList.toggle("ic--off", i > index));
  });
}

function boot() {
  wireMosaics();
  wireSegments();
  wireChips();
  wirePalette();
  wireStars();
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", boot);
} else {
  boot();
}
