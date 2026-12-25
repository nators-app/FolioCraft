// v2.6.28 도구창을 따로 뜨는 창으로 — 창 여닫기 · 두 창을 한 화면처럼 잇기 (detach.rs가 부름)
// 떼어낸 창은 빈 창에 우리 요소를 그대로 옮긴 것. 붙여 둔 듣기는 살아 있고, 문서 전체에 건 듣기는 새 창에도 같이 건다.
// 화면 코드(Rust)는 문서가 하나인 줄 알고 찾으므로, 떼어낸 동안만 document의 찾기가 두 창을 다 보게 한다.
const M = window, D = document, P = Document.prototype, wins = new Map(), regs = [];
const UI = new Set('pointerdown pointermove pointerup pointercancel pointerover pointerout mousedown mousemove mouseup mouseover mouseout click dblclick auxclick contextmenu wheel keydown keyup keypress beforeinput input change focusin focusout dragstart drag dragenter dragover dragleave drop dragend paste copy cut compositionstart compositionend touchstart touchmove touchend'.split(' '));
const kinds = [M, D, D.body], spot = (w, i) => [w, w.document, w.document.body][i];
kinds.forEach((t, i) => { const add = EventTarget.prototype.addEventListener; t.addEventListener = function (ev, fn, o) { add.call(t, ev, fn, o); if (UI.has(ev) && fn) { regs.push([i, ev, fn, o]); for (const x of wins.values()) add.call(spot(x.w, i), ev, fn, o); } }; });

const all = () => [...wins.values()].filter(x => !x.gone);
/** 지금 일어난 일의 창 (일이 없거나 본 창의 일이면 본 창) */
const evWin = () => { const t = M.event && M.event.target; const d = t && (t.nodeType === 9 ? t : t.ownerDocument); return d && d !== D && all().some(x => x.w.document === d) ? d.defaultView : M; };
const typing = () => { const w = evWin(); if (w !== M) return w.document; if (M.event && M.event.target && M.event.isTrusted) return D; const x = all().find(x => x.w.document.hasFocus()); return x ? x.w.document : D; };

// ── 두 창을 한 화면처럼 (떼어낸 동안만)
const mine = (d, e) => e !== d.documentElement && e !== d.body && !d.head.contains(e);
const listy = a => { a.item = i => a[i] || null; return a; };
const both = name => function (s) { const a = P[name].call(D, s), r = []; for (const x of all()) for (const e of P[name].call(x.w.document, s)) if (mine(x.w.document, e)) r.push(e); return r.length ? listy([...a, ...r]) : a; };
const LINK = {
  querySelector(s) { const e = P.querySelector.call(D, s); if (e) return e; for (const x of all()) for (const e of P.querySelectorAll.call(x.w.document, s)) if (mine(x.w.document, e)) return e; return null; },
  getElementById(s) { const e = P.getElementById.call(D, s); if (e) return e; for (const x of all()) { const e = x.w.document.getElementById(s); if (e && mine(x.w.document, e)) return e; } return null; },
  querySelectorAll: both('querySelectorAll'), getElementsByClassName: both('getElementsByClassName'),
  execCommand(...a) { const d = typing(); return P.execCommand.apply(d, a); }
};
// 화면 자리로 찾기: 떼어낸 창에서 일어난 일의 바로 그 자리를 물을 때만 그 창에서 찾음 (본 창의 자리를 셈해 묻는 것은 본 창)
for (const n of ['elementFromPoint', 'elementsFromPoint']) LINK[n] = (x, y) => { const w = evWin(), e = M.event; return P[n].call(w !== M && Math.abs(e.clientX - x) < 1 && Math.abs(e.clientY - y) < 1 ? w.document : D, x, y); };
const active = Object.getOwnPropertyDescriptor(P, 'activeElement').get, pick = M.getSelection;
function link(on) {
  for (const k in LINK) if (on) D[k] = LINK[k]; else delete D[k];
  if (on) { Object.defineProperty(D, 'activeElement', { configurable: true, get: () => active.call(typing()) }); M.getSelection = () => typing().getSelection(); } else { delete D.activeElement; M.getSelection = pick; }
}
// 새 창에서 태어난 요소는 본 창의 갈래 검사(instanceof)에 걸리지 않음 → 이름으로도 알아봄. 도로 붙인 뒤에도 그 요소들이 남으므로 한 번 켜면 둠
let kin = false;
function family() {
  if (kin) return; kin = true;
  const was = Function.prototype[Symbol.hasInstance];
  for (const n of 'Node Text Element HTMLElement SVGElement HTMLInputElement HTMLSelectElement HTMLTextAreaElement HTMLImageElement HTMLCanvasElement HTMLAnchorElement Range Event UIEvent MouseEvent PointerEvent WheelEvent KeyboardEvent InputEvent DragEvent ClipboardEvent FocusEvent DataTransfer Blob File FileList'.split(' ')) {
    const C = M[n]; if (!C) continue;
    Object.defineProperty(C, Symbol.hasInstance, { configurable: true, value(x) { if (was.call(C, x)) return true; if (this !== C || x === null || typeof x !== 'object') return false; for (let p = Object.getPrototypeOf(x); p; p = Object.getPrototypeOf(p)) { const g = Object.getOwnPropertyDescriptor(p, Symbol.toStringTag); if (g && g.value === n) return true; } return false; } });
  }
}

