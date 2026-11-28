// Highlights the packages that fit this device. The list stays complete and works without this file.
(function () {
  var ua = navigator.userAgent;
  var kinds = /Android/i.test(ua) ? ['apk'] : /Linux|X11/i.test(ua) ? ['flatpak', 'appimage'] : [];
  var note = document.getElementById('detected');
  if (!kinds.length) {
    if (note) { note.textContent = 'Desktop packages are for Linux. On this device, use the web app or the Android build.'; note.hidden = false; }
    return;
  }
  var items = document.querySelectorAll('.pk li');
  for (var i = 0; i < items.length; i++) {
    if (kinds.indexOf(items[i].getAttribute('data-kind')) >= 0) items[i].setAttribute('data-mine', '');
  }
  if (note) { note.textContent = 'Highlighted: packages that fit this device.'; note.hidden = false; }
})();
