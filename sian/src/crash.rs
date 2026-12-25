//! v2.6.20 화면이 멈췄을 때 — 겉은 멀쩡한데 고치기와 저장이 말없이 안 되던 것. 큰 알림을 띄우고 브라우저 보관에서 이어 엶 (crash.js)
use super::*;
use super::words as w;

/// 시작할 때 한 번: 안쪽 오류(패닉)는 까닭을 남기고 바로 알림, 브라우저 쪽 오류는 안쪽이 잠겼을 때만 알림
pub fn wire() {
    std::panic::set_hook(Box::new(|i| {
        let t: JsValue = i.to_string().into();
        let _ = Reflect::get(&win(), &"console".into()).and_then(|c| Reflect::get(&c, &"error".into()).and_then(|f| f.dyn_into::<Function>()).and_then(|f| f.call1(&c, &t)));
        if let Ok(f) = Reflect::get(&win(), &"__pasCrash".into()).and_then(|f| f.dyn_into::<Function>()) { let _ = f.call1(&JsValue::NULL, &t); }
    }));
    if vq::print_win() { return; }
    let o = js_sys::Object::new();
    for (k, v) in [("title", w::CRASH_TITLE), ("body", w::CRASH_BODY), ("typed", w::CRASH_TYPED), ("go", w::CRASH_GO), ("again", w::CRASH_AGAIN), ("saved", w::RESUME_NO)] { Reflect::set(&o, &k.into(), &v.into()).ok(); }
    let c = Closure::<dyn FnMut() -> bool>::new(|| APP.with(|a| a.try_borrow_mut().is_ok()));
    if let Some(f) = jsx::func("crash", "T,alive", include_str!("crash.js")) { let _ = f.call2(&JsValue::NULL, &o, c.as_ref()); }
    c.forget();
}