// ── 꾸밈을 두 창이 같게
const CSS = 'style,link[rel=stylesheet]';
function dress(x) {
  const d = x.w.document, put = () => { const keep = d.getElementById('fcwcss'); d.head.querySelectorAll(CSS).forEach(s => s !== keep && s.remove()); for (const s of P.querySelectorAll.call(D, CSS)) keep.before(d.importNode(s, true)); };
  const attrs = () => { for (const [a, b] of [[D.documentElement, d.documentElement], [D.body, d.body]]) { for (const t of a.attributes) if (b.getAttribute(t.name) !== t.value && t.name !== 'class') b.setAttribute(t.name, t.value); for (const t of [...b.attributes]) if (!a.hasAttribute(t.name) && t.name !== 'class') b.removeAttribute(t.name); const c = a.className.replace(/\bout-\w+ ?/g, '') + (b === d.body ? ' fcw fcw-' + x.id : ''); if (b.className !== c) b.className = c; } };
  const s = d.createElement('style'); s.id = 'fcwcss'; s.textContent = T.css; d.head.append(s); put(); attrs();
  let wait = 0; const later = () => { if (!wait) wait = setTimeout(() => { wait = 0; if (!x.gone) put(); }, 30); };
  const isCss = n => n.nodeType === 1 && n.matches(CSS), watchText = new MutationObserver(later), seen = n => watchText.observe(n, { childList: true, characterData: true, subtree: true });
  P.querySelectorAll.call(D, 'style').forEach(seen);
  const o = new MutationObserver(l => { for (const m of l) { if (m.type === 'attributes') { attrs(); continue; } for (const n of [...m.addedNodes, ...m.removedNodes]) if (isCss(n)) { if (n.isConnected && n.localName === 'style') seen(n); later(); } } });
  o.observe(D.documentElement, { attributes: true }); o.observe(D.head, { childList: true }); o.observe(D.body, { attributes: true, childList: true });
  x.off = () => { o.disconnect(); watchText.disconnect(); clearTimeout(wait); };
}

