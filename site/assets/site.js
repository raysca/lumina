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
})();
