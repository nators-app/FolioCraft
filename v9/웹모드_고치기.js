/* 웹 모드 ③ 눌러 고치기: 글 · 색 · 글자 크기 · 여백 · 둥글기 · 테두리. 원본은 두고 사본으로 저장
   고친 것은 상태 하나(S)에만 있고 화면은 언제나 「처음 모양 + S」 → 되돌리기는 상태를 바꿔 끼우는 것뿐
   하던 일은 문서 폴더 「웹시안\작업」에 저절로 남아, 같은 HTML을 다시 열면 이어짐 */
(() => {
'use strict';
const W = window.PASWeb, B = window.__pasBridge, { T, el, doc, view, at, under } = W, M = () => W.M;
Object.assign(T, {
  undo: '되돌리기', redo: '다시', save: '사본 저장', saveTip: '원본은 그대로 두고 새 HTML로 저장합니다 (Ctrl+S). 원본에 있던 코드와 주소는 사본에 그대로 들어갑니다',
  rule: w => w === '모두' ? 'AI가 넣은 규칙' : `${w} 너비에만 넣은 규칙`, ruleOff: '누르면 이 규칙을 뺍니다', pick: '고칠 곳을 눌러 고르세요.', pick2: '글 · 색 · 글자 크기 · 여백 · 둥글기 · 테두리를 고칠 수 있습니다.', up: '바깥 덩어리', off: '고르기 풀기', back: '이 요소 처음대로',
  text: '글', hid: '지금 안 보이는 글', noText: '이 글은 HTML의 자리를 찾지 못해 고칠 수 없습니다', many: n => `글 ${n}개는 줄였습니다. 안쪽 요소를 눌러 고치세요`,
  color: '글자색', bg: '바탕색', none: '없음', size: '글자 크기', pad: '안쪽 여백', mar: '바깥 여백', round: '둥글기', line: '테두리', thick: '두께', lineC: '색', sides: ['위', '오른쪽', '아래', '왼쪽'],
  allW: '고친 값은 PC · 태블릿 · 폰에 함께 들어갑니다.', saved: p => `사본을 저장했습니다: ${p}`, down: n => `사본을 내려받았습니다: ${n}`, saveFail: '사본을 저장하지 못했습니다', broken: '고친 자리를 HTML에 넣지 못했습니다. 원본은 그대로입니다',
  resumed: '지난번에 하던 일을 이어서 엽니다. 되돌리기로 처음 모양을 볼 수 있습니다', nothing: '고친 것이 없습니다', lose: '고친 것이 저장되지 않습니다. 닫을까요?',
});
const NAMES = { a: '링크', button: '단추', p: '문단', img: '그림', svg: '선 그림', ul: '목록', ol: '목록', li: '목록 한 줄', header: '머리', footer: '꼬리', nav: '메뉴', section: '구역', main: '본문', table: '표', td: '표 칸', th: '표 칸', tr: '표 줄', body: '페이지 전체', input: '적는 칸', textarea: '적는 칸', label: '이름표', span: '글', b: '글', strong: '글', em: '글', i: '글', small: '작은 글', video: '영상' };
const nameOf = e => NAMES[e.localName] || (/^h[1-6]$/.test(e.localName) ? '제목' : '덩어리'), short = e => { const t = (e.innerText || '').replace(/\s+/g, ' ').trim(); return t.length > 28 ? t.slice(0, 28) + '…' : t; };
const fresh = () => ({ style: {}, text: {}, rules: {}, marks: [] });
/* 너비마다 다른 규칙 (AI 제안으로만 들어옴): 'n|폰' → {모양: 값}. 사본에는 맨 끝에 규칙 한 덩어리로 */
const BANDS = { '모두': '', 'PC': '@media (min-width:1025px)', '태블릿': '@media (min-width:601px) and (max-width:1024px)', '폰': '@media (max-width:600px)' };
const css = attr => Object.entries(S.rules).sort((a, b) => Object.keys(BANDS).indexOf(a[0].split('|')[1]) - Object.keys(BANDS).indexOf(b[0].split('|')[1])).map(([k, o]) => { const [n, w] = k.split('|'), t = `[${attr}="${n}"]{${Object.entries(o).map(([p, v]) => `${p}:${v} !important`).join(';')}}`; return BANDS[w] ? `${BANDS[w]}{${t}}` : t; }).join('\n');
let S = fresh(), undo = [], redo = [], last = ['', 0], els = new Map(), txt = new Map(), was = new Map(), wasT = new Map(), sel = null, hov = null, raf = 0, draft = 0, id = '', U = null, savedAt = '{}';
const pasn = e => +e.getAttribute('data-pasn'), px = v => Math.round((parseFloat(v) || 0) * 100) / 100;
const hex = c => { const m = /rgba?\(([^)]+)\)/.exec(c || ''); if (!m) return null; const a = m[1].split(/[ ,/]+/).map(Number); return a.length > 3 && a[3] === 0 ? null : '#' + a.slice(0, 3).map(v => Math.round(v).toString(16).padStart(2, '0')).join(''); };
/* ───── 글 자리 찾기 ───── */
function keyOf(n) {
  const p = n.previousSibling, m = M(); if (!p) return n.parentElement && n.parentElement.hasAttribute('data-pasn') ? 's:' + pasn(n.parentElement) : null;
  if (p.nodeType === 8) { const c = /^pasc=(\d+)\|/.exec(p.data); return c ? 'c:' + c[1] : null; }
  if (p.nodeType !== 1 || !p.hasAttribute('data-pasn')) return null; const t = m.tags[pasn(p)]; return !t ? null : t.solo ? 's:' + t.n : t.end ? 'e:' + t.n : null;
}
const ta = document.implementation.createHTMLDocument('').createElement('textarea');
function same(key, node) { const r = M().texts[key]; if (!r) return false; ta.innerHTML = M().src.slice(r[0], r[1]).replace(/\r\n?/g, '\n'); const a = ta.textContent, b = wasT.has(key) ? wasT.get(key) : node.data; return a === b || a.replace(/^\n/, '') === b; }
function index() {
  els = new Map(); txt = new Map(); was = new Map(); wasT = new Map(); const D = doc(); for (const e of D.querySelectorAll('[data-pasn]')) els.set(pasn(e), e);
  const w = D.createTreeWalker(D.documentElement, NodeFilter.SHOW_TEXT); for (let n; (n = w.nextNode());) { if (!n.data.trim() || /^(script|style|title|textarea|noscript)$/.test(n.parentElement.localName)) continue; const k = keyOf(n); if (k && M().texts[k] && !txt.has(k)) { txt.set(k, n); wasT.set(k, n.data); } }
}
/* ───── 상태 → 화면 ───── */
const wrap = (o, v) => /^\s*/.exec(o)[0] + v + /\s*$/.exec(o)[0];
function show() {
  for (const [n, a] of was) { const e = els.get(n); if (a == null) e.removeAttribute('style'); else e.setAttribute('style', a); }
  for (const n in S.style) { const e = els.get(+n); if (!e) continue; if (!was.has(+n)) was.set(+n, e.getAttribute('style')); for (const p in S.style[n]) { const [v, imp] = S.style[n][p]; e.style.setProperty(p, v, imp ? 'important' : ''); } }
  let q = doc().getElementById('pas-web-rules'); const c = css('data-pasn'); if (c && !q) { q = doc().createElement('style'); q.id = 'pas-web-rules'; doc().body.append(q); } if (q && q.textContent !== c) q.textContent = c;
  for (const [k, n] of txt) { const o = wasT.get(k), v = k in S.text ? wrap(o, S.text[k]) : o; if (n.data !== v) n.data = v; }
}
const dirty = () => JSON.stringify(S) !== savedAt;
function step(key, f) {
  const now = Date.now(), z = JSON.stringify(S); if (!key || last[0] !== key || now - last[1] > 1500) { undo.push(z); if (undo.length > 200) undo.shift(); } redo = [];
  f(S); last = [key, now]; show(); after();
}
function after() { for (const p of W.parts) if (p.state) p.state(); btns(); clearTimeout(draft); draft = setTimeout(keep, 900); }
function go(from, to) { if (!from.length) return; to.push(JSON.stringify(S)); S = JSON.parse(from.pop()); last = ['', 0]; show(); panel(); after(); }
const btns = () => { if (!U) return; U.undo.disabled = !undo.length; U.redo.disabled = !redo.length; };
/* 하던 일 남기기 */
const base = () => M().name.replace(/\.html?$/i, '').replace(/[\\/:*?"<>|]/g, '_').replace(/_손봄_\d{8}-\d{6}$/, '');
const workFile = (b, i) => `${b}_${i}.웹작업.json`, workDoc = () => ({ 'PAS웹작업': 1, 'HTML': M().name, '지문': id, '고친것': { '모양': S.style, '글': S.text, '규칙': S.rules }, '표시': S.marks });
const finger = async t => [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(t)))].slice(0, 8).map(x => x.toString(16).padStart(2, '0')).join('');
async function keep() { clearTimeout(draft); draft = 0; if (!M() || !B.server || !id) return; await B.quietPut('웹시안/작업/' + workFile(base(), id), new Blob([JSON.stringify(workDoc())])); }
async function resume() {
  S = fresh(); undo = []; redo = []; id = await finger(M().src); if (!B.server) return;
  const l = await B.listFiles('웹시안/작업', `_${id}.웹작업.json`); if (!l.length) return; let v; try { v = JSON.parse(await B.readFile('웹시안/작업/' + l.sort((a, b) => b.t - a.t)[0].name, true)); } catch (e) { return; }
  if (!v || v['PAS웹작업'] !== 1 || v['지문'] !== id) return; const n = fresh(), g = v['고친것'] || {};
  for (const k in g['모양'] || {}) if (els.has(+k)) for (const p in g['모양'][k]) { const [x, i] = g['모양'][k][p] || []; if (fair(p, x)) (n.style[k] = n.style[k] || {})[p] = [x, i ? 1 : 0]; }
  for (const k in g['글'] || {}) if (txt.has(k) && typeof g['글'][k] === 'string') n.text[k] = g['글'][k]; if (Array.isArray(v['표시'])) n.marks = v['표시'].filter(x => x && typeof x === 'object' && W.KINDS.includes(x['종류']) && Number.isInteger(x['번호']) && els.has(x['요소']) && Array.isArray(x['자리']) && x['자리'].length === 4 && x['자리'].every(Number.isFinite)).map(x => ({ ...x, '메모': String(x['메모'] || ''), '이름': String(x['이름'] || '') }));
  for (const k in g['규칙'] || {}) { const [e, w] = k.split('|'); if (els.has(+e) && w in BANDS) for (const p in g['규칙'][k]) if (fairRule(p, g['규칙'][k][p])) (n.rules[k] = n.rules[k] || {})[p] = g['규칙'][k][p]; }
  if (JSON.stringify(n) === JSON.stringify(S)) return; undo.push(JSON.stringify(S)); S = n; show(); say(T.resumed);
}
/* 넣어도 되는 값만 (파일 · AI에서 온 것도 여기를 지남) */
const PROPS = /^(color|background-color|font-size|padding-(top|right|bottom|left)|margin-(top|right|bottom|left)|border-radius|border-width|border-style|border-color)$/;
function fair(p, v) { if (!PROPS.test(p) || typeof v !== 'string') return false; if (/color$/.test(p)) return /^(#[0-9a-f]{6}|transparent)$/i.test(v); if (p === 'border-style') return /^(solid|none|dashed|dotted)$/.test(v); const m = /^(-?\d{1,4}(\.\d+)?)px$/.exec(v); return !!m && (/^margin/.test(p) || +m[1] >= 0); }
const MORE = /^(font-weight|line-height|letter-spacing|text-align|white-space|display|flex-direction|flex-wrap|justify-content|align-items|align-self|order|gap|grid-template-columns|grid-column|(max-|min-)?(width|height)|object-fit|aspect-ratio)$/;
const fairRule = (p, v) => fair(p, v) || (typeof v === 'string' && (MORE.test(p) || /^margin-/.test(p) && v === 'auto') && /^[-\w\s.,%()+*\/]{1,120}$/.test(v) && !/\/\*|url|image|var|attr|expression/i.test(v) && CSS.supports(p, v));
function put(n, o, key) {
  const e = els.get(n); if (!e) return false; for (const p in o) if (!fair(p, o[p])) return false;
  step(key, s => { const st = s.style[n] = s.style[n] || {}; if (!was.has(n)) was.set(n, e.getAttribute('style'));
    for (const p in o) { /* 원본 규칙이 더 세면 이기게 */ const q = p.replace(/^border-(width|style|color)$/, 'border-top-$1').replace('border-radius', 'border-top-left-radius'), c = () => view().getComputedStyle(e).getPropertyValue(q); e.style.setProperty(p, o[p], 'important'); const a = c(); e.style.setProperty(p, o[p], ''); st[p] = [o[p], c() === a ? 0 : 1]; } });
  return true;
}
function write(k, v) { if (!txt.has(k) || !same(k, txt.get(k))) return false; step('t' + k, s => { if (v === wasT.get(k).trim()) delete s.text[k]; else s.text[k] = v; }); return true; }
/* ───── 사본 ───── */
const escT = t => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
function patched() {
  const m = M(), src = m.src, cut = [];
  for (const k in S.text) { const r = m.texts[k]; if (!r) throw new Error(T.broken); cut.push([r[0], r[1], wrap(src.slice(r[0], r[1]), escT(S.text[k]))]); }
  for (const n in S.style) {
    const t = m.tags[n], add = Object.entries(S.style[n]).map(([p, [v, i]]) => `${p}:${v}${i ? ' !important' : ''}`).join(';'); if (!add) continue; if (!t) throw new Error(T.broken);
    const re = /([^\s=\/>"']+)(?:\s*=\s*("[^"]*"|'[^']*'|[^\s>]+))?/g; re.lastIndex = t.nm; let x, hit = null; while ((x = re.exec(src)) && x.index < t.b - 1) if (x[1].toLowerCase() === 'style') { hit = x; break; }
    if (!hit) { cut.push([t.nm, t.nm, ` style="${add}"`]); continue; }
    const o = (hit[2] || '').replace(/^(["'])([\s\S]*)\1$/, '$2').replace(/"/g, '&quot;').trim().replace(/;$/, ''); cut.push([hit.index, hit.index + hit[0].length, `style="${o ? o + ';' : ''}${add}"`]);
  }
  if (Object.keys(S.rules).length) {
    for (const n of new Set(Object.keys(S.rules).map(k => k.split('|')[0]))) { const t = m.tags[n]; if (!t) throw new Error(T.broken); if (!/\sdata-pas-web=/.test(src.slice(t.nm, t.b))) cut.push([t.nm, t.nm, ` data-pas-web="${n}"`]); }
    const b = m.tags.find(t => t.name === 'body'), at0 = b && b.end ? b.end[0] : src.length; cut.push([at0, at0, `<style data-pas-web-rules>\n${css('data-pas-web')}\n</style>\n`]);
  }
  cut.sort((a, b) => a[0] - b[0]); let out = '', i = 0; for (const [a, b, v] of cut) { if (a < i) throw new Error(T.broken); out += src.slice(i, a) + v; i = b; } out += src.slice(i);
  const z = W.scan(out), had = m.tags.filter(t => /^\sdata-pas-web-rules/.test(src.slice(t.nm, t.b))).length; let skip = had; z.tags = z.tags.filter(t => !/^\sdata-pas-web-rules/.test(out.slice(t.nm, t.b)) || skip-- > 0); if (z.tags.length !== m.tags.length || z.tags.some((t, k) => t.name !== m.tags[k].name)) throw new Error(T.broken);
  if (m.code !== 'utf-8') out = out.replace(/(<meta[^>]*charset\s*=\s*["']?)[\w-]+/i, '$1utf-8'); return out;
}
const stampNow = () => new Date(Date.now() - new Date().getTimezoneOffset() * 6e4).toISOString().replace(/[-:]/g, '').replace('T', '-').slice(0, 15);
async function save() {
  try {
    const out = patched(), name = `${base()}_손봄_${stampNow()}.html`, at0 = JSON.stringify(S), files = [{ name, blob: new Blob([out], { type: 'text/html' }) }];
    const where = await B.saveFiles('웹시안', files); if (where === 'download') { savedAt = at0; say(T.down(name)); return name; }
    /* 표시 · 도장은 사본 옆 작업 파일에도 (요소 번호는 사본에서도 같음) */
    if (S.marks.length) { const i = await finger(out); await B.quietPut('웹시안/작업/' + workFile(base(), i), new Blob([JSON.stringify({ 'PAS웹작업': 1, 'HTML': name, '지문': i, '고친것': { '모양': {}, '글': {}, '규칙': {} }, '표시': S.marks })])); }
    savedAt = at0; say(T.saved(`${where}\\웹시안\\${name}`)); await keep(); return name;
  } catch (e) { say(e.message === T.broken ? T.broken : `${T.saveFail}: ${e.message}`, 1); return null; }
}
function say(t, bad) { if (!M()) return; const f = M().ui.foot; f.textContent = t; f.title = t; f.classList.toggle('bad', !!bad); }
/* ───── 고르기 ───── */
function box(cls) { const b = el('div', cls); M().ui.over.append(b); return b; }
function place(b, e) { if (!e || !e.isConnected) { b.style.display = 'none'; return; } const r = e.getBoundingClientRect(), k = M().k; b.style.display = r.width || r.height ? 'block' : 'none'; b.style.transform = `translate(${r.left * k}px,${r.top * k}px)`; b.style.width = r.width * k + 'px'; b.style.height = r.height * k + 'px'; }
function loop() { if (!M() || !U) return; place(U.sel, sel); place(U.hov, hov === sel ? null : hov); for (const p of W.parts) if (p.tick) p.tick(); raf = requestAnimationFrame(loop); }
function pick(e) { sel = e; last = ['', 0]; panel(); }
/* ───── 오른쪽 칸 ───── */
const row = (name, ...x) => { const r = el('div', 'wm-row'); r.append(el('span', 'wm-lab', name), ...x); return r; };
function num(n, props, v, min, label) { const i = el('input', 'wm-num'); i.type = 'number'; i.step = 1; i.min = min; i.max = 9999; i.value = px(v); i.dataset.p = props[0]; i.setAttribute('aria-label', label); i.title = label;
  i.addEventListener('input', () => { if (i.value === '' || !isFinite(+i.value)) return; const o = {}; for (const p of props) o[p] = Math.max(min, Math.min(9999, +i.value)) + 'px'; if (props[0] === 'border-width' && +i.value > 0 && view().getComputedStyle(els.get(n)).borderTopStyle === 'none') o['border-style'] = 'solid'; put(n, o, n + props[0]); }); return i; }
function color(n, prop, v, none) {
  const h = hex(v), c = el('input', 'wm-col'), t = el('input', 'wm-hex'); c.type = 'color'; c.value = h || '#ffffff'; t.value = h || T.none; t.dataset.p = prop; t.spellcheck = false; c.setAttribute('aria-label', prop === 'color' ? T.color : prop === 'background-color' ? T.bg : T.lineC); t.setAttribute('aria-label', c.getAttribute('aria-label'));
  c.addEventListener('input', () => { t.value = c.value; put(n, { [prop]: c.value }, n + prop); });
  t.addEventListener('input', () => { let x = t.value.trim(); if (/^#?[0-9a-f]{3}$/i.test(x)) x = x.replace('#', '').replace(/./g, '$&$&'); if (!/^#?[0-9a-f]{6}$/i.test(x)) return; x = '#' + x.replace('#', '').toLowerCase(); c.value = x; put(n, { [prop]: x }, n + prop); });
  const l = [c, t]; if (none) { const b = el('button', '', T.none); b.addEventListener('click', () => { t.value = T.none; put(n, { [prop]: 'transparent' }, n + prop); }); l.push(b); } return l;
}
function panel() {
  if (!M()) return; const d = M().ui.side, ac = document.activeElement, fk = d.contains(ac) ? ac.dataset.p : null; d.replaceChildren(); const P = el('div', 'wm-panel'); d.append(P); if (W.parts.some(p => p.take && p.take(P))) { if (sel) sel = null; focusBack(P, fk); return; }
  if (!sel || !sel.isConnected) { sel = null; P.append(el('p', 'wm-tip', T.pick), el('p', 'wm-mut', T.pick2), el('p', 'wm-mut', T.allW)); for (const p of W.parts) if (p.panel) p.panel(P, null); return; }
  const n = pasn(sel), c = view().getComputedStyle(sel), h = el('div', 'wm-h'), up = el('button', '', T.up), par = sel.parentElement && sel.parentElement.closest('[data-pasn]');
  h.append(el('b', '', nameOf(sel)), el('span', 'wm-mut', sel.localName === 'body' ? '' : short(sel))); up.disabled = !par || sel.localName === 'body'; up.addEventListener('click', () => pick(par)); const off = el('button', '', T.off); off.addEventListener('click', () => pick(null)); const hb = el('div', 'wm-btns'); hb.append(up, off); P.append(h, hb);
  for (const p of W.parts) if (p.panel) p.panel(P, sel);
  const ks = [...txt].filter(([, t]) => sel.contains(t)); if (ks.length && sel.localName !== 'body') { P.append(el('div', 'wm-sec', T.text));
    for (const [k, t] of ks.slice(0, 8)) { const r = doc().createRange(); r.selectNodeContents(t); const vis = r.getClientRects().length > 0, a = el('textarea', 'wm-text'), pre = /^(pre|break)/.test(view().getComputedStyle(t.parentElement).whiteSpace); a.dataset.p = 't' + k; a.value = pre ? t.data.trim() : t.data.replace(/\s+/g, ' ').trim(); a.rows = Math.min(5, 1 + Math.floor(a.value.length / 26)); a.setAttribute('aria-label', T.text);
      if (!same(k, t)) { a.disabled = true; a.title = T.noText; } if (!vis) P.append(el('div', 'wm-mut', T.hid)); a.addEventListener('keydown', e => { if (e.key === 'Enter' && !pre && !e.isComposing) e.preventDefault(); }); a.addEventListener('input', () => write(k, pre ? a.value : a.value.replace(/\s*\n\s*/g, ' '))); P.append(a); }
    if (ks.length > 8) P.append(el('div', 'wm-mut', T.many(ks.length - 8))); }
  if (sel.localName !== 'svg' && sel.localName !== 'img') P.append(row(T.size, num(n, ['font-size'], c.fontSize, 1, T.size)), row(T.color, ...color(n, 'color', c.color)));
  P.append(row(T.bg, ...color(n, 'background-color', c.backgroundColor, 1)));
  const four = (name, pre, min) => { const b = el('div', 'wm-four'); T.sides.forEach((s, i) => { const k = `${pre}-${['top', 'right', 'bottom', 'left'][i]}`, l = el('label', ''); l.append(el('small', '', s), num(n, [k], c.getPropertyValue(k), min, `${name} ${s}`)); b.append(l); }); P.append(el('div', 'wm-sec', name), b); };
  four(T.pad, 'padding', 0); four(T.mar, 'margin', -999);
  P.append(el('div', 'wm-sec', T.line), row(T.round, num(n, ['border-radius'], c.borderTopLeftRadius, 0, T.round)), row(T.thick, num(n, ['border-width'], c.borderTopWidth, 0, T.line)), row(T.lineC, ...color(n, 'border-color', c.borderTopColor)));
  for (const k of Object.keys(S.rules).filter(k => k.split('|')[0] === String(n))) { const b = el('button', 'wm-item'); b.append(el('b', '', T.rule(k.split('|')[1])), el('small', '', T.ruleOff)); b.addEventListener('click', () => { step('', s => { delete s.rules[k]; }); panel(); }); P.append(b); }
  const back = el('button', '', T.back); back.className = 'wm-back'; back.addEventListener('click', () => { step('', s => { delete s.style[n]; for (const k of Object.keys(s.rules)) if (k.split('|')[0] === String(n)) delete s.rules[k]; for (const [k, t] of txt) if (els.get(n).contains(t)) delete s.text[k]; }); panel(); }); P.append(back, el('p', 'wm-mut', T.allW));
  focusBack(P, fk);
}
function focusBack(P, k) { const f = k && P.querySelector(`[data-p="${CSS.escape(k)}"]`); if (f) f.focus({ preventScroll: true }); }
/* ───── 붙이기 ───── */
W.parts.push({
  async open() {
    index(); const u = M().ui, a = el('button', '', T.undo), b = el('button', '', T.redo), s = el('button', 'pri', T.save); a.title = 'Ctrl+Z'; b.title = 'Ctrl+Y'; s.title = T.saveTip; a.addEventListener('click', () => go(undo, redo)); b.addEventListener('click', () => go(redo, undo)); s.addEventListener('click', save); u.tools.append(a, b, s);
    U = { undo: a, redo: b, sel: box('wm-sel'), hov: box('wm-hov') }; sel = hov = null; last = ['', 0]; await resume(); savedAt = JSON.stringify(fresh()); if (!M()) return; panel(); btns(); u.over.addEventListener('pointermove', e => { hov = e.buttons ? null : under(...at(e)); }); u.over.addEventListener('pointerleave', () => { hov = null; }); cancelAnimationFrame(raf); loop();
  },
  frame() { panel(); },
  down(e) { if (e.button !== 0) return false; pick(under(...at(e))); return true; },
  key(e, typing) {
    if (e.isComposing) return false; const k = e.key.toLowerCase(), c = e.ctrlKey || e.metaKey; if (c && k === 'z' && !e.shiftKey) { go(undo, redo); return true; } if (c && (k === 'y' || k === 'z')) { go(redo, undo); return true; } if (c && k === 's') { save(); return true; }
    if (k === 'escape' && !typing && sel) { pick(null); return true; } return false;
  },
  async leave() { if (!B.server && dirty()) return window.confirm(T.lose); if (draft) await keep(); return true; },
  close() { cancelAnimationFrame(raf); clearTimeout(draft); U = null; sel = hov = null; els = new Map(); txt = new Map(); S = fresh(); id = ''; },
});
Object.defineProperties(W, { S: { get: () => S }, sel: { get: () => sel } });
Object.assign(W, { pick, step, put, write, save, say, panel, nameOf, short, pasn, place, patched, fair, fairRule, BANDS, same, els: () => els, txt: () => txt, wasT: () => wasT, row, keep });
})();
