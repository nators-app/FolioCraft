/* 웹 모드 ② 표시: 선 · 화살표 · 네모 · 글 · 도장. 표시마다 가리키는 요소를 함께 기억 (자리는 그 요소 안의 비율) → 너비를 바꾸거나 고쳐도 요소를 따라감
   HTML에는 넣지 않음 (사본 옆 작업 파일에만) */
(() => {
'use strict';
const W = window.PASWeb, { T, el, view, at, under, parts, pasn } = W, M = () => W.M, NS = 'http://www.w3.org/2000/svg';
Object.assign(T, {
  kinds: { '선': '선', '화살표': '화살표', '네모': '네모', '글': '글', '도장': '도장' }, pickTool: '고르기',
  tips: { '고르기': '요소나 표시를 눌러 고릅니다', '선': '끌어서 선을 긋습니다', '화살표': '끌어서 화살표를 긋습니다. 끝이 닿은 요소를 기억합니다', '네모': '끌어서 네모를 칩니다', '글': '누른 자리에 글을 적습니다', '도장': '누른 요소에 도장을 찍고 할 말을 적습니다' },
  memo: '할 말', memoTip: '이 자리를 어떻게 고치고 싶은지 적어 두세요. 배치를 바꾸거나 너비마다 다르게 하는 일도 여기에 적습니다.', on: n => `가리키는 요소: ${n}`, del: '이 표시 지우기', list: '표시와 도장', noMemo: '할 말 없음', gone: '가리키는 요소가 이 너비에서는 보이지 않습니다',
});
const COLORS = ['#E23B3B', '#F2B705', '#2F8FE0', '#1FA35B'], KINDS = Object.keys(T.kinds);
let tool = '고르기', cur = 0, G = null, draw = null, seen = '', bs = {}, color = COLORS[0];
const mark = id => W.S.marks.find(m => m['번호'] === id), node = m => W.els().get(m['요소']);
const widthName = () => ({ pc: 'PC', tab: '태블릿', phone: '폰' })[M().wid];
const r4 = x => Math.round(x * 1e4) / 1e4;
/* 화면 자리(연 페이지의 px) ↔ 요소 안의 비율 */
const rel = (e, x, y) => { const r = e.getBoundingClientRect(); return [r4((x - r.left) / Math.max(1, r.width)), r4((y - r.top) / Math.max(1, r.height))]; };
const abs = (e, x, y) => { const r = e.getBoundingClientRect(); return [r.left + x * Math.max(1, r.width), r.top + y * Math.max(1, r.height)]; };
function holder(kind, a, b) { /* 가리키는 요소: 화살표는 끝, 선은 가운데, 네모는 네모를 다 품는 가장 작은 것 */
  const mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], p = kind === '화살표' ? b : mid; let e = under(...p) || under(...a) || view().document.body;
  if (kind === '네모') { const x0 = Math.min(a[0], b[0]) + 8, y0 = Math.min(a[1], b[1]) + 8, x1 = Math.max(a[0], b[0]) - 8, y1 = Math.max(a[1], b[1]) - 8; for (; e.localName !== 'body'; e = e.parentElement.closest('[data-pasn]') || view().document.body) { const r = e.getBoundingClientRect(); if (r.left <= x0 && r.top <= y0 && r.right >= x1 && r.bottom >= y1) break; } }
  return e;
}
const pathOf = e => { const l = []; for (let x = e; x && x.localName !== 'html' && l.length < 6; x = x.parentElement) { l.unshift(x.localName + (x.id ? '#' + x.id : x.classList.length ? '.' + [...x.classList].slice(0, 2).join('.') : '')); if (x.id) break; } return l.join(' > '); };
function add(kind, a, b) {
  const e = holder(kind, a, b), n = pasn(e); if (!Number.isFinite(n)) return; const id = W.S.marks.reduce((x, m) => Math.max(x, m['번호'] || 0), 0) + 1;
  W.step('', s => s.marks.push({ '번호': id, '종류': kind, '요소': n, '이름': `${W.nameOf(e)}${W.short(e) && e.localName !== 'body' ? ` 「${W.short(e)}」` : ''}`, '길': pathOf(e), '자리': [...rel(e, ...a), ...rel(e, ...b)], '너비': widthName(), '색': color, '메모': '' }));
  choose(id); if (kind === '글' || kind === '도장') focus(); }
const focus = () => { const t = M().ui.side.querySelector('[data-p="memo"]'); if (t) t.focus(); };
function choose(id) { cur = id; if (id && W.sel) W.pick(null); else W.panel(); seen = ''; }
function setTool(t) { tool = t; draw = null; for (const k in bs) { bs[k].classList.toggle('on', k === t); bs[k].setAttribute('aria-pressed', String(k === t)); } M().ui.over.classList.toggle('draw', t !== '고르기'); }
/* ───── 그리기 ───── */
const sv = (tag, a, p) => { const e = document.createElementNS(NS, tag); for (const k in a) e.setAttribute(k, a[k]); if (p) p.append(e); return e; };
const good = c => /^#[0-9a-f]{6}$/i.test(c) ? c : COLORS[0];
function shape(p, m, a, b, k) {
  const c = good(m['색']), x = [a[0] * k, a[1] * k], y = [b[0] * k, b[1] * k], g = sv('g', { 'data-mk': m['번호'] || 0, class: 'wm-mk' + (m['번호'] && m['번호'] === cur ? ' on' : '') }, p), kind = m['종류'];
  const line = o => { sv('line', { x1: x[0], y1: x[1], x2: y[0], y2: y[1], ...o }, g); };
  if (kind === '선' || kind === '화살표') { line({ stroke: '#fff', 'stroke-width': 7, 'stroke-linecap': 'round', opacity: .55 }); line({ stroke: c, 'stroke-width': 3, 'stroke-linecap': 'round' });
    if (kind === '화살표') { const w = Math.atan2(y[1] - x[1], y[0] - x[0]), q = d => `${y[0] - 14 * Math.cos(w + d)},${y[1] - 14 * Math.sin(w + d)}`; sv('polygon', { points: `${y[0] + 3 * Math.cos(w)},${y[1] + 3 * Math.sin(w)} ${q(.45)} ${q(-.45)}`, fill: c }, g); } }
  if (kind === '네모') { const o = { x: Math.min(x[0], y[0]), y: Math.min(x[1], y[1]), width: Math.abs(y[0] - x[0]), height: Math.abs(y[1] - x[1]), rx: 3, fill: 'none' }; sv('rect', { ...o, stroke: '#fff', 'stroke-width': 7, opacity: .55 }, g); sv('rect', { ...o, stroke: c, 'stroke-width': 3 }, g); }
  if (!m['번호']) return;
  if (kind === '글') { const t = (m['메모'] || '…').split('\n').slice(0, 6).map(s => s.length > 40 ? s.slice(0, 40) + '…' : s), w = Math.max(...t.map(s => [...s].reduce((n, ch) => n + (ch.charCodeAt(0) > 255 ? 13.5 : 7.6), 0))) + 16; sv('rect', { x: x[0], y: x[1], width: w, height: t.length * 18 + 10, rx: 4, fill: '#fff', stroke: c, 'stroke-width': 2 }, g); t.forEach((s, i) => { sv('text', { x: x[0] + 8, y: x[1] + 19 + i * 18, fill: '#171D1F', 'font-size': 13 }, g).textContent = s; }); return; }
  const o = kind === '도장' ? y : x; sv('circle', { cx: o[0], cy: o[1], r: kind === '도장' ? 13 : 9, fill: c, stroke: '#fff', 'stroke-width': 2 }, g); sv('text', { x: o[0], y: o[1] + 4, fill: c === COLORS[1] ? '#171D1F' : '#fff', 'font-size': kind === '도장' ? 13 : 11, 'font-weight': 700, 'text-anchor': 'middle' }, g).textContent = m['번호'];
}
function tick() {
  if (!G || !M()) return; const k = M().k, l = []; for (const m of W.S.marks) { const e = node(m); if (!e) continue; const r = e.getBoundingClientRect(); if (!r.width && !r.height) continue; const p = m['자리']; l.push([m, abs(e, p[0], p[1]), abs(e, p[2], p[3])]); }
  const z = JSON.stringify([l, k, cur, draw && [draw.a, draw.b]]); if (z === seen) return; seen = z; G.replaceChildren(); for (const [m, a, b] of l) shape(G, m, a, b, k); if (draw && draw.b) shape(G, { '종류': draw.kind, '색': color }, draw.a, draw.b, k);
}
/* ───── 누르기 · 끌기 ───── */
let move = null;
function down(e) {
  if (e.button !== 0) return false; const p = at(e), o = M().ui.over;
  if (tool === '고르기') { const g = e.target.closest && e.target.closest('[data-mk]'); if (!g) { if (cur) cur = 0; return false; } const id = +g.dataset.mk; choose(id); move = { id, p, was: mark(id)['자리'].slice(), go: false, key: 'mv' + id + '-' + Date.now() }; o.setPointerCapture(e.pointerId); return true; }
  if (tool === '글' || tool === '도장') { e.preventDefault(); add(tool, p, p); setTool('고르기'); return true; }
  draw = { kind: tool, a: p, b: null }; o.setPointerCapture(e.pointerId); return true;
}
function moved(e) {
  if (!M()) return; const p = at(e); if (draw) { draw.b = p; return; } if (!move) return; if (!move.go && Math.hypot(p[0] - move.p[0], p[1] - move.p[1]) < 4) return; move.go = true;
  const m = mark(move.id), n = m && node(m); if (!n) return; const r = n.getBoundingClientRect(), dx = (p[0] - move.p[0]) / Math.max(1, r.width), dy = (p[1] - move.p[1]) / Math.max(1, r.height); W.step(move.key, s => { const x = s.marks.find(q => q['번호'] === move.id); x['자리'] = move.was.map((v, i) => r4(v + (i % 2 ? dy : dx))); });
}
function upped() { if (draw && draw.b && Math.hypot(draw.b[0] - draw.a[0], draw.b[1] - draw.a[1]) > 5) { const d = draw; draw = null; add(d.kind, d.a, d.b); setTool('고르기'); focus(); } draw = null; move = null; }
const drop = id => { W.step('', s => { s.marks = s.marks.filter(m => m['번호'] !== id); }); choose(0); };
function goTo(m) { const e = node(m); if (e) { const r = e.getBoundingClientRect(); if (!r.width && !r.height) W.say(T.gone); else if (r.top < 0 || r.top > view().innerHeight - 60) W.roll(view().document.scrollingElement, 0, r.top - 120); } choose(m['번호']); }
/* ───── 오른쪽 칸 ───── */
function take(P) {
  const m = cur && mark(cur); if (!m) { cur = 0; return false; } const h = el('div', 'wm-h'); h.append(el('b', '', `${T.kinds[m['종류']] || ''} ${m['번호']}`), el('span', 'wm-mut', T.on(m['이름'])));
  const t = el('textarea', 'wm-text'); t.rows = 5; t.value = m['메모'] || ''; t.dataset.p = 'memo'; t.placeholder = T.memoTip; t.setAttribute('aria-label', T.memo); t.addEventListener('input', () => W.step('mm' + m['번호'], s => { s.marks.find(q => q['번호'] === m['번호'])['메모'] = t.value; }));
  const cs = el('div', 'wm-btns'); for (const c of COLORS) { const b = el('button', 'wm-dot'); b.style.background = c; b.setAttribute('aria-label', `${W.T.lineC} ${COLORS.indexOf(c) + 1}`); b.classList.toggle('on', c === m['색']); b.addEventListener('click', () => { color = c; W.step('', s => { s.marks.find(q => q['번호'] === m['번호'])['색'] = c; }); W.panel(); }); cs.append(b); }
  const d = el('button', '', T.del); d.addEventListener('click', () => drop(m['번호'])); P.append(h, el('div', 'wm-sec', T.memo), t, cs, d); return true;
}
parts.unshift({
  open() { const u = M().ui; bs = {}; const g = el('div', 'wm-kinds'); for (const k of ['고르기', ...KINDS]) { const b = el('button', '', k === '고르기' ? T.pickTool : T.kinds[k]); b.title = T.tips[k]; b.dataset.tool = k; b.addEventListener('click', () => setTool(k)); bs[k] = b; g.append(b); } u.tools.append(g);
    G = sv('svg', { class: 'wm-marks' }, u.over); cur = 0; seen = ''; move = null; setTool('고르기'); u.over.addEventListener('pointermove', moved); u.over.addEventListener('pointerup', upped); u.over.addEventListener('pointercancel', () => { draw = move = null; }); },
  down, tick, take, state() { seen = ''; if (cur && !mark(cur)) { cur = 0; W.panel(); } },
  key(e, typing) { if (e.key === 'Escape' && !typing && (tool !== '고르기' || cur)) { setTool('고르기'); choose(0); return true; } if ((e.key === 'Delete' || e.key === 'Backspace') && !typing && cur) { drop(cur); return true; } return false; },
  panel(P, sel) { if (sel || !W.S.marks.length) return; P.append(el('div', 'wm-sec', T.list)); for (const m of W.S.marks) { const b = el('button', 'wm-item'); b.append(el('b', '', `${T.kinds[m['종류']] || ''} ${m['번호']}`), el('span', '', m['메모'] || T.noMemo), el('small', '', m['이름'] || '')); b.addEventListener('click', () => goTo(m)); P.append(b); } },
  close() { G = null; draw = move = null; cur = 0; },
});
Object.assign(W, { KINDS, pathOf });
})();
