/* 웹 모드 · AI 제안: 할 말을 적은 표시와 그 둘레 요소만 「AI와 대화」의 길(/api/chat/send)로 보내고, 답을 하나하나 검사해 제안으로 보임.
   받기를 눌러야 들어가고, 받으면 그 도장은 사라짐 (PAS 문서의 도장과 같음). 되돌리기 한 번으로 돌아옴 */
(() => {
'use strict';
const W = window.PASWeb, B = window.__pasBridge, { T, el, view, parts, pasn } = W, M = () => W.M;
Object.assign(T, {
  ai: 'AI 제안', ask: n => `도장 ${n}개로 AI 제안 부탁`, askNone: '도장이나 표시에 할 말을 적으면 AI에게 제안을 부탁할 수 있습니다.', stop: '멈추기', busy: 'AI가 제안을 만드는 중입니다…',
  goes: w => `누르면 도장의 할 말과 그 둘레 요소의 글 · 모양이 ${w} 회사로 나갑니다. 파일 전체는 보내지 않습니다.`, local: w => `내 PC의 ${w}이(가) 읽습니다. 밖으로 나가지 않습니다.`,
  noAi: '쓸 AI를 먼저 정해 주세요. 웹 모드를 닫고 통합정보 「화면」의 「AI 설정」에서 정할 수 있습니다.', noSrv: 'PAS_포트폴리오.exe로 연 화면에서 됩니다',
  take: '받기', drop: '버리기', spots: n => `고칠 곳 ${n}`, cant: '못 한 것', none: 'AI가 쓸 수 있는 제안을 내지 않았습니다. 할 말을 조금 더 자세히 적어 보세요', bad: n => `맞지 않는 고침 ${n}개는 뺐습니다`, took: '제안을 받았습니다. 되돌리기로 돌아올 수 있습니다', got: n => `제안 ${n}개가 왔습니다. 오른쪽에서 받거나 버리세요`, fail: 'AI에게 부탁하지 못했습니다', of: (k, n) => `${k} ${n}`, stamp: '도장', stale: '그 사이에 달라져 이 제안은 넣을 수 없습니다',
});
let who = null, job = 0, tok = 0, list = [], cant = [], sent = null;
/* 부탁할 때의 도장들 (번호 → 그때 모습). 지운 번호는 다시 쓰이므로, 받을 때 번호가 같아도 그때 그 도장일 때만 지움 */
let was = new Map();
const chat = async (p, b) => { const r = JSON.parse(await B.chat(p, b == null ? null : JSON.stringify(b))); if (!r['됨']) throw new Error(r['글'] || T.fail); return r['글'] ? JSON.parse(r['글']) : null; };
async function load() { who = null; if (!B.server || !B.chat) return; try { const s = await chat('state'), j = (s['일들'] || {})['시안'], id = j ? j['제공자'] : s['제공자'], p = (s['제공자들'] || []).find(x => x.id === id); if (p) who = { name: p['이름'], local: p['내PC'], ok: p['키'] === true && p['동의'] === true && !!(j ? j['모델'] : p['모델']) }; } catch (e) { /* 본체가 없으면 부탁 단추만 안 보임 */ } }
/* 보낼 자료: 표시가 가리키는 요소 · 바깥 덩어리 · 형제 · 아이들. 글은 자료 울타리 안에 들어감 */
const LOOK = ['display', 'flex-direction', 'grid-template-columns', 'gap', 'font-size', 'font-weight', 'line-height', 'color', 'background-color', 'text-align', 'padding', 'margin', 'border-radius', 'border-top-width'];
function gather(ms) {
  const set = new Set(), go = (e, d) => { if (!e || !e.hasAttribute || !e.hasAttribute('data-pasn') || e.localName === 'html' || /^(script|style|link|meta)$/.test(e.localName) || set.size >= 60) return; set.add(e); if (d) for (const c of [...e.children].slice(0, 12)) go(c, d - 1); };
  for (const m of ms) { const e = W.els().get(m['요소']); if (!e) continue; go(e, 2); if (e.localName !== 'body') go(e.parentElement, 1); }
  const keys = new Set(), l = []; for (const e of set) {
    const c = view().getComputedStyle(e), r = e.getBoundingClientRect(), o = { '요소': pasn(e), '표': e.localName + (e.classList.length ? '.' + [...e.classList].slice(0, 3).join('.') : ''), '바깥': e.parentElement && e.parentElement.hasAttribute('data-pasn') ? pasn(e.parentElement) : null, '크기': [Math.round(r.width), Math.round(r.height)], '모양': {} };
    for (const p of LOOK) { const v = c.getPropertyValue(p); if (v && !/^(normal|none|0px|rgba\(0, 0, 0, 0\)|start)$/.test(v) && !(p === 'flex-direction' && !/flex/.test(c.display))) o['모양'][p] = v.slice(0, 80); }
    const t = [...W.txt()].filter(([k, n]) => n.parentElement === e && W.same(k, n)).map(([k, n]) => { keys.add(k); return { '글': k, '값': n.data.replace(/\s+/g, ' ').trim().slice(0, 400) }; }); if (t.length) o['글들'] = t; const z = JSON.stringify(o); if (l.join('\n').length + z.length > 22000) { for (const x of t) keys.delete(x['글']); break; } l.push(z); }
  return { ids: new Set(l.map(z => JSON.parse(z)['요소'])), keys, text: `지금 보는 너비: ${M().w}px\n${l.join('\n')}` };
}
const ready = () => W.S.marks.filter(m => (m['메모'] || '').trim());
async function ask() {
  const ms = ready(); if (!ms.length || job) return; const my = ++tok, g = gather(ms), text = '도장마다 고칠 것을 정해 주세요.\n' + ms.map(m => `도장 ${m['번호']} (${T.kinds[m['종류']]}, 요소 ${m['요소']}, ${m['너비'] || 'PC'} 너비에서 찍음): ${m['메모'].trim().slice(0, 1500)}`).join('\n');
  job = -1; list = []; cant = []; sent = g; was = new Map(ms.map(m => [m['번호'], JSON.stringify(m)])); W.panel(); let out = '', from = 0, end = null, miss = 0;
  try {
    const r = await chat('send', { '글': text, '문서': '웹_' + M().name, '화면': g.text, '일': '시안', '웹': true }); if (my !== tok) { chat('stop', { '일': r['일'] }).catch(() => {}); return; } job = r['일'];
    while (!end) { let v; try { v = await chat(`events?${new URLSearchParams({ '일': job, '부터': from })}`); miss = 0; } catch (e) { if (++miss > 4) throw e; await new Promise(z => setTimeout(z, 800)); continue; } if (my !== tok) return; from = v['다음']; for (const e of v['일들']) { if (e['꼴'] === '글') out += e['값']; if (e['꼴'] === '다시') out = ''; if (e['꼴'] === '끝') end = e['값']; } if (v['끝'] && !v['일들'].length && !end) end = { '됨': true }; }
    job = 0; if (!end['됨']) { W.say(end['말'] || T.fail, 1); W.panel(); return; } const n = read(out); W.say((list.length ? T.got(list.length) : T.none) + (n ? ' · ' + T.bad(n) : ''), !list.length); W.panel();
  } catch (e) { if (my !== tok) return; job = 0; W.say(`${T.fail}: ${e.message}`, 1); W.panel(); }
}
function halt() { const j = job; tok++; job = 0; if (j > 0) chat('stop', { '일': j }).catch(() => {}); if (M()) W.panel(); }
/* 답 검사: 보낸 요소 · 보낸 글 · 허락한 모양만. 하나라도 틀리면 그 고침만 뺌 */
function read(out) {
  let v = null, bad = 0; const a = out.indexOf('{'), z = out.lastIndexOf('}'); try { v = JSON.parse(out.slice(a, z + 1)); } catch (e) { return 0; }
  const nums = was, str = x => typeof x === 'string' ? x.slice(0, 300) : '';
  for (const p of Array.isArray(v['제안']) ? v['제안'].slice(0, 40) : []) { if (!p || !nums.has(p['도장'])) { bad++; continue; } const fix = [];
    for (const f of Array.isArray(p['고치기']) ? p['고치기'].slice(0, 60) : []) {
      if (f && typeof f['글'] === 'string' && typeof f['값'] === 'string' && sent.keys.has(f['글']) && f['값'].trim() && f['값'].length < 5000) { fix.push({ k: f['글'], v: f['값'].replace(/\s+/g, ' ').trim() }); continue; }
      const w = f && (f['너비'] || '모두'); if (!f || !sent.ids.has(f['요소']) || !(w in W.BANDS) || !f['모양'] || typeof f['모양'] !== 'object') { bad++; continue; } const o = {}; for (const q in f['모양']) { const x = String(f['모양'][q]).replace(/\s*!important\s*$/i, '').trim(); if (W.fairRule(q, x)) o[q] = x; else bad++; } if (Object.keys(o).length) fix.push({ n: f['요소'], w, o }); }
    if (fix.length) list.push({ no: p['도장'], say: str(p['말']), fix }); }
  for (const p of Array.isArray(v['못함']) ? v['못함'].slice(0, 40) : []) if (p && nums.has(p['도장'])) cant.push([p['도장'], str(p['까닭'])]); return bad;
}
function accept(p) {
  if (p.fix.some(f => f.k ? !W.txt().has(f.k) : !W.els().has(f.n))) { W.say(T.stale, 1); return; }
  W.step('', s => { for (const f of p.fix) { if (f.k) { if (f.v === W.wasT().get(f.k).trim()) delete s.text[f.k]; else s.text[f.k] = f.v; continue; } const k = `${f.n}|${f.w}`; s.rules[k] = { ...(s.rules[k] || {}), ...f.o }; /* 앞서 손으로 넣은 같은 모양이 이기지 않게 */ if (f.w === '모두' && s.style[f.n]) for (const q in f.o) delete s.style[f.n][q]; } s.marks = s.marks.filter(m => m['번호'] !== p.no || JSON.stringify(m) !== was.get(p.no)); });
  list = list.filter(x => x !== p); W.say(T.took); W.panel();
}
function panel(P, sel) {
  if (sel || !B.server) return; const n = ready().length; if (!W.S.marks.length && !list.length && !cant.length) return; P.append(el('div', 'wm-sec', T.ai));
  if (job) { const b = el('button', '', T.stop); b.addEventListener('click', halt); P.append(el('p', '', T.busy), b); return; }
  for (const p of list) { const c = el('div', 'wm-card'), b = el('div', 'wm-btns'), y = el('button', 'pri', T.take), x = el('button', '', T.drop); y.addEventListener('click', () => accept(p)); x.addEventListener('click', () => { list = list.filter(q => q !== p); W.panel(); }); b.append(y, x); c.append(el('b', '', T.of(T.stamp, p.no)), el('span', '', p.say), el('small', 'wm-mut', T.spots(p.fix.length)), b); P.append(c); }
  if (cant.length) { P.append(el('div', 'wm-mut', T.cant)); for (const [k, t] of cant) P.append(el('p', 'wm-mut', `${T.of(T.stamp, k)}: ${t}`)); }
  if (!n) { P.append(el('p', 'wm-mut', T.askNone)); return; } if (!who || !who.ok) { P.append(el('p', 'wm-mut', T.noAi)); return; }
  const a = el('button', list.length ? '' : 'pri', T.ask(n)); a.dataset.ask = '1'; a.addEventListener('click', ask); P.append(a, el('p', 'wm-mut', who.local ? T.local(who.name) : T.goes(who.name)));
}
parts.splice(1, 0, { open: load, panel, close() { if (job) halt(); tok++; job = 0; list = []; cant = []; sent = null; } });
})();
