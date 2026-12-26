// 시작 화면과 새 문서 창 — 편집 화면(opens.rs)과 문서가 없을 때의 첫 화면(src/firstpage.html)이 같은 것을 씀
// 받는 것 O = {sizes: paper::starts(), srv: 본체가 있나, doc: 지금 문서 이름(없으면 돌아갈 곳이 없는 첫 화면), run(무엇, 값)}
//   run: 'new'(만들 값 글) · 'open' · 'recent'(파일 이름)
// 돌려줌 {home(), fresh(), hide(), say(글), busy(켬)}
var D = document, K = ['hdrTop', 'mb', 'ml', 'mr', 'gut', 'rgut'], ALL = ['w', 'h'].concat(K);
var el = function (t, c, x) { var e = D.createElement(t); if (c) e.className = c; if (x != null) e.textContent = x; return e };
var get = function (k) { try { return localStorage.getItem(k) } catch (e) { return null } }, put = function (k, v) { try { localStorage.setItem(k, v) } catch (e) { } };
var num = function (x) { return typeof x === 'number' && isFinite(x) }, mm = function (x) { return String(Math.round(x * 100) / 100) };
var S = Array.isArray(O.sizes) ? O.sizes : [], home, dlg, tab = '', v = {}, pick = '', busy = false, back = null;
// 이 PC에 남기는 것: 최근에 만든 값 8개 · 저장한 규격
var good = function (p) { return p && typeof p === 'object' && ALL.every(function (k) { return num(p[k]) && p[k] >= 0 && p[k] <= 2000 }) && p.w >= 50 && p.h >= 50 };
var kept = function () { var o = {}; try { o = JSON.parse(get('pas-newdoc') || '{}') || {} } catch (e) { } var f = function (l) { return (Array.isArray(l) ? l : []).filter(good) }; return { recent: f(o.recent).slice(0, 8), saved: f(o.saved).slice(0, 40) } };
var keep = function (o) { put('pas-newdoc', JSON.stringify(o)) };
var only = function (p) { var o = {}; ALL.forEach(function (k) { o[k] = p[k] }); return o };
var same = function (a, b) { return ALL.every(function (k) { return Math.abs(a[k] - b[k]) < .01 }) };
var sizeName = function (w, h) { var a = Math.min(w, h), b = Math.max(w, h), s = S.find(function (s) { return Math.abs(s.a - a) < .3 && Math.abs(s.b - b) < .3 }); return s ? s.n : '' };
var way = function (w, h) { return Math.abs(w - h) < .01 ? '' : w > h ? ' 가로' : ' 세로' };
var title = function (p) { var n = sizeName(p.w, p.h); return (n || '직접 정한 크기') + (n ? way(p.w, p.h) : '') };
var of = function (s, wide) { var o = only(s); o.w = wide ? s.b : s.a; o.h = wide ? s.a : s.b; return o };
// 종이 그림: 실제 비율로, 큰 용지는 조금 더 크게
var NS = 'http://www.w3.org/2000/svg';
var paper = function (p, H, W, o) {
  o = o || {}; var box = el('div', 'stpv'), s = D.createElementNS(NS, 'svg'), k = Math.min(W / p.w, H / p.h) * (o.full ? 1 : Math.min(1, .62 + Math.max(p.w, p.h) / 1600));
  s.setAttribute('viewBox', '0 0 ' + p.w + ' ' + p.h); s.setAttribute('width', p.w * k); s.setAttribute('height', p.h * k); s.setAttribute('aria-hidden', 'true');
  var r = function (c, x, y, w, h) { if (!(w > 0 && h > 0)) return; var e = D.createElementNS(NS, 'rect'); e.setAttribute('class', c); e.setAttribute('x', x); e.setAttribute('y', y); e.setAttribute('width', w); e.setAttribute('height', h); s.appendChild(e) };
  r('pp', 0, 0, p.w, p.h);
  if (o.grid) { var cw = (p.w - p.ml - p.mr - 11 * p.gut) / 12; if (cw > 0) for (var i = 0; i < 12; i++) r('co', p.ml + i * (cw + p.gut), p.hdrTop, cw, p.h - p.hdrTop - p.mb) }
  if (num(p.ml)) r('mg', p.ml, p.hdrTop, p.w - p.ml - p.mr, p.h - p.hdrTop - p.mb);
  (p.box || []).forEach(function (b) { var x = Math.max(0, b[0]), y = Math.max(0, b[1]); r('bx', x, y, Math.min(p.w, b[0] + b[2]) - x, Math.min(p.h, b[1] + b[3]) - y) });
  box.appendChild(s); return box
};
var card = function (p, name, sub, f, tip) {
  var c = el('div', 'stc'), b = el('button'); b.type = 'button'; b.appendChild(paper(p, 84, 112)); b.appendChild(el('b', '', name)); b.appendChild(el('small', '', sub)); if (tip) b.title = tip;
  b.addEventListener('click', f); c.appendChild(b); return c
};
var size = function (p) { return mm(p.w) + ' × ' + mm(p.h) + 'mm' };
var when = function (t) {
  var d = new Date(t), n = new Date(), day = function (x) { return new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime() }, k = Math.round((day(n) - day(d)) / 864e5), h = ('0' + d.getHours()).slice(-2) + ':' + ('0' + d.getMinutes()).slice(-2);
  return k === 0 ? '오늘 ' + h : k === 1 ? '어제 ' + h : (d.getFullYear() === n.getFullYear() ? '' : d.getFullYear() + '년 ') + (d.getMonth() + 1) + '월 ' + d.getDate() + '일'
};
var say = function (t, ok) { [dlg && !dlg.hidden ? dlg : home].forEach(function (x) { var s = x && x.querySelector('.stsay'); if (s) { s.textContent = t || ''; s.classList.toggle('ok', !!ok) } }) };
var lock = function (on) { busy = on; [home, dlg].forEach(function (x) { if (x) x.querySelectorAll('button').forEach(function (b) { b.disabled = on }) }) };
var run = function (a, x) { if (!busy) O.run(a, x) };

