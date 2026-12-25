// PDF로 그릴 것을 읽음: walk.js는 「고칠 수 있는 물건」을, 이것은 「보이는 그대로의 그림」을 차례대로 적음. 단위 px, 자리는 페이지 왼쪽 위에서.
// p 길(칠 · 선) · i 그림 · g 글자(글자마다의 자리) · s 흐린 그림자 · ( ) 묶음(투명도 · 섞기) · a 링크 · h 책갈피.  m = 그 물건의 자리표(없으면 페이지 그대로), cl = 오려 내는 모양 번호들
(() => {
  // 인쇄용 꾸밈을 켜고 화면용을 끔: 안내선 · 도장 · 고른 표시는 인쇄용 꾸밈에서 이미 숨겨짐
  const media = rs => { for (const r of rs) if (r.media && r.cssRules) { const t = r.media.mediaText; if (/\bprint\b/.test(t)) r.media.mediaText = 'all'; else if (/^(only )?screen\b/.test(t)) r.media.mediaText = 'not all'; media(r.cssRules); } };
  for (const s of document.styleSheets) try { media(s.cssRules); } catch (e) { }
  const sheets = [...document.querySelectorAll('.pwrap:not(.prtoff) .sheet')].filter(s => s.offsetWidth);
  const srcs = [], ix = new Map(), imgNo = s => { if (!ix.has(s)) { ix.set(s, srcs.length); srcs.push(s); } return ix.get(s); };
  const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true }), cc = new Map(), fm = new Map(), pre = new Map(), dpr = window.devicePixelRatio || 1;
  const n3 = v => Math.round(v * 1000) / 1000, px = v => parseFloat(v) || 0;
  const color = s => {
    if (!s || s === 'none' || s === 'transparent') return null; if (cc.has(s)) return cc.get(s);
    let r; const m = s.match(/^rgba?\(([\d.]+)[, ]+([\d.]+)[, ]+([\d.]+)(?:[,/ ]+([\d.]+)(%)?)?\)$/);
    if (m) r = [m[1], m[2], m[3], m[4] === undefined ? 1 : m[4] / (m[5] ? 100 : 1)].map(Number);
    else { cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = s; cv.fillRect(0, 0, 1, 1); const d = cv.getImageData(0, 0, 1, 1).data; r = [d[0], d[1], d[2], d[3] / 255]; }
    r = r[3] <= 0.004 ? null : ['#' + r.slice(0, 3).map(v => Math.round(v).toString(16).padStart(2, '0')).join(''), n3(r[3])]; cc.set(s, r); return r;
  };
  const urlImg = u => { if (!pre.has(u)) { const q = new Image(); q.src = u; pre.set(u, q); } return pre.get(u); };
  for (const s of sheets) for (const e of s.querySelectorAll('*')) { const b = getComputedStyle(e).backgroundImage; if (b.includes('url(')) for (const m of b.matchAll(/url\("?(.*?)"?\)/g)) urlImg(m[1]); }
  // 글꼴의 위 · 아래 높이 (글자 바닥선을 알려고)
  const metric = c => { const k = `${c.fontStyle} ${c.fontWeight} 1000px ${c.fontFamily}`; if (!fm.has(k)) { cv.font = k; const t = cv.measureText('가'); fm.set(k, [t.fontBoundingBoxAscent / 1000, t.fontBoundingBoxDescent / 1000]); } const [a, d] = fm.get(k), z = px(c.fontSize) * dpr; return [Math.round(a * z) / dpr, Math.round(d * z) / dpr]; };
  const mul = (b, a) => !b ? a : !a ? b : [b[0] * a[0] + b[2] * a[1], b[1] * a[0] + b[3] * a[1], b[0] * a[2] + b[2] * a[3], b[1] * a[2] + b[3] * a[3], b[0] * a[4] + b[2] * a[5] + b[4], b[1] * a[4] + b[3] * a[5] + b[5]];
  // 네모 길 (모서리 [가로, 세로] 넷: 왼위 · 오위 · 오아 · 왼아)
  const rect = (x, y, w, h, r) => {
    const n = n3; if (!r || r.every(q => q[0] <= 0.02 || q[1] <= 0.02)) return `M${n(x)} ${n(y)}H${n(x + w)}V${n(y + h)}H${n(x)}Z`;
    const a = (i, ex, ey) => `A${n(r[i][0])} ${n(r[i][1])} 0 0 1 ${n(ex)} ${n(ey)}`, [p, q, s, t] = r;
    return `M${n(x + p[0])} ${n(y)}H${n(x + w - q[0])}${a(1, x + w, y + q[1])}V${n(y + h - s[1])}${a(2, x + w - s[0], y + h)}H${n(x + t[0])}${a(3, x, y + h - t[1])}V${n(y + p[1])}${a(0, x + p[0], y)}Z`;
  };
  const radii = (cs, w, h) => {
    const r = ['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'].map(s => { const v = cs['border' + s + 'Radius'].split(' '), q = v[1] || v[0]; return [v[0].endsWith('%') ? w * px(v[0]) / 100 : px(v[0]), q.endsWith('%') ? h * px(q) / 100 : px(q)]; });
    if (r.every(q => !q[0] || !q[1])) return null; const k = Math.min(1, w / (r[0][0] + r[1][0] || 1), w / (r[2][0] + r[3][0] || 1), h / (r[0][1] + r[3][1] || 1), h / (r[1][1] + r[2][1] || 1)); return r.map(q => [q[0] * k, q[1] * k]);
  };
  const shrink = (r, b) => r && [[r[0][0] - b[3], r[0][1] - b[0]], [r[1][0] - b[1], r[1][1] - b[0]], [r[2][0] - b[1], r[2][1] - b[2]], [r[3][0] - b[3], r[3][1] - b[2]]].map(q => q.map(v => Math.max(0, v)));
  const args = s => { const o = []; let d = 0, a = 0; for (let i = 0; i < s.length; i++) { if (s[i] === '(') d++; else if (s[i] === ')') d--; else if (s[i] === ',' && !d) { o.push(s.slice(a, i).trim()); a = i + 1; } } o.push(s.slice(a).trim()); return o; };
  // 길이: 「50%」 「3px」 「calc(50% - 1px)」
  const len = (s, full) => { let v = 0; for (const m of s.replace(/\s*([+-])\s+/g, ' $1').matchAll(/([+-]?[\d.]+(?:e-?\d+)?)(%|px)?/g)) v += m[2] === '%' ? full * m[1] / 100 : +m[1]; return v; };
  // 다 비치는 색은 옆의 색을 따라가게 (브라우저가 색을 섞는 방식)
  const clean = st => { const o = []; st.forEach((s, i) => { if (s[2] > 0) { o.push(s); return; } const a = st.slice(0, i).reverse().find(q => q[2] > 0), b = st.slice(i + 1).find(q => q[2] > 0); if (a) o.push([s[0], a[1], 0]); if (b && (!a || a[1] !== b[1])) o.push([s[0], b[1], 0]); if (!a && !b) o.push([s[0], '#000000', 0]); }); return o; };
  // CSS 그라데이션 → 자리 px
  const cssGrad = (g, x, y, w, h) => {
    const m = g.match(/^(repeating-)?(linear|radial)-gradient\((.*)\)$/s); if (!m) return null; const a = args(m[3]); let p, L;
    if (m[2] === 'linear') {
      let an = 180; if (/^-?[\d.]+(deg|turn|rad)$/.test(a[0])) { const v = a.shift(); an = parseFloat(v) * (v.endsWith('turn') ? 360 : v.endsWith('rad') ? 180 / Math.PI : 1); }
      else if (/^to /.test(a[0])) { const t = a.shift(), v = t.includes('top') ? -1 : t.includes('bottom') ? 1 : 0, u = t.includes('left') ? -1 : t.includes('right') ? 1 : 0; an = u && v ? Math.atan2(u * h, -v * w) * 180 / Math.PI : u ? (u > 0 ? 90 : 270) : v > 0 ? 180 : 0; }
      const r = an * Math.PI / 180, s = Math.sin(r), c = -Math.cos(r); L = Math.abs(w * s) + Math.abs(h * c); const cx = x + w / 2, cy = y + h / 2; p = [cx - s * L / 2, cy - c * L / 2, cx + s * L / 2, cy + c * L / 2];
    } else { let cx = x + w / 2, cy = y + h / 2, sh = ''; if (!color(a[0].split(/\s(?![^(]*\))/)[0]) || /^(circle|ellipse|at |closest|farthest)/.test(a[0])) { sh = a.shift(); const at = sh.match(/at (\S+) (\S+)/); if (at) { cx = x + len(at[1], w); cy = y + len(at[2], h); } }
      const dx = Math.max(cx - x, x + w - cx), dy = Math.max(cy - y, y + h - cy); let rx = dx * Math.SQRT2, ry = dy * Math.SQRT2; if (/circle/.test(sh)) rx = ry = Math.hypot(dx, dy); const q = sh.match(/^(?:circle |ellipse )?([\d.]+px)(?: ([\d.]+px))?/); if (q) { rx = px(q[1]); ry = px(q[2] || q[1]); }
      L = rx; const o = { k: 'r', p: [0, 0, 0, 0, 0, rx], m: [1, 0, 0, ry / rx || 1, cx, cy] }; p = o; }
    let st = []; for (const s of a) { const cs = s.match(/^(rgba?\([^)]*\)|color\([^)]*\)|#\w+|[a-z]+)\s*(.*)$/s); if (!cs) continue; const c = color(cs[1]) || ['#000000', 0], ps = cs[2] ? cs[2].match(/calc\([^)]*\)|\S+/g) : [null]; for (const q of ps) st.push([q === null ? null : len(q, L) / (L || 1), c[0], c[1]]); }
    if (st.length < 2) return null; if (st[0][0] === null) st[0][0] = 0; if (st[st.length - 1][0] === null) st[st.length - 1][0] = 1;
    for (let i = 1, hi = st[0][0]; i < st.length; i++) { if (st[i][0] === null) { let j = i; while (st[j][0] === null) j++; const d = (st[j][0] - st[i - 1][0]) / (j - i + 1); for (let k = i; k < j; k++) st[k][0] = st[i - 1][0] + d * (k - i + 1); } if (st[i][0] < hi) st[i][0] = hi; hi = st[i][0]; }
    if (m[1]) { const a0 = st[0][0], d = st[st.length - 1][0] - a0, one = st; if (d * L > 0.05) { st = []; for (let k = Math.floor(-a0 / d) - 1; k * d + a0 < 1 && st.length < 4000; k++) for (const s of one) st.push([s[0] + k * d, s[1], s[2]]); } }
    st = clean(st); // 비치는 정도가 달라지는 곳은 브라우저처럼 투명도를 곱해 섞은 색으로 잘게
    if (st.length < 200) st = st.flatMap((q, i) => { const n = st[i + 1]; if (!n || n[0] - q[0] < 1e-4 || q[1] === n[1] || Math.abs(q[2] - n[2]) < 0.01) return [q]; const v = c => [1, 3, 5].map(j => parseInt(c.slice(j, j + 2), 16)), A = v(q[1]), B = v(n[1]), o = [q]; for (let k = 1; k < 8; k++) { const t = k / 8, al = q[2] + (n[2] - q[2]) * t; o.push([q[0] + (n[0] - q[0]) * t, '#' + A.map((x, j) => Math.round((x * q[2] * (1 - t) + B[j] * n[2] * t) / al).toString(16).padStart(2, '0')).join(''), al]); } return o; });
    st = st.map(s => [Math.round(s[0] * 1e5) / 1e5, s[1], s[2]]); return p.k ? { ...p, st } : { k: 'l', p: p.map(n3), st };
  };
  // 색이 든 그림 글자(이모지): 잉크 색을 바꿔도 그대로인 것. → 그림 주소와 폭(글자 크기 1에 대해), 보통 글자면 null
  const EMO = /\p{Extended_Pictographic}|\p{Regional_Indicator}|\u20e3/u, cut = window.Intl && Intl.Segmenter ? new Intl.Segmenter() : null, em = new Map();
  const emoji = (g, r) => { const z = Math.min(256, Math.max(64, Math.ceil(r.z * 4))), font = `${r.i ? 'italic' : 'normal'} ${r.w} ${z}px ${r.f}`, k = g + font; if (em.has(k)) return em.get(k);
    const c = document.createElement('canvas'), t = c.getContext('2d', { willReadFrequently: true }); t.font = font; const w = t.measureText(g).width; c.width = Math.ceil(w + 0.4 * z); c.height = Math.ceil(1.6 * z); t.font = font;
    const [a, b] = ['#f00', '#00f'].map(q => { t.clearRect(0, 0, c.width, c.height); t.fillStyle = q; t.fillText(g, 0.2 * z, 1.2 * z); return t.getImageData(0, 0, c.width, c.height).data; }), o = a.some(v => v) && a.every((v, i) => v === b[i]) ? { u: c.toDataURL('image/png'), w: c.width / z, h: c.height / z, n: w / z } : null; em.set(k, o); return o; };
  // <use>는 가리키는 것의 사본으로, ::before · ::after는 진짜 요소로 바꿈 (자리를 잴 수 있게)
  const real = root => {
    for (let k = 0; k < 4; k++) for (const u of root.querySelectorAll('use')) { const q = document.getElementById((u.getAttribute('href') || u.getAttribute('xlink:href') || '').slice(1)); if (!q || q.contains(u)) { u.remove(); continue; } if (u.closest('clipPath')) continue;
      const g = document.createElementNS('http://www.w3.org/2000/svg', 'g'); for (const a of u.attributes) if (!/^(x|y|width|height|href|xlink:href|transform)$/.test(a.name)) g.setAttribute(a.name, a.value);
      g.setAttribute('transform', `${u.getAttribute('transform') || ''} translate(${u.x.baseVal.value} ${u.y.baseVal.value})`); let c = q.cloneNode(true); c.removeAttribute('id');
      if (q.tagName === 'symbol') { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); for (const a of c.attributes) s.setAttribute(a.name, a.value); s.append(...c.childNodes); for (const n of ['width', 'height']) s.setAttribute(n, u.getAttribute(n) || '100%'); c = s; } g.append(c); u.replaceWith(g); }
    const st = document.createElement('style'); st.textContent = '.pasx0::before{content:none!important;display:none!important}.pasx1::after{content:none!important;display:none!important}'; document.head.append(st);
    const todo = [];
    for (const e of root.querySelectorAll('*')) {
      if (e.namespaceURI !== 'http://www.w3.org/1999/xhtml' || /^(IMG|BR|INPUT|CANVAS|COL|COLGROUP|TABLE|TBODY|THEAD|TR)$/.test(e.tagName)) continue;
      for (const [i, w] of ['::before', '::after'].entries()) {
        const c = getComputedStyle(e, w); if (!c.content || c.content === 'none' || c.content === 'normal' || c.display === 'none') continue;
        const t = c.content.match(/^"((?:[^"\\]|\\.)*)"/); const css = {}; for (const p of c) css[p] = c.getPropertyValue(p); todo.push([e, i, css, t ? t[1].replace(/\\(.)/g, '$1') : '']);
      }
    }
    for (const [e, i, css, t] of todo) { const s = document.createElement('span'); for (const p in css) if (p !== 'content') s.style.setProperty(p, css[p]); if (css.display === 'inline') { s.style.width = 'auto'; s.style.height = 'auto'; } s.textContent = t; e.classList.add(i ? 'pasx1' : 'pasx0'); i ? e.append(s) : e.prepend(s); }
  };

  const page = sheet => {
    const R0 = sheet.getBoundingClientRect(), z0 = R0.width / (sheet.offsetWidth || 1), Z = Math.abs(z0 - 1) < 0.003 ? 1 : z0; let out = [], M = null; const clips = [], notes = new Set();
    const rel = r => [(r.left - R0.left) / Z, (r.top - R0.top) / Z, r.width / Z, r.height / Z], at = e => rel(e.getBoundingClientRect());
    const mat = m => [m.a / Z, m.b / Z, m.c / Z, m.d / Z, (m.e - R0.left) / Z, (m.f - R0.top) / Z];
    const put = (o, cl, m) => { m = m ? mul(M, m) : M; if (m && !(m[0] === 1 && m[3] === 1 && !m[1] && !m[2] && !m[4] && !m[5])) o.m = m.map(v => Math.round(v * 1e6) / 1e6); if (cl && cl.length) o.cl = cl; out.push(o); };
    const clip = (d, m, eo) => { m = m ? mul(M, m) : M; clips.push({ d, ...(m ? { m: m.map(v => Math.round(v * 1e6) / 1e6) } : {}), ...(eo ? { eo: 1 } : {}) }); return clips.length - 1; };
    const fill = k => ({ c: k[0], a: k[1] });

    // 선 무늬: 브라우저처럼 끝이 딱 맞게 틈을 고름
    const dash = (st, w, L, closed) => { let d = st === 'dashed' ? w * (w >= 3 ? 2 : 3) : w, g = d; if (st === 'dotted' && w > 3) { d = 0; g = 2 * w; } const n0 = Math.floor((closed ? L : L + g) / (d + g)) || 1, gp = n => (L - n * d) / Math.max(1, closed ? n : n - 1), a = gp(n0), b = gp(n0 + 1); g = b <= 0 || Math.abs(a - g) < Math.abs(b - g) ? a : b; return g > 0 ? { d: [n3(d), n3(g)], ...(d ? {} : { cap: 1 }) } : {}; };
    const border = (r, B, cl, mid) => { // B = [두께, 색, 모양]×4 (위 오 아 왼)
      const [x, y, w, h] = r, bw = B.map(b => b ? b[0] : 0), same = B[0] && B.every(b => b && b[0] === B[0][0] && b[1][0] === B[0][1][0] && b[1][1] === B[0][1][1] && b[2] === B[0][2]), rd = r.rd;
      if (same && !mid && !/dashed|dotted|double/.test(B[0][2])) { put({ t: 'p', d: rect(x, y, w, h, rd) + rect(x + bw[3], y + bw[0], w - bw[1] - bw[3], h - bw[0] - bw[2], shrink(rd, bw)), eo: 1, f: fill(B[0][1]) }, cl); return; }
      if (same && rd && !mid && B[0][2] !== 'double') { const k = bw[0] / 2, q = [k, k, k, k], W = w - bw[0], H = h - bw[0], s = shrink(rd, q), L = 2 * (W + H) - s.reduce((a, v) => a + v[0] + v[1] - Math.PI / 2 * Math.sqrt((v[0] * v[0] + v[1] * v[1]) / 2), 0); put({ t: 'p', d: rect(x + k, y + k, W, H, s), s: { ...fill(B[0][1]), w: bw[0], ...dash(B[0][2], bw[0], L, 1) } }, cl); return; }
      const c2 = rd && !mid ? [...(cl || []), clip(rect(x, y, w, h, rd))] : cl;
      B.forEach((b, i) => { if (!b) return; const t = b[0], hz = i % 2 === 0, f = fill(b[1]);
        if (/dashed|dotted/.test(b[2]) || mid) { const o = mid ? 0 : t / 2, e = mid ? t / 2 : 0, l = [[x - e, y + o, x + w + e, y + o], [x + w - o, y - e, x + w - o, y + h + e], [x - e, y + h - o, x + w + e, y + h - o], [x + o, y - e, x + o, y + h + e]][i].map(n3); put({ t: 'p', d: `M${l[0]} ${l[1]}L${l[2]} ${l[3]}`, s: { ...f, w: t, ...(/dashed|dotted/.test(b[2]) ? dash(b[2], t, hz ? w : h) : {}) } }, c2); return; }
        const X = [x, x + w], Y = [y, y + h], I = [x + bw[3], x + w - bw[1]], J = [y + bw[0], y + h - bw[2]], P = p => 'M' + p.map(q => n3(q[0]) + ' ' + n3(q[1])).join('L') + 'Z';
        put({ t: 'p', d: P([[[X[0], Y[0]], [X[1], Y[0]], [I[1], J[0]], [I[0], J[0]]], [[X[1], Y[0]], [X[1], Y[1]], [I[1], J[1]], [I[1], J[0]]], [[X[1], Y[1]], [X[0], Y[1]], [I[0], J[1]], [I[1], J[1]]], [[X[0], Y[1]], [X[0], Y[0]], [I[0], J[0]], [I[0], J[1]]]][i]), f }, c2); });
    };
    const box = (e, cs, cl, r) => {
      const [x, y, w, h] = r; if (w <= 0 || h <= 0) return; const rd = r.rd = radii(cs, w, h), wh = rect(x, y, w, h, rd);
      const col = cs.borderCollapse === 'collapse' && /^T[DH]$/.test(e.tagName), bw = ['Top', 'Right', 'Bottom', 'Left'].map(s => cs['border' + s + 'Style'] === 'none' ? 0 : px(cs['border' + s + 'Width']));
      if (cs.boxShadow !== 'none') for (const s of args(cs.boxShadow).reverse()) { const c = color((s.match(/^(rgba?\([^)]*\)|color\([^)]*\)|#\w+)/) || [])[1]), v = s.replace(/^\S*\([^)]*\)/, '').match(/-?[\d.]+(?=px)/g).map(Number), ins = /inset/.test(s); if (!c) continue; const [ox, oy, b, sp] = v;
        const grow = (r, k) => r && r.map(q => q.map(v => v > 0 ? Math.max(0, v + k) : 0));
        if (!ins) { const q = [x + ox - sp, y + oy - sp, w + 2 * sp, h + 2 * sp], c2 = [...(cl || []), clip(rect(x - 9999, y - 9999, w + 19998, h + 19998) + wh, null, 1)]; if (q[2] <= 0 || q[3] <= 0) continue; put(b > 0.05 ? { t: 's', x: n3(q[0]), y: n3(q[1]), w: n3(q[2]), h: n3(q[3]), r: rd ? grow(rd, sp).map(q => n3(q[0])) : 0, b, ...fill(c) } : { t: 'p', d: rect(...q, grow(rd, sp)), f: fill(c) }, c2); }
        else later.push(() => { const q = [x + bw[3] + ox + sp, y + bw[0] + oy + sp, Math.max(0, w - bw[1] - bw[3] - 2 * sp), Math.max(0, h - bw[0] - bw[2] - 2 * sp)], c2 = [...(cl || []), clip(rect(x + bw[3], y + bw[0], w - bw[1] - bw[3], h - bw[0] - bw[2], shrink(rd, bw)))]; put(b > 0.05 ? { t: 's', in: 1, x: n3(q[0]), y: n3(q[1]), w: n3(q[2]), h: n3(q[3]), r: 0, b, o: [x, y, w, h].map(n3), ...fill(c) } : { t: 'p', d: rect(x - 1, y - 1, w + 2, h + 2) + rect(...q, grow(shrink(rd, bw), -sp)), eo: 1, f: fill(c) }, c2); }); }
      if (/text/.test(cs.backgroundClip)) { later.length = 0; return; } // 바탕을 글자에 입힌 것은 글자 쪽에서
      const bg = color(cs.backgroundColor); if (bg) put({ t: 'p', d: wh, f: fill(bg) }, cl);
      if (cs.backgroundImage !== 'none') { const im = args(cs.backgroundImage), pk = (k, i) => { const v = args(cs[k]); return v[i % v.length]; };
        for (let i = im.length - 1; i >= 0; i--) {
          const og = pk('backgroundOrigin', i), k = og === 'border-box' ? [0, 0, 0, 0] : og === 'content-box' ? bw.map((b, j) => b + px(cs['padding' + ['Top', 'Right', 'Bottom', 'Left'][j]])) : bw, A = [x + k[3], y + k[0], w - k[1] - k[3], h - k[0] - k[2]];
          const u = im[i].match(/^url\("?(.*?)"?\)$/s), q = u && urlImg(u[1]), nw = q ? q.naturalWidth || 24 : 0, nh = q ? q.naturalHeight || 24 : 0, sz = pk('backgroundSize', i); let W = A[2], H = A[3];
          if (/cover|contain/.test(sz)) { if (u) { const s = Math[sz === 'cover' ? 'max' : 'min'](W / nw, H / nh); W = nw * s; H = nh * s; } } else { const [a, b = 'auto'] = sz.split(/\s(?![^(]*\))/); const wa = a === 'auto', ha = b === 'auto'; if (u && wa && ha) { W = nw; H = nh; } else { if (!wa) W = len(a, A[2]); if (!ha) H = len(b, A[3]); if (u && wa) W = H * nw / nh; if (u && ha && !wa) H = W * nh / nw; } }
          if (!(W > 0.2 && H > 0.2)) continue; const ps = pk('backgroundPosition', i).split(/\s(?![^(]*\))/), rp = pk('backgroundRepeat', i), X0 = A[0] + len(ps[0], A[2] - W), Y0 = A[1] + len(ps[1] || '50%', A[3] - H);
          const rx = !/^(no-repeat|repeat-y)/.test(rp), ry = !/^(no-repeat|repeat-x)$/.test(rp) && !/ no-repeat$/.test(rp), x0 = rx ? X0 - Math.ceil((X0 - x) / W) * W : X0, y0 = ry ? Y0 - Math.ceil((Y0 - y) / H) * H : Y0; if ((rx ? w / W : 1) * (ry ? h / H : 1) > 20000) continue; const c2 = [...(cl || []), clip(wh)];
          for (let yy = y0; yy < y + h; yy += H) { for (let xx = x0; xx < x + w; xx += W) { if (u) put({ t: 'i', n: imgNo(u[1]), x: n3(xx), y: n3(yy), w: n3(W), h: n3(H) }, c2); else { const g = cssGrad(im[i], xx, yy, W, H); if (g) put({ t: 'p', d: rect(xx, yy, W, H), f: { g } }, c2); else notes.add('그라데이션 한 가지를 그리지 못했습니다'); } if (!rx) break; } if (!ry) break; }
        } }
      const later2 = later.splice(0); for (const f of later2) f();
      const B = ['Top', 'Right', 'Bottom', 'Left'].map((s, i) => { const st = cs['border' + s + 'Style'], k = color(cs['border' + s + 'Color']); return bw[i] > 0 && st !== 'hidden' && k ? [bw[i], k, st] : 0; });
      if (B.some(b => b)) border(r, B, cl, col);
      if (cs.outlineStyle !== 'none' && px(cs.outlineWidth) > 0) { const k = color(cs.outlineColor), v = px(cs.outlineWidth), o = px(cs.outlineOffset) + v; if (k) { const q = [x - o, y - o, w + 2 * o, h + 2 * o]; border(q, [0, 0, 0, 0].map(() => [v, k, cs.outlineStyle === 'auto' ? 'solid' : cs.outlineStyle]), cl); } }
    }, later = [];

    const feat = c => { const o = []; if (/tabular-nums/.test(c.fontVariantNumeric)) o.push('tnum=1'); if (c.fontFeatureSettings !== 'normal') for (const m of c.fontFeatureSettings.matchAll(/"(\w{4})"\s*(\d+|on|off)?/g)) o.push(m[1] + '=' + (m[2] === 'off' ? 0 : m[2] === 'on' || !m[2] ? 1 : m[2])); if (c.fontKerning === 'none') o.push('kern=0'); if (c.fontVariantLigatures === 'none') o.push('liga=0', 'clig=0', 'calt=0'); if (/small-caps/.test(c.fontVariantCaps)) o.push('smcp=1'); return o.join(); };
    const face = (c, ink) => ({ f: c.fontFamily, z: n3(px(c.fontSize)), w: +c.fontWeight || 400, c: ink[0], a: ink[1], ...(c.fontStyle !== 'normal' ? { i: 1 } : {}), ...(px(c.letterSpacing) ? { ls: px(c.letterSpacing) } : {}), ...(feat(c) ? { ft: feat(c) } : {}) });
    const rg = document.createRange(), clamp = new Map([...sheet.querySelectorAll('*')].filter(e => getComputedStyle(e).webkitLineClamp !== 'none').map(e => [e, 0]));
    // 줄의 그림 글자를 그림으로 빼고 그 자리는 빈칸으로
    const emo = (rows, cl, m) => { for (const r of rows) if (cut && EMO.test(r.s)) { let i = 0, o = ''; for (const { segment: g } of cut.segment(r.s)) { const a = i, q = EMO.test(g) && emoji(g, r); i += [...g].length; o += q ? ' '.repeat(i - a) : g; if (!q) continue; if (r.a < 1) put({ t: '(', op: r.a }); put({ t: 'i', n: imgNo(q.u), x: n3((r.x[a] + r.x[i] - q.n * r.z) / 2 - 0.2 * r.z), y: n3(r.y - 1.2 * r.z), w: n3(q.w * r.z), h: n3(q.h * r.z) }, cl, m); if (r.a < 1) put({ t: ')' }); } r.s = o; } return rows.filter(r => r.s.trim()); };
    const text = (nd, cl) => {
      const e = nd.parentElement, c = getComputedStyle(e); if (c.visibility === 'hidden') return; let ink = color(c.webkitTextFillColor || c.color), wash = null; if (!ink && nd.data.trim()) for (let p = e; p && p !== sheet; p = p.parentElement) { const q = getComputedStyle(p); if (!/text/.test(q.backgroundClip)) continue; wash = cssGrad(args(q.backgroundImage)[0], ...at(p)); ink = wash ? [wash.st[0][1], 1] : color(q.backgroundColor) || ['#000000', 1]; if (!wash && q.backgroundImage !== 'none') notes.add('바탕 그림을 입힌 글자는 한 색으로 그렸습니다'); break; }
      const z = px(c.fontSize); if (!nd.data.trim()) return; const [up, dn] = metric(c), D = nd.data, ls = px(c.letterSpacing);
      rg.selectNodeContents(nd); const all = rel(rg.getBoundingClientRect()); if (all[2] <= 0 || all[3] <= 0) return;
      const L = []; let l = null; const seg = D.length;
      for (let i = 0; i < seg;) {
        const st = i; i += D.codePointAt(i) > 0xffff ? 2 : 1; rg.setStart(nd, st); rg.setEnd(nd, i); const rs = rg.getClientRects(); let b = null; for (const q of rs) if (q.width) b = q; let ch = D.slice(st, i);
        if (!b) { if (l && /[\u200c-\u200f\u0300-\u036f\u20e3\ufe00-\ufe0f]|\p{Extended_Pictographic}|\p{Emoji_Modifier}|\p{Regional_Indicator}/u.test(ch)) { l.s += ch; l.x.push(l.x[l.x.length - 1]); } continue; } const q = rel(b);
        if (/[\u200b\u00ad\n]/.test(ch) && q[2] < 0.01) continue; if (/\s/.test(ch)) ch = ' '; else if (c.textTransform === 'uppercase') { const u = ch.toUpperCase(); if (u.length === ch.length) ch = u; } else if (c.textTransform === 'lowercase') ch = ch.toLowerCase();
        if (!l || Math.abs(l.t - q[1]) > 0.5 || q[0] < l.x[l.x.length - 1] - z) { l = { t: q[1], h: q[3], s: '', x: [] }; L.push(l); } if (l.x.length) l.x.pop(); l.s += ch; l.x.push(n3(q[0]), n3(q[0] + q[2]));
      }
      // 넘친 글을 말줄임표로 끝낸 칸
      let bx = e; while (bx && getComputedStyle(bx).display === 'inline') bx = bx.parentElement; const bc = bx && getComputedStyle(bx); let more = null;
      if (bc && bc.textOverflow === 'ellipsis' && bc.overflowX !== 'visible' && bx.scrollWidth > bx.clientWidth) { const r = at(bx), R = r[0] + r[2] - px(bc.borderRightWidth) - px(bc.paddingRight); cv.font = `${c.fontStyle} ${c.fontWeight} ${z}px ${c.fontFamily}`; const w = cv.measureText('…').width + ls; for (const l of L) if (l.x[l.x.length - 1] > R + 0.1 || l.x[0] > R) { let k = l.s.length; const ch = [...l.s]; k = ch.length; while (k > 0 && l.x[k] > R - w) k--; const cut = k < ch.length && (k > 0 || l.x[0] <= R - w || nd === bx.firstChild); if (!cut) { l.s = ''; continue; } const X = l.x[k]; l.s = ch.slice(0, k).join('') + '…'; l.x = [...l.x.slice(0, k + 1), n3(X + w)]; } }
      // 줄 수를 정해 줄인 칸: 넘친 줄은 빼고 마지막 줄을 「…」로
      let lc = clamp.size ? e : null; while (lc && !clamp.has(lc)) lc = lc.parentElement; const q = lc && getComputedStyle(lc);
      if (lc && q.overflowY !== 'visible' && lc.scrollHeight > lc.clientHeight + 1) { const r = at(lc), B = r[1] + r[3] - px(q.borderBottomWidth) - px(q.paddingBottom), R = r[0] + r[2] - px(q.borderRightWidth) - px(q.paddingRight), n = L.findIndex(l => l.t + l.h / 2 > B); if (n > 0) { const l = L[n - 1], ch = [...l.s]; cv.font = `${c.fontStyle} ${c.fontWeight} ${z}px ${c.fontFamily}`; const w = cv.measureText('…').width + ls; let k = ch.length; while (k > 0 && (l.x[k] > R - w || ch[k - 1] === ' ')) k--; l.s = ch.slice(0, k).join('') + '…'; l.x = [...l.x.slice(0, k + 1), n3(l.x[k] + w)]; clamp.set(lc, 1); } else if (n === 0 && !clamp.get(lc)) { clamp.set(lc, 1); notes.add('줄인 글 끝의 「…」를 넣지 못한 곳이 있습니다'); } if (n >= 0) L.length = n; }
      const F = ink && face(c, ink); if (wash) F.g = wash; const deco = []; let rows = [];
      for (let p = e; p && p !== sheet; p = p.parentElement) { const q = getComputedStyle(p), t = q.textDecorationLine; if (t !== 'none') deco.push([t, color(q.textDecorationColor), Math.max(1 / dpr, q.textDecorationThickness !== 'auto' && px(q.textDecorationThickness) ? px(q.textDecorationThickness) : px(q.fontSize) / 10), q.textDecorationStyle, px(q.textUnderlineOffset)]); if (!/^inline$|contents/.test(q.display)) break; }
      for (const l of L) { if (!l.s) continue; const y = l.t + up + Math.max(0, (l.h - up - dn) / 2) * (l.h - up - dn > 1 ? 1 : 0); if (l.s.trim() && F) rows.push({ ...F, y: n3(y), s: l.s, x: l.x });
        for (const [t, k, th, st, of] of deco) if (k) { const a = l.x[0], b = l.x[l.x.length - 1], ln = yy => put(st === 'dashed' || st === 'dotted' ? { t: 'p', d: `M${a} ${n3(yy + th / 2)}H${b}`, s: { ...fill(k), w: th, d: st === 'dashed' ? [3 * th, 3 * th] : [th, th] } } : { t: 'p', d: rect(a, yy, b - a, th), f: fill(k) }, cl); if (t.includes('underline')) ln(y + Math.max(1, Math.ceil(th / 2)) + of); if (t.includes('line-through')) ln(y - up + 2 * up / 3 - th / 2); if (t.includes('overline')) ln(y - up); } }
      rows = emo(rows, cl); if (!rows.length) return; const o = { t: 'g', l: rows }, sw = px(c.webkitTextStrokeWidth), sk = sw > 0 && color(c.webkitTextStrokeColor); if (sk) o.s = { ...fill(sk), w: sw };
      if (c.textShadow !== 'none') for (const s of args(c.textShadow).reverse()) { const k = color((s.match(/^(rgba?\([^)]*\)|#\w+)/) || [])[1]), v = s.replace(/^\S*\([^)]*\)/, '').match(/-?[\d.]+(?=px)/g).map(Number); if (!k) continue; if (v[2] > 0.3) notes.add('글자의 흐린 그림자는 또렷한 그림자로 넣었습니다'); put({ t: 'g', l: rows.map(r => ({ ...r, c: k[0], a: v[2] > 0.3 ? k[1] / 2 : k[1], y: n3(r.y + v[1]), x: r.x.map(q => n3(q + v[0])) })) }, cl); }
      put(o, cl);
    };
    // 목록 앞의 점 · 번호
    const mark = (e, cs, cl) => { const t = cs.listStyleType, tw = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); let nd; while ((nd = tw.nextNode()) && !nd.data.trim()); if (!nd) return; rg.selectNodeContents(nd); const f = rg.getClientRects()[0]; if (!f) return;
      const r = rel(f), [up] = metric(cs), ink = color(cs.color); if (!ink) return; const X = at(e)[0] + px(cs.borderLeftWidth) + px(cs.paddingLeft), a = Math.trunc(up), of = Math.trunc(a * 2 / 3), b = Math.trunc((of + 1) / 2), y0 = r[1] + r[3] / 2 - (up + metric(cs)[1]) / 2, y = y0 + Math.trunc(3 * (a - of) / 2), x = cs.listStylePosition === 'inside' ? r[0] - b - 8 : X - of - 8;
      if (/disc|circle|square/.test(t)) { const d = t === 'square' ? rect(x, y, b, b) : rect(x, y, b, b, [0, 0, 0, 0].map(() => [b / 2, b / 2])); put({ t: 'p', d, ...(t === 'circle' ? { s: { ...fill(ink), w: 1 } } : { f: fill(ink) }) }, cl); return; }
      const li = [...e.parentElement.children].filter(q => q.tagName === 'LI'), n = (e.value || +(e.parentElement.start || 1) + li.indexOf(e)), al = v => { let s = ''; while (v > 0) { v--; s = String.fromCharCode(97 + v % 26) + s; v = Math.floor(v / 26); } return s; }, s = t.startsWith('"') ? t.slice(1, -1) : (/lower-(alpha|latin)/.test(t) ? al(n) : /upper-(alpha|latin)/.test(t) ? al(n).toUpperCase() : t === 'decimal-leading-zero' ? String(n).padStart(2, '0') : String(n)) + '. ';
      cv.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`; const w = q => cv.measureText(q).width, W = w(s); put({ t: 'g', l: [{ ...face(cs, ink), y: n3(y0 + up), s, x: [...s].map((q, i) => n3(X - W + w(s.slice(0, i)))).concat(n3(X)) }] }, cl); };

    /* 도형(SVG) */
    const pathOf = e => { const g = n => { const v = e[n]; return v && v.baseVal ? v.baseVal.value : 0; };
      switch (e.tagName) {
        case 'path': { const c = getComputedStyle(e).d; return (c && c !== 'none' && (c.match(/^path\("(.*)"\)$/s) || [])[1]) || e.getAttribute('d') || ''; }
        case 'line': return `M${g('x1')} ${g('y1')}L${g('x2')} ${g('y2')}`;
        case 'polyline': case 'polygon': { const p = [...e.points].map(q => `${q.x} ${q.y}`); return p.length ? 'M' + p.join('L') + (e.tagName === 'polygon' ? 'Z' : '') : ''; }
        case 'rect': { const w = g('width'), h = g('height'); let rx = g('rx'), ry = g('ry'); if (!(w > 0 && h > 0)) return ''; if (!e.hasAttribute('rx') && !rx) rx = ry; if (!e.hasAttribute('ry') && !ry) ry = rx; const q = [Math.min(rx, w / 2), Math.min(ry, h / 2)]; return rect(g('x'), g('y'), w, h, [q, q, q, q]); }
        case 'circle': case 'ellipse': { const x = g('cx'), y = g('cy'), a = e.tagName === 'circle' ? g('r') : g('rx'), b = e.tagName === 'circle' ? a : g('ry') || a; return a > 0 && b > 0 ? `M${x - a} ${y}A${a} ${b} 0 1 1 ${x + a} ${y}A${a} ${b} 0 1 1 ${x - a} ${y}Z` : ''; }
      } return ''; };
    const id = (v, t) => { const u = v && v.match(/^url\(["']?#([^"')]+)/), q = u && document.getElementById(u[1]); return q && (!t || t.test(q.tagName)) ? q : null; };
    const loc = t => { const q = t && t.baseVal.consolidate(); return q ? [q.matrix.a, q.matrix.b, q.matrix.c, q.matrix.d, q.matrix.e, q.matrix.f] : null; };
    // 그라데이션의 값: 적히지 않은 것은 가리킨 그라데이션 → 기본값에서, 퍼센트는 도형 네모에 대해. fx · fy가 없으면 가운데
    const chain = d => { const l = [d]; for (let i = 0; i < 5; i++) { const q = l[i], h = (q.getAttribute('href') || q.getAttribute('xlink:href') || '').slice(1), n = h && document.getElementById(h); if (!n || l.includes(n)) break; l.push(n); } return l; };
    const gv = (d, n) => { const l = chain(d), q = l.find(x => x.hasAttribute(n) && x[n]); if (!q && /^f[xy]$/.test(n)) return gv(d, 'c' + n[1]); const v = (q || d)[n].baseVal, u = l.find(x => x.hasAttribute('gradientUnits')); return v.unitType === 2 && (!u || u.gradientUnits.baseVal === 2) ? v.valueInSpecifiedUnits / 100 : v.value; };
    // 되풀이(repeat) · 되비침(reflect) 그라데이션: 도형을 덮을 만큼 색 자리를 늘어놓음
    const again = (d, st, m, e) => { const w = (chain(d).find(x => x.hasAttribute('spreadMethod')) || d).spreadMethod.baseVal; if (w < 2) return st; const b = e.getBBox(), g = n => gv(d, n), I = new DOMMatrix(m || undefined).inverse(), s = px(getComputedStyle(e).strokeWidth), T = [[b.x - s, b.y - s], [b.x + b.width + s, b.y - s], [b.x - s, b.y + b.height + s], [b.x + b.width + s, b.y + b.height + s]].map(q => { const p = I.transformPoint({ x: q[0], y: q[1] }); if (d.tagName[0] === 'l') { const x = g('x2') - g('x1'), y = g('y2') - g('y1'); return ((p.x - g('x1')) * x + (p.y - g('y1')) * y) / (x * x + y * y); } return 2 * Math.hypot(p.x - g('cx'), p.y - g('cy')) / g('r') + 1; });
      const lo = d.tagName[0] === 'l' ? Math.floor(Math.min(...T)) : 0, hi = Math.ceil(Math.max(...T)); if (!(hi - lo < 400)) { notes.add('너무 촘촘한 그라데이션 하나는 되풀이 없이 그렸습니다'); return st; }
      const one = [[0, st[0][1], st[0][2]], ...st, [1, st[st.length - 1][1], st[st.length - 1][2]]], o = []; for (let k = lo; k < hi; k++) for (const q of w === 2 && k % 2 ? one.map(q => [1 - q[0], q[1], q[2]]).reverse() : one) o.push([n3(k + q[0]), q[1], q[2]]); return o; };
    const paint = (v, op, e) => {
      const d = id(v); if (!d) { const k = /^url/.test(v) ? color(v.replace(/^url\([^)]*\)\s*/, '')) : color(v); return k ? { c: k[0], a: n3(k[1] * op) } : null; }
      const bb = u => { if (u !== 2) return null; const b = e.getBBox(); return [b.width, 0, 0, b.height, b.x, b.y]; };
      if (/Gradient$/.test(d.tagName)) {
        const ch = chain(d), q = ch.find(x => x.querySelector('stop')); let hi = 0;
        const st = q ? [...q.querySelectorAll('stop')].map(s => { const c = getComputedStyle(s), k = color(c.stopColor) || ['#000000', 0]; hi = Math.max(hi, Math.min(1, Math.max(0, s.offset.baseVal))); return [n3(hi), k[0], n3(k[1] * +c.stopOpacity * op)]; }) : []; if (!st.length) return null; if (st.length === 1) return { c: st[0][1], a: st[0][2] };
        const g = n => gv(d, n), own = n => ch.find(x => x.hasAttribute(n)) || d, m = mul(bb(own('gradientUnits').gradientUnits.baseVal), loc(own('gradientTransform').gradientTransform)); return { g: { k: d.tagName[0], p: d.tagName[0] === 'l' ? [g('x1'), g('y1'), g('x2'), g('y2')] : [g('fx'), g('fy'), 0, g('cx'), g('cy'), g('r')], ...(m ? { m } : {}), st: again(d, clean(st), m, e) } };
      }
      if (d.tagName !== 'pattern') return null; const B = bb(d.patternUnits.baseVal), g = n => d[n].baseVal.value, k = B || [1, 0, 0, 1, 0, 0], X = g('x') * k[0] + k[4], Y = g('y') * k[3] + k[5], W = g('width') * k[0], H = g('height') * k[3]; if (!(W > 0.01 && H > 0.01)) return null;
      const it = []; const go = (n, m, o) => { for (const x of n.children) { const c = getComputedStyle(x); if (c.display === 'none') continue; const m2 = mul(m, loc(x.transform)), o2 = o * +c.opacity; if (x.children.length) { go(x, m2, o2); continue; } const p = pathOf(x); if (!p) continue; const f = x.tagName === 'line' ? null : color(c.fill), s = color(c.stroke), sw = px(c.strokeWidth); it.push({ d: p, ...(m2 ? { m: m2 } : {}), ...(f ? { f: { c: f[0], a: n3(f[1] * +c.fillOpacity * o2) } } : {}), ...(s && sw ? { s: { c: s[0], a: n3(s[1] * +c.strokeOpacity * o2), w: sw, ...(c.strokeLinecap === 'round' ? { cap: 1 } : c.strokeLinecap === 'square' ? { cap: 2 } : {}) } } : {}) }); } }; go(d, null, op);
      const T = loc(d.patternTransform); return { pt: { w: W, h: H, m: mul(T, [1, 0, 0, 1, X, Y]), it } };
    };
    const SHAPE = /^(path|line|polyline|polygon|rect|circle|ellipse)$/;
    const clipOf = (cs, e, cl, m) => { const cd = id(cs.clipPath, /^clipPath$/); if (!cd) return cl; const u = cd.clipPathUnits.baseVal === 2 && e.getBBox ? (b => [b.width, 0, 0, b.height, b.x, b.y])(e.getBBox()) : null; let d = ''; const one = []; for (const c of cd.children) { let q = c, t = loc(c.transform); if (c.tagName === 'use') { q = document.getElementById((c.getAttribute('href') || c.getAttribute('xlink:href') || '').slice(1)) || c; t = mul(t, loc(q.transform)); } const p = pathOf(q); if (p) one.push([p, t]); }
      if (!one.length) return cl; if (one.every(q => !q[1])) { d = one.map(q => q[0]).join(''); return [...(cl || []), clip(d, mul(m, u))]; } if (one.length > 1) notes.add('오려 낸 모양 하나를 조금 다르게 그렸습니다'); return [...(cl || []), clip(one[0][0], mul(mul(m, u), one[0][1]))]; };
    const shape = (e, cs, cl, m, op) => {
      const d = pathOf(e); if (!d || cs.visibility === 'hidden') return; const f = e.tagName === 'line' ? null : paint(cs.fill, +cs.fillOpacity * op, e), s = paint(cs.stroke, +cs.strokeOpacity * op, e), k = Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2])) || 1; let sw = px(cs.strokeWidth); const ns = cs.vectorEffect === 'non-scaling-stroke' ? 1 / k : 1; sw *= ns;
      const o = { t: 'p', d }; if (f) { o.f = f; if (cs.fillRule === 'evenodd') o.eo = 1; }
      if (s && sw > 0) { o.s = { ...s, w: n3(sw * 100) / 100 }; const da = cs.strokeDasharray; if (da && da !== 'none') { let v = da.split(/[ ,]+/).map(q => px(q) * ns); if (v.length % 2) v = [...v, ...v]; if (v.some(q => q > 0)) { o.s.d = v.map(n3); if (px(cs.strokeDashoffset)) o.s.o = px(cs.strokeDashoffset) * ns; } } const c = { round: 1, square: 2 }; if (c[cs.strokeLinecap]) o.s.cap = c[cs.strokeLinecap]; const j = { round: 1, bevel: 2 }; if (j[cs.strokeLinejoin]) o.s.join = j[cs.strokeLinejoin]; else o.s.ml = +cs.strokeMiterlimit || 4; }
      if (o.f || o.s) put(o, cl, m);
      if (sw > 0 && e.getTotalLength) for (const [w, n] of [['markerStart', 0], ['markerEnd', 1], ['markerMid', 2]]) { const q = id(cs[w], /^marker$/); if (!q) continue; let at = []; const T = e.getTotalLength(), P = v => e.getPointAtLength(v), ep = Math.min(0.05, T / 100), ang = (a, b) => Math.atan2(b.y - a.y, b.x - a.x);
        if (n === 0) at = [[P(0), ang(P(0), P(ep))]]; else if (n === 1) at = [[P(T), ang(P(T - ep), P(T))]]; else if (e.points) at = [...e.points].slice(1, -1).map((p, i) => [p, ang(e.points[i], e.points[i + 2])]);
        for (let [p, a] of at) { const or = q.getAttribute('orient') || '0'; if (or === 'auto-start-reverse' && n === 0) a += Math.PI; else if (!/^auto/.test(or)) a = px(or) * Math.PI / 180; const u = q.markerUnits.baseVal === 2 ? px(cs.strokeWidth) * ns : 1, v = q.viewBox.baseVal, mw = q.markerWidth.baseVal.value, mh = q.markerHeight.baseVal.value, sc = v && v.width ? Math.min(mw / v.width, mh / v.height) : 1, c = Math.cos(a) * u * sc, s2 = Math.sin(a) * u * sc, M2 = mul(m, mul([c, s2, -s2, c, p.x, p.y], [1, 0, 0, 1, -q.refX.baseVal.value, -q.refY.baseVal.value]));
          const go = (n, m3, o3) => { for (const x of n.children) { const c = getComputedStyle(x), m4 = mul(m3, loc(x.transform)), o4 = o3 * +c.opacity; if (SHAPE.test(x.tagName)) shape(x, new Proxy(c, { get: (t, k) => /^marker/.test(k) ? 'none' : /^context-/.test(t[k]) ? (t[k] === 'context-stroke' ? cs.stroke : cs.fill) : typeof t[k] === 'function' ? t[k].bind(t) : t[k] }), cl, m4, o4); else go(x, m4, o4); } }; go(q, M2, op); } }
    };
    const stext = (e, cs, cl, m, op) => {
      let N = 0; try { N = e.getNumberOfChars(); } catch (x) { } if (!N) return; const rows = []; let k = 0, last = ' ', T = []; const tw = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
      for (let nd = tw.nextNode(); nd; nd = tw.nextNode()) { const c = getComputedStyle(nd.parentElement); if (c.display === 'none') continue; const keep = /pre/.test(c.whiteSpace); let s = nd.data; if (!keep) { s = s.replace(/[ \t\r\n\f]+/g, ' '); if (last === ' ') s = s.replace(/^ /, ''); } if (s) { last = keep ? 'x' : s.slice(-1); T.push([s, c]); } }
      if (T.length && last === ' ') { const t = T[T.length - 1]; if (T.reduce((a, q) => a + q[0].length, 0) > N) t[0] = t[0].replace(/ $/, ''); }
      const O = { t: 'g', l: rows }; let sk = null;
      for (const [s, c] of T) { const f = paint(c.fill, +c.fillOpacity * op, e), ink = f && (f.c ? [f.c, f.a] : f.g ? [f.g.st[0][1], 1] : null), s1 = paint(c.stroke, +c.strokeOpacity * op, e), F = face(c, ink || ['#000000', 0]); if (s1 && s1.c && px(c.strokeWidth) > 0) { sk = { ...s1, w: px(c.strokeWidth) }; if (/^stroke/.test(c.paintOrder)) sk.back = 1; } if (f && f.g) { if (sk) notes.add('테두리가 있는 그라데이션 글자는 첫 색으로 그렸습니다'); else F.g = f.g; } if ((f && f.pt) || (s1 && !s1.c)) notes.add('무늬를 입힌 도면 글자나 글자 테두리 하나는 빠졌습니다');
        let r = null; for (let i = 0; i < s.length && k < N; i++, k++) { if (/[\udc00-\udfff]/.test(s[i])) { if (r) r.s += s[i]; continue; } let a, b; try { a = e.getStartPositionOfChar(k); b = e.getEndPositionOfChar(k); } catch (x) { continue; }
          const an = e.getRotationOfChar(k) * Math.PI / 180; if (Math.abs(an) > 1e-4) { const q = s.codePointAt(i) > 0xffff ? s.slice(i, i + 2) : s[i], C = Math.cos(an), D = Math.sin(an), o = { t: 'g', l: [{ ...F, y: 0, s: q, x: [0, n3(Math.hypot(b.x - a.x, b.y - a.y))] }] }; r = null; if (F.g) { notes.add('돌린 그라데이션 글자는 첫 색으로 그렸습니다'); delete o.l[0].g; } if (sk) o.s = sk; if (q.trim()) put(o, cl, mul(m, [C, D, -D, C, a.x, a.y])); continue; }
          if (!r || Math.abs(r.y - a.y) > 0.01 * r.z) { r = { ...F, y: n3(a.y), s: '', x: [] }; rows.push(r); } if (r.x.length) r.x.pop(); r.s += c.textTransform === 'uppercase' ? s[i].toUpperCase() : s[i]; r.x.push(n3(a.x), n3(b.x)); } }
      O.l = emo(rows, cl, m); if (sk) O.s = sk; if (O.l.length) put(O, cl, m);
    };
    /* 흐림만 있는 효과의 세기(σ)와 자르는 칸 */
    const blurOf = (v, e) => {
      const b = v.match(/^blur\(([\d.]+)px\)$/); if (b) return { s: +b[1] }; const q = id(v, /^filter$/); if (!q || q.children.length !== 1 || q.children[0].tagName !== 'feGaussianBlur') return null;
      const k = q.primitiveUnits.baseVal === 2 ? e.getBBox().width : 1, g = n => q[n].baseVal.valueInSpecifiedUnits / (q[n].baseVal.unitType === 2 ? 100 : 1), o = q.filterUnits.baseVal === 2 && e.getBBox();
      return { s: q.children[0].stdDeviationX.baseVal * k, r: o ? [o.x + g('x') * o.width, o.y + g('y') * o.height, g('width') * o.width, g('height') * o.height] : ['x', 'y', 'width', 'height'].map(n => q[n].baseVal.value) };
    };
    /* 흐린 도형 하나를 그림으로 구움 → 못 하면 false */
    const soft = (e, cs, cl, m, op) => {
      const B = blurOf(cs.filter, e), d = pathOf(e); if (!B || !d || !(B.s > 0)) return false; const f = paint(cs.fill, +cs.fillOpacity * op, e), s = paint(cs.stroke, +cs.strokeOpacity * op, e), sw = px(cs.strokeWidth); if ((f && !f.c) || (s && !s.c)) return false;
      const b = e.getBBox(), g = 3 * B.s + (s ? sw : 0); let x = b.x - g, y = b.y - g, X = b.x + b.width + g, Y = b.y + b.height + g; if (B.r) { x = Math.max(x, B.r[0]); y = Math.max(y, B.r[1]); X = Math.min(X, B.r[0] + B.r[2]); Y = Math.min(Y, B.r[1] + B.r[3]); } const w = X - x, h = Y - y; if (!(w > 0 && h > 0)) return true;
      const k = Math.min(6 / B.s, 2000 / Math.max(w, h)), c = document.createElement('canvas'); c.width = Math.ceil(w * k); c.height = Math.ceil(h * k); const t = c.getContext('2d'), P = new Path2D(d); if (!('filter' in t)) return false;
      t.setTransform(c.width / w, 0, 0, c.height / h, -x * c.width / w, -y * c.height / h); t.filter = `blur(${B.s * k}px)`; // 칠과 선을 한 덩이로 흐리려면 먼저 다른 판에 그림
      const c0 = document.createElement('canvas'); c0.width = c.width; c0.height = c.height; const u = c0.getContext('2d'); u.setTransform(t.getTransform()); if (f) { u.fillStyle = f.c; u.globalAlpha = f.a; u.fill(P, cs.fillRule); } if (s && sw) { u.strokeStyle = s.c; u.globalAlpha = s.a; u.lineWidth = sw; u.stroke(P); }
      t.setTransform(1, 0, 0, 1, 0, 0); t.drawImage(c0, 0, 0); put({ t: 'i', n: imgNo(c.toDataURL('image/png')), x, y, w, h }, cl, m); return true;
    };
    /* 가림판(mask)이 걸린 것: 가린 것이 파일에 남지 않게 보이는 그대로의 그림으로 바꿔 넣음 */
    const PR = ['fill', 'fill-opacity', 'fill-rule', 'stroke', 'stroke-width', 'stroke-opacity', 'stroke-dasharray', 'stroke-dashoffset', 'stroke-linecap', 'stroke-linejoin', 'stroke-miterlimit', 'opacity', 'display', 'visibility', 'mix-blend-mode', 'clip-path', 'clip-rule', 'mask', 'mask-type', 'filter', 'marker-start', 'marker-mid', 'marker-end', 'stop-color', 'stop-opacity', 'color', 'font-family', 'font-size', 'font-weight', 'font-style', 'letter-spacing', 'text-anchor', 'paint-order', 'd'];
    const bake = (e, cl, m) => {
      const r = at(e), W = R0.width / Z, H = R0.height / Z; let x = r[0] - 2, y = r[1] - 2, X = x + r[2] + 4, Y = y + r[3] + 4; if (!M) { x = Math.max(x, 0); y = Math.max(y, 0); X = Math.min(X, W); Y = Math.min(Y, H); } if (!(X > x && Y > y)) return;
      const S = 'http://www.w3.org/2000/svg', v = document.createElementNS(S, 'svg'), df = document.createElementNS(S, 'defs'), had = new Set(); v.append(df);
      const copy = o => { const c = o.cloneNode(true), A = [o, ...o.querySelectorAll('*')], B = [c, ...c.querySelectorAll('*')]; A.forEach((a, i) => { const q = getComputedStyle(a), t = B[i]; t.removeAttribute('class'); for (const n of PR) { const w = q.getPropertyValue(n); if (w && !(n === 'd' && (w === 'none' || a.tagName !== 'path'))) t.style.setProperty(n, w); }
          if (a.tagName === 'image' && !a.href.baseVal.startsWith('data:')) { const g = urlImg(a.href.baseVal), k = document.createElement('canvas'); k.width = g.naturalWidth || 1; k.height = g.naturalHeight || 1; try { k.getContext('2d').drawImage(g, 0, 0); t.setAttribute('href', k.toDataURL()); } catch (x) { } }
          const refs = [...PR.map(n => q.getPropertyValue(n)).join(' ').matchAll(/url\(["']?#([^"')]+)/g)].map(q => q[1]), h = a.getAttribute('href') || a.getAttribute('xlink:href') || ''; if (h[0] === '#') refs.push(h.slice(1)); for (const n of refs) { const d = document.getElementById(n); if (d && !had.has(n) && !d.contains(e)) { had.add(n); df.append(copy(d)); } } }); return c; };
      const c = copy(e); c.setAttribute('transform', `matrix(${m.join(' ')})`); c.style.opacity = 1; c.style.mixBlendMode = 'normal'; v.append(c); const w = X - x, h = Y - y; for (const [k, q] of [['xmlns', S], ['width', w], ['height', h], ['viewBox', `${x} ${y} ${w} ${h}`]]) v.setAttribute(k, q);
      if (e.tagName === 'text' || e.querySelector('text,foreignObject')) notes.add('가림판이 걸린 도면 글자는 그림으로 넣었습니다. 글꼴이 조금 다를 수 있습니다');
      put({ t: 'i', n: imgNo('data:image/svg+xml;charset=utf-8,' + encodeURIComponent(new XMLSerializer().serializeToString(v))), x: n3(x), y: n3(y), w: n3(w), h: n3(h) }, cl);
    };
    const svg = (el, cs0, cl) => {
      const go = (e, cl) => {
        if (e.nodeType !== 1 || /^(defs|marker|pattern|clipPath|mask|title|desc|style|linearGradient|radialGradient|symbol|script|metadata|filter)$/.test(e.tagName)) return; const cs = getComputedStyle(e); if (cs.display === 'none') return;
        const hid = cs.mask && cs.mask !== 'none' && id(cs.mask);
        const sm = e.getScreenCTM && e.getScreenCTM(), m = sm ? mat(sm) : [1, 0, 0, 1, 0, 0], bm = cs.mixBlendMode, op = +cs.opacity, gp = op < 0.999 || bm !== 'normal'; if (op < 0.004) return;
        cl = clipOf(cs, e, cl, m); const leaf = SHAPE.test(e.tagName), one = !hid && leaf && bm === 'normal' && (cs.fill === 'none' || cs.stroke === 'none' || !px(cs.strokeWidth)) && cs.markerEnd === 'none' && cs.markerStart === 'none'; if (gp && !one) put({ t: '(', op, ...(bm !== 'normal' ? { bm } : {}) });
        if (hid) { bake(e, cl, m); if (gp) put({ t: ')' }); return; }
        const fx = cs.filter !== 'none' && !(/^url\([^)]*\)$/.test(cs.filter) && !id(cs.filter)); if (fx && leaf && soft(e, cs, cl, m, one ? op : 1)) { if (gp && !one) put({ t: ')' }); return; } if (fx) notes.add('효과(filter)가 걸린 도형은 효과 없이 그렸습니다');
        if (leaf) shape(e, cs, cl, m, one ? op : 1); else if (e.tagName === 'text') { if (cs.visibility !== 'hidden') stext(e, cs, cl, m, 1); }
        else if (e.tagName === 'image') { const h = e.href.baseVal; if (h && cs.visibility !== 'hidden') { const g = n => e[n].baseVal.value, q = urlImg(h); let x = g('x'), y = g('y'), w = g('width') || q.naturalWidth, H = g('height') || q.naturalHeight; const pa = e.getAttribute('preserveAspectRatio') || 'xMidYMid meet', c2 = [...(cl || []), clip(rect(x, y, w, H), m)]; if (!/none/.test(pa) && q.naturalWidth) { const s = Math[/slice/.test(pa) ? 'max' : 'min'](w / q.naturalWidth, H / q.naturalHeight), nw = q.naturalWidth * s, nh = q.naturalHeight * s; x += (w - nw) * (/xMin/.test(pa) ? 0 : /xMax/.test(pa) ? 1 : 0.5); y += (H - nh) * (/YMin/.test(pa) ? 0 : /YMax/.test(pa) ? 1 : 0.5); w = nw; H = nh; } put({ t: 'i', n: imgNo(h), x, y, w, h: H }, c2, m); } }
        else if (e.tagName === 'foreignObject') { for (const c of e.children) layer(c, { cl, acl: cl }); }
        else { if (e.tagName === 'svg' && cs.overflow !== 'visible') { const g = n => e[n].baseVal.value, p = e.parentNode.getScreenCTM && e.parentNode.getScreenCTM(); if (p) cl = [...(cl || []), clip(rect(g('x'), g('y'), g('width'), g('height')), mat(p))]; } if (e.tagName === 'a' && e.href.baseVal) out.push({ t: 'a', href: e.href.baseVal, r: at(e).map(n3), ...(M ? { m: M } : {}) }); const sw = e.tagName === 'switch' ? [e.firstElementChild] : e.children; for (const c of sw) if (c) go(c, cl); }
        if (gp && !one) put({ t: ')' });
      };
      const r = at(el), bw = ['Top', 'Right', 'Bottom', 'Left'].map(s => px(cs0['border' + s + 'Width']) + px(cs0['padding' + s])); if (cs0.overflowX !== 'visible') cl = [...(cl || []), clip(rect(r[0] + bw[3], r[1] + bw[0], r[2] - bw[1] - bw[3], r[3] - bw[0] - bw[2]))]; for (const c of el.children) go(c, cl);
    };
    const pic = (e, cs, cl) => {
      const nw = e.naturalWidth || e.width, nh = e.naturalHeight || e.height; if (!nw || !nh) return; const r = at(e), p = s => px(cs['padding' + s]) + px(cs['border' + s + 'Width']), q = [p('Top'), p('Right'), p('Bottom'), p('Left')], b = [r[0] + q[3], r[1] + q[0], r[2] - q[1] - q[3], r[3] - q[0] - q[2]]; if (b[2] <= 0 || b[3] <= 0) return;
      let W = b[2], H = b[3]; const f = cs.objectFit, a = Math.min(W / nw, H / nh), c = Math.max(W / nw, H / nh); if (f === 'contain' || (f === 'scale-down' && a < 1)) { W = nw * a; H = nh * a; } else if (f === 'cover') { W = nw * c; H = nh * c; } else if (f === 'none' || f === 'scale-down') { W = nw; H = nh; }
      const op = cs.objectPosition.split(/\s(?![^(]*\))/), x = b[0] + len(op[0], b[2] - W), y = b[1] + len(op[1] ?? op[0], b[3] - H), rd = radii(cs, r[2], r[3]); if (rd || W > b[2] + 0.02 || H > b[3] + 0.02 || x < b[0] - 0.02 || y < b[1] - 0.02) cl = [...(cl || []), clip(rect(...b, shrink(rd, q)))];
      let src = e.tagName === 'CANVAS' ? e.toDataURL('image/png') : e.currentSrc || e.src;
      if (cs.filter !== 'none' && !/url|shadow/.test(cs.filter)) { const c = document.createElement('canvas'), t = c.getContext('2d'); c.width = nw; c.height = nh; t.filter = cs.filter.replace(/blur\(([\d.]+)px\)/g, (_, v) => `blur(${v * nw / W}px)`); try { t.drawImage(e, 0, 0); src = /^data:image\/jpe?g|\.jpe?g(\?|$)/i.test(src) ? c.toDataURL('image/jpeg', 0.95) : c.toDataURL('image/png'); } catch (x) { notes.add('그림 하나는 효과(filter) 없이 그렸습니다'); } }
      put({ t: 'i', n: imgNo(src), x: n3(x), y: n3(y), w: n3(W), h: n3(H), ...(cs.imageRendering === 'pixelated' ? { px: 1 } : {}) }, cl);
    };
    /* 겹침 차례대로: 뒤로 보낸 것 → 흐르는 것 → 자리 잡은 것(z 차례) */
    const SKIP = /^(SCRIPT|STYLE|TEMPLATE|BUTTON|INPUT|SELECT|TEXTAREA|VIDEO|AUDIO|IFRAME|NOSCRIPT)$/;
    const zOf = (cs, flex) => cs.zIndex !== 'auto' && (cs.position !== 'static' || flex) ? +cs.zIndex : null;
    const own = (cs, z) => z !== null || +cs.opacity < 0.999 || cs.transform !== 'none' || cs.filter !== 'none' || cs.mixBlendMode !== 'normal' || cs.isolation === 'isolate' || cs.clipPath !== 'none' || cs.position === 'fixed' || cs.position === 'sticky' || (cs.rotate && cs.rotate !== 'none') || (cs.scale && cs.scale !== 'none') || (cs.translate && cs.translate !== 'none');
    const layer = (e, cx, up, flex) => { // e 하나와 그 속을 한 겹으로
      const cs = getComputedStyle(e), op = +cs.opacity; if (cs.display === 'none' || SKIP.test(e.tagName) || op < 0.004) return; const z = zOf(cs, flex), me = own(cs, z), bm = cs.mixBlendMode, gp = op < 0.999 || bm !== 'normal', was = M, old = [];
      if (cs.position === 'absolute' || cs.position === 'fixed') cx = { cl: cx.acl, acl: cx.acl };
      if (cs.filter !== 'none' && !(e.tagName === 'IMG' && !/url|shadow/.test(cs.filter))) notes.add('효과(filter)가 걸린 칸은 효과 없이 그렸습니다');
      if (cs.display !== 'inline' && (cs.transform !== 'none' || (cs.rotate && cs.rotate !== 'none') || (cs.scale && cs.scale !== 'none') || (cs.translate && cs.translate !== 'none'))) { // 바로 세워 읽고, 돌림 · 뒤집음 · 크기를 자리표로 적음
        const a = e.namespaceURI.endsWith('svg') && e.tagName !== 'svg' ? null : e.getBoundingClientRect(), T = new DOMMatrix(); if (cs.translate && cs.translate !== 'none') { const v = cs.translate.split(' '); T.translateSelf(len(v[0], e.offsetWidth), v[1] ? len(v[1], e.offsetHeight) : 0); } if (cs.rotate && cs.rotate !== 'none') T.rotateSelf(0, 0, px(cs.rotate)); if (cs.scale && cs.scale !== 'none') { const v = cs.scale.split(' '); T.scaleSelf(+v[0], +(v[1] ?? v[0])); } T.multiplySelf(new DOMMatrix(cs.transform));
        const o = cs.transformOrigin.split(' ').map(px); for (const k of ['transform', 'rotate', 'scale', 'translate', 'transition']) { old.push([k, e.style.getPropertyValue(k), e.style.getPropertyPriority(k)]); e.style.setProperty(k, 'none', 'important'); }
        const r = at(e), X = r[0] + o[0], Y = r[1] + o[1]; M = mul(M, mul([T.a, T.b, T.c, T.d, T.e + X, T.f + Y], [1, 0, 0, 1, -X, -Y]));
      }
      if (gp) put({ t: '(', op, ...(bm !== 'normal' ? { bm } : {}) });
      const rnd = cs.clipPath.match(/^(circle|ellipse)\((.*?)\s*(?:at (.*))?\)$/); if (rnd) { const r = at(e), v = (rnd[2] || '').match(/calc\([^)]*\)|\S+/g) || [], c = (rnd[3] || '50% 50%').match(/calc\([^)]*\)|\S+/g), x = len(c[0], r[2]), y = len(c[1] ?? '50%', r[3]), R = (t, full, a, b) => !t || t === 'closest-side' ? Math.min(...a) : t === 'farthest-side' ? Math.max(...a) : len(t, full), X = [x, r[2] - x], Y = [y, r[3] - y], one = rnd[1] === 'circle', rx = R(v[0], one ? Math.hypot(r[2], r[3]) / Math.SQRT2 : r[2], one ? [...X, ...Y] : X), ry = one ? rx : R(v[1], r[3], Y), k = clip(rect(r[0] + x - rx, r[1] + y - ry, 2 * rx, 2 * ry, [0, 0, 0, 0].map(() => [rx, ry]))); cx = { cl: [...(cx.cl || []), k], acl: [...(cx.acl || []), k] }; }
      if (cs.maskImage && cs.maskImage !== 'none') notes.add('가림 효과(mask)가 걸린 칸은 가림 없이 그렸습니다. 가린 것이 보일 수 있으니 확인해 주세요'); if (/^(path|url|shape)/.test(cs.clipPath) && !(e instanceof SVGElement)) notes.add('모양대로 오린 칸 하나는 오리지 않고 그렸습니다. 가린 것이 보일 수 있으니 확인해 주세요');
      const poly = cs.clipPath.match(/^polygon\((.*)\)$/), ins = cs.clipPath.match(/^inset\(([^)]*?)(?: round .*)?\)$/); if (poly || ins) { const r = at(e); let d; if (poly) d = 'M' + args(poly[1].replace(/^(evenodd|nonzero),\s*/, '')).map(p => { const v = p.match(/calc\([^)]*\)|\S+/g); return n3(r[0] + len(v[0], r[2])) + ' ' + n3(r[1] + len(v[1], r[3])); }).join('L') + 'Z'; else { const v = ins[1].trim().split(/\s+/), a = len(v[0], r[3]), b = len(v[1] || v[0], r[2]), c = len(v[2] || v[0], r[3]), f = len(v[3] || v[1] || v[0], r[2]); d = rect(r[0] + f, r[1] + a, r[2] - b - f, r[3] - a - c); } const c = clip(d); cx = { cl: [...(cx.cl || []), c], acl: [...(cx.acl || []), c] }; }
      const L = { neg: [], zero: [], pos: [] }, L2 = { neg: [], zero: [], pos: [] }; if (cs.visibility !== 'hidden' && e.tagName !== 'BR') deco(e, cs, cx.cl); const mine = out; out = []; flow(e, cs, cx, L); const mid = out; out = mine;
      const by = (a, b) => a[0] - b[0], run = l => { l.sort(by); for (const [, n, c, f] of l) layer(n, c, null, f); }; if (me || !up) run(L.neg); else up.neg.push(...L.neg); for (const o of mid) out.push(o); for (const [, n, c, f] of L.zero) layer(n, c, L2, f); if (me || !up) run([...L.pos, ...L2.pos]); else up.pos.push(...L.pos, ...L2.pos);
      if (gp) put({ t: ')' }); M = was; for (const [k, v, p] of old) { if (v) e.style.setProperty(k, v, p); else e.style.removeProperty(k); }
    };
    const deco = (e, cs, cl) => { // 바탕 · 테두리 · 링크
      if (e.classList.contains('pdfh')) return; if (cs.display === 'inline' && !/^(IMG|CANVAS|svg)$/.test(e.tagName)) { for (const r of e.getClientRects()) box(e, cs, cl, rel(r)); } else if (cs.display !== 'contents') box(e, cs, cl, at(e));
      if (cs.display === 'list-item' && cs.listStyleType !== 'none') mark(e, cs, cl);
      if (e.tagName === 'A' && e.getAttribute('href')) for (const r of e.getClientRects()) out.push({ t: 'a', href: e.getAttribute('href'), r: rel(r).map(n3), ...(M ? { m: M } : {}) });
    };
    const flow = (e, cs, cx, L) => {
      if (e.classList.contains('pdfh')) { out.push({ t: 'h', lv: +e.getAttribute('aria-level') || 1, s: e.textContent }); return; }
      if (e.tagName === 'svg') { if (cs.visibility !== 'hidden') svg(e, cs, cx.cl); return; } if (e.tagName === 'IMG' || e.tagName === 'CANVAS') { if (cs.visibility !== 'hidden') pic(e, cs, cx.cl); return; }
      let cl = cx.cl; if (/hidden|clip|auto|scroll/.test(cs.overflowX + cs.overflowY) && !/^inline$|contents/.test(cs.display)) { const r = at(e), b = ['Top', 'Right', 'Bottom', 'Left'].map(s => px(cs['border' + s + 'Width'])); if (r[2] - b[1] - b[3] <= 0 || r[3] - b[0] - b[2] <= 0) return; cl = [...(cl || []), clip(rect(r[0] + b[3], r[1] + b[0], r[2] - b[1] - b[3], r[3] - b[0] - b[2], shrink(radii(cs, r[2], r[3]), b)))]; }
      cx = { cl, acl: cs.position !== 'static' || cs.transform !== 'none' ? cl : cx.acl }; const flex = /flex|grid/.test(cs.display);
      for (const n of e.childNodes) { if (n.nodeType === 3) { text(n, cl); continue; } if (n.nodeType !== 1 || SKIP.test(n.tagName) || n.tagName === 'BR') continue; const c = getComputedStyle(n); if (c.display === 'none') continue; const z = zOf(c, flex);
        if (c.position !== 'static' || own(c, z)) { (z < 0 ? L.neg : z > 0 ? L.pos : L.zero).push([z || 0, n, cx, flex]); continue; } if (c.visibility !== 'hidden') deco(n, c, cl); flow(n, c, cx, L); }
    };
    layer(sheet, { cl: null, acl: null }, null);
    return { p: +(sheet.dataset.p ?? -1), nm: sheet.getAttribute('aria-label') || '', w: n3(R0.width / Z), h: n3(R0.height / Z), pdf: 1, items: out, clips, notes: [...notes] };
  };
  window.__pasWalk = i => { const s = sheets[i]; if (!s) return 'null'; real(s); return JSON.stringify(page(s)); };
  window.__pasImg = async n => { const s = srcs[n]; if (!s) return '';
    if (/^data:image\/svg/.test(s) || /\.svg([?#]|$)/i.test(s)) { const i = new Image(); i.src = s; await i.decode(); const c = document.createElement('canvas'), k = Math.min(4, 4000 / Math.max(i.naturalWidth, i.naturalHeight, 1)); c.width = i.naturalWidth * k; c.height = i.naturalHeight * k; c.getContext('2d').drawImage(i, 0, 0, c.width, c.height); return c.toDataURL('image/png'); }
    const ok = /^image\/(png|jpeg|webp|bmp)/; if (s.startsWith('data:') && ok.test(s.slice(5))) return s; const b = await (await fetch(s)).blob(); if (!ok.test(b.type)) { const i = await createImageBitmap(b), c = document.createElement('canvas'); c.width = i.width; c.height = i.height; c.getContext('2d').drawImage(i, 0, 0); return c.toDataURL('image/png'); } return await new Promise((yes, no) => { const r = new FileReader(); r.onload = () => yes(r.result); r.onerror = no; r.readAsDataURL(b); }); };
  return sheets.length;
})()
