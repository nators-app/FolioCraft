// v2.6.20 화면이 멈추면 알리고 이어서 열기 (crash.rs가 부름). 멈춘 뒤에는 안쪽을 믿을 수 없어 알림은 안쪽을 부르지 않고 여기서만 그림
// 인자: T 문구 묶음 · alive 안쪽이 살아 있는지 보는 함수
let dead = false, box = null;
const block = e => {
  if (!dead) return;
  if (box && box.contains(e.target) && !(e.ctrlKey && /^[szy]$/i.test(e.key || ''))) { if (e.type.startsWith('key')) e.stopImmediatePropagation(); return; }
  if (e.type === 'keydown' && (e.key === 'F5' || e.key === 'F12' || (e.ctrlKey && /^r$/i.test(e.key)))) { e.stopImmediatePropagation(); return; }
  e.preventDefault(); e.stopImmediatePropagation();
};
for (const t of ['keydown', 'keyup', 'keypress', 'beforeinput', 'pointerdown', 'pointermove', 'pointerup', 'mousedown', 'mouseup', 'click', 'dblclick', 'contextmenu', 'dragstart', 'drop', 'paste', 'cut']) window.addEventListener(t, block, { capture: true, passive: false });
const reload = drop => {
  const k = window.__pasKeep;
  if (drop && k) try { const m = JSON.parse(localStorage.getItem(k + ':지문')) || {}; m.d = 1; localStorage.setItem(k + ':지문', JSON.stringify(m)); } catch (e) {}
  window.__pasLeave = true; location.reload();
};
window.__pasCrash = why => {
  if (dead) return;
  dead = true;
  let again = false;
  try { again = Date.now() - (+sessionStorage.getItem('pas-crash') || 0) < 60000; sessionStorage.setItem('pas-crash', Date.now()); } catch (e) {}
  const a = document.activeElement;
  const typed = !a ? '' : a.isContentEditable ? a.innerText : a.tagName === 'TEXTAREA' ? a.value : '';
  const el = (t, css, text) => { const x = document.createElement(t); x.style.cssText = css; if (text) x.textContent = text; return x; };
  box = el('div', 'position:fixed;inset:0;z-index:2147483647;background:rgba(20,28,31,.6);display:flex;align-items:center;justify-content:center;font:15px/1.6 sans-serif');
  box.id = 'pasCrash'; box.setAttribute('role', 'alertdialog');
  const w = el('div', 'background:#fff;color:#1B272B;border-radius:12px;padding:24px 28px;max-width:520px;box-shadow:0 12px 40px rgba(0,0,0,.4)');
  w.append(el('div', 'font-size:18px;font-weight:700;margin-bottom:8px', T.title), el('div', '', T.body));
  if (typed.trim()) { const x = el('textarea', 'width:100%;height:90px;margin-top:6px;font:inherit;box-sizing:border-box'); x.value = typed; x.readOnly = true; w.append(el('div', 'margin-top:12px', T.typed), x); }
  const row = el('div', 'margin-top:16px;display:flex;gap:8px;flex-wrap:wrap'), b = 'font:inherit;padding:7px 16px;border-radius:8px;cursor:pointer;';
  const go = el('button', b + 'border:0;background:#E0A23A;color:#1B272B;font-weight:700', T.go);
  go.onclick = () => reload(false); row.append(go);
  if (again || !window.__sianReady) { // 이어서 열자마자 또 멈추면 빠져나갈 길
    w.append(el('div', 'margin-top:12px', T.again));
    const s = el('button', b + 'border:1px solid #9aa7aa;background:#fff;color:#1B272B', T.saved);
    s.onclick = () => reload(true); row.append(s);
  }
  if (window.__pasReport) { const r = el('button', b + 'border:1px solid #9aa7aa;background:#fff;color:#1B272B', '문제 알리기'); r.onclick = () => window.__pasReport(); row.append(r); }
  w.append(row); box.append(w); document.body.append(box); go.focus();
  try { // 까닭 한 줄씩
    const l = JSON.parse(localStorage.getItem('pas-crash-log') || '[]');
    l.push(new Date().toLocaleString('ko') + ' ' + String(why).slice(0, 300)); while (l.length > 20) l.shift();
    localStorage.setItem('pas-crash-log', JSON.stringify(l));
    if (window.__pasToken) fetch('/api/write?path=' + encodeURIComponent('자동저장/멈춤기록.txt'), { method: 'POST', headers: { 'x-pas-token': window.__pasToken }, body: l.join('\n') + '\n' }).catch(() => {});
  } catch (e) {}
};
// 브라우저 쪽 오류가 안쪽을 지나가며 잠근 것도 잡음
const look = e => { if (dead) return; const why = (e.error || e.reason || e.message || '') + ''; setTimeout(() => { let ok = false; try { ok = alive(); } catch (x) {} if (!ok) window.__pasCrash(why); }, 0); };
window.addEventListener('error', look); window.addEventListener('unhandledrejection', look);