// 보이기 · 감추기 (on = 명령어 창과 단축키가 「창이 떠 있음」을 아는 표)
var open = function (x, on) { x.hidden = !on; x.classList.toggle('on', on) };

// ───── 시작 화면 ─────
var MARK = '<svg viewBox="0 0 256 256" aria-hidden="true"><rect width="256" height="256" rx="52" fill="#2A7F8C"/><rect x="52" y="44" width="152" height="56" rx="11" fill="#fff"/><rect x="52" y="116" width="56" height="96" rx="11" fill="#fff"/><rect x="124" y="116" width="64" height="52" rx="11" fill="#F2B33D"/></svg>';
var button = function (t, f, c) { var b = el('button', 'bt' + (c || ''), t); b.type = 'button'; b.addEventListener('click', f); return b };
var hideHome = function () { if (home) open(home, false) };
var drawHome = function () {
  if (!home) { home = el('div'); home.id = 'stHome'; home.setAttribute('role', 'dialog'); home.setAttribute('aria-label', '시작 화면'); D.body.appendChild(home) }
  home.textContent = ''; var w = el('div', 'in'), h = el('div', 'hd'), t = el('div'); home.appendChild(w);
  h.innerHTML = MARK; t.appendChild(el('h1', '', 'FolioCraft')); t.appendChild(el('p', '', O.doc ? '하던 문서를 이어서 하거나, 새 문서로 시작합니다' : '아직 문서가 없습니다. 새 문서를 만들거나 가지고 있는 문서를 열어 주세요')); h.appendChild(t); w.appendChild(h);
  var g = el('div', 'go'); if (O.doc) { var c = button('이어서 작업하기', hideHome, ' pri'); c.title = O.doc; g.appendChild(c) }
  g.appendChild(button('새 문서', function () { fresh() }, O.doc ? '' : ' pri')); g.appendChild(button('열기', function () { run('open') }));
  w.appendChild(g); var sy = el('p', 'stsay'); sy.setAttribute('role', 'status'); w.appendChild(sy);
  if (O.srv && O.doc) {
    w.appendChild(el('h2', '', '최근 문서')); var rl = el('div', 'stcs'), no = el('p', 'stno', '저장한 문서를 찾는 중입니다'); rl.id = 'stRecent'; w.appendChild(no); w.appendChild(rl);
    fetch('/api/recent', { headers: { 'X-PAS-Token': window.__pasToken || '' } }).then(function (r) { if (!r.ok) throw 0; return r.json() }).then(function (l) {
      if (!l.length) { no.textContent = '저장한 문서가 아직 없습니다. 저장하면 여기에 보입니다'; return }
      no.remove(); l.slice(0, 10).forEach(function (d) {
        rl.appendChild(card(num(d.w) && d.w > 0 && d.h > 0 ? { w: d.w, h: d.h, box: d.box } : { w: 420, h: 297 }, d.title, when(d.t) + (d.pages ? ' · ' + d.pages + '페이지' : ''), function () { run('recent', d.name) }, d.name + (d.n > 1 ? '\n저장본 ' + d.n + '개 가운데 가장 새것' : '')))
      })
    }).catch(function () { no.textContent = '최근 문서를 읽지 못했습니다. 「열기」에서 파일을 골라 주세요' })
  }
  w.appendChild(el('h2', '', '크기를 골라 새 문서')); var sl = el('div', 'stcs'); w.appendChild(sl);
  [['A4', 0], ['A4', 1], ['A3', 0], ['A3', 1], ['A2', 1], ['A1', 0], ['화면 16:9', 1], ['정사각', 0]].forEach(function (x) { var s = S.find(function (s) { return s.n === x[0] }); if (!s) return; var p = of(s, x[1]); sl.appendChild(card(p, title(p), size(p), function () { fresh(p) })) });
  if (O.doc && O.srv) {
    var f = el('div', 'ft'), l = el('label'), i = el('input'); i.type = 'checkbox'; i.checked = get('pas-home') !== '0'; i.addEventListener('change', function () { put('pas-home', i.checked ? '1' : '0') });
    l.appendChild(i); l.appendChild(D.createTextNode('PAS를 켤 때 이 화면부터 보기')); f.appendChild(l); w.appendChild(f)
  }
};
var showHome = function () { drawHome(); open(home, true); home.scrollTop = 0; var b = home.querySelector('.pri'); if (b) b.focus() };

