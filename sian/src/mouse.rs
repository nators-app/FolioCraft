//! 마우스 기본 편의 — 창(대화 상자) 끌어 옮기기 · 끄는 중 가장자리 자동 굴림 · 뒤로/앞으로 단추 · 끌어다 놓기 지키기 · 숫자 칸 휠
//! 화면 설정일 뿐이라 문서 · 출력에는 아무것도 남지 않음
use super::*;
use std::cell::Cell;
use web_sys::{DragEvent, WheelEvent};

const CSS: &str = "
.toast:not(.on){pointer-events:none}.toast.on{pointer-events:auto;cursor:pointer;max-width:min(720px,calc(92vw/var(--uiz,1)))}
body.mdrag,body.mdrag *{cursor:move!important}body.gdrag,body.gdrag *{cursor:grabbing!important}
.bld .bh,#cfm .cfmh,#dlg .dh,#gdlg .dh{cursor:move;user-select:none}.bld .bh button,.bld .bh input,.bld .bh select{cursor:pointer}
header.top,nav#tabs,#mbar,#side summary,#side .dkbar,#dkbar,.intro .itabs{user-select:none}
.bwin,.pcl,.pgl,.hsl,.fdl,.mn,#side,.pop,#tray,#patList,#kanProp{overscroll-behavior:contain}
#tray .th .rm::after,.lrm::after{content:'';position:absolute;inset:-4px}
";

/// 끄는 중인 것: 0 없음 · 1 칸(옮기기 · 크기) · 2 서랍 그림 · 견본 (유령) · 3 여러 칸 긁어 고르기
fn dragging() -> u8 {
    if q(".mqbox").is_some() { return 3; }
    with(|a| match &a.drag {
        Some(Drag::Move(_)) => 1,
        Some(Drag::Tray { .. }) | Some(Drag::Swap { .. }) => 2,
        Some(Drag::Smp { g, .. }) if g.is_some() => 2,
        _ => 0,
    }).unwrap_or(0)
}

thread_local! {
    /// 마지막 마우스 자리 · 누른 자리 · 포인터 번호
    static AT: Cell<(i32, i32, i32)> = const { Cell::new((0, 0, 1)) };
    static FROM: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static DOWN: Cell<bool> = const { Cell::new(false) };
    static LOOP: Cell<bool> = const { Cell::new(false) };
    static SCROLL: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    /// 창 끌기: 마우스 시작 자리 · 창이 이미 옮겨 있던 만큼 · 끌기 전 창 자리
    static WIN: RefCell<Option<(Element, f64, f64, f64, f64, f64, f64, bool)>> = const { RefCell::new(None) };
    static EAT: Cell<bool> = const { Cell::new(false) };
    static FRESH: RefCell<Option<Element>> = const { RefCell::new(None) };
    static WHEEL: Cell<f64> = const { Cell::new(0.0) };
}

/// 마우스는 그대로인데 화면이 움직였거나 글쇠가 바뀐 때: 같은 자리에서 움직인 것으로 다시 알림
fn nudge(shift: bool, alt: bool, ctrl: bool) {
    let Some(b) = view::board() else { return };
    let (x, y, id) = AT.with(|a| a.get());
    let i = web_sys::PointerEventInit::new();
    i.set_bubbles(true); i.set_cancelable(true); i.set_client_x(x); i.set_client_y(y); i.set_pointer_id(id);
    i.set_buttons(1); i.set_button(-1); i.set_shift_key(shift); i.set_alt_key(alt); i.set_ctrl_key(ctrl);
    if let Ok(ev) = PointerEvent::new_with_event_init_dict("pointermove", &i) { let _ = b.dispatch_event(&ev); }
}

/// 가장자리에서 얼마나 빨리 (px/화면). d = 가장자리까지 거리(밖이면 음수)
fn speed(d: f64) -> f64 { const Z: f64 = 36.0; if d >= Z { 0.0 } else { ((Z - d) / Z * 12.0).min(24.0).ceil() } }

