// AI의 손: 화면 좌표 x, y 에 마우스 일 하나를 보냄. o = {t:종류, b:단추, d:누르고 있음, n:몇 번째, shift, alt}
var el = document.elementFromPoint(x, y); if (!el) return false;
var s = { bubbles: true, cancelable: true, composed: true, view: window, clientX: x, clientY: y, screenX: x, screenY: y, button: o.b || 0, buttons: o.d ? (o.b === 2 ? 2 : 1) : 0, detail: o.n || 1, shiftKey: !!o.shift, altKey: !!o.alt };
var p = function (t) { el.dispatchEvent(new PointerEvent(t, Object.assign({ pointerId: 1, pointerType: 'mouse', isPrimary: true }, s))); };
var m = function (t) { el.dispatchEvent(new MouseEvent(t, s)); };
if (o.t === 'down') { p('pointerdown'); m('mousedown'); var f = el.closest('input,textarea,select,button,[contenteditable="true"],[tabindex]'); if (f) f.focus({ preventScroll: true }); else if (document.activeElement && document.activeElement !== document.body) document.activeElement.blur(); }
else if (o.t === 'move') { p('pointermove'); m('mousemove'); }
else if (o.t === 'up') { p('pointerup'); m('mouseup'); }
else m(o.t);
return true;
