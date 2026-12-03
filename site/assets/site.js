// Lumina product page: OS adaptation and a solid nav after scrolling.
// Runs locally with zero network requests.
(function () {
  "use strict";

  // Solid nav after scrolling past the top.
  var nav = document.querySelector(".nav");
  var ticking = false;
  function onScroll() {
    if (nav) nav.classList.toggle("solid", window.scrollY > 24);
    ticking = false;
  }
  window.addEventListener("scroll", function () {
    if (!ticking) {
      ticking = true;
      requestAnimationFrame(onScroll);
    }
  }, { passive: true });
  onScroll();

  // The download button names the visitor's platform, and the matching
  // platform card is marked as the current one.
  var ua = navigator.userAgent;
  var os = /Mac/.test(ua) ? "mac" : (/Linux|X11/.test(ua) && !/Android/.test(ua)) ? "linux" : null;
  var label =
    os === "mac" ? "Download for macOS" : os === "linux" ? "Download for Linux" : "Download";

  document.querySelectorAll("[data-download]").forEach(function (button) {
    button.setAttribute("data-os", os || "other");
    var text = button.querySelector("[data-download-label]");
    if (text) text.textContent = label;
  });

  document.querySelectorAll(".platform[data-os]").forEach(function (card) {
    if (card.getAttribute("data-os") === os) card.classList.add("mine");
  });

  var heroDownload = document.getElementById("hero-download");
  if (heroDownload && (os === "mac" || os === "linux")) {
    heroDownload.textContent = label;
  }
  if (os === "linux") {
    document.querySelectorAll("[data-linux-key]").forEach(function (el) {
      el.textContent = el.getAttribute("data-linux-key");
    });
  }

  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var map = document.querySelector(".map");
  if (map) {
    if ("IntersectionObserver" in window && !reduce) {
      var io = new IntersectionObserver(function (entries) {
        entries.forEach(function (e) {
          if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
        });
      }, { rootMargin: "0px 0px -12% 0px", threshold: 0.15 });
      io.observe(map);
    } else {
      map.classList.add("in");
    }
  }

  var keys = document.querySelectorAll(".keys kbd");
  if (keys.length && !reduce) {
    var i = 0;
    setInterval(function () {
      keys.forEach(function (k) { k.classList.remove("lit"); });
      keys[i % keys.length].classList.add("lit");
      i++;
    }, 1100);
  }

  var tablist = document.querySelector('[role="tablist"]');
  if (tablist) {
    var tabs = Array.prototype.slice.call(tablist.querySelectorAll('[role="tab"]'));
    function activateTab(tab, moveFocus) {
      tabs.forEach(function (t) {
        var selected = t === tab;
        t.setAttribute("aria-selected", selected ? "true" : "false");
        t.setAttribute("tabindex", selected ? "0" : "-1");
        var panel = document.getElementById(t.getAttribute("aria-controls"));
        if (panel) panel.hidden = !selected;
      });
      if (moveFocus) tab.focus();
    }
    tabs.forEach(function (tab, idx) {
      tab.addEventListener("click", function () { activateTab(tab, false); });
      tab.addEventListener("keydown", function (e) {
        var next = null;
        if (e.key === "ArrowRight") next = tabs[(idx + 1) % tabs.length];
        else if (e.key === "ArrowLeft") next = tabs[(idx - 1 + tabs.length) % tabs.length];
        else if (e.key === "Home") next = tabs[0];
        else if (e.key === "End") next = tabs[tabs.length - 1];
        if (next) { e.preventDefault(); activateTab(next, true); }
      });
    });
  }
})();