fn edge_step() -> bool {
    let k = dragging();
    if !DOWN.with(|d| d.get()) || k == 0 { return false; }
    let Some(b) = view::board() else { return false };
    let (x, y, _) = AT.with(|a| a.get());
    let f = FROM.with(|f| f.get());
    if ((x - f.0).pow(2) + (y - f.1).pow(2)) < 100 { return true; }
    let r = b.get_bounding_client_rect();
    if r.width() < 1.0 { return true; }
    let (x, y) = (x as f64, y as f64);
    // 옆 패널 위에서는 굴리지 않음 (서랍에서 꺼내 가는 중)
    if k == 2 && doc().element_from_point(x as f32, y as f32).and_then(|t| t.closest("#side").ok().flatten()).is_some() { return true; }
    // 아래에 붙은 명령어 창이 가리면 그 위가 끝
    let bottom = q("#cl:not(.fl)").map(|c| c.get_bounding_client_rect()).filter(|c| c.height() > 0.0).map(|c| c.top().min(r.bottom())).unwrap_or(r.bottom());
    let right = r.left() + b.client_width() as f64;
    let dy = speed(bottom - y) - speed(y - r.top());
    let dx = speed(right - x) - speed(x - r.left());
    // 잡은 곳보다 그 끝 쪽으로 옮겼을 때만 굴림 (가장자리에서 잡아 안쪽으로 끌면 굴리지 않음)
    let toward = |d: f64, at: f64, from: i32| if (d > 0.0 && at <= from as f64) || (d < 0.0 && at >= from as f64) { 0.0 } else { d };
    let (dx, dy) = (toward(dx, x, f.0), toward(dy, y, f.1));
    if dx != 0.0 { b.set_scroll_left(b.scroll_left() + dx as i32); }
    if dy != 0.0 { b.set_scroll_top(b.scroll_top() + dy as i32); }
    true
}
fn run_loop() {
    if LOOP.with(|l| l.replace(true)) { return; }
    fn frame() {
        let c = Closure::once_into_js(|| { if edge_step() { frame(); } else { LOOP.with(|l| l.set(false)); } });
        if win().request_animation_frame(c.unchecked_ref()).is_err() { LOOP.with(|l| l.set(false)); }
    }
    frame();
}
fn cursor() {
    let k = if DOWN.with(|d| d.get()) { dragging() } else { 0 };
    if let Some(b) = doc().body() {
        let mv = k == 1 && !has(&b, "hand") && with(|a| matches!(&a.drag, Some(Drag::Move(m)) if !m.sizing())).unwrap_or(false);
        if has(&b, "mdrag") != mv { cls(&b, "mdrag", mv); }
        if has(&b, "gdrag") != (k == 2) { cls(&b, "gdrag", k == 2); }
    }
}

// ───── 창 끌어 옮기기 ─────
fn size() -> (f64, f64) { view::size() }
/// 창을 (dx, dy)만큼 옮겨 둠. 머리줄은 늘 화면 안에
fn place(w: &Element, dx: f64, dy: f64) {
    let z = view::zoom_at(w);
    css(w, "translate", &format!("{:.1}px {:.1}px", dx.round() / z, dy.round() / z));
    w.set_attribute("data-mx", &dx.round().to_string()).ok();
    w.set_attribute("data-my", &dy.round().to_string()).ok();
}
fn moved(w: &Element) -> (f64, f64) { (data(w, "mx").parse().unwrap_or(0.0), data(w, "my").parse().unwrap_or(0.0)) }
/// 옮기기 전 자리 (l, t, 너비)에서 (dx, dy)를 화면 안으로
fn clamp(dx: f64, dy: f64, l: f64, t: f64, w: f64) -> (f64, f64) {
    let (vw, vh) = size();
    (dx.max(80.0 - l - w).min(vw - 80.0 - l), dy.max(-t).min(vh - 40.0 - t))
}
fn keep_in() {
    for w in qa("[data-mx]") {
        let r = w.get_bounding_client_rect();
        if r.width() < 1.0 { continue; }
        let (dx, dy) = moved(&w);
        let (x, y) = clamp(dx, dy, r.left() - dx, r.top() - dy, r.width());
        place(&w, x, y);
    }
}
fn head_of(t: &Option<web_sys::EventTarget>) -> Option<(Element, Element)> {
    if closest(t, "button, input, select, textarea, a, label, [contenteditable=\"true\"]").is_some() { return None; }
    let h = closest(t, ".bld .bh, #cfm .cfmh, #dlg .dh, #gdlg .dh")?;
    let w = h.closest(".bwin, .cfmbox, #dlg, #gdlg").ok().flatten()?;
    Some((h, w))
}

