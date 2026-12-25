// Layout audit for review stills: what the visible text on this frame looks like.
// Returns every visible text run with its rendered size, opacity, colour, line boxes
// and words that wrap across lines. look.rs turns this into problems.
(() => {
  const opacityOf = element => {
    let value = 1;
    for (let node = element; node && node.nodeType === 1; node = node.parentNode) {
      const style = getComputedStyle(node);
      if (style.display === 'none' || style.visibility === 'hidden') return 0;
      value *= parseFloat(style.opacity || '1');
    }
    return value;
  };
  const scaleOf = element => {
    if (element instanceof SVGGraphicsElement && element.getScreenCTM) {
      const m = element.getScreenCTM();
      return m ? Math.hypot(m.a, m.b) : 1;
    }
    const rect = element.getBoundingClientRect();
    return element.offsetWidth ? rect.width / element.offsetWidth : 1;
  };
  window.MOTION_LAYOUT_AUDIT = () => {
    const runs = [];
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.textContent.replace(/\s+/g, ' ').trim();
      const element = node.parentElement;
      if (!text || !element || ['SCRIPT', 'STYLE', 'TITLE'].includes(element.tagName)) continue;
      const opacity = opacityOf(element);
      if (opacity < 0.05) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const lines = [...range.getClientRects()]
        .filter(r => r.width > 0.5 && r.height > 0.5)
        .map(r => [r.left, r.top, r.width, r.height]);
      if (!lines.length) continue;
      const style = getComputedStyle(element);
      const size = parseFloat(style.fontSize) * scaleOf(element);
      // A word whose glyphs sit on two line boxes was broken across lines.
      const broken = [];
      const content = node.textContent;
      const tops = new Set(lines.map(l => Math.round(l[1])));
      if (tops.size > 1) {
        for (const match of content.matchAll(/\S+/g)) {
          if (match[0].length < 2) continue;
          const word = document.createRange();
          word.setStart(node, match.index);
          word.setEnd(node, match.index + match[0].length);
          const rows = new Set([...word.getClientRects()].filter(r => r.width > 0.5).map(r => Math.round(r.top)));
          if (rows.size > 1) broken.push(match[0]);
        }
      }
      const clipped = element.scrollWidth > element.clientWidth + 2 &&
        ['hidden', 'clip'].includes(style.overflowX) && element.clientWidth > 0;
      runs.push({
        text: text.slice(0, 80), size: Math.round(size * 10) / 10, opacity: Math.round(opacity * 100) / 100,
        color: element instanceof SVGElement ? (style.fill && style.fill !== 'none' ? style.fill : style.color) : style.color,
        lines, broken, clipped,
      });
    }
    // A list of fonts of which this computer has none is shown in some other letter shape.
    const pen = document.createElement('canvas').getContext('2d');
    const wide = font => { pen.font = `72px ${font}`; return pen.measureText('mmmmmmmmmmlliWQ@').width; };
    const general = /^(serif|sans-serif|monospace|cursive|fantasy|math|emoji|system-ui|ui-.*|-apple-system|BlinkMacSystemFont)$/;
    const loaded = new Set([...document.fonts].map(f => f.family.replace(/["']/g, '')));
    const has = name => loaded.has(name) || ['serif', 'monospace', 'sans-serif'].some(base => wide(`"${name}", ${base}`) !== wide(base));
    const lists = new Set([...document.querySelectorAll('body, body *')].filter(e => e.textContent.trim()).map(e => getComputedStyle(e).fontFamily));
    const fonts = [...lists].filter(list => {
      const names = list.split(',').map(n => n.trim().replace(/["']/g, '')).filter(n => !general.test(n));
      return names.length && !names.some(has);
    });
    return {width: innerWidth, height: innerHeight, runs, fonts};
  };
})();
