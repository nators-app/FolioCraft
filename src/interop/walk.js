// 그려진 페이지를 물건(칸 · 글 · 그림 · 도형 · 표) 목록으로 읽음. 단위 px(1/96인치), 자리는 페이지 왼쪽 위에서.
// window.__pasWalk(i) = i번째 페이지 하나, window.__pasImg(n) = 그 페이지들이 쓴 그림 하나(data 주소)
(() => {
  const sheets = [...document.querySelectorAll('.pwrap:not(.prtoff) .sheet')].filter(s => s.offsetWidth);
  const srcs = [], ix = new Map();
  const imgNo = s => { if (!ix.has(s)) { ix.set(s, srcs.length); srcs.push(s); } return ix.get(s); };
  const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const cc = new Map();
  // 색 → [#rrggbb, 진하기]
  const color = s => {
    if (!s || s === 'none' || s === 'transparent') return null;
    if (cc.has(s)) return cc.get(s);
    let r = null; const m = s.match(/^rgba?\(([\d.]+)[, ]+([\d.]+)[, ]+([\d.]+)(?:[,/ ]+([\d.]+)(%)?)?\)$/);
    if (m) { const a = m[4] === undefined ? 1 : +m[4] / (m[5] ? 100 : 1); r = ['#' + [1, 2, 3].map(i => Math.round(+m[i]).toString(16).padStart(2, '0')).join(''), a]; }
    else { cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = s; cv.fillRect(0, 0, 1, 1); const d = cv.getImageData(0, 0, 1, 1).data; r = ['#' + [0, 1, 2].map(i => d[i].toString(16).padStart(2, '0')).join(''), d[3] / 255]; }
    if (r[1] <= 0.004) r = null;
    cc.set(s, r); return r;
  };
  const n2 = v => Math.round(v * 100) / 100;
  const px = v => parseFloat(v) || 0;

  // 앞뒤 꾸밈(::before · ::after)은 자리를 잴 수 없어 진짜 요소로 바꿈
  const real = root => {
    const st = document.createElement('style'); st.textContent = '.pasx0::before{content:none!important;display:none!important}.pasx1::after{content:none!important;display:none!important}'; document.head.append(st);
    const todo = [];
    for (const e of root.querySelectorAll('*')) {
      if (e.namespaceURI !== 'http://www.w3.org/1999/xhtml' || /^(IMG|BR|INPUT|CANVAS|COL|COLGROUP|TABLE|TBODY|THEAD|TR)$/.test(e.tagName)) continue;
      for (const [i, w] of ['::before', '::after'].entries()) {
        const c = getComputedStyle(e, w); if (!c.content || c.content === 'none' || c.content === 'normal' || c.display === 'none') continue;
        const t = c.content.match(/^"((?:[^"\\]|\\.)*)"/); const css = {}; for (const p of c) css[p] = c.getPropertyValue(p);
        todo.push([e, i, css, t ? t[1].replace(/\\(.)/g, '$1') : '']);
      }
    }
    for (const [e, i, css, t] of todo) {
      const s = document.createElement('span'); for (const p in css) if (p !== 'content') s.style.setProperty(p, css[p]);
      if (css.display === 'inline') { s.style.width = 'auto'; s.style.height = 'auto'; }
      s.textContent = t; e.classList.add(i ? 'pasx1' : 'pasx0'); i ? e.append(s) : e.prepend(s);
    }
  };

  const inline = (e, cs) => cs.display === 'inline' || cs.display === 'contents';
  const cut = (a, b) => { if (!b) return a; const x = Math.max(a[0], b[0]), y = Math.max(a[1], b[1]); return [x, y, Math.min(a[0] + a[2], b[0] + b[2]) - x, Math.min(a[1] + a[3], b[1] + b[3]) - y]; };

  const page = sheet => {
    const R0 = sheet.getBoundingClientRect(), Z = R0.width / sheet.offsetWidth || 1, items = [];
    const rel = r => [(r.left - R0.left) / Z, (r.top - R0.top) / Z, r.width / Z, r.height / Z];
    let turn = null; // 지금 돌려진 칸 안이면 {a, cx, cy}
    const push = (o, cx) => {
      for (const k of ['x', 'y', 'w', 'h']) o[k] = n2(o[k]);
      if (cx.op < 0.999) o.op = n2(cx.op);
      if (cx.k) o.k = cx.k; if (cx.nm) o.nm = cx.nm;
      if (turn) o.turn = turn;
      items.push(o);
    };
    const box = (e, cs, cx) => {
      let r = rel(e.getBoundingClientRect()); if (r[2] <= 0 || r[3] <= 0) return;
      const c = cut(r, cx.clip); if (c[2] <= 0.05 || c[3] <= 0.05) return;
      const o = { t: 'r', x: c[0], y: c[1], w: c[2], h: c[3] };
      const f = color(cs.backgroundColor); if (f) o.f = f;
      const g = cs.backgroundImage;
      if (g.includes('linear-gradient(')) {
        const cs2 = g.match(/rgba?\([^)]*\)|#[0-9a-f]{3,8}/gi) || [], an = g.match(/(-?[\d.]+)deg/), to = g.match(/gradient\(to ([a-z ]+),/);
        if (cs2.length > 1) { const a = color(cs2[0]), b = color(cs2[cs2.length - 1]); if (a || b) o.g = { a: an ? +an[1] : to ? ({ top: 0, right: 90, bottom: 180, left: 270, 'right bottom': 135, 'bottom right': 135, 'top right': 45, 'right top': 45, 'left bottom': 225, 'bottom left': 225, 'left top': 315, 'top left': 315 })[to[1].trim()] ?? 180 : 180, from: a || [b[0], 0], to: b || [a[0], 0] }; }
      } else if (/^url\(/.test(g)) {
        const u = g.match(/^url\("?(.*?)"?\)/)[1], q = document.createElement('img'); q.src = u; const nw = q.naturalWidth, nh = q.naturalHeight; let W = c[2], H = c[3];
        if (nw && /cover|contain/.test(cs.backgroundSize)) { const s = cs.backgroundSize === 'cover' ? Math.max(W / nw, H / nh) : Math.min(W / nw, H / nh); W = nw * s; H = nh * s; }
        if (o.f) push({ ...o }, cx);
        push({ t: 'i', n: imgNo(u), x: c[0] + (c[2] - W) / 2, y: c[1] + (c[3] - H) / 2, w: W, h: H, clip: c.map(n2) }, cx); delete o.f;
      }
      const b = ['Top', 'Right', 'Bottom', 'Left'].map(s => { const w = px(cs['border' + s + 'Width']), st = cs['border' + s + 'Style'], k = color(cs['border' + s + 'Color']); return w > 0 && st !== 'none' && st !== 'hidden' && k ? [n2(w), k[0], k[1], st] : 0; });
      if (b.some(x => x)) o.b = b;
      else if (cs.outlineStyle !== 'none' && px(cs.outlineWidth) > 0) { const k = color(cs.outlineColor); if (k) { const l = [n2(px(cs.outlineWidth)), k[0], k[1], cs.outlineStyle]; o.b = [l, l, l, l]; } }
      const rd = px(cs.borderTopLeftRadius); if (rd > 0.5) o.rad = n2(cs.borderTopLeftRadius.includes('%') ? Math.min(c[2], c[3]) * rd / 100 : Math.min(rd, c[2] / 2, c[3] / 2));
      if (o.f || o.g || o.b) push(o, cx);
    };
    // 글 조각의 모양
    const face = e => {
      const c = getComputedStyle(e), k = color(c.color) || ['#000000', 1], r = { f: c.fontFamily.split(',')[0].replace(/["']/g, '').trim(), z: n2(px(c.fontSize)), w: +c.fontWeight || 400, c: k[0] };
      if (k[1] < 0.999) r.ca = n2(k[1]);
      r.l = n2(c.lineHeight === 'normal' ? px(c.fontSize) * 1.2 : px(c.lineHeight)); if (c.fontStyle !== 'normal') r.i = 1; if (px(c.letterSpacing)) r.ls = n2(px(c.letterSpacing));
      const d = (() => { let s = ''; for (let p = e; p && p !== sheet; p = p.parentElement) { const q = getComputedStyle(p); s += q.textDecorationLine + ' '; if (!inline(p, q)) break; } return s; })();
      if (d.includes('underline')) r.u = 1; if (d.includes('line-through')) r.s = 1;
      const v = c.verticalAlign; if (v === 'super' || e.closest('sup')) r.v = 1; else if (v === 'sub' || e.closest('sub')) r.v = -1;
      if (c.textTransform === 'uppercase') r.up = 1;
      return r;
    };
    // 이어진 글 마디들 → 문단들 [[조각..]..]
    const paras = nodes => {
      const ps = [[]]; let last = ' ';
      const go = nd => {
        if (nd.nodeType === 3) {
          const p = nd.parentElement, ws = getComputedStyle(p).whiteSpace, keep = /pre|break-spaces/.test(ws); let t = nd.data;
          if (!keep) { t = t.replace(/[ \t\r\n\f]+/g, ' '); if (/\s$/.test(last) || last === '\n') t = t.replace(/^ /, ''); }
          if (!t) return; last = t.slice(-1);
          const a = face(p), parts = keep && ws !== 'nowrap' ? t.split('\n') : [t];
          parts.forEach((x, i) => { if (i) ps.push([]); x = a.up ? x.toUpperCase() : x; if (x) ps[ps.length - 1].push({ ...a, t: x }); });
        } else if (nd.nodeType === 1) {
          if (nd.tagName === 'BR') { ps.push([]); last = '\n'; return; }
          const c = getComputedStyle(nd); if (c.display === 'none' || c.visibility === 'hidden') return;
          const gap = (a, b) => { const v = px(c[a]) + px(c[b]); const p = ps[ps.length - 1]; if (Math.abs(v) > 0.6 && p.some(r => r.t.trim())) { const r = face(nd); cv.font = `${r.w} ${r.z}px "${r.f}"`; r.t = ' '; r.ls = n2(v - cv.measureText(' ').width); r.gp = 1; delete r.u; delete r.s; p.push(r); } };
          gap('marginLeft', 'paddingLeft'); nd.childNodes.forEach(go); gap('marginRight', 'paddingRight');
        }
      };
      nodes.forEach(go);
      for (const p of ps) { while (p.length && p[p.length - 1].gp) p.pop(); if (!p.length) continue; const e = p[p.length - 1]; e.t = e.t.replace(/ +$/, ''); }
      while (ps.length > 1 && !ps[ps.length - 1].some(r => r.t)) ps.pop();
      return ps;
    };
    const words = (el, cs, nodes, cx, flex) => {
      const rg = document.createRange(); rg.setStartBefore(nodes[0]); rg.setEndAfter(nodes[nodes.length - 1]);
      const rs = [...rg.getClientRects()].filter(r => r.width > 0.1 && r.height > 0.1); if (!rs.length) return;
      const ps = paras(nodes); if (!ps.some(p => p.some(r => r.t.trim()))) return;
      const S = (el.getBoundingClientRect().height / Z) / (el.offsetHeight || 1) || 1, big = Math.max(...ps.flat().map(r => r.z)); if (big * S < 3) return; // PDF 책갈피용으로 숨긴 글
      const tops = []; for (const r of rs.map(rel)) { const m = r[1] + r[3] / 2; if (!tops.some(t => Math.abs(t - m) < big * S * 0.55)) tops.push(m); }
      tops.sort((a, b) => a - b);
      const lh = cs.lineHeight === 'normal' ? big * 1.2 : px(cs.lineHeight), u = rel(rg.getBoundingClientRect()), er = rel(el.getBoundingClientRect());
      const li = cs.display === 'list-item' && cs.listStyleType !== 'none';
      let x = er[0] + (px(cs.paddingLeft) + px(cs.borderLeftWidth)) * S, w = er[2] - (px(cs.paddingLeft) + px(cs.paddingRight) + px(cs.borderLeftWidth) + px(cs.borderRightWidth)) * S;
      if (flex) { x = u[0]; w = u[2]; }
      let al = cs.textAlign; if (al === 'start' || al === '-webkit-auto') al = 'left'; if (al === 'end') al = 'right';
      if (al.startsWith('-webkit-')) al = al.slice(8);
      if (S !== 1) for (const r of ps.flat()) { r.z = n2(r.z * S); r.l *= S; if (r.ls) r.ls = n2(r.ls * S); }
      // 문단마다 줄 높이가 다르면(큰 제목 + 작은 설명) 따로 적음
      const lhs = ps.map(p => p.length ? Math.max(lh * S, ...p.map(r => r.l)) : lh * S), bl = lhs.some(v => Math.abs(v - lhs[0]) > 0.4) ? lhs.map(v => ({ n: 1, lh: n2(v), al, gap: 0 })) : null, H = tops.length === ps.length ? lhs.reduce((a, b) => a + b, 0) : tops[tops.length - 1] - tops[0] + lhs[0] / 2 + lhs[lhs.length - 1] / 2;
      for (const r of ps.flat()) { delete r.l; delete r.gp; }
      const top = tops[0] - lhs[0] / 2; if (cx.clip && (top + lh * S * 0.6 < cx.clip[1] - 1 || top + lh * S * 0.4 > cx.clip[1] + cx.clip[3] + 1)) return;
      let ln = null; if (window.__pasLines) { ln = []; // 줄마다 자리와 글 (SVG는 줄을 스스로 바꾸지 못함)
        const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), q = document.createRange();
        for (let nd = tw.nextNode(); nd; nd = tw.nextNode()) { if (!nodes.some(m => m === nd || m.contains(nd))) continue; const a = face(nd.parentElement); delete a.l; if (S !== 1) { a.z = n2(a.z * S); if (a.ls) a.ls = n2(a.ls * S); }
          const D = nd.data; for (let i = 0; i < D.length;) { const st = i; i += D.codePointAt(i) > 0xffff ? 2 : 1; q.setStart(nd, st); q.setEnd(nd, i); const b0 = q.getClientRects()[0]; if (!b0 || !b0.width) continue; const b = rel(b0), m = b[1] + b[3] / 2; let ch = D.slice(st, i); if (/\s/.test(ch)) ch = ' '; if (a.up) ch = ch.toUpperCase();
            let l = ln.find(l => Math.abs(l.y - m) < big * S * 0.55); if (!l) { l = { x: b[0], y: m, e: b[0], r: [] }; ln.push(l); } l.x = Math.min(l.x, b[0]); l.e = Math.max(l.e, b[0] + b[2]); const z = l.r[l.r.length - 1]; if (z && z.nd === nd) z.t += ch; else l.r.push({ ...a, t: ch, nd, x: n2(b[0]) }); } }
        for (const l of ln) { l.x = n2(l.x); l.w = n2(l.e - l.x); l.y = n2(l.y); delete l.e; for (const r of l.r) delete r.nd; } }
      push({ ...(ln ? { ln } : {}), t: 't', x, y: top, w, h: H, lh: n2(lhs[0]), ...(bl ? { bl } : {}), al, n: tops.length, tx: [n2(u[0]), n2(u[2])], ps, ...(li ? { li: 1 } : {}), ...(cx.clip && (u[0] < cx.clip[0] - 2 || u[1] < cx.clip[1] - 2 || u[0] + u[2] > cx.clip[0] + cx.clip[2] + 2 || u[1] + u[3] > cx.clip[1] + cx.clip[3] + 2) ? { hid: 1 } : {}) }, cx);
    };
    const pathOf = e => {
      const g = n => { const v = e[n]; return v && v.baseVal ? v.baseVal.value : 0; };
      switch (e.tagName) {
        case 'path': return e.getAttribute('d') || '';
        case 'line': return `M${g('x1')} ${g('y1')}L${g('x2')} ${g('y2')}`;
        case 'polyline': case 'polygon': { const p = [...e.points].map(q => `${q.x} ${q.y}`); return p.length ? 'M' + p.join('L') + (e.tagName === 'polygon' ? 'Z' : '') : ''; }
        case 'rect': { const x = g('x'), y = g('y'), w = g('width'), h = g('height'); let rx = g('rx') || g('ry'); if (!(w > 0 && h > 0)) return ''; rx = Math.min(rx, w / 2, h / 2); return rx > 0 ? `M${x + rx} ${y}H${x + w - rx}A${rx} ${rx} 0 0 1 ${x + w} ${y + rx}V${y + h - rx}A${rx} ${rx} 0 0 1 ${x + w - rx} ${y + h}H${x + rx}A${rx} ${rx} 0 0 1 ${x} ${y + h - rx}V${y + rx}A${rx} ${rx} 0 0 1 ${x + rx} ${y}Z` : `M${x} ${y}H${x + w}V${y + h}H${x}Z`; }
        case 'circle': case 'ellipse': { const cx = g('cx'), cy = g('cy'), a = e.tagName === 'circle' ? g('r') : g('rx'), b = e.tagName === 'circle' ? a : g('ry'); return a > 0 && b > 0 ? `M${cx - a} ${cy}A${a} ${b} 0 1 1 ${cx + a} ${cy}A${a} ${b} 0 1 1 ${cx - a} ${cy}Z` : ''; }
      }
      return '';
    };
    const paint = (v, op, e) => {
      const u = v.match(/^url\(["']?#([^"')]+)/); if (!u) { const k = color(v); return k ? { c: k[0], a: n2(k[1] * op) } : null; }
      const d = document.getElementById(u[1]); if (!d) return null;
      if (/Gradient$/.test(d.tagName)) {
        const st = [...d.querySelectorAll('stop')]; if (!st.length) return null; const f = s => { const c = getComputedStyle(s), k = color(c.stopColor) || ['#000000', 1]; return [k[0], n2(k[1] * +c.stopOpacity * op)]; };
        const g = n => d[n].baseVal.value; let a = 90; if (d.tagName[0] === 'l') a = Math.atan2(g('y2') - g('y1'), g('x2') - g('x1')) * 180 / Math.PI + 90;
        const p = f(st[0]), q = f(st[st.length - 1]); return { c: p[0], a: p[1], g: { a: n2(a), from: p, to: q, r: d.tagName[0] === 'r' ? 1 : 0 } };
      }
      const l = [...d.querySelectorAll('path,line,circle,rect')]; let ink = null, bg = null, lw = 0;
      for (const x of l) { const c = getComputedStyle(x), s = color(c.stroke), f = color(c.fill); if (s) { ink = s; lw = Math.max(lw, px(c.strokeWidth)); } else if (f) { if (x.tagName === 'rect') bg = f; else ink = f; } }
      ink = ink || bg; return ink ? { c: ink[0], a: n2(ink[1] * op), pt: { c: ink[0], b: bg ? bg[0] : 0, k: d.dataset.kind || 'diag', g: d.width.baseVal.value, w: lw || 1 } } : null;
    };
    const vec = (svg, cx0) => {
      const vb = rel(svg.getBoundingClientRect()); let clip = getComputedStyle(svg).overflow === 'visible' ? cx0.clip : cut(vb, cx0.clip);
      let cps = []; const mat = m => [m.a / Z, m.b / Z, m.c / Z, m.d / Z, (m.e - R0.left) / Z, (m.f - R0.top) / Z];
      const go = (e, op) => {
        const cs = getComputedStyle(e); if (cs.display === 'none' || /^(defs|marker|pattern|clipPath|mask|title|desc|style|linearGradient|radialGradient|symbol|script|metadata)$/.test(e.tagName)) return;
        op *= +cs.opacity; const was = [clip, cps], u = cs.clipPath.match(/^url\(["']?#([^"')]+)/), cd = u && document.getElementById(u[1]);
        if (cd && cd.tagName === 'clipPath') { const m = e.getScreenCTM(), l = []; // 오려 내는 모양 (평면을 외곽선으로 오린 것)
          for (const c of cd.children) { let q = c; if (c.tagName === 'use') q = document.getElementById((c.getAttribute('href') || c.getAttribute('xlink:href') || '').slice(1)) || c; const d = pathOf(q), t = c.transform && c.transform.baseVal.consolidate(); if (d && m) l.push({ d, m: mat(t ? m.multiply(t.matrix) : m) }); }
          if (l.length) cps = [...cps, l]; }
        const cx = { ...cx0, op, clip };
        kids(e, op, cs, cx); [clip, cps] = was;
      };
      const kids = (e, op, cs, cx) => {
        if (/^(path|line|polyline|polygon|rect|circle|ellipse)$/.test(e.tagName)) {
          if (cs.visibility === 'hidden') return;
          const d = pathOf(e), m = e.getScreenCTM(); if (!d || !m) return;
          const M = mat(m), k = Math.sqrt(Math.abs(M[0] * M[3] - M[1] * M[2])) || 1;
          const f = /^line$/.test(e.tagName) ? null : paint(cs.fill, +cs.fillOpacity, e), s = paint(cs.stroke, +cs.strokeOpacity, e); if (f && f.pt) { f.pt.g = n2(f.pt.g * k); f.pt.w = n2(f.pt.w * k); } let sw = px(cs.strokeWidth); if (cs.vectorEffect !== 'non-scaling-stroke') sw *= k; else sw /= Z;
          const o = { t: 'v', d, m: M.map(v => Math.round(v * 1e5) / 1e5), x: 0, y: 0, w: 0, h: 0 }; if (f) { o.f = f; if (cs.fillRule === 'evenodd') o.eo = 1; }
          if (s && sw > 0.01) { o.s = { ...s, w: n2(sw) }; const da = cs.strokeDasharray; if (da && da !== 'none') o.s.d = da.split(/[ ,]+/).map(v => n2(px(v) * (cs.vectorEffect === 'non-scaling-stroke' ? 1 : k))); if (cs.strokeLinecap === 'round') o.s.cap = 1; }
          if (o.s) { if (cs.markerStart !== 'none') o.ms = mk(cs.markerStart); if (cs.markerEnd !== 'none') o.me = mk(cs.markerEnd); }
          if (clip) o.cl = clip.map(n2); if (cps.length) o.cp = cps;
          if (o.f || o.s) push(o, cx);
        } else if (e.tagName === 'text') {
          const bb = rel(e.getBoundingClientRect()), m = e.getScreenCTM(), k = m ? Math.hypot(m.a, m.b) / Z : 1, an = cs.textAnchor, rows = [];
          const parts = e.querySelectorAll('tspan').length ? [...e.childNodes].filter(q => q.textContent.trim()) : [e];
          for (const q of parts) { const el = q.nodeType === 1 ? q : e, r = face(el), k2 = color(getComputedStyle(el).fill); r.z = n2(r.z * k); delete r.l; if (k2) r.c = k2[0]; r.t = q.textContent; const y = q.nodeType === 1 ? q.getBoundingClientRect().top : 0; const l = rows[rows.length - 1]; if (l && Math.abs(l.y - y) < 2) l.p.push(r); else rows.push({ y, p: [r] }); }
          const z = Math.max(...rows.flatMap(r => r.p.map(q => q.z)), 1), rot = m ? Math.atan2(m.b, m.a) * 180 / Math.PI : 0; let X = bb[0], Y = bb[1], W = bb[2], H = bb[3];
          if (Math.abs(rot) > 0.5) { const b = e.getBBox(); W = b.width * k; H = b.height * k; X = bb[0] + bb[2] / 2 - W / 2; Y = bb[1] + bb[3] / 2 - H / 2; }
          const o = { t: 't', x: X, y: Y, w: W, h: H, lh: n2(H / rows.length), al: an === 'middle' ? 'center' : an === 'end' ? 'right' : 'left', n: rows.length, tx: [n2(X), n2(W)], ps: rows.map(r => r.p) }; if (Math.abs(rot) > 0.5) o.rot = n2(rot);
          if (rows.some(r => r.p.some(q => q.t.trim()))) push(o, cx);
        } else if (e.tagName === 'image') { const b = rel(e.getBoundingClientRect()), h = e.href.baseVal; if (h) push({ t: 'i', n: imgNo(h), x: b[0], y: b[1], w: b[2], h: b[3], clip: cut(b, clip).map(n2) }, cx); }
        else if (e.tagName === 'foreignObject') [...e.children].forEach(c => walk(c, cx));
        else [...e.children].forEach(c => go(c, op));
      };
      const s0 = cx0.op; [...svg.children].forEach(c => go(c, s0));
    };
    const mk = u => { const m = document.getElementById((u.match(/#([^"')]+)/) || [])[1] || ''); if (!m) return 0; const s = m.querySelector('circle') ? 'dot' : m.querySelector('polyline,line') || (m.querySelector('path') && getComputedStyle(m.querySelector('path')).fill === 'none') ? 'open' : 'arrow'; return s; };
    const pic = (e, cs, cx) => {
      const nw = e.naturalWidth || e.width, nh = e.naturalHeight || e.height; if (!nw || !nh) return;
      const r = rel(e.getBoundingClientRect()), S = r[2] / (e.offsetWidth || 1), pl = px(cs.paddingLeft) * S, pt = px(cs.paddingTop) * S, b = [r[0] + pl, r[1] + pt, r[2] - pl - px(cs.paddingRight) * S, r[3] - pt - px(cs.paddingBottom) * S];
      let W = b[2], H = b[3]; const f = cs.objectFit, a = Math.min(W / nw, H / nh), c = Math.max(W / nw, H / nh);
      if (f === 'contain' || (f === 'scale-down' && a < 1)) { W = nw * a; H = nh * a; } else if (f === 'cover') { W = nw * c; H = nh * c; } else if (f === 'none' || f === 'scale-down') { W = nw; H = nh; }
      const op = cs.objectPosition.split(' ').map((v, i) => { const s = i ? b[3] - H : b[2] - W; return v.endsWith('%') ? s * parseFloat(v) / 100 : px(v); });
      const cl = cut(b, cx.clip); if (cl[2] <= 0.2 || cl[3] <= 0.2) {
        // 용지 밖으로 나간 그림은 담지 않고 수만 알림 (칸에 가려진 것은 세지 않음)
        const q = cx.clip, sw = sheet.offsetWidth, sh = sheet.offsetHeight; if (q && (q[2] <= 0 || q[3] <= 0 || (q[2] >= sw && q[3] >= sh)) && (b[0] > sw + 2 || b[1] > sh + 2 || b[0] + b[2] < -2 || b[1] + b[3] < -2)) push({ t: 'i', n: -1, x: b[0], y: b[1], w: b[2], h: b[3], clip: b.map(n2) }, cx);
        return; }
      const src = e.tagName === 'CANVAS' ? e.toDataURL('image/png') : e.currentSrc || e.src, o = { t: 'i', n: imgNo(src), x: b[0] + op[0], y: b[1] + (op[1] ?? op[0]), w: W, h: H, clip: cl.map(n2) }; if (e.alt) o.alt = e.alt;
      push(o, cx);
    };
    // 표: 칸에 글만 있으면 표 그대로, 아니면 낱낱이
    const table = (e, cx) => {
      if (window.__pasLines || e.querySelector('img,svg,canvas,table')) return false;
      const rows = [...e.rows].filter(r => r.offsetHeight), xs = new Set(), ys = new Set(), cells = []; if (!rows.length) return false;
      for (const r of rows) for (const c of r.cells) {
        const b = rel(c.getBoundingClientRect()), cs = getComputedStyle(c); if (!b[2] || !b[3]) continue;
        for (const d of c.querySelectorAll('*')) { const q = getComputedStyle(d); if (color(q.backgroundColor) || q.position === 'absolute' || (!inline(d, q) && px(q.borderTopWidth) + px(q.borderLeftWidth) > 0)) return false; }
        const ps = []; const add = el => { let run = []; const fl = () => { if (run.length) { const p = paras(run); if (p.some(x => x.some(y => y.t.trim())) || el === c) ps.push(...p); run = []; } }; for (const n of el.childNodes) { if (n.nodeType === 3 || (n.nodeType === 1 && (n.tagName === 'BR' || inline(n, getComputedStyle(n))))) run.push(n); else if (n.nodeType === 1 && getComputedStyle(n).display !== 'none') { fl(); add(n); } } fl(); }; add(c);
        const bd = ['Top', 'Right', 'Bottom', 'Left'].map(s => { const w = px(cs['border' + s + 'Width']), k = color(cs['border' + s + 'Color']), st = cs['border' + s + 'Style']; return w > 0 && st !== 'none' && st !== 'hidden' && k ? [n2(w), k[0], k[1], st] : 0; });
        let al = cs.textAlign; if (al === 'start') al = 'left'; if (al === 'end') al = 'right'; if (al.startsWith('-webkit-')) al = al.slice(8);
        xs.add(Math.round(b[0] * 2) / 2); ys.add(Math.round(b[1] * 2) / 2); xs.add(Math.round((b[0] + b[2]) * 2) / 2); ys.add(Math.round((b[1] + b[3]) * 2) / 2);
        cells.push({ b4: b, f: color(cs.backgroundColor) || color(getComputedStyle(r).backgroundColor) || 0, b: bd, al, va: cs.verticalAlign, pad: ['Top', 'Right', 'Bottom', 'Left'].map(s => n2(px(cs['padding' + s]))), lh: n2(cs.lineHeight === 'normal' ? px(cs.fontSize) * 1.2 : px(cs.lineHeight)), ps });
      }
      const near = s => [...s].sort((a, b) => a - b).reduce((l, v) => { if (!l.length || v - l[l.length - 1] > 1.6) l.push(v); return l; }, []), X = near(xs), Y = near(ys), at = (l, v) => l.reduce((m, q, i) => Math.abs(q - v) < Math.abs(l[m] - v) ? i : m, 0);
      if (X.length < 2 || Y.length < 2) return false;
      const full = new Set();
      for (const c of cells) { const b = c.b4; c.c = at(X, b[0]); c.r = at(Y, b[1]); c.cs = Math.max(1, at(X, b[0] + b[2]) - c.c); c.rs = Math.max(1, at(Y, b[1] + b[3]) - c.r); delete c.b4; for (let i = 0; i < c.rs; i++) for (let j = 0; j < c.cs; j++) { const k = (c.r + i) + '_' + (c.c + j); if (full.has(k)) return false; full.add(k); } }
      push({ t: 'tb', x: X[0], y: Y[0], w: X[X.length - 1] - X[0], h: Y[Y.length - 1] - Y[0], cols: X.slice(1).map((v, i) => n2(v - X[i])), rows: Y.slice(1).map((v, i) => n2(v - Y[i])), cells }, cx);
      return true;
    };
    const walk = (e, cx) => {
      const cs = getComputedStyle(e); if (cs.display === 'none' || /^(SCRIPT|STYLE|TEMPLATE|BUTTON|INPUT|SELECT|TEXTAREA)$/.test(e.tagName)) return;
      const op = cx.op * +cs.opacity; if (op < 0.004) return; cx = { ...cx, op };
      if (e.classList.contains('blk')) { cx.k = e.dataset.k || e.id || ''; const l = e.querySelector('.ttl, .lab'); cx.nm = (l ? l.textContent : '').trim().slice(0, 40); }
      // 돌린 칸: 잠깐 바로 세워 읽고, 돌린 만큼을 따로 적음
      if (cs.transform !== 'none') {
        const m = new DOMMatrix(cs.transform), a = Math.atan2(m.b, m.a) * 180 / Math.PI, flip = m.a * m.d - m.b * m.c < 0, sc = Math.hypot(m.a, m.b);
        if (Math.abs(a) > 0.05 || flip) {
          const o = cs.transformOrigin.split(' ').map(px), old = [e.style.getPropertyValue('transform'), e.style.getPropertyPriority('transform')], was = turn;
          e.style.setProperty('transform', sc > 0.001 && Math.abs(sc - 1) > 0.001 ? `translate(${m.e}px,${m.f}px) scale(${sc})` : `translate(${m.e}px,${m.f}px)`, 'important');
          const r = rel(e.getBoundingClientRect()), k = e.offsetWidth ? r[2] / e.offsetWidth : 1;
          turn = { a: n2(flip ? Math.atan2(-m.b, -m.a) * 180 / Math.PI : a), cx: n2(r[0] + o[0] * k), cy: n2(r[1] + o[1] * k), ...(flip ? { fl: 1 } : {}), ...(was ? { up: was } : {}) };
          inner(e, cs, { ...cx, clip: null }); turn = was; e.style.setProperty('transform', old[0], old[1]); return;
        }
      }
      inner(e, cs, cx);
    };
    const inner = (e, cs, cx) => {
      if (e.tagName === 'svg') return vec(e, cx);
      const vis = cs.visibility !== 'hidden';
      if (e !== sheet || color(cs.backgroundColor)) if (vis) box(e, cs, cx);
      if (e.tagName === 'IMG' || e.tagName === 'CANVAS') { if (vis) pic(e, cs, cx); return; }
      if (e.tagName === 'TABLE' && table(e, cx)) return;
      if (/hidden|clip|auto|scroll/.test(cs.overflowX + cs.overflowY)) cx = { ...cx, clip: cut(rel(e.getBoundingClientRect()), cx.clip) };
      const flex = /flex|grid/.test(cs.display); let run = []; const later = [];
      const fl = () => { if (run.length && vis) words(e, cs, run, cx, flex || mixed); run = []; };
      const kids = [...e.childNodes], mixed = kids.some(n => n.nodeType === 1 && /^inline-/.test(getComputedStyle(n).display));
      for (const n of kids) {
        if (n.nodeType === 3) { if (flex) { fl(); if (n.data.trim()) { run = [n]; fl(); } } else run.push(n); continue; }
        if (n.nodeType !== 1) continue;
        const c = getComputedStyle(n);
        if (n.tagName === 'BR') { run.push(n); continue; }
        if (c.display === 'none') continue;
        if (!flex && inline(n, c) && c.position === 'static' && !n.querySelector('img,svg,canvas') && !/^(IMG|svg|CANVAS)$/.test(n.tagName)) { if (color(c.backgroundColor) && vis) box(n, c, cx); run.push(n); continue; }
        fl(); const z = c.position === 'static' && !flex ? 0 : parseInt(c.zIndex) || 0; if (z > 0 || (z === 0 && c.position !== 'static')) later.push([z, n]); else walk(n, cx);
      }
      fl(); later.sort((a, b) => a[0] - b[0]); for (const [, n] of later) walk(n, cx);
    };
    walk(sheet, { op: 1, clip: [0, 0, sheet.offsetWidth, sheet.offsetHeight], k: '', nm: '' });
    return { p: +(sheet.dataset.p ?? -1), nm: sheet.getAttribute('aria-label') || '', w: n2(sheet.offsetWidth), h: n2(sheet.offsetHeight), items };
  };
  window.__pasWalk = i => { const s = sheets[i]; if (!s) return 'null'; real(s); return JSON.stringify(page(s)); };
  window.__pasImg = async n => { const s = srcs[n]; if (!s) return '';
    if (/^data:image\/svg/.test(s) || /\.svg([?#]|$)/i.test(s)) { const i = new Image(); i.src = s; await i.decode(); const c = document.createElement('canvas'), k = Math.min(4, 4000 / Math.max(i.naturalWidth, i.naturalHeight, 1)); c.width = i.naturalWidth * k; c.height = i.naturalHeight * k; c.getContext('2d').drawImage(i, 0, 0, c.width, c.height); return c.toDataURL('image/png'); }
    if (s.startsWith('data:')) return s; const b = await (await fetch(s)).blob(); return await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(b); }); };
  return sheets.length;
})()
