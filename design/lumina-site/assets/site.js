// Lumina product page (prototype): the download button names the visitor's
// platform, and the matching platform card is marked as the current one.
// Runs locally with zero network requests.
(function () {
  "use strict";

  var ua = navigator.userAgent;
  var os = /Mac/.test(ua)
    ? "mac"
    : /Linux|X11/.test(ua) && !/Android/.test(ua)
      ? "linux"
      : null;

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