// ── 창 사이로 끌기: 누른 창이 바깥 자리까지 계속 받으므로, 다른 창 위에 있으면 그 창의 자리로 바꿔 보냄
const cal = new WeakMap(), body = w => w.document.body;
const learn = e => { const w = e.view; if (!w || !e.isTrusted) return; const k = w.outerWidth && Math.abs(w.outerWidth / w.innerWidth - 1) > .12 ? w.outerWidth / w.innerWidth : 1; cal.set(w, { k, x: e.screenX - e.clientX * k - w.screenX, y: e.screenY - e.clientY * k - w.screenY }); };
const base = w => cal.get(w) || { k: 1, x: Math.max(0, (w.outerWidth - w.innerWidth) / 2), y: Math.max(0, w.outerHeight - w.innerHeight) };
const inside = (w, sx, sy) => { const c = base(w), x = (sx - w.screenX - c.x) / c.k, y = (sy - w.screenY - c.y) / c.k; return x >= 0 && y >= 0 && x < w.innerWidth && y < w.innerHeight ? [x, y] : null; };
const ghosts = w => { for (const v of [M, ...all().map(x => x.w)]) if (v !== w) P.querySelectorAll.call(v.document, 'body>.ghost').forEach(g => body(w).append(g)); };
let press = null;
const route = e => {
  if (!e.isTrusted) return;
  if (e.type === 'pointerdown') { learn(e); press = e.view; return; }
  if (!press) { if (e.view === M || !cal.has(e.view)) learn(e); return; }
  const src = e.view, up = e.type !== 'pointermove';
  if (src === press && all().length && T.carry()) {
    const out = e.clientX < 0 || e.clientY < 0 || e.clientX >= src.innerWidth || e.clientY >= src.innerHeight;
    let to = null, at = null; if (out) for (const w of [M, ...all().map(x => x.w)]) if (w !== src && (at = inside(w, e.screenX, e.screenY))) { to = w; break; }
    ghosts(to || src);
    if (to) {
      const o = { bubbles: true, cancelable: true, composed: true, view: to, clientX: at[0], clientY: at[1], screenX: e.screenX, screenY: e.screenY, button: e.button, buttons: e.buttons, pointerId: e.pointerId, pointerType: e.pointerType, isPrimary: e.isPrimary, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey, metaKey: e.metaKey };
      (P.elementFromPoint.call(to.document, at[0], at[1]) || body(to)).dispatchEvent(new to.PointerEvent(e.type, o));
      if (!up) e.stopImmediatePropagation(); // 떼기는 그대로 흘려보내야 누른 창 쪽도 끝난 줄 앎 (끌던 것은 이미 놓였음)
    }
  }
  if (up) press = null;
};
for (const ev of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel']) M.addEventListener(ev, route, true);

// ── 여닫기
const rectOf = w => [w.screenX, w.screenY, w.innerWidth, w.innerHeight].map(Math.round).join();
const rolled = l => { const r = []; for (const e of l) for (const x of [e, ...e.querySelectorAll('*')]) if (x.scrollTop || x.scrollLeft) r.push([x, x.scrollLeft, x.scrollTop]); return () => r.forEach(([x, a, b]) => x.scrollTo({ left: a, top: b, behavior: 'instant' })); };
function open(id, title, sels, rect, note) {
  if (wins.has(id)) { wins.get(id).w.focus(); return true; }
  const l = sels.map(s => P.querySelector.call(D, s)).filter(Boolean); if (!l.length) return false;
  const [x0, y0, ww, hh] = rect, s = M.screen, far = x0 < s.availLeft || y0 < s.availTop || x0 >= s.availLeft + s.availWidth || y0 >= s.availTop + s.availHeight;
  // 다른 모니터에 있던 자리: 브라우저가 허락을 받아야 그리로 보낼 수 있음 (Chrome · Edge). 없으면 이 모니터에 열림
  const ask = far && M.getScreenDetails ? M.getScreenDetails().catch(() => null) : null;
  let w = null; try { w = M.open('', 'fc-' + id, `popup,left=${x0},top=${y0},width=${ww},height=${hh}`); } catch (e) { /* 막힘 */ }
  if (!w || w.closed) return false;
  const d = w.document; d.head.textContent = ''; d.body.textContent = ''; d.title = title; for (const a of [...d.body.attributes]) d.body.removeAttribute(a.name);
  const x = { id, w, gone: false, back: [] }, roll = rolled(l); family();
  wins.set(id, x); dress(x);
  for (const e of l) { const c = D.createComment(''); e.before(c); x.back.push([c, e]); d.body.append(d.adoptNode(e)); }
  if (note) { const n = d.createElement('p'); n.className = 'fcwno'; n.textContent = note; d.body.append(n); }
  link(true); roll();
  for (const [i, ev, fn, o] of regs) spot(w, i).addEventListener(ev, fn, o);
  w.addEventListener('keydown', e => { if (e.key === 'F5' || (e.ctrlKey || e.metaKey) && /^Key[RPW]$/.test(e.code) && e.code !== 'KeyW') e.preventDefault(); }, true);
  // 본 창의 큰 창(확인 · 만들기 창)을 열었으면 본 창을 앞으로
  w.addEventListener('click', () => setTimeout(() => { if (!x.gone && T.cover()) M.focus(); }, 0));
  w.addEventListener('resize', () => { T.sized(); });
  const keep = () => { if (!x.gone && !w.closed) { const r = rectOf(w); if (r !== x.rect) { x.rect = r; T.rect(id, r); } } };
  for (const ev of ['blur', 'resize', 'pointerout']) w.addEventListener(ev, keep);
  w.addEventListener('pagehide', () => { if (x.gone) return; keep(); home(x); T.closed(id); });
  x.tick = setInterval(() => { if (w.closed) { if (!x.gone) { home(x); T.closed(id); } } else keep(); }, 1000);
  if (ask) ask.then(ok => { if (ok && !x.gone) { try { w.moveTo(x0, y0); } catch (e) { /* 못 옮기면 그대로 */ } } });
  w.focus(); return true;
}
/** 요소를 제자리로 */
function home(x) {
  if (x.gone) return; const roll = rolled(x.back.map(b => b[1])); x.gone = true; clearInterval(x.tick); x.off(); wins.delete(x.id);
  for (const [c, e] of x.back) { D.adoptNode(e); c.replaceWith(e); }
  // 떼어낸 창에 떠 있던 작은 창(색 고르기 · 메뉴 · 설명)도 데려옴
  for (const e of [...x.w.document.body.children]) if (!e.matches('.fcwno')) D.body.append(D.adoptNode(e));
  if (!wins.size) link(false); roll();
}
const close = id => { const x = wins.get(id); if (!x) return; if (!x.w.closed) { x.rect = rectOf(x.w); T.rect(id, x.rect); } home(x); try { x.w.close(); } catch (e) { /* 이미 닫힘 */ } };
M.addEventListener('pagehide', () => { for (const id of [...wins.keys()]) close(id); });
return { open, close, here: () => evWin().document, at: () => [M.screenX, M.screenY, M.outerWidth, M.outerHeight, base(M).x, base(M).y] };
