// 페이지 하나를 그림으로 (화면에 보이는 그대로의 지금 상태). 인자: sheet, wmm, hmm, width(px), stamps(도장도 보이기), type
// 화면을 건드리지 않고 복사본을 SVG 안에 넣어 그림 — 다른 페이지가 숨어 있거나 창이 가려져 있어도 됨
return (async () => {
  const t0 = performance.now(), px = 96 / 25.4, W = wmm * px, H = hmm * px, k = width / W;
  const NS = 'http://www.w3.org/1999/xhtml', out = [];
  const b64 = b => new Promise((ok, no) => { const f = new FileReader(); f.onload = () => ok(f.result); f.onerror = no; f.readAsDataURL(b); });
  // 1) 글꼴 · 스타일 (글꼴은 한 번만 만들어 둠)
  let font = window.__pasSnapFont || '', css = '';
  for (const s of document.styleSheets) { if (s.ownerNode && s.ownerNode.id === 'thcss') continue; let r; try { r = s.cssRules; } catch (e) { continue; } for (const x of r) { if (x.type === 5) { if (!window.__pasSnapFont) font += x.cssText + '\n'; } else css += x.cssText + '\n'; } }
  window.__pasSnapFont = font;
  // 2) 페이지 복사 + 바깥 틀(선택자가 맞도록 껍데기만)
  const copy = sheet.cloneNode(true);
  const a = [...sheet.querySelectorAll('img')], c = [...copy.querySelectorAll('img')];
  let miss = 0;
  await Promise.all(a.map(async (im, i) => {
    try {
      if (im.dataset.iq) { im.src = im.dataset.iq; delete im.dataset.iq; }
      if (!im.complete || !im.naturalWidth) { im.loading = 'eager'; await im.decode(); }
      const nw = im.naturalWidth, nh = im.naturalHeight, f = Math.min(1, Math.max(im.offsetWidth || parseFloat(im.style.width) * px || W, 8) * k * 1.25 / nw);
      const cv = document.createElement('canvas'); cv.width = Math.max(1, Math.round(nw * f)); cv.height = Math.max(1, Math.round(nh * f));
      const g = cv.getContext('2d'); g.imageSmoothingQuality = 'high'; g.drawImage(im, 0, 0, cv.width, cv.height);
      c[i].removeAttribute('loading'); c[i].removeAttribute('srcset'); c[i].setAttribute('src', cv.toDataURL('image/webp', 0.92));
    } catch (e) { miss++; c[i].removeAttribute('src'); }
  }));
  const inline = async u => b64(await (await fetch(u)).blob());
  for (const e of copy.querySelectorAll('image')) { const u = e.getAttribute('href') || e.getAttribute('xlink:href') || ''; if (u.startsWith('blob:')) try { e.setAttribute('href', await inline(u)); } catch (x) { miss++; } }
  for (const e of copy.querySelectorAll('[style*="blob:"]')) { const s = e.getAttribute('style'), m = s.match(/blob:[^"')]+/); if (m) try { e.setAttribute('style', s.replace(m[0], await inline(m[0]))); } catch (x) { miss++; } }
  let node = copy;
  for (let p = sheet.parentElement; p && p !== document.body; p = p.parentElement) { const q = p.cloneNode(false); q.classList.remove('tabhide', 'prtoff'); q.appendChild(node); node = q; }
  const body = document.createElementNS(NS, 'body');
  body.setAttribute('class', (document.body.className + ' prt').replace(/\bstamp-hide\b/, ''));
  for (const x of document.body.attributes) if (x.name.startsWith('data-')) body.setAttribute(x.name, x.value);
  body.appendChild(node);
  const root = document.documentElement;
  const rootAttr = [...root.attributes].filter(x => x.name === 'style' || x.name === 'class' || x.name.startsWith('data-')).map(x => x.name + '="' + x.value.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;') + '"').join(' ');
  const more = 'body.prt{margin:0!important}body.prt .sheet{width:' + wmm + 'mm!important;height:' + hmm + 'mm!important}' + (stamps ? 'body.prt .stamps{display:block!important}' : '');
  const x = new XMLSerializer().serializeToString(body);
  const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + Math.round(W * k) + '" height="' + Math.round(H * k) + '" viewBox="0 0 ' + W + ' ' + H + '" ' + rootAttr + '><style>' + esc(font + css + more) + '</style><foreignObject x="0" y="0" width="' + W + '" height="' + H + '">' + x + '</foreignObject></svg>';
  const im = new Image();
  im.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  await im.decode();
  const cv = document.createElement('canvas'); cv.width = Math.round(W * k); cv.height = Math.round(H * k);
  const g = cv.getContext('2d');
  // 글꼴이 처음 한 번은 늦게 붙음 → 두 번 그려 같아질 때까지
  let old = '', data = '';
  for (let i = 0; i < 6; i++) { g.fillStyle = '#fff'; g.fillRect(0, 0, cv.width, cv.height); g.drawImage(im, 0, 0, cv.width, cv.height); data = cv.toDataURL(type, 0.9); if (data === old) break; old = data; await new Promise(r => setTimeout(r, 120)); }
  return JSON.stringify({ data: data.slice(data.indexOf(',') + 1), w: cv.width, h: cv.height, miss: miss, ms: Math.round(performance.now() - t0) });
})();
