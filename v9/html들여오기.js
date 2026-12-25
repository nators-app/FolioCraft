/* PAS v2.6.14 — HTML 들여오기: 다 그려진 HTML 페이지를 읽어 PAS 칸(그림 · 글 · 표 · 도형)으로 바꿈.
   글은 고칠 수 있는 글로, 표는 표로, 선 그림은 도형으로. 화면을 사진처럼 찍지 않음.
   PAS_HTML_IN(win) → {판, 쪽:[…], 프로젝트:{}, 그림:{길:dataURL}, 알림:[…]} (win = 그 HTML을 배율 100%로 띄운 창) */
const pages0 = D => D.querySelector('section.page,.page,[data-page],section.sheet') || D.body;
/* v2.6.28 svg 거르기: 허락한 태그 · 속성 · 함수만 남김 (목록은 core/src/shapes.rs와 같음). 스크립트 · 바깥 주소 · 다른 문서를 담는 태그가 저장 문서에 들어가지 않게.
   살아 있는 문서에 붙이기 전에 부름 — 붙은 뒤에는 이미 바깥 주소를 부름 */
const SVG_OK = {
  tag: new Set('svg g path rect circle ellipse line polyline polygon text tspan defs marker clippath lineargradient radialgradient stop pattern mask symbol use image title desc'.split(' ')),
  attr: new Set('id x y x1 y1 x2 y2 cx cy r rx ry fx fy fr dx dy width height d points pathlength transform transform-origin viewbox preserveaspectratio version href xlink:href xml:space style clippathunits gradientunits gradienttransform spreadmethod offset maskunits maskcontentunits patternunits patterncontentunits patterntransform markerwidth markerheight markerunits refx refy orient textlength lengthadjust rotate startoffset method spacing side fill fill-opacity fill-rule stroke stroke-width stroke-opacity stroke-linecap stroke-linejoin stroke-miterlimit stroke-dasharray stroke-dashoffset stop-color stop-opacity opacity color display visibility overflow clip-path clip-rule mask mask-type filter marker marker-start marker-mid marker-end paint-order vector-effect shape-rendering text-rendering image-rendering color-rendering color-interpolation mix-blend-mode isolation font font-family font-size font-size-adjust font-style font-weight font-stretch font-variant font-kerning font-feature-settings font-variation-settings text-anchor text-decoration text-transform letter-spacing word-spacing line-height white-space writing-mode text-orientation direction unicode-bidi dominant-baseline alignment-baseline baseline-shift glyph-orientation-vertical glyph-orientation-horizontal data-name data-lock data-rot data-sc data-pas data-kind data-c data-bg data-gap data-ang'.split(' ')),
  fn: new Set('url rgb rgba hsl hsla hwb lab lch oklab oklch color color-mix calc min max clamp var matrix matrix3d translate translatex translatey translatez translate3d scale scalex scaley scalez scale3d rotate rotatex rotatey rotatez rotate3d skew skewx skewy perspective blur brightness contrast drop-shadow grayscale hue-rotate invert opacity saturate sepia linear-gradient radial-gradient conic-gradient inset circle ellipse polygon path not is where nth-child nth-of-type nth-last-child nth-last-of-type'.split(' ')),
};
const svgVal = (n, v) => {
  if (n === 'd' || n === 'data-name' || n === 'id') return true;
  const l = v.replace(/[\s\u0000-\u001f\u007f-\u009f]+/g, '').toLowerCase();
  if (n === 'href' || n === 'xlink:href') return v.startsWith('#') || (l.startsWith('data:image/') && !l.startsWith('data:image/svg'));
  if (/javascript:|@import|\\/.test(l) || /url\((?!["']?#)/.test(l)) return false; // CSS는 \75rl( 처럼 글자를 숨겨 적을 수 있음
  return n === 'font-family' || [...v.toLowerCase().matchAll(/([\p{L}\p{N}_-]*)\(/gu)].every(m => !m[1] || SVG_OK.fn.has(m[1]));
};
const svgCss = t => { t = t.replace(/\/\*[\s\S]*?(\*\/|$)/g, ' ').replace(/@(import|charset|namespace)\b(\s*(url\([^)]*\)|"[^"]*"|'[^']*'|[^;{}"'()])*;?)/gi, ''); return (t.match(/[^}]*\}/g) || []).filter(b => svgVal('style', b)).join(''); };
window.PAS_SVG_SAFE = function (g, css) {
  for (const e of [...g.querySelectorAll('*')]) {
    if (!g.contains(e)) continue;
    const t = e.localName.toLowerCase(), mine = e.namespaceURI === 'http://www.w3.org/2000/svg';
    if (mine && t === 'style' && css) { e.textContent = svgCss(e.textContent); continue; }
    if (mine && (t === 'a' || t === 'switch')) { e.replaceWith(...e.childNodes); continue; } // 링크로 싼 도형은 도형만 남김
    if (!mine || !SVG_OK.tag.has(t)) e.remove();
  }
  for (const e of [g, ...g.querySelectorAll('*')]) for (const a of [...e.attributes]) {
    const n = a.name.toLowerCase(); let v = a.value;
    if (n === 'class' && css) continue;
    if (n === 'style') { v = v.split(';').filter(d => { const i = d.indexOf(':'), p = d.slice(0, Math.max(0, i)).trim().toLowerCase(); return i > 0 && (p.startsWith('--') || (SVG_OK.attr.has(p) && p !== 'style' && !/^data-|:/.test(p))) && svgVal(p === 'font-family' ? p : 'style', d); }).join(';'); if (!v.trim()) e.removeAttributeNode(a); else if (v !== a.value) a.value = v; continue; }
    if (!SVG_OK.attr.has(n) || !svgVal(n, v)) e.removeAttributeNode(a);
  }
  return g;
};
window.PAS_HTML_IN = async function (win, opt) {
  opt = opt || {};
  const D = win.document, MM = 25.4 / 96, note = [];
  const r2 = x => Math.round(x * 100) / 100, r3 = x => Math.round(x * 1000) / 1000;
  const cs = e => win.getComputedStyle(e), px = v => parseFloat(v) || 0;
  const hex = c => { if (!c || c === 'transparent') return null; const m = c.match(/rgba?\(([^)]+)\)/); if (!m) return null; const a = m[1].split(/[ ,/]+/).filter(Boolean).map(Number); if (a.length > 3 && a[3] === 0) return null; let q = a.slice(0, 3); if (a.length > 3 && a[3] < 1) q = q.map(v => Math.round(v * a[3] + 255 * (1 - a[3]))); return '#' + q.map(v => Math.round(v).toString(16).padStart(2, '0')).join('').toUpperCase(); };
  const isEl = n => n.nodeType === 1, tagOf = e => e.tagName.toLowerCase();
  for (let e = pages0(D); e && e.nodeType === 1; e = e.parentElement) { const z = win.getComputedStyle(e).zoom; if (z && z !== '1' && z !== 'normal') e.style.setProperty('zoom', '1', 'important'); }
  await D.fonts.ready;
  /* 쪽 찾기 */
  let pages = [...D.querySelectorAll('section.page')];
  if (!pages.length) pages = [...D.querySelectorAll('.page,[data-page],section.sheet')].filter(e => !e.parentElement.closest('.page,[data-page],section.sheet'));
  if (!pages.length) { const b = D.body; pages = [...b.children].filter(e => e.getBoundingClientRect().height > 300 && !/^(script|style)$/i.test(e.tagName)); }
  if (!pages.length) throw new Error('이 HTML에서 페이지를 찾지 못했습니다 (class="page" 인 덩어리가 있어야 합니다)');
  /* ① 꾸밈으로만 있던 것(::before · ::after)을 진짜 요소로 */
  const st0 = D.createElement('style'); st0.textContent = '.__pb::before,.__pa::after{content:none!important;display:none!important}'; D.head.appendChild(st0);
  const all = []; for (const p of pages) for (const e of p.querySelectorAll('*')) if (!e.closest('svg')) all.push(e);
  const jobs = [];
  for (const e of all) for (const w of ['::before', '::after']) {
    const c = win.getComputedStyle(e, w); if (!c.content || c.content === 'none' || c.content === 'normal') continue;
    let t = c.content; if (/^["']/.test(t)) t = t.slice(1, -1).replace(/\\(.)/g, '$1'); else if (/^(open|close)-quote/.test(t)) { const q = (win.getComputedStyle(e).quotes.match(/"[^"]*"/g) || ['"“"', '"”"']).map(x => x.slice(1, -1)); t = /^open/.test(t) ? q[0] : q[1]; } else t = '';
    let s = ''; for (const k of c) if (!/^(content|transition|animation)/.test(k)) s += k + ':' + c.getPropertyValue(k) + ';';
    jobs.push([e, w, t, s]);
  }
  for (const [e, w, t, s] of jobs) { const n = D.createElement('x-t'); n.setAttribute('style', s); n.textContent = t; n.className = '__ps'; if (w === '::before') { e.insertBefore(n, e.firstChild); e.classList.add('__pb'); } else { e.appendChild(n); e.classList.add('__pa'); } }
  /* 칸 위치 재기 */
  const imgs = {}, seen = new Map(), projs = {};
  const toBlobUrl = async src => { const w = await win.fetch(src); if (!w.ok) throw new Error('그림'); const b = await w.blob(); if (b.type && !/^image\//.test(b.type)) throw new Error('그림'); return await new Promise(r => { const f = new FileReader(); f.onload = () => r(f.result); f.readAsDataURL(b); }); };
  const safe = s => (s || '').replace(/[\\/:*?"<>|\n\r\t#%&{}]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 28).trim();
  async function saveImg(src, pno, name) {
    let url = src.startsWith('data:') ? src : await toBlobUrl(src);
    if (seen.has(url)) return seen.get(url);
    const ext = ((url.match(/^data:image\/([a-z+]+)/) || [])[1] || 'jpg').replace('jpeg', 'jpg').replace('svg+xml', 'svg');
    const base = `그림/p${String(pno).padStart(2, '0')}_${safe(name) || '그림'}`; let n = base + '.' + ext, i = 2; while (imgs[n]) n = `${base}_${i++}.${ext}`;
    imgs[n] = url; seen.set(url, n); return n;
  }
  const out = [];
  for (let pi = 0; pi < pages.length; pi++) {
    const P = pages[pi], O = P.getBoundingClientRect(), blocks = [], pno = pi + 1;
    const pageW = O.width * MM, pageH = O.height * MM;
    const R = r => ({ x: (r.left - O.left) * MM, y: (r.top - O.top) * MM, w: r.width * MM, h: r.height * MM });
    const used = {};
    const uniq = n => { n = (n || '칸').slice(0, 26); used[n] = (used[n] || 0) + 1; return used[n] > 1 ? `${n} ${used[n]}` : n; };
    const push = (k, r, o) => { const b = Object.assign({ k, label: uniq(o.name || (k === 'img' ? '그림' : k === 'tbl' ? '표' : k === 'acc' ? '바탕' : '글')), c: 0, n: 1, r: 0, m: 1, mm: [r3(r.x), r3(r.y), Math.max(0.05, r3(r.w)), Math.max(0.05, r3(r.h))], text: '', '이름보이기': false, '테두리': '없음', '칸꾸밈': {} }, o); delete b.name; b['이름표'] = b.label; if (!Object.keys(b['칸꾸밈']).length) delete b['칸꾸밈']; blocks.push(b); return b; };
    /* 바탕 · 테두리 */
    const paintOf = e => {
      const c = cs(e), o = {}; const bg = hex(c.backgroundColor); if (bg) o.bg = bg;
      const B = ['Top', 'Right', 'Bottom', 'Left'].map(s => { const w = px(c['border' + s + 'Width']), st = c['border' + s + 'Style'], k = hex(c['border' + s + 'Color']); return w > 0 && st !== 'none' && k ? `${r3(w * MM)} ${k}${st === 'dashed' || st === 'dotted' ? ' 점선' : ''}` : null; });
      if (B.some(Boolean)) o.bs = { t: B[0], r: B[1], b: B[2], l: B[3] };
      const rd = c.borderTopLeftRadius; if (rd && rd !== '0px') { const q = e.getBoundingClientRect(); o.rd = rd.endsWith('%') ? r2(Math.min(q.width, q.height) * MM * px(rd) / 100) : r2(px(rd) * MM); }
      if (c.clipPath && c.clipPath.startsWith('polygon(')) o.cp = c.clipPath.replace(/^polygon\((nonzero|evenodd),\s*/, 'polygon(');
      if (c.boxShadow && c.boxShadow !== 'none') { const m = c.boxShadow.match(/(rgba?\([^)]+\)) 0px 0px 0px ([\d.]+)px/); if (m && hex(m[1])) o.ring = `${r3(px(m[2]) * MM)} ${hex(m[1])}`; else { const q = c.boxShadow.match(/(rgba?\([^)]+\)) (-?[\d.]+)px (-?[\d.]+)px ([\d.]+)px/); if (q) o.sh = c.boxShadow; } }
      if (c.outlineStyle === 'solid' && px(c.outlineWidth) > 0 && hex(c.outlineColor)) o.ol = `${r3(px(c.outlineWidth) * MM)} ${hex(c.outlineColor)}${px(c.outlineOffset) ? ' ' + r3(px(c.outlineOffset) * MM) : ''}`;
      return o;
    };
    const painted = p => !!(p.ol || p.bg || p.bs || p.ring || p.sh || p.cp);
    const putPaint = (o, p) => { if (p.bg) o['배경'] = p.bg; else o['칸꾸밈'].nobg = true; if (p.bs) o['칸꾸밈'].bs = p.bs; if (p.rd) o['칸꾸밈'].rnd = p.rd; if (p.cp) o['칸꾸밈'].cp = p.cp; if (p.ring) o['칸꾸밈'].ring = p.ring; if (p.ol) o['칸꾸밈'].ol = p.ol; return o; };
    /* 글 모으기 */
    const inl = d => /^(inline|contents)/.test(d) || d === 'ruby';
    const hasMedia = e => !!e.querySelector('img,svg,table,video,canvas,iframe');
    const posd = c => c.position === 'absolute' || c.position === 'fixed';
    const visible = e => { const c = cs(e); return c.display !== 'none' && c.visibility !== 'hidden'; };
    const textual = e => { /* 이 덩어리를 글 칸 하나로 담을 수 있는가 */
      if (/^(img|svg|table|video|canvas|iframe|script|style)$/i.test(tagOf(e))) return false;
      if (hasMedia(e) || !e.textContent.trim()) return false;
      const ok = (x, top) => { for (const k of x.children) { if (!visible(k)) continue; const c = cs(k); if (posd(c)) return false; if (c.transform !== 'none' || c.clipPath !== 'none') return false;
          if (/^inline(-block|-flex|-grid)?$/.test(c.display)) { if (c.display !== 'inline' && k.children.length > 0 && [...k.querySelectorAll('*')].some(z => !/^inline$/.test(cs(z).display))) return false; if (!ok(k)) return false; continue; }
          if (!/^(block|list-item|flow-root)$/.test(c.display) && !(c.display === 'flex' && c.flexDirection === 'column')) { if (!(c.display === 'flex' && k.children.length === 0)) return false; }
          if (painted(paintOf(k)) ) return false; if (c.columnCount !== 'auto') return false; if (!ok(k)) return false; } return true; };
      const c = cs(e); if (c.columnCount !== 'auto') return false;
      if (/^(grid|inline-grid)$/.test(c.display) || (/flex/.test(c.display) && !/column/.test(c.flexDirection))) { if (e.children.length) return false; }
      return ok(e);
    };
    const lhOf = c => c.lineHeight === 'normal' ? px(c.fontSize) * 1.193 : px(c.lineHeight);
    const styleOf = e => { const c = cs(e), f = px(c.fontSize); return { pt: r2(f * .75), w: +c.fontWeight || 400, c: hex(c.color) || '#1B272B', lh: r3(lhOf(c) / f * 100), ls: c.letterSpacing === 'normal' ? 0 : r2(px(c.letterSpacing) / f * 100), i: c.fontStyle === 'italic', u: /underline/.test(c.textDecorationLine), up: c.textTransform === 'uppercase' }; };
    /* 요소 → 문단들 [{runs, top, bottom, left, right, al}] */
    const paras = e => {
      const L = []; let cur = null; const own = (blk) => { cur = { runs: [], blk, rects: [], lh: 0 }; L.push(cur); return cur; };
      const add = (blk, t, s, x, rects) => { if (!cur || cur.blk !== blk) own(blk); cur.runs.push(Object.assign({ t }, s, x || {})); for (const r of rects || []) if (r.width || r.height) cur.rects.push([r, s.lh / 100 * s.pt / .75]); };
      const go = (n, blk, acc) => {
        for (const k of [...n.childNodes]) {
          if (k.nodeType === 3) {
            const pre = /^pre/.test(cs(n).whiteSpace); let t = k.nodeValue; if (!pre) t = t.replace(/[ \t\n\r\f]+/g, ' ');
            if (!t) continue; if (t === ' ' && (!cur || cur.blk !== blk || !cur.runs.length)) continue;
            const g = D.createRange(); g.selectNodeContents(k); const s = styleOf(n); if (s.up) t = t.toUpperCase();
            add(blk, t, s, acc, t.trim() ? [...g.getClientRects()] : []); continue;
          }
          if (!isEl(k) || !visible(k)) continue;
          if (tagOf(k) === 'br') { if (!cur || cur.blk !== blk) own(blk); cur.runs.push(Object.assign({ t: '\n' }, styleOf(n))); continue; }
          const c = cs(k);
          if (c.display === 'inline') { const x = Object.assign({}, acc); const ml = px(c.marginLeft) + px(c.paddingLeft), mr = px(c.marginRight) + px(c.paddingRight); const bg = hex(c.backgroundColor);
            const i0 = cur && cur.blk === blk ? cur.runs.length : 0; const before = cur; go(k, blk, x); const rr = (cur === before ? cur.runs.slice(i0) : cur ? cur.runs : []).filter(r => r.t !== '\n');
            if (rr.length) { if (ml) rr[0].ml = r2((rr[0].ml || 0) + ml * MM); if (mr) { const z = rr[rr.length - 1]; z.mr = r2((z.mr || 0) + mr * MM); } if (bg) rr.forEach(r => { r.bx = { bg, inl: 1 }; }); }
            continue; }
          if (/^inline-/.test(c.display)) { const q = k.getBoundingClientRect(), s = styleOf(k), p = paintOf(k), t = k.textContent.replace(/\s+/g, ' ').trim();
            if (!t && p.bg && q.width * MM < 2.5) { add(blk, '▌', s, { bar: p.bg, ml: r2(px(c.marginLeft) * MM) || undefined, mr: r2(px(c.marginRight) * MM), bw: r2(q.width * MM), bh: r2(q.height * MM), va: /px$/.test(c.verticalAlign) ? r2(px(c.verticalAlign) * MM) : undefined }, [q]); continue; }
            const bx = { w: r2(q.width * MM), h: r2(q.height * MM), tlh: r2(lhOf(c) * MM), va: /px$/.test(c.verticalAlign) ? r2(px(c.verticalAlign) * MM) : undefined, vm: c.verticalAlign === 'middle' ? 1 : undefined }; if (p.bg) bx.bg = p.bg; if (p.rd) bx.rd = p.rd; if (p.bs && p.bs.t) { bx.bw = +p.bs.t.split(' ')[0]; bx.bc = p.bs.t.split(' ')[1]; } if (px(c.marginLeft)) bx.ml = r2(px(c.marginLeft) * MM); if (px(c.marginRight)) bx.mr = r2(px(c.marginRight) * MM);
            if (/flex|grid/.test(c.display) && c.alignItems === 'center') bx.tlh = r2((q.height - 2 * px(c.borderTopWidth)) * MM); if (c.textAlign === 'left' || c.textAlign === 'start') if (!/flex|grid/.test(c.display)) bx.al = 'l';
            if (bx.al === 'l' && px(c.paddingLeft)) bx.pl = r2(px(c.paddingLeft) * MM);
            add(blk, t || '\u00a0', s, { bx }, [q]); continue; }
          cur = null; go(k, k, acc); cur = null;
        }
      };
      go(e, e, {});
      const res = [];
      for (const p of L) {
        while (p.runs.length && /^ *$/.test(p.runs[0].t) ) p.runs.shift(); if (!p.runs.length) continue;
        for (let i = 0; i < p.runs.length; i++) { const a = p.runs[i], b = p.runs[i - 1]; if (!b || /[\n ]$/.test(b.t)) if (a.t !== '\n') a.t = a.t.replace(/^ /, ''); if (a.t === '\n' && b && b.t !== '\n') b.t = b.t.replace(/ $/, ''); }
        const z = p.runs[p.runs.length - 1]; z.t = z.t.replace(/ $/, ''); p.runs = p.runs.filter(r => r.t); while (p.runs.length && p.runs[p.runs.length - 1].t === '\n') p.runs.pop();
        if (!p.runs.length || !p.rects.length) continue;
        const c = cs(p.blk), q = p.blk.getBoundingClientRect(), isB = !inl(c.display);
        const tops = p.rects.map(([r, l]) => r.top + (r.height - l) / 2), bots = p.rects.map(([r, l]) => r.bottom - (r.height - l) / 2);
        const slh = lhOf(c);
        const onlyKid = [...p.blk.childNodes].every(k => k.nodeType === 3 || (isEl(k) && /^inline/.test(cs(k).display)) || (isEl(k) && tagOf(k) === 'br'));
        const L0 = q.left + px(c.paddingLeft) + px(c.borderLeftWidth), R0 = q.right - px(c.paddingRight) - px(c.borderRightWidth);
        const flex = /flex|grid/.test(c.display);
        res.push({ runs: p.runs, slh, strut: styleOf(p.blk), top: isB && onlyKid && !flex ? q.top + px(c.paddingTop) + px(c.borderTopWidth) : Math.min(...tops), bottom: isB && onlyKid && !flex ? q.bottom - px(c.paddingBottom) - px(c.borderBottomWidth) : Math.max(...bots),
          left: L0, right: R0, tl: Math.min(...p.rects.map(x => x[0].left)), tr: Math.max(...p.rects.map(x => x[0].right)), al: flex ? 'flex' : c.textAlign, nw: c.whiteSpace === 'nowrap' || /^pre$/.test(c.whiteSpace), ind: px(c.textIndent), lines: new Set(p.rects.map(x => Math.round((x[0].top + x[0].bottom) / 2 / 6))).size, wb: c.wordBreak === 'keep-all', tw: c.textWrapStyle && c.textWrapStyle !== 'auto' ? c.textWrapStyle : undefined, sh: c.textShadow !== 'none' });
      }
      return res;
    };
    /* 문단들 → 서식글 · 글모양 */
    const runsOut = (ps, base, dt) => {
      const o = []; let prevB = null;
      for (const p of ps) {
        if (prevB !== null) { o.push({ t: '\n', g: r3(Math.max(0, (p.top - prevB) * MM)) }); }
        for (const r of p.runs) {
          const q = { t: r.t }; if (r.pt !== base.pt) q.pt = r.pt; if (r.w !== base.w) q.w = r.w; if (r.c !== base.c) q.c = r.c; if (Math.abs(r.lh - base.lh) > .5) q.lh = r.lh; if (Math.abs(r.ls - base.ls) > .05) q.ls = r.ls; if (r.i) q.i = true; if (r.u) q.u = true;
          for (const k of ['ml', 'mr', 'bar', 'bw', 'bh', 'va', 'bx']) if (r[k] !== undefined) q[k] = r[k];
          const z = o[o.length - 1]; if (z && !('g' in z) && !z.bar && !q.bar && !z.bx && !q.bx && z.t !== '\n' && q.t !== '\n' && z.mr === undefined && q.ml === undefined) { const a = JSON.stringify(Object.assign({}, z, { t: '', mr: undefined })), b = JSON.stringify(Object.assign({}, q, { t: '', mr: undefined })); if (a === b) { z.t += q.t; if (q.mr !== undefined) z.mr = q.mr; continue; } }
          o.push(q);
        }
        prevB = p.bottom;
      }
      return o;
    };
    const rot0 = c => { if (c.transform === 'none') return 0; const m = c.transform.match(/matrix\(([^)]+)\)/); if (!m) return 0; const a = m[1].split(',').map(Number); return r2(Math.atan2(a[1], a[0]) * 180 / Math.PI); };
    const putText = (ps, box, paint, name, extra) => {
      /* 바탕이 되는 글: 줄 높이가 가장 작은 조각 (칸의 받침 줄이 글보다 커지지 않게) */
      const cand = []; for (const p of ps) for (const r of p.runs) if (r.t.trim() && !r.bar && !r.bx) cand.push(r); if (!cand.length) for (const p of ps) cand.push(...p.runs);
      const cnt = {}; cand.forEach(r => { const k = [r.pt, r.w, r.c, r.lh, r.ls].join('|'); cnt[k] = (cnt[k] || 0) + r.t.length; });
      const mn = Math.min(...cand.map(r => r.pt * r.lh)); const base = cand.filter(r => r.pt * r.lh <= mn + .6).sort((a, b) => cnt[[b.pt, b.w, b.c, b.lh, b.ls].join('|')] - cnt[[a.pt, a.w, a.c, a.lh, a.ls].join('|')])[0];
      const runs = runsOut(ps, base); const text = runs.map(r => r.t).join('');
      const g = { lh: base.lh, pd: 0 }; if (base.ls) g.ls = base.ls; g.fw = base.w;
      const o = { name: name || safe(text.replace(/▌/g, '').split('\n')[0]).slice(0, 16), text, '글자': base.pt, '글자꾸밈': true, '글씨': base.c, '글모양': g, '칸꾸밈': Object.assign({}, extra || {}) };
      if (runs.some(r => Object.keys(r).length > 1)) o['서식글'] = runs;
      if (ps[0].wb) o['칸꾸밈'].wb = true; if (ps[0].tw) o['칸꾸밈'].tw = ps[0].tw; if (!paint || !paint.bg) o['칸꾸밈'].nobg = true; if (ps[0].sh) o['칸꾸밈'].tsh = true;
      let r;
      const p0 = ps[0], oneline = ps.length === 1 && p0.lines === 1;
      let al = p0.al === 'center' ? '가운데' : (p0.al === 'right' || p0.al === 'end') ? '오른쪽' : null;
      const top = p0.top, bot = ps[ps.length - 1].bottom;
      if (paint) {
        r = box; const l = p0.left - box.l, rr = box.rt - p0.right; let pl = l, pr = rr;
        if (p0.al === 'flex' || p0.left !== p0.left) { const gl = p0.tl - box.l, gr = box.rt - p0.tr; if (Math.abs(gl - gr) < 1.5 && gl > 1) { al = '가운데'; pl = pr = Math.max(0, Math.min(gl, gr) - 1); } else if (gl > gr + 2) { al = '오른쪽'; pl = 0; pr = gr; } else { pl = gl; pr = 0; } }
        if (oneline && al === '가운데' && Math.abs(pl - pr) < 1) pl = pr = 0;
        const gt = top - box.t, gb = box.b - bot, mid = Math.abs(gt - gb) < 1 && gt > 1; if (mid) g.va = '가운데';
        o['칸꾸밈'].pdl = [mid ? 0 : r3(gt * MM), r3(pr * MM), 0, r3(pl * MM)]; if (oneline) o['칸꾸밈'].nw = true; putPaint(o, paint);
        if (al) g.ta = al; o['칸꾸밈'].ov = true;
        return push('txt', { x: (box.l - O.left) * MM, y: (box.t - O.top) * MM, w: (box.rt - box.l) * MM, h: (box.b - box.t) * MM }, o);
      }
      let L = Math.min(...ps.map(p => p.left)), Rt = Math.max(...ps.map(p => p.right));
      if (p0.al === 'flex') { L = p0.tl; Rt = p0.tr + 1; al = null; const gl = p0.tl - p0.left, gr = p0.right - p0.tr; if (Math.abs(gl - gr) < 1.5 && gl > 1) { L = p0.left; Rt = p0.right; al = '가운데'; } }
      if (al) g.ta = al; if (oneline || p0.nw) o['칸꾸밈'].nw = true; o['칸꾸밈'].ov = true;
      return push('txt', { x: (L - O.left) * MM, y: (top - O.top) * MM, w: (Rt - L) * MM + .02, h: Math.max(.5, (bot - top) * MM) }, o);
    };
    const SK = ['fill', 'stroke', 'stroke-width', 'stroke-dasharray', 'stroke-linejoin', 'stroke-linecap', 'opacity', 'fill-opacity', 'stroke-opacity', 'font-size', 'font-weight', 'letter-spacing', 'text-anchor', 'dominant-baseline', 'fill-rule', 'stop-color'], SD = { fill: 'rgb(0, 0, 0)', stroke: 'none', 'stroke-width': '1px', 'stroke-dasharray': 'none', 'stroke-linejoin': 'miter', 'stroke-linecap': 'butt', opacity: '1', 'fill-opacity': '1', 'stroke-opacity': '1', 'letter-spacing': 'normal', 'text-anchor': 'start', 'dominant-baseline': 'auto', 'fill-rule': 'nonzero' };
    /* 그림 */
    const clipBox = e => { let b = { l: O.left, t: O.top, r: O.right, b: O.bottom }; for (let p = e.parentElement; p && p !== P.parentElement; p = p.parentElement) { const c = cs(p); if (/hidden|clip|auto|scroll/.test(c.overflowX + c.overflowY)) { const q = p.getBoundingClientRect(); b = { l: Math.max(b.l, q.left), t: Math.max(b.t, q.top), r: Math.min(b.r, q.right), b: Math.min(b.b, q.bottom) }; } } return b; };
    const natural = async src => { const i = new win.Image(); i.src = src; await i.decode().catch(() => {}); return [i.naturalWidth || 1, i.naturalHeight || 1]; };
    const nameNear = e => { const f = e.closest('figure'); const c = (f && f.querySelector('figcaption')) || null; if (c) { const b = c.querySelector('b'); return safe(b ? b.textContent : c.textContent); } if (e.alt) return safe(e.alt); let p = e.parentElement; for (let i = 0; i < 3 && p && p !== P; i++, p = p.parentElement) { const t = p.querySelector('h2,h3,b'); if (t && t.textContent.trim()) return safe(t.textContent); } return '그림'; };
    /* 화면에 보이는 자리 vis, 그림이 실제로 그려진 자리 im (둘 다 px) → 칸 하나 */
    const svgText = async src => { if (/^data:image\/svg/i.test(src)) { const c = src.indexOf(','), h = src.slice(0, c), b = src.slice(c + 1); return /base64/.test(h) ? new TextDecoder().decode(Uint8Array.from(atob(b), z => z.charCodeAt(0))) : decodeURIComponent(b); } if (/\.svg(\?|#|$)/i.test(src)) { const w = await win.fetch(src); if (!w.ok) throw new Error('그림'); return await w.text(); } return null; };
    let lost = 0;
    const putImg = async (src, vis, im, nm, name, extra, simple) => {
      /* 선으로 된 그림(SVG)은 사진이 아니라 도형으로: 확대해도 또렷하고 안의 글도 고칠 수 있음 */
      let sx = null, file = null; try { sx = await svgText(src); if (!sx) file = await saveImg(src, pno, name); } catch (x) { sx = null; } // 인터넷이나 옆 파일의 그림은 못 읽음 → 빈 그림 칸
      if (sx) {
        const h = D.createElement('div'); h.style.cssText = 'position:absolute;left:-9999px;top:0'; /* 걸러 낸 뒤에만 문서에 붙임 */
        const g = new win.DOMParser().parseFromString(sx.replace(/<\?xml[^>]*>|<!DOCTYPE[^>]*>/g, ''), 'text/html').querySelector('svg'); if (g) h.appendChild(D.adoptNode(window.PAS_SVG_SAFE(g, true))); D.body.appendChild(h);
        if (g) {
          let vb = (g.getAttribute('viewBox') || '').trim().split(/[ ,]+/).map(Number); if (vb.length !== 4 || vb.some(isNaN)) vb = [0, 0, px(g.getAttribute('width')) || 100, px(g.getAttribute('height')) || 100];
          if (g.querySelector('style')) { for (const o of g.querySelectorAll('[class]')) { const c = cs(o); for (const k of SK) { const v = c.getPropertyValue(k); if (v && v !== SD[k]) { const q = /^rgb\(/.test(v) ? hex(v) : v; o.setAttribute(k, /px$/.test(q) ? String(px(q)) : q); } } o.removeAttribute('class'); } g.querySelectorAll('style').forEach(x => x.remove()); }
          window.PAS_SVG_SAFE(g);
          let q = im; const W = im.r - im.l, H = im.b - im.t, a = Math.min(W / vb[2], H / vb[3]); q = { l: im.l + (W - vb[2] * a) / 2, t: im.t + (H - vb[3] * a) / 2 };
          const v = { l: Math.max(vis.l, im.l), t: Math.max(vis.t, im.t), r: Math.min(vis.r, im.r), b: Math.min(vis.b, im.b) };
          const root = ['fill', 'stroke', 'stroke-width', 'stroke-linejoin', 'stroke-linecap', 'font-size', 'font-family'].map(k => g.getAttribute(k) ? ` ${k}="${g.getAttribute(k)}"` : '').join('');
          const inner = g.innerHTML.replace(/&nbsp;/g, '\u00a0').replace(/ xmlns(:xlink)?="[^"]*"/g, ''); h.remove();
          if (v.r - v.l < .5 || v.b - v.t < .5) return null;
          return push('txt', { x: (v.l - O.left) * MM, y: (v.t - O.top) * MM, w: (v.r - v.l) * MM, h: (v.b - v.t) * MM }, { name, '자료': { '종류': '도형', vb: [vb[0] + (v.l - q.l) / a, vb[1] + (v.t - q.t) / a, (v.r - v.l) / a, (v.b - v.t) / a].map(r3), par: 'none', svg: root ? `<g${root}>${inner}</g>` : inner }, '칸꾸밈': Object.assign({}, extra || {}) });
        } h.remove();
      }
      if (!sx && !file) { lost++; const v = { l: Math.max(vis.l, im.l), t: Math.max(vis.t, im.t), r: Math.min(vis.r, im.r), b: Math.min(vis.b, im.b) }, z = v.r - v.l < 5 || v.b - v.t < 5 ? vis : v; if (z.r - z.l < .5 || z.b - z.t < .5) return null; return push('img', { x: (z.l - O.left) * MM, y: (z.t - O.top) * MM, w: (z.r - z.l) * MM, h: (z.b - z.t) * MM }, { name, '칸꾸밈': Object.assign({}, extra || {}) }); }
      if (!file) file = await saveImg(src, pno, name); const g = { '파일': file, '추가': true };
      if (simple) Object.assign(g, simple); else {
        const v = { l: Math.max(vis.l, im.l), t: Math.max(vis.t, im.t), r: Math.min(vis.r, im.r), b: Math.min(vis.b, im.b) }; if (v.r - v.l < .5 || v.b - v.t < .5) return null;
        const W = im.r - im.l, H = im.b - im.t, c = [(v.l - im.l) / W, (v.t - im.t) / H, (v.r - im.l) / W, (v.b - im.t) / H].map(x => Math.round(x * 1e4) / 1e4); vis = v; g['맞춤'] = 'cover'; if (c[0] > .0005 || c[1] > .0005 || c[2] < .9995 || c[3] < .9995) g['자르기'] = c;
      }
      return push('img', { x: (vis.l - O.left) * MM, y: (vis.t - O.top) * MM, w: (vis.r - vis.l) * MM, h: (vis.b - vis.t) * MM }, { name, '그림': g, '칸꾸밈': Object.assign({}, extra || {}) });
    };
    const doImg = async (e, ex) => {
      const c = cs(e), q = e.getBoundingClientRect(); if (q.width < 1 || q.height < 1) return; const src = e.currentSrc || e.src; const [nw, nh] = await natural(src);
      const b = { l: q.left + px(c.paddingLeft) + px(c.borderLeftWidth), t: q.top + px(c.paddingTop) + px(c.borderTopWidth), r: q.right - px(c.paddingRight) - px(c.borderRightWidth), b: q.bottom - px(c.paddingBottom) - px(c.borderBottomWidth) };
      const p = paintOf(e); if (painted(p)) push('acc', R(q), putPaint({ '칸꾸밈': {} }, p));
      const W = b.r - b.l, H = b.b - b.t, fit = c.objectFit; let w = W, h = H; if (fit === 'cover' || fit === 'contain') { const s = fit === 'cover' ? Math.max(W / nw, H / nh) : Math.min(W / nw, H / nh); w = nw * s; h = nh * s; }
      const op = c.objectPosition.split(' '); const pos = (v, room) => /%$/.test(v) ? room * px(v) / 100 : px(v); const x = b.l + pos(op[0], W - w), y = b.t + pos(op[1] || '50%', H - h);
      const extra = Object.assign({}, ex); if (c.mixBlendMode === 'multiply') extra.mul = true; if (px(c.borderTopLeftRadius)) extra.rnd = p.rd; if (+c.opacity < 1) extra.cop = Math.round(c.opacity * 100);
      const cl = clipBox(e), same = cl.l <= b.l + .6 && cl.t <= b.t + .6 && cl.r >= b.r - .6 && cl.b >= b.b - .6;
      const simple = same && (fit === 'cover' || fit === 'contain') && op.every(v => /%$/.test(v)) ? { '맞춤': fit, '위치': `${px(op[0])}% ${px(op[1])}%` } : null;
      const vis = simple ? b : { l: Math.max(b.l, cl.l), t: Math.max(b.t, cl.t), r: Math.min(b.r, cl.r), b: Math.min(b.b, cl.b) };
      await putImg(src, vis, { l: x, t: y, r: x + w, b: y + h }, 0, nameNear(e), extra, simple);
    };
    /* 선 그림 (SVG) → 그림 칸 + 도형 */
    const doSvg = async (e, ex) => {
      const q = e.getBoundingClientRect(); if (q.width < .5 || q.height < .5) return; const m = e.getScreenCTM(); if (!m) return; const inv = m.inverse();
      const pt = (x, y) => { const p = e.createSVGPoint(); p.x = x; p.y = y; return p.matrixTransform(inv); };
      { const p = paintOf(e); if (painted(p)) push('acc', R(q), putPaint({ '칸꾸밈': Object.assign({}, ex) }, p)); }
      const c0 = cs(e), over = c0.overflow === 'visible' || c0.overflowX === 'visible'; const name = nameNear(e);
      const cl0 = clipBox(e); const V = over ? cl0 : { l: Math.max(cl0.l, q.left), t: Math.max(cl0.t, q.top), r: Math.min(cl0.r, q.right), b: Math.min(cl0.b, q.bottom) };
      const hot = []; for (const i of e.querySelectorAll('image,use')) { if (i.closest('defs,symbol,pattern,clipPath,mask')) continue; let t = i; if (tagOf(i) === 'use') { t = D.querySelector((i.getAttribute('href') || i.getAttribute('xlink:href') || '#__none').replace(/([^\w#-])/g, '\\$1')); if (!t || tagOf(t) !== 'image') continue; } hot.push([i, t]); }
      let first = null, nimg = 0;
      for (const [i, t] of hot) {
        const src = t.getAttribute('href') || t.getAttribute('xlink:href'); if (!src) continue; const a = i.getBoundingClientRect(); const [nw, nh] = await natural(src);
        let v = V; const cp = i.closest('[clip-path]'); if (cp) { const id = (cp.getAttribute('clip-path').match(/#([^)"']+)/) || [])[1], ce = id && D.getElementById(id), sh = ce && ce.querySelector('rect'); if (sh) { const mm = cp.getScreenCTM(), g = (x, y) => { const p = e.createSVGPoint(); p.x = x; p.y = y; return p.matrixTransform(mm); }; const A = n => +sh.getAttribute(n) || 0, p1 = g(A('x'), A('y')), p2 = g(A('x') + A('width'), A('y') + A('height')); v = { l: Math.max(V.l, p1.x), t: Math.max(V.t, p1.y), r: Math.min(V.r, p2.x), b: Math.min(V.b, p2.y) }; } else note.push(`${pno}쪽: 「${name}」 그림의 오려 낸 모양은 네모로 바꿨습니다`); }
        let im = { l: a.left, t: a.top, r: a.right, b: a.bottom }; const par = t.getAttribute('preserveAspectRatio') || ''; if (!/none/.test(par)) { const W = a.width, H = a.height, sl = /slice/.test(par), s = sl ? Math.max(W / nw, H / nh) : Math.min(W / nw, H / nh), w = nw * s, h = nh * s; const fx = /xMin/.test(par) ? 0 : /xMax/.test(par) ? 1 : .5, fy = /YMin/.test(par) ? 0 : /YMax/.test(par) ? 1 : .5; if (sl) v = { l: Math.max(v.l, a.left), t: Math.max(v.t, a.top), r: Math.min(v.r, a.right), b: Math.min(v.b, a.bottom) }; im = { l: a.left + (W - w) * fx, t: a.top + (H - h) * fy, r: 0, b: 0 }; im.r = im.l + w; im.b = im.t + h; }
        const xx = Object.assign({}, ex); if (+cs(i).opacity < 1) xx.cop = Math.round(cs(i).opacity * 100); if (cs(i).mixBlendMode === 'multiply') xx.mul = true;
        const b = await putImg(src, v, im, 0, name, xx, null); if (b) { nimg++; if (!first) first = b; }
      }
      /* 나머지 선 · 글 · 면 */
      const cp = e.cloneNode(true), A = [...e.querySelectorAll('*')], B = [...cp.querySelectorAll('*')];
      A.forEach((o, i) => { const n = B[i]; if (!n) return; if (hot.some(h => h[0] === o)) { n.setAttribute('data-x', '1'); return; } const c = cs(o); for (const k of SK) { let v = c.getPropertyValue(k); const pk = (k in SD) ? SD[k] : ''; if (/^font|^letter|^text-anchor|^dominant/.test(k) && !/^(text|tspan)$/i.test(o.tagName)) { n.removeAttribute(k); continue; } if (v === pk || !v) { n.removeAttribute(k); if (n.style) n.style.removeProperty(k); continue; } if (/^url/.test(v)) v = v.replace(/url\(["']?[^#]*#([^)"']+)["']?\)/, 'url(#$1)').replace(/\).*$/, ')'); if (n.style) n.style.removeProperty(k); const h = /^rgb/.test(v) && !/rgba/.test(v) ? hex(v) : v; n.setAttribute(k, /px$/.test(h) ? String(r3(px(h))) : h); }
        for (const k of ['marker-start', 'marker-mid', 'marker-end']) { const v = c.getPropertyValue(k); if (v && v !== 'none') { n.setAttribute(k, v.replace(/url\(["']?[^#]*#([^)"']+)["']?\)/, 'url(#$1)')); } }
        n.removeAttribute('class'); if (n.getAttribute('style') === '') n.removeAttribute('style'); if (/^text$/i.test(o.tagName)) n.removeAttribute('font-family'); });
      B.filter(n => n.hasAttribute('data-x')).forEach(n => n.remove()); window.PAS_SVG_SAFE(cp);
      const inner = cp.innerHTML.replace(/&nbsp;/g, '\u00a0').replace(/ xmlns(:xlink)?="[^"]*"/g, '').replace(/>\s+</g, '><').trim(); const drawn = cp.querySelector('path,rect,circle,ellipse,line,polyline,polygon,text,use'); if (!drawn || ![...cp.querySelectorAll('path,rect,circle,ellipse,line,polyline,polygon,text,use')].some(n => !n.closest('defs,clipPath,mask,pattern,symbol,marker'))) return;
      const near1 = b => { const [x, y, w, h] = b.mm; return O.left + x / MM <= q.left + 1.5 && O.top + y / MM <= q.top + 1.5 && O.left + (x + w) / MM >= Math.min(q.right, cl0.r) - 1.5 && O.top + (y + h) / MM >= Math.min(q.bottom, cl0.b) - 1.5; };
      if (first && !over && !near1(first)) first = null; // 그림 옆에 따로 그린 것이 잘리지 않게
      let box; if (first && nimg === 1 && first.k === 'img') { const [x, y, w, h] = first.mm; box = { l: O.left + x / MM, t: O.top + y / MM, r: O.left + (x + w) / MM, b: O.top + (y + h) / MM }; } else box = { l: q.left, t: q.top, r: q.right, b: q.bottom };
      const p1 = pt(box.l, box.t), p2 = pt(box.r, box.b), dat = { '종류': '도형', vb: [p1.x, p1.y, p2.x - p1.x, p2.y - p1.y].map(r3), par: 'none', svg: inner }; if (over) dat['넘침'] = true;
      if (first && nimg === 1 && first.k === 'img') first['자료'] = dat; else push('txt', { x: (box.l - O.left) * MM, y: (box.t - O.top) * MM, w: (box.r - box.l) * MM, h: (box.b - box.t) * MM }, { name: (name === '그림' ? '도형' : name + ' 도형').slice(0, 24), '자료': dat, '칸꾸밈': Object.assign({}, ex) });
    };
    /* 표 */
    const doTable = (e, ex) => {
      const q = e.getBoundingClientRect(), rows = [...e.rows]; if (!rows.length || e.querySelector('img,svg')) return false;
      const occ = [], cells = []; let nc = 0; rows.forEach((tr, r) => { occ[r] = occ[r] || []; let c = 0; for (const td of tr.cells) { while (occ[r][c]) c++; const rs = td.rowSpan, k = td.colSpan; for (let y = 0; y < rs; y++) { occ[r + y] = occ[r + y] || []; for (let x = 0; x < k; x++) occ[r + y][c + x] = 1; } cells.push([r, c, rs, k, td]); c += k; nc = Math.max(nc, c); } });
      const X = Array(nc + 1).fill(null), Y = rows.map(t => t.getBoundingClientRect()); for (const [r, c, rs, k, td] of cells) { const b = td.getBoundingClientRect(); X[c] = X[c] === null ? b.left : Math.min(X[c], b.left); X[c + k] = Math.max(X[c + k] || 0, b.right); } for (let i = 1; i <= nc; i++) if (X[i] === null) X[i] = X[i - 1];
      const g = rows.map(() => Array(nc).fill('')), look = {}, merge = [];
      for (const [r, c, rs, k, td] of cells) { const s = cs(td), ps = paras(td), o = {}; if (rs > 1 || k > 1) merge.push([r, c, rs, k]); const line = w => { const v = px(s['border' + w + 'Width']), h = hex(s['border' + w + 'Color']); return v > 0 && s['border' + w + 'Style'] !== 'none' && h ? `${r3(v * MM)} ${h}` : null; };
        const p = paintOf(td), rp = paintOf(td.parentElement); if (p.bg || rp.bg) o.bg = p.bg || rp.bg; const L = [['bt', line('Top')], ['bb', line('Bottom')], ['bl', line('Left')], ['br', line('Right')]]; for (const [n, v] of L) if (v) o[n] = v;
        o.pd = [px(s.paddingTop), px(s.paddingRight), px(s.paddingBottom), px(s.paddingLeft)].map(v => r3(v * MM)); const b = styleOf(td); if (s.textAlign === 'center') o.al = '가운데'; else if (/right|end/.test(s.textAlign)) o.al = '오른쪽'; o.va = s.verticalAlign === 'middle' ? '가운데' : s.verticalAlign === 'bottom' ? '아래' : '위'; if (s.whiteSpace === 'nowrap') o.nw = true;
        o.pt = b.pt; o.w = b.w; o.lh = b.lh; o.fg = b.c; if (b.ls) o.ls = b.ls;
        if (ps.length) { const base = { pt: b.pt, w: b.w, c: b.c, lh: b.lh, ls: b.ls }, rn = runsOut(ps, base); g[r][c] = rn.map(x => x.t).join(''); if (rn.some(x => Object.keys(x).length > 1)) o.rt = rn; }
        look[`${r},${c}`] = o; }
      const d = { '종류': '표', '표': g, '머리줄': false, '표꼴': { '열': X.slice(1).map((x, i) => r3((x - X[i]) * MM)), '줄': Y.map(y => r3(y.height * MM)) }, '셀꾸밈': look }; if (merge.length) d['합침'] = merge;
      push('tbl', R(q), { name: nameNear(e) === '그림' ? '표' : nameNear(e) + ' 표', '자료': d, '칸꾸밈': Object.assign({}, ex) }); return true;
    };
    /* 돌린 것: 돌리기 전 크기로 놓고 rot 값으로 */
    const walk = async (e, ex) => {
      if (!visible(e)) return; const tag = tagOf(e); if (/^(script|style|link|meta|template)$/.test(tag)) return; const c = cs(e); ex = Object.assign({}, ex);
      if (+c.opacity < 1 && tag !== 'img') ex.cop = Math.round((ex.cop || 100) * c.opacity);
      const ro = tag === 'svg' ? 0 : rot0(c);
      if (Math.abs(ro) > .1) { const q = e.getBoundingClientRect(), cx = (q.left + q.right) / 2, cy = (q.top + q.bottom) / 2, old = e.style.transform; e.style.setProperty('transform', 'none', 'important'); const z = e.getBoundingClientRect(), dx = cx - (z.left + z.right) / 2, dy = cy - (z.top + z.bottom) / 2, n0 = blocks.length; await walk(e, ex); for (const b of blocks.slice(n0)) { const [x, y, w, h] = b.mm, ccx = x + w / 2, ccy = y + h / 2, zx = ((z.left + z.right) / 2 - O.left) * MM, zy = ((z.top + z.bottom) / 2 - O.top) * MM, a = ro * Math.PI / 180, vx = ccx - zx, vy = ccy - zy; b.mm = [r3(zx + vx * Math.cos(a) - vy * Math.sin(a) + dx * MM - w / 2), r3(zy + vx * Math.sin(a) + vy * Math.cos(a) + dy * MM - h / 2), w, h]; (b['칸꾸밈'] = b['칸꾸밈'] || {}).rot = ro; } e.style.transform = old; return; }
      if (tag === 'img') return doImg(e, ex); if (tag === 'svg') return doSvg(e, ex); if (tag === 'table' && doTable(e, ex)) return;
      const q = e.getBoundingClientRect(), box = { l: q.left, t: q.top, rt: q.right, b: q.bottom }; let p = paintOf(e);
      /* 바탕으로 깐 사진 (background-image: url) → 바탕 칸 + 그림 칸 */
      const bu = (c.backgroundImage.match(/^url\("(.*?)"\)/) || [])[1];
      if (bu && q.width > 3 && q.height > 3) {
        if (painted(p)) push('acc', R(q), putPaint({ '칸꾸밈': Object.assign({}, ex) }, p)); p = {};
        const [nw, nh] = await natural(bu), z = c.backgroundSize.split(' '), one = (v, whole) => /%$/.test(v) ? whole * px(v) / 100 : px(v); let w, h;
        if (/^(cover|contain)$/.test(z[0])) { const s = (z[0] === 'cover' ? Math.max : Math.min)(q.width / nw, q.height / nh); w = nw * s; h = nh * s; }
        else { w = z[0] === 'auto' ? 0 : one(z[0], q.width); h = !z[1] || z[1] === 'auto' ? 0 : one(z[1], q.height); if (!w && !h) { w = nw; h = nh; } else if (!w) w = h * nw / nh; else if (!h) h = w * nh / nw; }
        const at = (v, room) => /%$/.test(v) ? room * px(v) / 100 : px(v), [ox, oy] = c.backgroundPosition.split(' '), x = q.left + at(ox, q.width - w), y = q.top + at(oy || '50%', q.height - h), cl = clipBox(e);
        if (nw === 1 && nh === 1) await putImg(bu, { l: q.left, t: q.top, r: q.right, b: q.bottom }, { l: q.left, t: q.top, r: q.right, b: q.bottom }, 0, nameNear(e), Object.assign({}, ex), null);
        else await putImg(bu, { l: Math.max(q.left, cl.l), t: Math.max(q.top, cl.t), r: Math.min(q.right, cl.r), b: Math.min(q.bottom, cl.b) }, { l: x, t: y, r: x + w, b: y + h }, 0, nameNear(e), Object.assign({}, ex), null);
        if (!/no-repeat/.test(c.backgroundRepeat) && (w < q.width - 1 || h < q.height - 1)) note.push(`${pno}페이지: 되풀이해 깔린 바탕 그림은 한 장만 들어왔습니다`);
      }
      if (textual(e)) {
        const ps = paras(e); if (ps.length) {
          const same = ps.every(x => Math.abs(x.left - ps[0].left) < 1.2 && x.al === ps[0].al && (Math.abs(x.right - ps[0].right) < 1.2)), near = ps.every((x, i) => !i || (x.top - ps[i - 1].bottom) * MM < 14);
          if (same && near) { putText(ps, box, painted(p) ? p : null, null, ex); return; }
          if (painted(p)) push('acc', R(q), putPaint({ '칸꾸밈': Object.assign({}, ex) }, p));
          let grp = []; const flush = () => { if (grp.length) putText(grp, null, null, null, ex); grp = []; };
          for (const x of ps) { const y = grp[grp.length - 1]; if (y && !(Math.abs(x.left - y.left) < 1.2 && Math.abs(x.right - y.right) < 1.2 && x.al === y.al && x.top >= y.bottom - .6 && (x.top - y.bottom) * MM < 14)) flush(); grp.push(x); } flush(); return; }
      }
      if (painted(p) && q.width > .2 && q.height > .2 && !(e === P && (!p.bg || p.bg === '#FFFFFF'))) push('acc', R(q), putPaint({ '칸꾸밈': Object.assign({}, ex) }, p));
      /* 섞인 글: 감싸서 따로 */
      for (const k of [...e.childNodes]) if (k.nodeType === 3 && k.nodeValue.trim()) { const s = D.createElement('x-t'); e.insertBefore(s, k); s.appendChild(k); }
      const z = k => { const v = cs(k).zIndex; return v === 'auto' ? (posd(cs(k)) || cs(k).position === 'relative' && false ? 0.5 : 0) : +v; };
      const kids = [...e.children].filter(k => !k.matches('header.hd,footer.ft')).map((k, i) => [k, z(k), i]).sort((a, b) => a[1] - b[1] || a[2] - b[2]).map(x => x[0]);
      /* 이어지는 글 형제(같은 왼쪽 · 폭)는 한 칸으로 */
      const flow = /^(block|list-item|flow-root)$/.test(c.display) || (/flex/.test(c.display) && c.flexDirection === 'column'); let grp = [];
      const flush = () => { if (grp.length) putText(grp, null, null, null, ex); grp = []; };
      for (const k of kids) {
        const kc = cs(k);
        if (flow && !posd(kc) && !painted(paintOf(k)) && +kc.opacity === 1 && Math.abs(rot0(kc)) < .1 && textual(k) && !inl(kc.display)) { const ps = paras(k); let ok = ps.length > 0; for (const x of ps) { const y = grp[grp.length - 1]; if (y && !(Math.abs(x.left - y.left) < 1.2 && Math.abs(x.right - y.right) < 1.2 && x.al === y.al && x.al !== 'flex' && x.top >= y.bottom - .6 && (x.top - y.bottom) * MM < 9)) flush(); grp.push(x); } if (ok) continue; }
        flush(); await walk(k, ex);
      }
      flush();
    };
    const hd = P.querySelector(':scope > header.hd'), ft = P.querySelector(':scope > footer.ft'), pg = { '블록': blocks };
    const T = (r, s) => { const x = r && r.querySelector(s); return x ? x.textContent.replace(/\s+/g, ' ').trim() : ''; };
    const pc = cs(P); await walk(P, {});
    { const c = {}; for (const e of P.querySelectorAll('canvas,video,iframe,object,embed')) { const q = e.getBoundingClientRect(); if (q.width < 3 || q.height < 3) continue; const n = ({ canvas: '그림판(캔버스)', video: '영상' })[tagOf(e)] || '끼워 넣은 문서'; c[n] = (c[n] || 0) + 1; } for (const n in c) note.push(`${pno}페이지: ${n} ${c[n]}개`); }
    if (lost) note.push(`${pno}페이지: 그림 ${lost}개는 인터넷이나 다른 파일에 있어 가져오지 못했습니다. 그 자리는 빈 그림 칸으로 두었습니다`);
    if (hd) { const l = hd.querySelector('.meta span'), b = l && l.querySelector('b'), h1 = hd.querySelector('h1'), sm = h1 && h1.querySelector('small'); const chip = b ? b.textContent.trim() : ''; const nm = l ? l.textContent.replace(chip, '').trim() : ''; const big = h1 ? h1.textContent.replace(sm ? sm.textContent : '', '').trim() : '';
      const m = chip.match(/PROJECT\s*0*(\d+)/i); if (m) { const id = 'P' + m[1].padStart(2, '0'); projs[id] = projs[id] || { '연번': m[1].padStart(2, '0'), '이름': nm, '짧은이름': nm, '연도': '', '역할': '', '선정이유': '', '색': hex(cs(b).color) }; pg.sec = id; }
      pg['헤더'] = true; pg['대제목'] = big; pg['이름'] = T(hd, '.meta span:last-child'); pg['머리'] = { '틀': '가는선', '칩': chip, '부': nm, '쪽': pg['이름'], '글': big, '작은': sm ? sm.textContent.trim() : '' }; if (!m) pg['이름'] = nm || pg['이름'];
    } else { pg['헤더'] = false; const t = P.querySelector('h1'); pg['대제목'] = t ? t.textContent.replace(/\s+/g, ' ').trim() : ''; pg['이름'] = pg['대제목'].slice(0, 20) || `${pno}쪽`; pg['머리'] = {}; const m = (P.querySelector('.pn') || P).textContent.match(/PROJECT\s*0*(\d+)/i); if (m && P.className.includes('open')) { pg.sec = 'P' + m[1].padStart(2, '0'); const a = pc.getPropertyValue('--acc').trim(); projs[pg.sec] = projs[pg.sec] || { '연번': m[1].padStart(2, '0'), '이름': pg['대제목'], '짧은이름': pg['대제목'], '연도': '', '역할': '', '선정이유': '', '색': a || '#1B272B' }; projs[pg.sec]['이름'] = projs[pg.sec]['짧은이름'] = pg['대제목']; pg['이름'] = '오프닝'; } }
    if (ft) { const q = R(ft.getBoundingClientRect()); if (q.x > 21 || q.x < 19) pg['머리']['바닥'] = { x: r2(q.x) }; pg.foot = T(ft, 'span'); } else pg['머리']['바닥'] = { '숨김': true };
    pg.w = r2(pageW); pg.h = r2(pageH); out.push(pg); if (opt.onPage) opt.onPage(pno, pages.length);
  }
  /* 구역: 앞쪽 공통 C, 마지막 묶음 뒤 마무리 E */
  let last = -1; out.forEach((p, i) => { if (p.sec) last = i; });
  const w = out[0].w, h = out[0].h, foot = (out.find(p => p.foot) || {}).foot;
  const qp = out.map((p, i) => { const sec = p.sec || (last < 0 || i < last ? 'C' : 'E'); const o = { '구역': sec, '이름': p['이름'], '틀': '들여옴', '대제목': p['대제목'], '묶음': sec === 'C' ? '공통' : sec === 'E' ? '마무리' : `프로젝트${+sec.slice(1)} · ${projs[sec]['짧은이름']}`, '헤더': p['헤더'], '머리': p['머리'], '블록': p['블록'] }; if (!Object.keys(o['머리']).length) delete o['머리']; return o; });
  const pan = { w: Math.round(w), h: Math.round(h), ml: 20, mr: 20, mt: 45, mb: 19, gut: 4, rgut: 4, hdrTop: 13, footY: 286.6, cols: 12, rows: 8, '머리높이': 26, '머리간격': 6, '없는쪽': '빈자리', '머리': { '작은pt': 8.5, '제목pt': 25 } };
  if (Math.abs(w - 420) > 2) Object.assign(pan, { ml: r2(w / 21), mr: r2(w / 21), mt: r2(h * .15), mb: r2(h * .064), hdrTop: r2(h * .044), footY: r2(h * .965), '머리높이': r2(h * .0875) });
  if (foot) pan['바닥글'] = { '글': foot, pt: 7.5, '색': '#8C979B', '번호pt': 9, '번호색': '#1B272B', '아래': 8.5 };
  return { '판': pan, '쪽': qp, '프로젝트': projs, '그림': imgs, '알림': note };
};
/* 읽은 것 → PAS 문서 (base = 지금 문서의 배치표 · 통합정보에서 이어받을 것) */
window.PAS_HTML_DOC = function (r, base) {
  base = base || {}; const c0 = (base['프로젝트'] && base['프로젝트'].C) || { '연번': '', '이름': '', '짧은이름': '', '연도': '', '역할': '', '선정이유': '', '색': '#1B272B' };
  const plan = { '버전': 'HTML에서 들여옴', '설명': 'HTML 문서를 PAS 칸(그림 · 글 · 표 · 도형)으로 바꾼 배치표', '판': r['판'], '글자위계': base['글자위계'] || [['title', '대제목', 25, true], ['meta', '프로젝트명 · 섹션 경로', 8.5, false], ['sub', '소제목', 12.5, true], ['body', '본문 · 도면 글', 9.6, false], ['cap', '캡션 · 표 · 숫자', 8.2, false], ['num', '쪽번호', 9, true]].map(x => ({ id: x[0], name: x[1], o: x[2], p: x[2], b: x[3] })), '단계규칙': base['단계규칙'] || { '단계': [] }, '프로젝트': Object.assign({ C: c0 }, r['프로젝트']), '쪽': r['쪽'], '묶음': [] };
  for (const p of r['쪽']) { const z = plan['묶음'][plan['묶음'].length - 1]; if (z && z['이름'] === p['묶음']) z['쪽']++; else plan['묶음'].push({ '이름': p['묶음'], '종류': p['구역'] === 'C' ? '공통' : p['구역'] === 'E' ? '마무리' : '프로젝트', '쪽': 1 }); }
  const use = {}; const cnt = c => { if (/^#[0-9A-F]{6}$/i.test(c || '')) use[c.toUpperCase()] = (use[c.toUpperCase()] || 0) + 1; }; for (const p of r['쪽']) for (const b of p['블록']) { cnt(b['배경']); cnt(b['글씨']); }
  const pc = Object.values(r['프로젝트']).map(x => x['색'].toUpperCase()), fix = ['#1B272B', '#56646A', '#8C979B', '#C9D0D2', '#F2F4F4', '#FFFFFF'], cols = [...new Set([...pc.slice(0, 6), ...fix])].slice(0, 10); while (cols.length < 10) cols.push('#FFFFFF');
  const kinds = cols.map((c, i) => i < Math.min(3, pc.length) ? '주조' : i < pc.length ? '보조' : /^#(1B272B|56646A)$/.test(c) ? '글자' : '보조');
  const imgs = {}; for (const n of Object.keys(r['그림'])) imgs[n] = n;
  return { 'PAS문서': 1, '배치표': plan, '그림': imgs, '기록': [], _색: { cols, kinds } };
};
