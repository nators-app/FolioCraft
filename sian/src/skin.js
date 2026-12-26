// 스킨 그림 보관 (skin.rs가 부름). 이 브라우저에 담고, 프로그램이 켜져 있으면 이 PC에도 담아 둠(포트가 바뀌거나 브라우저를 비워도 남게)
// 인자: op put·get·bytes·sweep, id, x
const db = () => new Promise((ok, no) => { const r = indexedDB.open('pas-skin', 1); r.onupgradeneeded = () => r.result.createObjectStore('img'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
const run = async (mode, f) => { const d = await db(); try { return await new Promise((ok, no) => { const t = d.transaction('img', mode), r = f(t.objectStore('img')); t.oncomplete = () => ok(r && r.result); t.onerror = t.onabort = () => no(t.error); }); } finally { d.close(); } };
const pc = async o => { const t = window.__pasToken; if (!t) return null; try { const r = await fetch('/api/skin?id=' + id, { ...o, headers: { 'x-pas-token': t } }); return r.ok || r.status === 413 ? r : null; } catch (e) { return null; } };
/** 그림 하나를 재기: 어두운 바탕 위의 가장 밝은 곳, 밝은 바탕 위의 가장 어두운 곳 (글자에 가장 나쁜 밝기). 공식 스킨은 눈으로 본 것이라 양 끝 2%를 빼고, 남의 스킨은 3px 조각까지 봄 */
const BASE = [42, 240];
const lum = (i, W, H, g, own) => { const k = Math.max(own ? 8 : 3, Math.sqrt(W * H / 4e6)), w = Math.max(1, Math.round(W / k)), h = Math.max(1, Math.round(H / k)), c = new OffscreenCanvas(w, h).getContext('2d', { willReadFrequently: true }); c.fillStyle = `rgb(${g},${g},${g})`; c.fillRect(0, 0, w, h); c.imageSmoothingQuality = 'high'; c.drawImage(i, 0, 0, w, h); const d = c.getImageData(0, 0, w, h).data, l = new Float32Array(w * h); for (let n = 0, m = 0; n < d.length; n += 4) l[m++] = d[n] * .2126 + d[n + 1] * .7152 + d[n + 2] * .0722; return l; };
const ends = (l, hi, own) => { if (own) return l.slice().sort()[Math.floor((l.length - 1) * (hi ? .98 : .02))]; let v = l[0]; for (const x of l) if (hi ? x > v : x < v) v = x; return v; };
const moves = async b => b.type === 'image/gif' || b.type === 'image/webp' && new TextDecoder('latin1').decode(await b.slice(0, 64).arrayBuffer()).includes('ANIM');
const first = async b => { const i = await createImageBitmap(b), c = new OffscreenCanvas(i.width, i.height); c.getContext('2d').drawImage(i, 0, 0); i.close(); return c.convertToBlob({ type: 'image/webp', quality: .9 }); };
/** 움직이는 그림의 모든 장면을 잼. 너무 길거나, 넓은 곳이 빠르게 깜빡이면 null */
const scenes = async (b, W, H, r) => {
  if (!window.ImageDecoder) return null;
  const d = new ImageDecoder({ data: await b.arrayBuffer(), type: b.type });
  try {
    await d.tracks.ready; const n = d.tracks.selectedTrack.frameCount; if (n > 240 || n * W * H > 1.2e8) return null;
    let was = null, one = null, sum = 0, len = 0;
    for (let k = 0; k <= n; k++) {
      let l = one; if (k < n) { const f = (await d.decode({ frameIndex: k })).image; l = lum(f, W, H, BASE[0]); r = [Math.max(r[0], ends(l, true)), Math.min(r[1], ends(lum(f, W, H, BASE[1]), false))]; len = (f.duration || 1e5) / 1000; f.close(); one = one || l; }
      if (was) { let c = 0; for (let m = 0; m < l.length; m++) if (Math.abs(l[m] - was[m]) > 25) c++; if (c > l.length * .1) { if (len < 334) sum++; } }
      was = l;
    }
    return sum > 2 ? null : r;
  } finally { d.close(); }
};
/** PC에 아직 못 담은 것이 있음. '2:이름,이름' = 이제 담을 것, '1' = 자리(50MB)가 찼음(쓰는 것을 모두 다시 봄), '1:…' = 찬 뒤에 새 그림이 생김. 담는 사이에 달라졌으면 지우지 않음 */
const OVER = 'pas-skin-over', left = () => { try { return localStorage.getItem(OVER) || ''; } catch (e) { return ''; } }, mark = v => { try { v ? localStorage.setItem(OVER, v) : localStorage.removeItem(OVER); } catch (e) { } };
/** 막 담은 그림은 아직 설정에 안 적혔을 수 있어 1분 동안 비우지 않음 */
const FRESH = window.__pasSkinNew = window.__pasSkinNew || {};
return (async () => {
  if (op === 'put') { // x = {b: 바이트, t: 종류, own: 공식 스킨} → [가로, 세로, 가장 밝은 곳, 가장 어두운 곳, 첫 장면만 남겼는지] (그림으로 열리지 않으면 실패). PC에는 sweep이 뒤에서 담음 — 페이지 그림을 받느라 연결이 다 차 있으면 몇 초씩 밀리므로 여기서 기다리지 않음
    let b = new Blob([x.b], { type: x.t }), cut = 0; const i = await createImageBitmap(b), W = i.width, H = i.height; let r = BASE.map((g, k) => ends(lum(i, W, H, g, x.own), !k, x.own)); i.close();
    if (!x.own && await moves(b)) { const s = await scenes(b, W, H, r).catch(() => null); if (s) r = s; else { b = await first(b); cut = 1; } }
    FRESH[id] = Date.now(); await run('readwrite', o => o.put(b, id)); if (window.__pasToken) { const v = left(); mark(v[0] === '1' ? '1:' + Date.now() + Math.random() : (v ? v + ',' : '2:') + id); } return [W, H, ...r.map(Math.round), cut];
  }
  const load = async () => { const b = await run('readonly', o => o.get(id)).catch(() => null); if (b) return b; const r = await pc({}); return r && new Blob([await r.arrayBuffer()], { type: r.headers.get('content-type') }); };
  if (op === 'get') { const b = await load(); if (!b) return null; const s = await moves(b) ? await first(b).catch(() => null) : null; return [URL.createObjectURL(b), s ? URL.createObjectURL(s) : null]; } // 움직이는 그림이면 멈춘 그림도
  if (op === 'bytes') { const b = await load(); return b ? new Uint8Array(await b.arrayBuffer()) : null; }
  if (op === 'sweep') { // x = 쓰는 이름들 → 이번에 PC의 자리가 찬 것을 알게 됐으면 1. PC에 담은 것은 자리가 모자랄 때 본체가 안 쓰는 것만 비움
    const k = await run('readonly', o => o.getAllKeys()), del = k.filter(n => !x.includes(n) && !(Date.now() - FRESH[n] < 6e4));
    if (del.length) await run('readwrite', o => { del.forEach(n => o.delete(n)); });
    const was = left(); if (!was || !window.__pasToken) return 0;
    if (was[0] === '1') await new Promise(r => setTimeout(r, 3000)); // 뺀 스킨이 PC의 설정에 적힌 뒤에
    let full = false, miss = false; const what = was[0] === '1' ? null : was.slice(2).split(',');
    for (const n of k) if (x.includes(n) && (!what || what.includes(n))) { const b = await run('readonly', o => o.get(n)); id = n; const r = b && await pc({ method: 'POST', body: b }); if (b && !r) miss = true; if (r && r.status === 413) { full = true; break; } }
    if (left() === was) mark(full ? '1' : miss ? was : '');
    return full && was !== '1' ? 1 : 0;
  }
})();
