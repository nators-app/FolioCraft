// v2.6.20 브라우저 보관 자리 고르기 (keep.rs가 부름). 인자: K 이번 화면의 보관 이름 · B 바탕 지문 · N 문서 이름 · PR 인쇄 창인가
// 자리마다 「:지문」 = {b 바탕 지문, n 문서 이름, t 마지막으로 담은 때, u 저장하지 않은 작업이 있나, s 통합정보를 고쳤나, d 버리기로 함, v 마지막으로 연 화면}
// 창마다 자기 자리에 자물쇠를 걸어 두므로, 다른 창이 쓰는 보관은 건드리지 않음
const run = (async () => {
  const L = localStorage, S = sessionStorage, P = 'pas-sian-rs:', LK = 'pas-keep:', MY = 'pas-keep', DAY = 864e5, now = Date.now();
  const SUB = [':도형', ':기록', ':내보냄', ':설정', ':판번호', ':만든때', ':지문', ':못담음', ':설정처음', ':저장본', ':연때', ':연맞춤', ':연것', ':연설정'];
  const locks = navigator.locks;
  const meta = n => { try { return JSON.parse(L.getItem(n + ':지문')) || {}; } catch (e) { return {}; } };
  const has = n => L.getItem(n) !== null || L.getItem(n + ':설정') !== null;
  const drop = n => { L.removeItem(n); for (const s of SUB) L.removeItem(n + s); };
  const names = () => { const o = new Set(); for (let i = 0; i < L.length; i++) { let k = L.key(i); if (!k.startsWith(P)) continue; for (const s of SUB) if (k.endsWith(s)) { k = k.slice(0, -s.length); break; } o.add(k); } return [...o]; };
  const my = S.getItem(MY);
  if (PR) { // 인쇄 창은 연 창의 보관을 읽기만 함
    let k = null; try { k = window.opener && window.opener.__pasKeep; } catch (e) {}
    return { key: k || (my && meta(my).b === B ? my : K), how: '' };
  }
  const grab = async (n, tries) => {
    if (!locks) return true;
    for (let i = 0; ; i++) {
      const ok = await new Promise((yes, no) => { locks.request(LK + n, { ifAvailable: true }, l => { yes(!!l); return l ? new Promise(() => {}) : undefined; }).catch(no); });
      if (ok || i >= (tries || 0)) return ok;
      await new Promise(r => setTimeout(r, 150)); // 새로고침 바로 뒤에는 앞 화면의 자물쇠가 늦게 풀림
    }
  };
  const newest = a => a.sort((x, y) => (meta(y).t || 0) - (meta(x).t || 0));
  let key = null, how = '';
  // 0) 「새로 만들기」로 막 만든 문서: 빈 문서끼리는 바탕 지문이 같으므로, 앞의 빈 문서에 하던 작업을 이어 쓰지 않고 늘 새 자리
  let fresh = S.getItem('pas-fresh'); S.removeItem('pas-fresh');
  // 「열기」로 지금 문서를 다시 고름: 하던 작업(방금 자동 저장에 남김)이 아니라 저장본이 나오게
  const again = S.getItem('pas-reopen'); S.removeItem('pas-reopen');
  if (again && my && meta(my).b === B) { fresh = '1'; try { L.setItem(my + ':지문', JSON.stringify({ ...meta(my), d: 1 })); L.setItem('pas-resume-skip', String(now)); } catch (e) {} }
  // 1) 이 창이 쓰던 자리 (새로고침 · 본체를 다시 켬)
  if (!fresh && my && meta(my).b === B && !meta(my).d && await grab(my, 8)) { key = my; if (meta(my).v !== K && has(my)) how = '이어'; }
  const held = async () => new Set(locks ? (await locks.query()).held.map(l => l.name) : []);
  let h = await held();
  if (!key && my) for (let i = 0; i < 8 && h.has(LK + my); i++) { await new Promise(r => setTimeout(r, 150)); h = await held(); } // 다른 문서로 바뀐 창: 앞 화면의 자물쇠가 풀리기를 기다림
  const live = n => h.has(LK + n);
  const twin = key || fresh ? [] : newest(names().filter(n => live(n) && meta(n).b === B));
  // 2) 같은 문서가 다른 창에 열려 있음 → 그 창의 지금 작업을 베껴 따로 보관
  if (twin.length) {
    key = K + ':창' + now.toString(36) + Math.random().toString(36).slice(2, 5); how = '둘째';
    await grab(key);
    try { for (const s of ['', ...SUB]) { const v = L.getItem(twin[0] + s); if (v !== null && s !== ':지문') L.setItem(key + s, v); } } catch (e) { drop(key); how = '둘째새'; }
  }
  // 3) 이 화면의 자리, 4) 같은 문서에서 저장하지 못하고 끝난 작업
  if (!key && !fresh && has(K) && !meta(K).d && await grab(K)) key = K;
  if (!key && !fresh) for (const n of newest(names().filter(n => n !== K && !live(n) && has(n) && meta(n).b === B && meta(n).u && !meta(n).d))) if (await grab(n)) { key = n; how = '이어'; break; }
  if (!key) { key = has(K) || !(await grab(K)) ? K + ':새' + now.toString(36) : K; if (key !== K) await grab(key); }
  const m = meta(key);
  try { L.setItem(key + ':지문', JSON.stringify({ b: B, n: N, t: m.t || now, u: m.u || 0, s: m.s || 0, v: K })); S.setItem(MY, key); } catch (e) {}
  window.__pasKeep = key;
  // 5) 남은 자리 정리: 저장한 것은 치우고, 저장하지 않은 것은 14일 · 5개까지 둠 (다른 창이 쓰는 것은 그대로)
  // 방금 「자동 저장만 하고 계속」이라고 답하고 떠난 문서는 이번 한 번만 다시 묻지 않음 (답한 뒤에 더 고쳤으면 물음)
  let asked = {}; try { asked = JSON.parse(S.getItem('pas-asked')) || {}; } catch (e) {} S.removeItem('pas-asked');
  const told = n => n === asked.k && (meta(n).t || 0) <= asked.t + 2000;
  let kept = 0, left = null, done = 0;
  for (const n of newest(names().filter(n => n !== key && !live(n)))) {
    const x = meta(n), age = now - (x.t || 0);
    if (!x.b) { // 옛 버전이 남긴 것 (바탕을 알 수 없음)
      if (x.t) { if (age > DAY) drop(n); } else try { L.setItem(n + ':지문', JSON.stringify({ t: now })); } catch (e) { drop(n); }
      continue;
    }
    if (!has(n) || (x.u ? age > 14 * DAY || kept >= 5 : locks || age > DAY)) { drop(n); continue; }
    if (!x.u) continue;
    kept++;
    if (told(n)) { done = asked.t; continue; }
    if (!left && !x.d && (fresh || x.b !== B) && x.n) left = { key: n, n: x.n, t: x.t };
  }
  return { key, how, left, done };
})().catch(e => { console.warn(e); return null; });
return Promise.race([run, new Promise(r => setTimeout(() => r(null), 5000))]).then(r => r || (window.__pasKeep = K, { key: K, how: '' }));
