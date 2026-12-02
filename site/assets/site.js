// Lumina product page: offline map reveal, culling key sequence, and OS adaptation.
// Runs locally with zero network requests.
(function () {
  "use strict";
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Offline map pin pop-in when scrolled into view.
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

  // Solid nav after scrolling past the top.
  var nav = document.querySelector(".nav");
  var ticking = false;
  function onScroll() {
    if (nav) nav.classList.toggle("solid", window.scrollY > 24);
    ticking = false;
  }
  window.addEventListener("scroll", function () {
    if (!ticking) { ticking = true; requestAnimationFrame(onScroll); }
  }, { passive: true });
  onScroll();

  // Dealt moment: culling key sequence.
  var keys = document.querySelectorAll(".keys kbd");
  if (keys.length && !reduce) {
    var i = 0;
    setInterval(function () {
      keys.forEach(function (k) { k.classList.remove("lit"); });
      keys[i % keys.length].classList.add("lit");
      i++;
    }, 1100);
  }

  // Highlight supported downloadable platform and adapt shortcut labels for Linux.
  var ua = navigator.userAgent;
  var os = /Mac/.test(ua) ? "mac" : (/Linux|X11/.test(ua) && !/Android/.test(ua)) ? "linux" : null;
  if (os) {
    var card = document.querySelector('.platform[data-os="' + os + '"]');
    if (card) card.classList.add("mine");
    var hero = document.getElementById("hero-download");
    if (hero && os === "mac") hero.textContent = "Download for macOS";
    if (hero && os === "linux") hero.textContent = "Download for Linux";
  }
  if (os === "linux") {
    document.querySelectorAll("[data-linux-key]").forEach(function (el) {
      el.textContent = el.getAttribute("data-linux-key");
    });
  }
})();
