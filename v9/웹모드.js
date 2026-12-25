/* 웹 모드 (작가 2026-12-25) — HTML을 원본 모양 그대로 열어 봄. PAS 칸으로 바꾸지 않음.
   지키는 것: 원본 파일은 쓰지 않음 · 연 HTML의 코드는 돌지 않음(가둔 틀에 프로그램 허락 없음 + 코드 비움) · 바깥 주소로 나가지 않음(주소를 지우고, 보안 표로 한 번 더 막음)
   소스의 여는 표마다 번호(data-pasn)를 붙여 화면의 요소가 소스의 어디인지 앎 → 고친 자리만 바꿔 사본을 만듦 */
(() => {
'use strict';
/* ───── 문구 · 너비 표 ───── */
const T = {
  title: '웹 모드', close: '닫기', closeTip: '웹 모드를 닫고 PAS 문서로 돌아갑니다',
  xml: '블로그 스킨 파일(.xml)은 바로 열 수 없습니다. 블로그 화면을 브라우저에서 HTML로 저장한 파일을 열어 주세요.',
  notHtml: 'HTML 파일이 아닙니다', readFail: '파일을 읽지 못했습니다', empty: '빈 파일입니다',
  safe: '코드는 돌리지 않고, 바깥 주소로도 나가지 않습니다', out: n => `바깥 파일 ${n}개는 받지 않아 모양이 조금 다를 수 있습니다`,
  frame: '연 웹 페이지', zoom: p => `${p}%로 줄여 봄`, real: '실제 크기',
};
const WIDTHS = [['pc', 'PC', 1440], ['tab', '태블릿', 820], ['phone', '폰', 390]];
/* ───── 소스 읽기: 여는 표마다 번호 ───── */
const VOID = /^(area|base|br|col|embed|hr|img|input|link|meta|param|source|track|wbr)$/, RAW = /^(script|style|textarea|title|xmp|iframe|noembed|noframes)$/;
function scan(src) {
  const tags = [], texts = {}, out = []; let i = src.charCodeAt(0) === 0xFEFF ? 1 : 0, last = 'top', at = i, notes = 0; const st = [];
  const text = (a, b) => { if (b > a && last) texts[last] = [a, b]; };
  const endOf = j => { /* 표의 끝 '>' (따옴표 안은 건너뜀) */ for (; j < src.length; j++) { const c = src[j]; if (c === '>') return j; if (c === '=') { let k = j + 1; while (/\s/.test(src[k] || '')) k++; if (src[k] === '"' || src[k] === "'") { const e = src.indexOf(src[k], k + 1); if (e < 0) return -1; j = e; } } } return -1; };
  const inSvg = () => st.some(x => x.name === 'svg' || x.name === 'math');
  while (i < src.length) {
    const lt = src.indexOf('<', i); if (lt < 0) break; const c = src[lt + 1] || '';
    if (src.startsWith('!--', lt + 1)) {
      let e = src.indexOf('--', lt + 4); while (e >= 0 && !/^--!?>/.test(src.slice(e, e + 4))) e = src.indexOf('--', e + 1);
      if (/^-?>/.test(src.slice(lt + 4, lt + 6))) e = -2;
      if (e < 0) { if (e === -2) { text(at, lt); i = at = src.indexOf('>', lt) + 1; last = null; continue; } break; }
      text(at, lt); out.push(src.slice(out.at_ || 0, lt + 4), `pasc=${notes}|`); out.at_ = lt + 4; last = 'c:' + notes++; i = at = src.indexOf('>', e) + 1; continue;
    }
    if (c === '!' || c === '?') { const e = src.indexOf('>', lt); if (e < 0) break; text(at, lt); i = at = e + 1; last = null; continue; }
    if (/[a-z]/i.test(c)) {
      const m = /^[^\s\/>]+/.exec(src.slice(lt + 1, lt + 80)), name = m[0].toLowerCase(), e = endOf(lt + 1 + m[0].length); if (e < 0) break;
      text(at, lt); const n = tags.length, svg = inSvg(), solo = VOID.test(name) || (svg && src[e - 1] === '/');
      const t = { n, name, a: lt, nm: lt + 1 + m[0].length, b: e + 1, solo }; tags.push(t);
      out.push(src.slice(out.at_ || 0, t.nm), ` data-pasn="${n}"`); out.at_ = t.nm;
      last = 's:' + n; i = at = e + 1; if (solo) continue;
      if (RAW.test(name) && !svg) { const r = new RegExp('<\\/' + name + '(?=[\\s/>])', 'gi'); r.lastIndex = i; const z = r.exec(src); if (!z) break; const q = src.indexOf('>', z.index); if (q < 0) break; t.end = [z.index, q + 1]; i = at = q + 1; last = 'e:' + n; continue; }
      st.push(t); continue;
    }
    if (c === '/' && /[a-z]/i.test(src[lt + 2] || '')) {
      const m = /^[^\s\/>]+/.exec(src.slice(lt + 2, lt + 80)), name = m[0].toLowerCase(), e = src.indexOf('>', lt); if (e < 0) break;
      text(at, lt); let k = st.length - 1; while (k >= 0 && st[k].name !== name) k--;
      if (k >= 0) { st[k].end = [lt, e + 1]; last = 'e:' + st[k].n; st.length = k; } else last = null;
      i = at = e + 1; continue;
    }
    i = lt + 1; /* 글 속의 < */
  }
  text(at, src.length); out.push(src.slice(out.at_ || 0)); return { tags, texts, marked: out.join('').replace(/^\uFEFF/, '') };
}
/* ───── 안전하게 비우기 ───── */
const URLS = /^(src|srcset|imagesrcset|href|xlink:href|poster|data|background|action|formaction|ping|manifest|longdesc|lowsrc|dynsrc)$/i;
const ownUrl = v => /^\s*(data:(image|font|audio|video)\/|#)/i.test(v);
function cssSafe(t, seen) {
  return t.replace(/@import\s+(?:url\([^)]*\)|"[^"]*"|'[^']*')[^;]*;?/gi, () => { seen.n++; return ''; })
    .replace(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^)"']*))\s*\)/gi, (m, a, b, c) => { const v = a || b || c || ''; if (!v.trim() || /^\s*(data:|#)/i.test(v)) return m; seen.n++; return 'url("data:,")'; })
    .replace(/\b((?:-webkit-)?image-set|src)\(\s*(["'])(?!data:)[^)]*\)/gi, () => { seen.n++; return 'none'; });
}
function clean(D) {
  const seen = { n: 0 };
  for (const e of D.querySelectorAll('*')) {
    const tag = e.localName;
    if (tag === 'script' && e.getAttribute('src')) seen.n++;
    if (tag === 'link' && /stylesheet/i.test(e.getAttribute('rel') || '') && !/^data:/i.test(e.getAttribute('href') || '')) seen.n++;
    if (/^(iframe|object|embed|frame|portal|fencedframe)$/.test(tag) && (e.getAttribute('src') || e.getAttribute('data'))) seen.n++;
    for (const a of [...e.attributes]) {
      const k = a.name.toLowerCase();
      if (/^on/.test(k) || /^(srcdoc|target|autofocus|shadowrootmode|nonce|http-equiv|integrity|autoplay)$/.test(k)) { e.removeAttribute(a.name); continue; }
      if (k === 'style') { const v = cssSafe(a.value, seen); if (v !== a.value) e.setAttribute('style', v); continue; }
      if (!URLS.test(k)) continue;
      if ((tag === 'a' || tag === 'area') && /href$/.test(k)) { e.setAttribute(a.name, '#'); continue; } /* 눌러도 나가지 않게. 링크 모양은 그대로 */
      if (/^(script|link|iframe|object|embed|frame|base|portal|fencedframe)$/.test(tag)) { if (!(tag === 'link' && /^\s*data:text\/css/i.test(a.value))) e.removeAttribute(a.name); continue; }
      if (!ownUrl(a.value)) { if (/^(src|srcset|href|xlink:href|poster|background)$/.test(k) && a.value.trim()) seen.n++; e.removeAttribute(a.name); }
    }
    if (tag === 'script') { e.setAttribute('type', 'text/plain'); e.textContent = ''; }
    else if (/^(noscript|iframe|object|noembed|noframes)$/.test(tag)) e.textContent = '';
    else if (tag === 'template') e.innerHTML = '';
    else if (tag === 'style') e.textContent = cssSafe(e.textContent, seen);
    else if (/^(animate|set|animatemotion|animatetransform)$/i.test(tag) && /href/i.test(e.getAttribute('attributeName') || '')) e.removeAttribute('attributeName');
  }
  return seen.n;
}
const GUARD = "default-src 'none'; style-src 'unsafe-inline' data:; img-src data: blob:; font-src data:; media-src data: blob:; form-action 'none'; base-uri 'none'";
function viewHtml(marked) {
  const D = new DOMParser().parseFromString(marked, 'text/html'), out = clean(D), quirks = D.compatMode === 'BackCompat';
  const m = D.createElement('meta'); m.setAttribute('http-equiv', 'Content-Security-Policy'); m.setAttribute('content', GUARD); D.head.insertBefore(m, D.head.firstChild);
  const s = D.createElement('style'); s.textContent = '*,*::before,*::after{transition:none!important}'; D.head.appendChild(s);
  return { html: (quirks ? '' : '<!DOCTYPE html>') + D.documentElement.outerHTML, out, D };
}
/* ───── 글자표 ───── */
function decode(buf) {
  const b = new Uint8Array(buf);
  try { return { src: new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(b), code: 'utf-8' }; } catch (e) { /* 옛 글자표 */ }
  const head = new TextDecoder('latin1').decode(b.slice(0, 4096)), m = /charset\s*=\s*["']?([\w-]+)/i.exec(head); let code = m && !/^utf-?8$/i.test(m[1]) ? m[1] : 'euc-kr';
  if (b[0] === 0xFF && b[1] === 0xFE) code = 'utf-16le'; else if (b[0] === 0xFE && b[1] === 0xFF) code = 'utf-16be';
  try { return { src: new TextDecoder(code).decode(b), code }; } catch (e) { return { src: new TextDecoder('euc-kr').decode(b), code: 'euc-kr' }; }
}
/* ───── 화면 ───── */
let M = null; /* 열려 있는 것 */
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; if (tag === 'button') e.type = 'button'; return e; };
const parts = []; /* 뒤 단계(고치기 · 표시)가 붙는 자리: {open, frame, down, key, close} */
const each = (k, ...a) => { for (const p of parts) if (p[k]) p[k](...a); };
const any = (k, ...a) => parts.some(p => p[k] && p[k](...a));
function build() {
  const R = el('div'); R.id = 'webm'; R.setAttribute('role', 'dialog'); R.setAttribute('aria-label', T.title);
  const bar = el('div', 'wm-bar'), nm = el('span', 'wm-name'), ws = el('div', 'wm-ws'), zm = el('span', 'wm-zoom'), sp = el('span', 'wm-sp'), tools = el('div', 'wm-tools'), x = el('button', 'wm-x', T.close);
  x.title = T.closeTip; x.addEventListener('click', () => close());
  for (const [id, name, w] of WIDTHS) { const b = el('button', '', name); b.dataset.w = id; b.title = `너비 ${w}`; b.append(el('small', '', String(w))); b.addEventListener('click', () => { M.w = w; M.wid = id; fit(); each('frame'); }); ws.append(b); }
  bar.append(el('b', '', T.title), nm, ws, zm, sp, tools, x);
  const main = el('div', 'wm-main'), stage = el('div', 'wm-stage'), box = el('div', 'wm-box'), f = document.createElement('iframe'), over = el('div', 'wm-over'), side = el('div', 'wm-side'), foot = el('div', 'wm-foot');
  f.setAttribute('sandbox', 'allow-same-origin'); f.setAttribute('tabindex', '-1'); f.setAttribute('referrerpolicy', 'no-referrer'); f.title = T.frame; over.tabIndex = 0;
  box.append(f, over); stage.append(box); main.append(stage, side); R.append(bar, main, foot); document.body.append(R);
  return { R, bar, nm, ws, zm, tools, main, stage, box, f, over, side, foot };
}
function fit() {
  if (!M) return; const { stage, box, f, ws, zm } = M.ui, aw = stage.clientWidth - 24, ah = stage.clientHeight - 24, k = Math.min(1, aw / M.w), h = Math.max(200, Math.round(ah / k));
  M.k = k; f.style.width = M.w + 'px'; f.style.height = h + 'px'; f.style.transform = `scale(${k})`; box.style.width = Math.floor(M.w * k) + 'px'; box.style.height = Math.floor(h * k) + 'px';
  for (const b of ws.children) { b.classList.toggle('on', b.dataset.w === M.wid); b.setAttribute('aria-pressed', String(b.dataset.w === M.wid)); }
  zm.textContent = k < .995 ? T.zoom(Math.round(k * 100)) : T.real; bars();
}
/* 굴림 막대는 그대로 잡을 수 있게 덮개를 그만큼 좁힘 */
function bars() { const d = M.ui.f.contentDocument, r = d && d.documentElement; if (!r) return; const w = M.ui.f.contentWindow, sb = Math.max(0, w.innerWidth - r.clientWidth); M.ui.over.style.right = sb * M.k + 'px'; }
const doc = () => M.ui.f.contentDocument, view = () => M.ui.f.contentWindow;
function at(e) { const r = M.ui.over.getBoundingClientRect(); return [(e.clientX - r.left) / M.k, (e.clientY - r.top) / M.k]; }
function under(x, y) { let e = doc().elementFromPoint(x, y); if (!e) return null; const s = e.closest('svg'); if (s) { let t = s; while (t.parentElement && t.parentElement.closest('svg')) t = t.parentElement.closest('svg'); e = t; } return e.closest('[data-pasn]'); }
function roller(e, dx, dy) {
  for (; e && e !== doc().body && e !== doc().documentElement; e = e.parentElement) { const c = view().getComputedStyle(e), can = v => /auto|scroll/.test(v);
    if (dy && can(c.overflowY) && e.scrollHeight > e.clientHeight + 1 && (dy < 0 ? e.scrollTop > 0 : e.scrollTop + e.clientHeight < e.scrollHeight - 1)) return e; if (dx && can(c.overflowX) && e.scrollWidth > e.clientWidth + 1 && (dx < 0 ? e.scrollLeft > 0 : e.scrollLeft + e.clientWidth < e.scrollWidth - 1)) return e; }
  return doc().scrollingElement || doc().documentElement;
}
const roll = (e, x, y) => e && e.scrollBy({ left: x, top: y, behavior: 'instant' });
let pan = null;
/* 가운데 단추 끌기: PAS 화면의 끌기보다 먼저 받아 연 웹 페이지를 끎 */
window.addEventListener('pointerdown', e => {
  if (!M || e.button !== 1 || e.target !== M.ui.over) return; e.preventDefault(); e.stopImmediatePropagation(); const o = M.ui.over;
  pan = { x: e.clientX, y: e.clientY, e: roller(under(...at(e)), 0, 1) }; o.setPointerCapture(e.pointerId); o.classList.add('pan');
}, true);
function wire(ui) {
  const o = ui.over;
  o.addEventListener('wheel', e => { e.preventDefault(); e.stopPropagation(); if (e.ctrlKey) return; const u = e.deltaMode === 1 ? 32 : e.deltaMode === 2 ? view().innerHeight : 1; let x = e.deltaX * u, y = e.deltaY * u; if (e.shiftKey && !x) { x = y; y = 0; } roll(roller(under(...at(e)), x, y), x / M.k, y / M.k); }, { passive: false });
  o.addEventListener('pointerdown', e => { o.focus({ preventScroll: true }); any('down', e); });
  o.addEventListener('pointermove', e => { if (!pan) return; roll(pan.e, (pan.x - e.clientX) / M.k, (pan.y - e.clientY) / M.k); pan.x = e.clientX; pan.y = e.clientY; });
  const end = () => { pan = null; o.classList.remove('pan'); }; o.addEventListener('pointerup', end); o.addEventListener('pointercancel', end); o.addEventListener('auxclick', e => e.preventDefault()); o.addEventListener('contextmenu', e => e.preventDefault());
  new ResizeObserver(() => { fit(); each('frame'); }).observe(ui.stage);
}
/* 열려 있는 동안의 글쇠는 뒤의 PAS 문서로 넘기지 않음 (문서가 모르게 바뀌지 않게) */
window.addEventListener('keydown', e => {
  if (!M || document.querySelector('#cfm.on')) return; e.stopImmediatePropagation();
  const t = e.target, typing = t && t.matches && t.matches('input,textarea,select'); if (any('key', e, typing)) { e.preventDefault(); return; }
  if (e.isComposing) return;
  if ((e.ctrlKey || e.metaKey) && /^[sopwn]$/i.test(e.key) || /^F(5|3)$/.test(e.key) && !e.ctrlKey) { e.preventDefault(); return; }
  if (e.key === 'Escape') { e.preventDefault(); if (typing) t.blur(); return; }
  if (typing || t && t.tagName === 'BUTTON' && /^( |Enter)$/.test(e.key)) return;
  const h = view().innerHeight, d = { ArrowDown: 60, ArrowUp: -60, PageDown: h * .9, PageUp: -h * .9, ' ': e.shiftKey ? -h * .9 : h * .9, Home: -1e9, End: 1e9 }[e.key]; if (d) { e.preventDefault(); roll(doc().scrollingElement, 0, d); }
}, true);
for (const k of ['keyup', 'keypress', 'paste', 'copy', 'cut']) window.addEventListener(k, e => { if (M && !document.querySelector('#cfm.on')) e.stopImmediatePropagation(); }, true);
async function open(file) {
  if (/\.(xml|xhtml)$/i.test(file.name)) throw new Error(T.xml); if (!/\.html?$/i.test(file.name)) throw new Error(T.notHtml);
  let buf; try { buf = await file.arrayBuffer(); } catch (e) { throw new Error(T.readFail); } if (!buf.byteLength) throw new Error(T.empty);
  const { src, code } = decode(buf), sc = scan(src), v = viewHtml(sc.marked); if (M) shut();
  const ui = build(); M = { ui, src, code, name: file.name, tags: sc.tags, texts: sc.texts, w: WIDTHS[0][2], wid: 'pc', k: 1, out: v.out, bytes: buf.byteLength };
  document.body.classList.add('webm-on'); ui.nm.textContent = file.name; ui.nm.title = file.name; ui.foot.textContent = T.safe + (v.out ? ' · ' + T.out(v.out) : ''); wire(ui); fit();
  await new Promise(ok => { ui.f.addEventListener('load', ok, { once: true }); ui.f.srcdoc = v.html; });
  if (!M || M.ui !== ui) return; try { await Promise.race([doc().fonts.ready, new Promise(r => setTimeout(r, 1500))]); } catch (e) { /* 글꼴 없이 */ }
  if (!M || M.ui !== ui) return; bars(); for (const p of parts) if (p.open) await p.open(); if (M && M.ui === ui) { M.ready = true; ui.R.dataset.ready = '1'; ui.over.focus({ preventScroll: true }); }
}
function shut() { if (!M) return; each('close'); M.ui.R.remove(); M = null; document.body.classList.remove('webm-on'); }
async function close() { for (const p of parts) if (p.leave && !await p.leave()) return; shut(); }
window.__pasBridge.webOpen = open;
window.PASWeb = { get M() { return M; }, T, parts, el, doc, view, at, under, fit, scan, cssSafe, roll };
})();
