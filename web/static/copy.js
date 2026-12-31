// The copy button on the pages that ship without the app's JavaScript. The site's routes are prerendered with
// csr = false, so a Svelte click handler never exists there: this file is the handler. A page that cannot run a
// script still shows the command in a <code> block, so nothing depends on this succeeding.
(function () {
  function label(el, text, aria) {
    el.setAttribute('aria-label', aria);
    var span = el.querySelector('span');
    if (span) span.textContent = text;
  }
  document.addEventListener('click', function (ev) {
    var el = ev.target && ev.target.closest ? ev.target.closest('[data-copy]') : null;
    if (!el) return;
    var text = el.getAttribute('data-copy') || '';
    var done = function (ok) {
      label(el, ok ? 'Copied' : 'Copy blocked', ok ? 'Copied' : 'Copy blocked by the browser');
      setTimeout(function () { label(el, 'Copy', 'Copy the command'); }, ok ? 1800 : 4000);
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { done(true); }, function () { fallback(); });
    } else {
      fallback();
    }
    function fallback() {
      var t = document.createElement('textarea');
      t.value = text;
      document.body.appendChild(t);
      t.select();
      var ok = false;
      try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
      t.remove();
      done(ok);
    }
  });
})();
