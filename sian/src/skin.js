// 스킨 그림을 이 브라우저에 담아 둠 (skin.rs가 부름). 인자: op put·get·bytes·sweep, id, x
const db = () => new Promise((ok, no) => { const r = indexedDB.open('pas-skin', 1); r.onupgradeneeded = () => r.result.createObjectStore('img'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
const run = async (mode, f) => { const d = await db(); try { return await new Promise((ok, no) => { const t = d.transaction('img', mode), r = f(t.objectStore('img')); t.oncomplete = () => ok(r && r.result); t.onerror = t.onabort = () => no(t.error); }); } finally { d.close(); } };
return (async () => {
  if (op === 'put') { // x = {b: 바이트, t: 종류} → [가로, 세로] (그림으로 열리지 않으면 실패)
    const b = new Blob([x.b], { type: x.t }), i = await createImageBitmap(b), s = [i.width, i.height]; i.close();
    await run('readwrite', o => o.put(b, id)); return s;
  }
  if (op === 'get') { const b = await run('readonly', o => o.get(id)); return b ? URL.createObjectURL(b) : null; }
  if (op === 'bytes') { const b = await run('readonly', o => o.get(id)); return b ? new Uint8Array(await b.arrayBuffer()) : null; }
  if (op === 'sweep') { // x = 쓰는 이름들
    const k = await run('readonly', o => o.getAllKeys()), del = k.filter(n => !x.includes(n));
    if (del.length) await run('readwrite', o => { del.forEach(n => o.delete(n)); });
  }
})();
