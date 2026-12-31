'use strict';

// A page may not paint a surface without the family contour. The runtime already refuses any painted element
// that carries no contour (surface-not-nine-slice) — it strips the paint, names the code and records it — but
// only when something asks it to look. This is that ask: once when the drawing is loaded, and again whenever
// the log grows, so a message bubble is held to the same rule as the buttons in the markup.
(async function audit() {
  const contour = await import('./contour.js');
  await contour.loadContour('./contour.json');
  const run = () => {
    contour.fillContours(document);
    const refused = contour.auditSurfaces(document);
    // T-BUFFY-0031 (2026-12-27): the audit's result belongs to the audit. It stays on
    // body[data-contour-audit] ('held' or 'refused:N') and a console warning, and it does NOT write into
    // #state: that line is app.js's connection status (reading account, the waiting card, offline, the model
    // name). Writing the count there put 'contour refused: 1' where 'offline' had been, and nothing put the
    // connection line back until the next boot stage wrote it.
    document.body.dataset.contourAudit = refused ? 'refused:' + refused : 'held';
    if (refused) console.warn('contour refused: ' + refused);
  };
  if (document.readyState === 'complete') run();
  else window.addEventListener('load', run, { once: true });
  const log = document.getElementById('log');
  if (log) new MutationObserver(run).observe(log, { childList: true, subtree: true });
})();