// ───── 끌어다 놓기 ─────
fn types(dt: &web_sys::DataTransfer) -> Vec<String> { dt.types().iter().filter_map(|t| t.as_string()).collect() }
fn entry(t: &Option<web_sys::EventTarget>) -> bool { closest(t, "input, textarea, [contenteditable=\"true\"]").is_some() }
/// 놓은 파일 가운데 문서(.json) · HTML 이 있으면 「불러오기」의 그 자리로 넘김
fn open_doc(e: &DragEvent) -> bool {
    let Some(files) = e.data_transfer().and_then(|d| d.files()) else { return false };
    // 문서가 둘 이상이면 첫 것만 조용히 열지 않음: winlink::dropped 가 「하나씩」이라고 알림
    if (0..files.length()).filter_map(|i| files.get(i)).filter(|f| { let n = f.name().to_lowercase(); [".folc", ".json", ".html", ".htm"].iter().any(|x| n.ends_with(x)) }).count() > 1 { return false; }
    let found = (0..files.length()).filter_map(|i| files.get(i)).find_map(|f| {
        let n = f.name().to_lowercase();
        if pas_core::docname::is_json(&n) { Some((f, "#ldFile")) } else if n.ends_with(".html") || n.ends_with(".htm") { Some((f, "#ldHtml")) } else { None }
    });
    let Some((f, id)) = found else { return false };
    let Some(i) = q(id).and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) else { return false };
    let Ok(d) = web_sys::DataTransfer::new() else { return false };
    if d.items().add_with_file(&f).is_err() { return false; }
    i.set_files(d.files().as_ref());
    for x in qa(".blk.drop, .sd-img.drop") { cls(&x, "drop", false); }
    if let Ok(ev) = web_sys::Event::new("change") { let _ = i.dispatch_event(&ev); }
    true
}

fn num_field(t: &Option<web_sys::EventTarget>) -> Option<Element> { closest(t, "input.nump, input[type=\"number\"]") }

