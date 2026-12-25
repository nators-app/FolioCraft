// AI의 손: 커서가 있는 곳에 글을 넣음. o = {글, 이어서, 글쇠}. 돌려줌: 빈 글 = 됨, 아니면 까닭
var e = document.activeElement;
if (o['글쇠']) { (e || document.body).dispatchEvent(new KeyboardEvent('keydown', { key: o['글쇠'], code: o['글쇠'], bubbles: true, cancelable: true, composed: true, shiftKey: !!o.shift })); var u = document.activeElement || document.body; u.dispatchEvent(new KeyboardEvent('keyup', { key: o['글쇠'], code: o['글쇠'], bubbles: true, composed: true })); return ''; }
var t = String(o['글'] == null ? '' : o['글']);
if (!e || e === document.body) return '커서가 있는 글 칸이 없습니다';
var fire = function (n) { e.dispatchEvent(new Event(n, { bubbles: true })); };
if (e.tagName === 'SELECT') { var h = [].filter.call(e.options, function (x) { return x.value === t || x.text.trim() === t.trim(); })[0]; if (!h) return '고를 수 있는 것: ' + [].map.call(e.options, function (x) { return x.text.trim(); }).join(' · ').slice(0, 300); e.value = h.value; fire('input'); fire('change'); return ''; }
if (e.tagName === 'INPUT' || e.tagName === 'TEXTAREA') {
  if (e.disabled || e.readOnly) return '고칠 수 없는 칸입니다';
  if (/^(checkbox|radio|file|button|submit|password)$/.test(e.type)) return '글을 넣는 칸이 아닙니다';
  var v = o['이어서'] ? e.value + t : t; e.value = v; if (e.value !== v) return '이 칸에 맞지 않는 값입니다'; fire('input'); fire('change'); return '';
}
if (e.isContentEditable) {
  var r = document.createRange(), g = getSelection(); r.selectNodeContents(e); if (o['이어서']) r.collapse(false); g.removeAllRanges(); g.addRange(r);
  return document.execCommand('insertText', false, t) ? '' : '글을 넣지 못했습니다';
}
return '글을 넣는 칸이 아닙니다';
