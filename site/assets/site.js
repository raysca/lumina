// Lumina product page. Without this script the page is complete: every
// download button links to the releases page. With it, the main button
// offers the file for the visitor's OS, the ▾ menu lists every platform,
// shortcuts show Linux keys on Linux, shown keys light up when pressed,
// the sidecar diagram writes itself in, and the nav turns solid on scroll.
(function () {
  "use strict";

  // Phones and tablets get the releases page, never a desktop installer.
  // iPhone and iPad browsers say "like Mac OS X", Android says "Linux", and
  // iPadOS Safari can claim to be a Mac outright, so check touch too. The
  // only Linux package is amd64, so other Linux machines get the list.
  function detectOs(ua, touchPoints) {
    if (/iPhone|iPad|iPod|Android/i.test(ua)) return null;
    if (/Macintosh|Mac OS X/.test(ua)) return touchPoints > 1 ? null : "mac";
    if (/Linux|X11/.test(ua)) return /x86_64|amd64/.test(ua) ? "linux" : null;
    return null;
  }

  var os = detectOs(navigator.userAgent, navigator.maxTouchPoints || 0);
  var labels = { mac: "Download for macOS", linux: "Download for Linux" };

  function setupSplit(split) {
    var main = split.querySelector("[data-download]");
    var more = split.querySelector(".split-more");
    var menu = split.querySelector(".split-menu");
    var file = os && menu.querySelector('[data-os-link="' + os + '"]');
    if (file) {
      main.href = file.href;
      main.querySelector("[data-download-label]").textContent = labels[os];
    }
    more.hidden = false;

    function setOpen(open) {
      menu.hidden = !open;
      more.setAttribute("aria-expanded", String(open));
    }
    more.addEventListener("click", function () { setOpen(menu.hidden); });
    split.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && !menu.hidden) { setOpen(false); more.focus(); }
    });
    document.addEventListener("click", function (e) {
      if (!menu.hidden && !split.contains(e.target)) setOpen(false);
    });
  }
  Array.prototype.forEach.call(document.querySelectorAll(".split"), setupSplit);

  var card = os && document.querySelector('.platform[data-os="' + os + '"]');
  if (card) {
    card.classList.add("mine");
    var badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = "Your platform";
    card.querySelector(".body").insertBefore(badge, card.querySelector("h3"));
  }

  if (os === "linux") {
    Array.prototype.forEach.call(document.querySelectorAll("[data-linux-key]"), function (el) {
      el.textContent = el.getAttribute("data-linux-key");
    });
  }

  // The culling keys shown on the page light up when pressed, so a visitor
  // can feel the keyboard flow before installing anything.
  var keys = document.querySelectorAll("kbd");
  document.addEventListener("keydown", function (e) {
    if (e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    Array.prototype.forEach.call(keys, function (k) {
      if (k.textContent.toLowerCase() !== e.key.toLowerCase()) return;
      k.classList.add("hit");
      setTimeout(function () { k.classList.remove("hit"); }, 250);
    });
  });

  // Write the sidecars in once the folder diagram is mostly on screen.
  var xmp = document.querySelector(".xmp-card");
  if (xmp && "IntersectionObserver" in window) {
    xmp.classList.add("armed");
    var io = new IntersectionObserver(function (entries) {
      if (!entries[0].isIntersecting) return;
      xmp.classList.add("in");
      io.disconnect();
    }, { threshold: 0.6 });
    io.observe(xmp);
  }

  var nav = document.querySelector(".nav");
  function onScroll() { nav.classList.toggle("solid", window.scrollY > 24); }
  window.addEventListener("scroll", onScroll, { passive: true });
  onScroll();
})();