pub fn wire() {
    let s = create("style", ""); s.set_text_content(Some(CSS));
    if let Some(h) = doc().head() { h.append_child(&s).ok(); }

    // ── 끄는 동안: 자리 기억 · 가장자리 자동 굴림 · 커서
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || !e.is_trusted() { return; }
        DOWN.with(|d| d.set(true));
        FROM.with(|f| f.set((e.client_x(), e.client_y())));
        AT.with(|a| a.set((e.client_x(), e.client_y(), e.pointer_id())));
        if let Some(b) = view::board() { SCROLL.with(|s| s.set((b.scroll_left(), b.scroll_top()))); }
    });
    listen::<PointerEvent>(win().as_ref(), "pointermove", None, |e| {
        if !e.is_trusted() || !DOWN.with(|d| d.get()) || detach::foreign(&e.target()) { return; }
        AT.with(|a| a.set((e.client_x(), e.client_y(), e.pointer_id())));
        cursor();
        if dragging() != 0 { run_loop(); }
    });
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, |e| {
        if !e.is_trusted() { return; }
        DOWN.with(|d| d.set(false));
        if let Some(b) = doc().body() { cls(&b, "mdrag", false); cls(&b, "gdrag", false); }
    }); }
    listen::<web_sys::Event>(win().as_ref(), "blur", None, |_| { DOWN.with(|d| d.set(false)); if let Some(b) = doc().body() { cls(&b, "mdrag", false); cls(&b, "gdrag", false); } });
    // 화면이 굴러가면(휠 · 자동 굴림) 끄는 것도 따라옴
    if let Some(b) = view::board() {
        listen::<web_sys::Event>(&b, "scroll", None, |_| {
            let Some(b) = view::board() else { return };
            let now = (b.scroll_left(), b.scroll_top());
            let was = SCROLL.with(|s| s.replace(now));
            let k = dragging();
            if !DOWN.with(|d| d.get()) || k == 0 { return; }
            if k == 3 { multi::scrolled((now.0 - was.0) as f64, (now.1 - was.1) as f64); }
            nudge(false, false, false);
        });
    }
    // Shift(한 방향) · Alt(붙기 끄기)는 마우스를 움직이지 않아도 바로
    for ev in ["keydown", "keyup"] { hub::cap::<KeyboardEvent>(ev, |e| {
        if matches!(e.key().as_str(), "Shift" | "Alt") && DOWN.with(|d| d.get()) && dragging() == 1 { e.prevent_default(); nudge(e.shift_key(), e.alt_key(), e.ctrl_key()); }
    }); }

    // ── 마우스 뒤로 · 앞으로 단추(4 · 5번)로 작업 화면을 벗어나지 않게
    for ev in ["pointerdown", "mousedown", "pointerup", "mouseup", "auxclick"] { hub::cap::<MouseEvent>(ev, |e| { if e.button() == 3 || e.button() == 4 { e.prevent_default(); } }); }

    // ── 화면 안의 그림 · 링크를 브라우저가 끌고 가지 않게 (놓으면 작은 미리보기가 새 그림으로 들어갔음)
    hub::cap::<DragEvent>("dragstart", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if matches!(t.tag_name().as_str(), "IMG" | "A" | "svg") && t.closest("[draggable=\"true\"]").ok().flatten().is_none() { e.prevent_default(); }
    });
    // ── 바깥에서 끌어온 주소: 브라우저가 그 주소로 넘어가지 않게
    hub::cap::<DragEvent>("dragover", |e| {
        let Some(dt) = e.data_transfer() else { return };
        let t = types(&dt);
        if t.iter().any(|x| x == "text/uri-list") && !t.iter().any(|x| x == "Files") && !entry(&e.target()) { e.prevent_default(); dt.set_drop_effect("none"); }
    });
    hub::cap::<DragEvent>("drop", |e| {
        let Some(dt) = e.data_transfer() else { return };
        let t = types(&dt);
        if t.iter().any(|x| x == "Files") { if open_doc(&e) { e.prevent_default(); e.stop_immediate_propagation(); } }
        else if t.iter().any(|x| x == "text/uri-list") && !entry(&e.target()) { e.prevent_default(); }
    });

    // ── 창(대화 상자): 머리줄을 끌어 옮기기 · 두 번 누르면 가운데로
    hub::cap::<PointerEvent>("pointerdown", |e| {
        EAT.with(|x| x.set(false));
        if e.button() != 0 { return; }
        let Some((_, w)) = head_of(&e.target()) else { return };
        let r = w.get_bounding_client_rect();
        let (dx, dy) = moved(&w);
        WIN.with(|m| *m.borrow_mut() = Some((w, e.client_x() as f64 - dx, e.client_y() as f64 - dy, r.left() - dx, r.top() - dy, r.width(), 0.0, false)));
        e.prevent_default();
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        WIN.with(|m| {
            let mut m = m.borrow_mut();
            let Some(m) = m.as_mut() else { return };
            if e.buttons() & 1 == 0 { return; }
            let (dx, dy) = (e.client_x() as f64 - m.1, e.client_y() as f64 - m.2);
            let (ox, oy) = moved(&m.0);
            if !m.7 && (dx - ox).hypot(dy - oy) < 4.0 { return; }
            m.7 = true;
            let (x, y) = clamp(dx, dy, m.3, m.4, m.5);
            place(&m.0, x, y);
            e.stop_propagation();
        });
    });
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, |_| { if let Some(m) = WIN.with(|m| m.borrow_mut().take()) { if m.7 { EAT.with(|x| x.set(true)); } } }); }
    // 끌고 난 뒤의 누름이 「창 밖 누르기」로 보여 닫히지 않게
    hub::cap::<MouseEvent>("click", |e| if EAT.with(|x| x.replace(false)) { e.prevent_default(); e.stop_immediate_propagation(); });
    hub::cap::<MouseEvent>("dblclick", |e| { if let Some((_, w)) = head_of(&e.target()) { place(&w, 0.0, 0.0); } });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| keep_in());
    // 창 뒤 어두운 곳의 휠이 뒤 화면을 굴리지 않게
    hub::cap::<WheelEvent>("wheel", |e| {
        if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { if has(&t, "bld") || t.id() == "cfm" { e.prevent_default(); } }
    });

    // ── 숫자 칸: 처음 누르면 값 전체가 골라짐 · 고른 숫자 칸 위에서 휠 = 값 바꾸기 (Shift 10배 · Alt 0.1배)
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let f = num_field(&e.target()).filter(|i| e.button() == 0 && !doc().active_element().map(|x| x.is_same_node(Some(i))).unwrap_or(false));
        FRESH.with(|x| *x.borrow_mut() = f);
    });
    hub::cap::<PointerEvent>("pointerup", |_| {
        let Some(i) = FRESH.with(|x| x.borrow_mut().take()) else { return };
        let c = Closure::once_into_js(move || {
            let Ok(i) = i.dyn_into::<HtmlInputElement>() else { return };
            if !doc().active_element().map(|x| x.is_same_node(Some(&i))).unwrap_or(false) { return; }
            // 글자를 긁어 골랐으면 그대로
            if let (Ok(Some(a)), Ok(Some(b))) = (i.selection_start(), i.selection_end()) { if a != b { return; } }
            i.select();
        });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    });
    hub::cap::<WheelEvent>("wheel", |e| {
        if e.ctrl_key() || e.meta_key() { return; }
        let Some(i) = closest(&e.target(), "input.nump") else { return };
        if !doc().active_element().map(|x| x.is_same_node(Some(&i))).unwrap_or(false) { return; }
        // Shift를 누르면 브라우저가 옆 방향 값으로 바꿔 보냄
        let d = if e.delta_y() != 0.0 { e.delta_y() } else { e.delta_x() };
        e.prevent_default(); e.stop_propagation();
        // 터치판처럼 잘게 오는 값은 모아서 한 칸
        let sum = WHEEL.with(|w| { let s = w.get() + d * if e.delta_mode() == 1 { 33.0 } else { 1.0 }; if s.abs() < 50.0 { w.set(s); 0.0 } else { w.set(0.0); s } });
        if sum == 0.0 { return; }
        let k = web_sys::KeyboardEventInit::new();
        k.set_bubbles(true); k.set_cancelable(true); k.set_shift_key(e.shift_key()); k.set_alt_key(e.alt_key());
        let name = if sum < 0.0 { "ArrowUp" } else { "ArrowDown" };
        k.set_key(name); k.set_code(name);
        if let Ok(ev) = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &k) { let _ = i.dispatch_event(&ev); }
    });

    // ── 배율 막대를 두 번 누르면 페이지 맞춤
    if let Some(z) = q("#z") { listen::<MouseEvent>(&z, "dblclick", None, |_| view::fit_page()); }

    // ── 알림: 마우스를 올려 두면 안 사라지고, 누르면 바로 닫힘
    listen::<PointerEvent>(&doc().into(), "pointerover", None, |e| {
        let Some(t) = closest(&e.target(), ".toast.on") else { return };
        if let Some(h) = t.get_attribute("data-t").and_then(|h| h.parse().ok()) { win().clear_timeout_with_handle(h); }
    });
    listen::<PointerEvent>(&doc().into(), "pointerout", None, |e| {
        let Some(t) = closest(&e.target(), ".toast.on") else { return };
        if let Some(h) = t.get_attribute("data-t").and_then(|h| h.parse().ok()) { win().clear_timeout_with_handle(h); }
        hide_later(t, 1500);
    });
    listen::<MouseEvent>(&doc().into(), "click", None, |e| { if let Some(t) = closest(&e.target(), ".toast.on") { cls(&t, "on", false); } });
}
/// 알림이 떠 있는 시간: 긴 말일수록 오래 (2.6 ~ 9초)
pub fn toast_ms(t: &str) -> i32 { (1200 + 70 * t.chars().count() as i32).clamp(2600, 9000) }
pub fn hide_later(el: Element, ms: i32) {
    let e2 = el.clone();
    let c = Closure::once_into_js(move || cls(&e2, "on", false));
    let h = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms).unwrap_or(0);
    el.set_attribute("data-t", &h.to_string()).ok();
}
