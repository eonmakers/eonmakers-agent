// What a visitor can see now: words, text that is cut or tiny, and controls that are hard to use.
(touch) => {
  const seen = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 1;
  const name = (e) => (e.getAttribute('aria-label') || e.labels?.[0]?.textContent || e.textContent || e.title || e.tagName).trim().slice(0, 40);
  const scrolls = (e) => { for (let p = e.parentElement; p; p = p.parentElement) { const s = getComputedStyle(p); if (/auto|scroll/.test(s.overflowY + s.overflowX)) return true; } return false; };
  const out = { words: 0, wide: document.documentElement.scrollWidth > innerWidth + 1, outside: [], cut: [], small: [], tiny: [], unnamed: [] };
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const done = new Set();
  while (walk.nextNode()) {
    const e = walk.currentNode.parentElement, text = walk.currentNode.textContent.trim();
    if (!text || ['SCRIPT', 'STYLE', 'NOSCRIPT'].includes(e.tagName) || !seen(e)) continue;
    out.words += /[\u3040-\u9fff]/.test(text) ? Math.ceil(text.length / 2) : text.split(/\s+/).length;
    if (done.has(e)) continue;
    done.add(e);
    if (parseFloat(getComputedStyle(e).fontSize) < 12) out.small.push(text.slice(0, 40));
    if (e.scrollWidth > e.clientWidth + 2 && /hidden|clip/.test(getComputedStyle(e).overflowX)) out.cut.push(text.slice(0, 40));
  }
  for (const e of document.querySelectorAll('button, a[href], input, select, textarea, [role=button], [role=slider]')) {
    if (!seen(e)) continue;
    const r = e.getBoundingClientRect();
    if (!(e.getAttribute('aria-label') || e.labels?.length || e.textContent.trim() || e.title || e.getAttribute('aria-labelledby'))) out.unnamed.push(e.outerHTML.slice(0, 80));
    if ((r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) && !scrolls(e)) out.outside.push(name(e));
    // Its own size, not that of a moment in an animation.
    const w = e.offsetWidth ?? r.width, h = e.offsetHeight ?? r.height;
    if (touch && (w < 40 || h < 40)) out.tiny.push(`${name(e)} ${Math.round(w)}x${Math.round(h)}`);
  }
  return out;
}