// ───── 새 문서 창 ─────
var F = function (k) { return dlg.querySelector('[data-f="' + k + '"]') };
var read = function () { var o = {}, bad = []; ALL.concat('n').forEach(function (k) { var i = F(k), x = i.value.trim() === '' ? NaN : Number(i.value); var no = !(isFinite(x) && x >= 0) || (k === 'n' && !(x >= 1 && x <= 300 && x % 1 === 0)) || ((k === 'w' || k === 'h') && !(x >= 50 && x <= 2000)); i.classList.toggle('bad', no); if (no) bad.push(k); else o[k] = x }); return { v: o, bad: bad } };
var WHY = function (b) { return b.indexOf('w') >= 0 || b.indexOf('h') >= 0 ? '너비와 높이는 50~2000mm 사이로 적어 주세요' : b.indexOf('n') >= 0 ? '페이지 수는 1~300 사이로 적어 주세요' : '여백과 간격에 0 이상의 숫자를 적어 주세요' };
// 칸이 들어갈 자리 (본체의 paper::check 와 같은 기준. 마지막 판단은 만들 때 본체가 함)
var room = function (p) { return (p.w - p.ml - p.mr - 11 * p.gut) / 12 < 2 ? '왼쪽 · 오른쪽 여백이나 칸 간격이 커서 칸이 들어갈 너비가 없습니다' : p.h - p.hdrTop - p.mb < 23 * p.rgut + 24 ? '위 · 아래 여백이나 칸 간격이 커서 칸이 들어갈 높이가 없습니다' : '' };
var live = function () {
  var r = read(), er = r.bad.length ? WHY(r.bad) : room(r.v), pv = dlg.querySelector('.r .stpv'); say(er);
  dlg.querySelector('.ndgo').disabled = busy || !!er;
  if (!r.bad.length) { v = r.v; pv.replaceWith(paper(v, 96, 236, { full: 1, grid: 1 })); dlg.querySelector('.ndsz').textContent = title(v) }
  if (num(r.v.w) && num(r.v.h)) dlg.querySelectorAll('[data-way]').forEach(function (b) { var on = (b.dataset.way === 'wide') === (r.v.w >= r.v.h); b.classList.toggle('on', on); b.setAttribute('aria-pressed', on) });
  mark()
};
var fill = function (p) { ALL.forEach(function (k) { F(k).value = mm(p[k]) }); if (num(p.n)) F('n').value = p.n; F('eq').checked = p.hdrTop === p.mb && p.mb === p.ml && p.ml === p.mr; live() };
var mark = function () { dlg.querySelectorAll('.l .stc').forEach(function (c) { var on = !!c.__p && same(c.__p, v); c.firstChild.classList.toggle('on', on); c.firstChild.setAttribute('aria-pressed', on) }) };
var wide = function () { return !(num(v.w) && num(v.h)) || v.w >= v.h };
var TABS = [['recent', '최근'], ['saved', '저장한 규격'], ['print', '인쇄'], ['screen', '화면']];
var show = function (t) {
  tab = t; dlg.querySelectorAll('[role=tab]').forEach(function (b) { var on = b.dataset.t === t; b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1 });
  var l = dlg.querySelector('.l'), o = kept(), g = el('div', 'stcs'), W = wide(); l.textContent = ''; l.scrollTop = 0;
  var add = function (p, name, sub) { var c = card(p, name, sub, function () { fill(p); say('') }); c.__p = p; c.firstChild.addEventListener('dblclick', make); g.appendChild(c); return c };
  if (t === 'recent' || t === 'saved') {
    o[t].forEach(function (p, i) {
      var c = add(p, p.name ? String(p.name) : title(p), size(p) + (t === 'recent' && p.n > 1 ? ' · ' + p.n + '페이지' : ''));
      if (t === 'saved') { var x = el('button', 'rm', '빼기'); x.type = 'button'; x.title = '이 규격을 목록에서 뺍니다. 문서는 그대로입니다'; x.addEventListener('click', function () { o.saved.splice(i, 1); keep(o); show('saved') }); c.appendChild(x) }
    });
    if (!o[t].length) l.appendChild(el('p', 'stno', t === 'saved' ? '자주 쓰는 크기와 여백을 정한 뒤 「규격으로 저장」을 누르면 여기에 모입니다' : '새 문서를 만들면 그 크기와 여백이 여기에 남습니다'))
  } else S.filter(function (s) { return s.k === t }).forEach(function (s) { var p = of(s, W); add(p, title(p), size(p)) });
  l.appendChild(g); mark()
};
var make = function () {
  if (busy) return; var r = read(), er = r.bad.length ? WHY(r.bad) : room(r.v); if (er) { say(er); return }
  var o = kept(), p = only(r.v); p.n = r.v.n; o.recent = [p].concat(o.recent.filter(function (x) { return !same(x, p) })).slice(0, 8); keep(o);
  var s = only(r.v); s['쪽수'] = r.v.n; s['이름'] = F('name').value.trim(); run('new', JSON.stringify(s))
};
var hideNew = function () { if (!dlg || dlg.hidden) return; open(dlg, false); if (back && back.isConnected) back.focus(); back = null };
var build = function () {
  dlg = el('div'); dlg.id = 'ndDlg'; dlg.hidden = true;
  var f = function (k, n, u) { return '<label class="f"><span>' + n + '</span><input type="number" data-f="' + k + '" min="0" step="0.5" inputmode="decimal">' + (u === '' ? '' : '<i>mm</i>') + '</label>' };
  dlg.innerHTML = '<div class="w" role="dialog" aria-modal="true" aria-label="새 문서"><div class="t"><b>새 문서</b><div role="tablist" aria-label="규격 갈래">' + TABS.map(function (t) { return '<button type="button" role="tab" data-t="' + t[0] + '">' + t[1] + '</button>' }).join('') + '</div></div>'
    + '<div class="m"><div class="l"></div><div class="r"><div class="stpv"></div><h4>이름</h4><input type="text" data-f="name" maxlength="60" placeholder="새 문서" aria-label="문서 이름">'
    + '<h4>크기 <span class="ndsz" style="font-weight:400;color:var(--t2);margin-left:4px"></span></h4><div class="g">' + f('w', '너비') + f('h', '높이') + '<div class="sg" role="group" aria-label="방향"><button type="button" data-way="wide">가로</button><button type="button" data-way="tall">세로</button></div><label class="f"><span>페이지</span><input type="number" data-f="n" min="1" max="300" step="1" value="1"><i>장</i></label></div>'
    + '<h4>여백</h4><div class="g">' + f('hdrTop', '위') + f('mb', '아래') + f('ml', '왼쪽') + f('mr', '오른쪽') + '</div><label class="ck"><input type="checkbox" data-f="eq">네 여백 모두 같게</label>'
    + '<h4>칸 간격</h4><div class="g">' + f('gut', '가로') + f('rgut', '세로') + '</div></div></div>'
    + '<div class="b"><button type="button" class="bt ndsave" title="지금 크기와 여백을 「저장한 규격」에 남깁니다">규격으로 저장</button><p class="stsay" role="status"></p><span class="sp"></span><button type="button" class="bt ndno">취소</button><button type="button" class="bt pri ndgo">만들기</button></div></div>';
  D.body.appendChild(dlg);
  var down = null; dlg.addEventListener('mousedown', function (e) { down = e.target });
  dlg.addEventListener('click', function (e) {
    var t = e.target, b = t.closest('button'); if (t === dlg && down === dlg) { hideNew(); return } if (!b || busy) return;
    if (b.dataset.t) show(b.dataset.t);
    else if (b.dataset.way) { var r = read().v; if (num(r.w) && num(r.h) && (b.dataset.way === 'wide') !== (r.w >= r.h)) { F('w').value = mm(r.h); F('h').value = mm(r.w); live(); if (tab === 'print' || tab === 'screen') show(tab) } }
    else if (b.classList.contains('ndno')) hideNew();
    else if (b.classList.contains('ndgo')) make();
    else if (b.classList.contains('ndsave')) {
      var q = read(), er = q.bad.length ? WHY(q.bad) : room(q.v); if (er) { say(er); return }
      var o = kept(), p = only(q.v), n = F('name').value.trim(); if (n) p.name = n; p.n = q.v.n; o.saved = [p].concat(o.saved.filter(function (x) { return !(same(x, p) && (x.name || '') === n) })).slice(0, 40); keep(o); show('saved'); say('「' + (n || title(p)) + '」 규격을 저장했습니다', true)
    }
  });
  dlg.addEventListener('input', function (e) {
    var k = e.target.dataset.f; if (!k || k === 'name') return;
    if (F('eq').checked && ['hdrTop', 'mb', 'ml', 'mr', 'eq'].indexOf(k) >= 0) { var x = k === 'eq' ? F('hdrTop').value : e.target.value;['hdrTop', 'mb', 'ml', 'mr'].forEach(function (y) { if (F(y) !== e.target) F(y).value = x }) }
    live()
  })
};
var fresh = function (p) {
  if (busy) return; if (!dlg) build(); if (dlg.hidden) back = D.activeElement;
  open(dlg, true); F('name').value = ''; F('n').value = 1; var o = kept(), a3 = S.find(function (s) { return s.n === 'A3' });
  p = p || o.recent[0] || (a3 && of(a3, true)); if (!p) return; v = only(p); fill(p); F('n').value = 1;
  var hit = S.find(function (s) { return same(of(s, v.w >= v.h), v) }); show(hit ? hit.k : o.recent.length ? 'recent' : 'print'); live(); F('name').focus()
};
// 열려 있는 동안 글쇠가 뒤의 편집 화면(명령어 창 · 단축키)으로 가지 않게. 위에 뜬 물음 막대가 있으면 그쪽이 받음
var upon = function () { return dlg && !dlg.hidden ? dlg : home && !home.hidden ? home : null };
window.addEventListener('keydown', function (e) {
  var x = upon(); if (!x || D.querySelector('#leaveAsk,.bld.on')) return; e.stopImmediatePropagation(); if (e.isComposing) return;
  if (e.key === 'Escape') { e.preventDefault(); if (busy) return; if (x === dlg) hideNew(); else if (O.doc) hideHome(); return }
  if (e.key === 'Enter' && x === dlg && e.target.tagName === 'INPUT') { e.preventDefault(); make(); return }
  if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && e.target.getAttribute && e.target.getAttribute('role') === 'tab') { var i = TABS.findIndex(function (t) { return t[0] === tab }) + (e.key === 'ArrowRight' ? 1 : 3); show(TABS[i % 4][0]); dlg.querySelector('[aria-selected=true]').focus(); return }
  if (e.key === 'Tab') { var l = [].filter.call(x.querySelectorAll('button,input'), function (b) { return !b.disabled && b.tabIndex >= 0 && b.offsetParent }), a = D.activeElement, n = l.indexOf(a); if (n < 0 || (e.shiftKey ? n === 0 : n === l.length - 1)) { e.preventDefault(); if (l.length) l[e.shiftKey ? l.length - 1 : 0].focus() } return }
  if ((e.ctrlKey || e.metaKey) && /^[sopegf]$/i.test(e.key)) e.preventDefault()
}, true);
// 프로그램을 켜서 연 화면인가. 표를 바로 지워, 새로고침이나 문서를 바꿔 연 뒤에는 시작 화면이 나오지 않게
var launched = location.hash === '#home'; if (launched) try { history.replaceState(null, '', location.pathname + location.search) } catch (e) { }
return { launched: launched, home: showHome, fresh: fresh, hide: function () { hideNew(); hideHome() }, say: say, busy: function (on) { lock(on); if (!on && dlg && !dlg.hidden) live() } };
