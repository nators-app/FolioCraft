//! 레이어 창 (작가 12-25 「일러스트레이터나 인디자인처럼 레이어를 관리하고 켜고 끌수 있게. 투명도 조절도 여기서」)
//! 지금 페이지의 칸을 위에 있는 것부터 줄로 보임. 새 문서 값은 없음 — 예전부터 있던 꾸밈만 씀:
//!   숨김 = 칸 투명도 cop 0 (화면 · PDF · 저장 · 옛 버전에서 모두 안 보임) · 투명도 = cop · 섞기 = mul · 앞뒤 = z · 그룹 = gp · 잠금 = lock · 이름 = 이름표 tag
//! 「이것만 보기」는 화면에서만 가리는 것이라 문서에 적지 않음. 문구는 wlyr.rs, 모양은 lyr.css, 차례 셈은 lyrdrop.rs
use super::*;
use super::lyrdrop::{reorder, restack, At, It};
use super::words as ws;
use super::wlyr as w;
use pas_core::menutab::Item;
use std::cell::Cell;

struct Grab { x: f64, y: f64, id: String, on: bool, to: Option<(At, Option<String>)> }
thread_local! {
    /// 오른쪽 클릭한 줄 (이름 바꾸기가 씀)
    static ROW: RefCell<Option<String>> = const { RefCell::new(None) };
    static SOON: Cell<bool> = const { Cell::new(false) };
    /// 지금 보이는 페이지 · 그려 둔 줄 (같으면 다시 만들지 않음)
    static PAGE: Cell<usize> = const { Cell::new(usize::MAX) };
    static SIG: RefCell<String> = const { RefCell::new(String::new()) };
    /// 펴 둔 그룹 (페이지, 이름)
    static OPEN: RefCell<HashSet<(usize, String)>> = RefCell::new(HashSet::new());
    /// 줄 여러 개 고르기의 시작 줄
    static FROM: RefCell<Option<String>> = const { RefCell::new(None) };
    /// 숨기기 전 투명도 (이름표, 없으면 칸 번호 → 값) — 이 창을 닫을 때까지만
    static WAS: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
    /// 이것만 보기 (페이지, 칸들)
    static ONLY_SEE: RefCell<Option<(usize, Vec<String>)>> = const { RefCell::new(None) };
    /// 「이것만 보기」로 가린 것이 화면에 있는지
    static MASKED: Cell<bool> = const { Cell::new(false) };
    static GRAB: RefCell<Option<Grab>> = const { RefCell::new(None) };
    /// 끌어 놓은 바로 뒤의 누르기는 버림
    static DROPPED: Cell<bool> = const { Cell::new(false) };
}
const G: &str = "g:";

// ───────────────────────── 값 읽기 ─────────────────────────
pub fn is_off(st: &Value) -> bool { st["cop"].as_f64().map(|v| v <= 0.0).unwrap_or(false) }
pub fn hidden(a: &App, k: &str) -> bool { v269::sty_opt(a, k).map(|s| is_off(&s)).unwrap_or(false) }
fn cop(st: &Value) -> f64 { st["cop"].as_f64().map(|v| v.clamp(0.0, 100.0)).unwrap_or(100.0) }
fn lock(a: &App, k: &str) -> &'static str { hub::lock_of(&a.s, k, a.page_of(k)) }
/// 꾸밈(투명도 · 앞뒤 · 그룹)을 바꿀 수 있는 칸인지
fn free(a: &App, k: &str) -> bool { matches!(lock(a, k), "자유" | "꾸밈만") }
fn name(a: &App, k: &str) -> String {
    a.s.tag.get(k).filter(|t| !t.trim().is_empty()).cloned().or_else(|| a.s.lab.get(k).filter(|t| !t.trim().is_empty()).cloned()).unwrap_or_else(|| kn(&a.kind_of(k)).to_string())
}
/// 숨기기 전 투명도를 적어 둘 이름 — 이름표는 문서에 하나뿐이라 페이지를 옮겨도 그대로
fn was_key(a: &App, k: &str) -> String { a.s.tag.get(k).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| k.to_string()) }
fn icon(a: &App, k: &str) -> &'static str {
    let d = a.s.dat.get(k).unwrap_or(&Value::Null);
    if note::is_lead(d) { return "leada"; }
    match d["종류"].as_str() { Some("도형") => return "poly", Some("복합") => return "layout", Some(t) if !t.is_empty() => return "tablei", _ => {} }
    if a.img_of(k).is_some() || is_pick(&a.kind_of(k)) { return "image"; }
    match a.kind_of(k).as_str() { "tbl" => "tablei", "mix" => "layout", _ => "type" }
}
/// 이 페이지의 칸을 화면에 쌓인 차례대로 (아래 → 위) + 문서 차례
fn stack(a: &App, p: usize) -> Vec<(String, usize)> {
    let Some(sh) = sheet_of(p) else { return vec![] };
    let mut v: Vec<(String, usize)> = qa_in(&sh, ".blk[data-k]").iter().enumerate().map(|(i, e)| (data(e, "k"), i)).filter(|x| a.live(&x.0) && a.s.geo.contains_key(&x.0)).collect();
    v.sort_by_key(|(k, i)| (a.z_of(k), *i));
    v
}
/// 보고 있는 페이지. 지금 페이지가 웬만큼 보이면 그 페이지, 아니면 화면 가운데의 페이지 (페이지가 많아도 모두 훑지 않게 자리로 찾음)
fn seen_page(a: &App) -> usize {
    let Some(b) = view::board().map(|b| b.get_bounding_client_rect()).filter(|r| r.height() > 0.0) else { return a.cur };
    if let Some(r) = sheet_of(a.cur).map(|s| s.get_bounding_client_rect()) {
        if r.width() > 0.0 && r.bottom().min(b.bottom()) - r.top().max(b.top()) >= r.height().min(b.height()) * 0.35 { return a.cur; }
    }
    [0.5, 0.35, 0.65, 0.2, 0.8].iter().find_map(|f| {
        let e = doc().element_from_point((b.left() + b.width() * 0.45) as f32, (b.top() + b.height() * f) as f32)?;
        e.closest(".sheet[data-p]").ok().flatten().and_then(|s| data(&s, "p").parse().ok())
    }).unwrap_or(a.cur)
}
/// 줄 이름 → 칸들 (그룹 줄이면 그 그룹의 칸 모두)
fn keys_of(a: &App, id: &str) -> Vec<String> {
    let Some(g) = id.strip_prefix(G) else { return if a.live(id) { vec![id.to_string()] } else { vec![] } };
    stack(a, PAGE.with(|p| p.get())).into_iter().map(|x| x.0).filter(|k| grp::name_of(a, k).as_deref() == Some(g)).collect()
}
enum Line { Group { g: String, ks: Vec<String>, open: bool }, Cell { k: String, inn: bool } }
/// 위에 있는 것부터. 그룹은 그 그룹에서 맨 위에 있는 칸 자리에 모아 보임
fn lines(a: &App, p: usize, st: &[(String, usize)], picked: &[String]) -> Vec<Line> {
    let mut by: HashMap<String, Vec<String>> = HashMap::new();
    for (k, _) in st.iter().rev() { if let Some(g) = grp::name_of(a, k) { by.entry(g).or_default().push(k.clone()); } }
    by.retain(|_, v| v.len() > 1);
    let (mut out, mut done) = (vec![], HashSet::new());
    for (k, _) in st.iter().rev() {
        let Some((g, ks)) = grp::name_of(a, k).and_then(|g| by.get(&g).map(|v| (g.clone(), v.clone()))) else { out.push(Line::Cell { k: k.clone(), inn: false }); continue };
        if !done.insert(g.clone()) { continue; }
        let n = ks.iter().filter(|x| picked.contains(x)).count();
        // 그룹 안의 칸만 골랐으면 저절로 펴서 보임
        let open = n > 0 && n < ks.len() || OPEN.with(|o| o.borrow().contains(&(p, g.clone())));
        out.push(Line::Group { g, ks: ks.clone(), open });
        if open { out.extend(ks.into_iter().map(|k| Line::Cell { k, inn: true })); }
    }
    out
}

// ───────────────────────── 그리기 ─────────────────────────
/// 고르기 · 고치기가 있을 때마다 불리므로 모아서 한 번만
pub fn soon() {
    if SOON.with(|s| s.replace(true)) { return; }
    let c = Closure::once_into_js(|| { SOON.with(|s| s.set(false)); with(|a| draw(a)); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 16);
}
fn later(ms: i32, f: impl FnOnce() + 'static) { let c = Closure::once_into_js(f); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }
fn btn(c: &str, attr: &str, tip: &str, on: bool, body: &str) -> String { format!(r#"<button type="button" class="{}" {} aria-pressed="{}" title="{}" aria-label="{}">{}</button>"#, c, attr, on, esc(tip), esc(tip), body) }
fn row_html(id: &str, class: &str, eye: (bool, bool), lv: &str, ops: Option<f64>, pic: &str, nm: &str, sub: &str, fold: &str) -> String {
    let (on, part) = eye;
    let sign = ws::lock_row(lv).4;
    format!(r#"<div class="lyrow {}" role="option" data-lr="{}">{}{}{}<span class="lyt">{}</span><span class="lyn" title="{}"><b>{}</b><small>{}</small></span><input type="number" class="lyo" min="0" max="100" step="5" value="{}" placeholder="–" aria-label="{}" title="{}"></div>"#,
        class, esc(id),
        btn(if on && !part { "lye" } else if on { "lye part" } else { "lye off" }, "data-lye", if on { w::EYE_ON } else { w::EYE_OFF }, on, &look::svg(if on { "eye" } else { "eyeoff" })),
        btn(if lv == "자유" { "lyl" } else { "lyl on" }, "data-lyl", &w::lock_tip(lv), lv != "자유", &format!("{}{}", look::svg(if lv == "자유" { "unlock" } else { "lock" }), if matches!(lv, "자유" | "잠김") { String::new() } else { format!("<i>{}</i>", esc(sign)) })),
        fold, pic, w::NAME_TIP, esc(nm), esc(sub), ops.map(|v| format!("{}", v.round())).unwrap_or_default(), w::OP_ROW, w::OP_ROW)
}
fn rows_html(a: &App, p: usize, st: &[(String, usize)], picked: &[String]) -> String {
    let styles = v269::styles();
    let sty = |k: &str| pas_core::doc::sty_merge(a.s.sty.get(k).unwrap_or(&Value::Null), &styles);
    let mut h = String::new();
    for l in lines(a, p, st, picked) {
        match l {
            Line::Cell { k, inn } => {
                let s = sty(&k);
                let nm = name(a, &k);
                let t: String = kan::text_of(a, &k).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(24).collect();
                let sub = if t.is_empty() || nm.starts_with(t.as_str()) || t.starts_with(nm.as_str()) { String::new() } else { t };
                let pic = match a.img_of(&k) { Some(i) => format!(r#"<img alt="" data-lyi="{}">"#, esc(&i)), None => look::svg(icon(a, &k)) };
                h += &row_html(&k, &format!("{}{}", if inn { "in" } else { "" }, if is_off(&s) { " hid" } else { "" }), (!is_off(&s), false), lock(a, &k), Some(cop(&s)), &pic, &nm, &sub, "");
            }
            Line::Group { g, ks, open } => {
                let ss: Vec<Value> = ks.iter().map(|k| sty(k)).collect();
                let off = ss.iter().filter(|s| is_off(s)).count();
                let lv = lock(a, &ks[0]);
                let lv = if ks.iter().all(|k| lock(a, k) == lv) { lv } else { "자유" };
                let o = cop(&ss[0]);
                let fold = btn(if open { "lyg open" } else { "lyg" }, "data-lyg", w::GROUP_TIP, open, &look::svg("chevr"));
                h += &row_html(&format!("{}{}", G, g), if off == ks.len() { "grp hid" } else { "grp" }, (off < ks.len(), off > 0), lv, ss.iter().all(|s| cop(s) == o).then_some(o), &look::svg("group"), &g, &w::group_n(ks.len()), &fold);
            }
        }
    }
    h
}
/// 고른 칸들의 값이 모두 같으면 그 값
fn same<T: PartialEq>(mut it: impl Iterator<Item = T>) -> Option<T> { let x = it.next()?; it.all(|y| y == x).then_some(x) }
fn draw(a: &App) {
    see_only(a);
    let Some(body) = q("#lyBody") else { return };
    if doc().body().map(|b| has(&b, "sidehide")).unwrap_or(true) || a.mode == Mode::View { return; }
    // 이름을 쓰는 중 · 줄을 끄는 중에는 그대로 둠 (끝나면 다시 부름)
    if q("#lyBody .lyin").is_some() || GRAB.with(|g| g.borrow().as_ref().map(|g| g.on).unwrap_or(false)) { return; }
    let p = seen_page(a);
    let moved = PAGE.with(|x| x.replace(p)) != p;
    let st = stack(a, p);
    if let Some(t) = q("#lyHead small") { t.set_text_content(Some(&w::head(p + 1, st.len()))); }
    if !dsplit::is_open() { return; }
    let picked = multi::targets(a);
    let h = if st.is_empty() { format!(r#"<p class="lyno">{}</p>"#, w::NONE) } else { rows_html(a, p, &st, &picked) };
    if SIG.with(|s| *s.borrow() != h) || moved {
        let top = body.scroll_top();
        body.set_inner_html(&h);
        body.set_scroll_top(if moved { 0 } else { top });
        for im in qa_in(&body, "img[data-lyi]") { if let Some(i) = a.imgs.get(&data(&im, "lyi")) { for (k, v) in [("loading", "lazy"), ("decoding", "async"), ("draggable", "false"), ("src", i.url.as_str())] { im.set_attribute(k, v).ok(); } } }
        SIG.with(|s| *s.borrow_mut() = h);
    }
    // 고른 줄 표시 — 화면에서 고른 것이 창 밖에 있으면 보이는 데까지만 굴림
    let mut first: Option<Element> = None;
    for r in qa_in(&body, ".lyrow[data-lr]") {
        let id = data(&r, "lr");
        let on = if id.starts_with(G) { let ks = keys_of(a, &id); !ks.is_empty() && ks.iter().all(|k| picked.contains(k)) } else { picked.contains(&id) };
        if on && !has(&r, "on") && first.is_none() { first = Some(r.clone()); }
        cls(&r, "on", on); r.set_attribute("aria-selected", if on { "true" } else { "false" }).ok();
    }
    if let Some(r) = first {
        let (x, b) = (r.get_bounding_client_rect(), body.get_bounding_client_rect());
        let z = view::uiz();
        if x.top() < b.top() { body.set_scroll_top(body.scroll_top() - ((b.top() - x.top()) / z) as i32); }
        else if x.bottom() > b.bottom() { body.set_scroll_top(body.scroll_top() + ((x.bottom() - b.bottom()) / z) as i32 + 1); }
    }
    draw_top(a, &picked);
    draw_note(a, &st);
}
fn input(sel: &str) -> Option<HtmlInputElement> { q(sel).and_then(|e| e.dyn_into().ok()) }
fn draw_top(a: &App, picked: &[String]) {
    let none = picked.is_empty();
    let ss: Vec<Value> = picked.iter().map(|k| v269::sty_opt(a, k).unwrap_or(Value::Null)).collect();
    let o = same(ss.iter().map(|s| cop(s).round()));
    let act = doc().active_element();
    for id in ["#lyOp", "#lyOpN"] {
        let Some(i) = input(id) else { continue };
        i.set_disabled(none);
        if act.as_ref().map(|x| x.id() == i.id()).unwrap_or(false) && id == "#lyOpN" && !none { continue; }
        i.set_value(&o.map(|v| v.to_string()).unwrap_or_else(|| if id == "#lyOp" { "100".into() } else { String::new() }));
        i.set_placeholder(if none { "" } else { w::MIX });
    }
    if let Some(r) = q("#lyTop") { r.set_attribute("title", if none { w::OP_PICK } else { w::OP_TIP }).ok(); cls(&r, "no", none); }
    if let Some(s) = q("#lyBl").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { s.set_disabled(none); s.set_value(same(ss.iter().map(|s| s["mul"] == true)).map(|m| if m { "1" } else { "0" }).unwrap_or(if none { "0" } else { "" })); }
    let grouped = picked.iter().any(|k| !grp::members(a, k).is_empty());
    for b in qa("#lyFoot [data-lya]") {
        let on = match data(&b, "lya").as_str() { "group" => picked.len() > 1, "ungroup" => grouped, _ => !none };
        if on { b.remove_attribute("disabled").ok(); } else { b.set_attribute("disabled", "").ok(); }
    }
}
fn all_hidden(a: &App) -> Vec<String> { a.s.sty.iter().filter(|(k, s)| is_off(s) && a.live(k) && a.s.geo.contains_key(*k)).map(|x| x.0.clone()).collect() }
/// 숨긴 칸이 PDF · 인쇄에 안 나온다는 알림 줄
fn draw_note(a: &App, st: &[(String, usize)]) {
    let Some(n) = q("#lyNote") else { return };
    let all = all_hidden(a);
    let here = st.iter().filter(|x| hidden(a, &x.0)).count();
    let there = all.iter().filter(|k| !st.iter().any(|x| x.0 == **k)).count();
    cls(&n, "on", here + there > 0);
    if here + there == 0 { return; }
    let h = format!(r#"<span title="{}">{}</span>{}"#, w::HID_TIP, w::hid_note(here, here + there), if here > 0 { format!(r#"<button type="button" data-lyx="all" title="{}">{}</button>"#, w::B_ALL, w::HID_ALL) } else { format!(r#"<button type="button" data-lyx="go">{}</button>"#, w::HID_GO) });
    if data(&n, "g") != h { n.set_inner_html(&h); n.set_attribute("data-g", &h).ok(); }
}

// ───────────────────────── 이것만 보기 (화면에서만) ─────────────────────────
fn see_only(a: &App) {
    let now = ONLY_SEE.with(|o| o.borrow().clone()).filter(|(_, ks)| ks.iter().any(|k| a.live(k)));
    if now.is_none() { ONLY_SEE.with(|o| *o.borrow_mut() = None); }
    if now.is_none() && !MASKED.with(|m| m.replace(false)) { return; } // 가린 것이 없으면 문서를 훑지 않음
    if now.is_some() { MASKED.with(|m| m.set(true)); }
    for s in by_class("lyiso") { if now.as_ref().map(|n| data(&s, "p") != n.0.to_string()).unwrap_or(true) { cls(&s, "lyiso", false); } }
    for b in by_class("lysee") { if now.as_ref().map(|n| !n.1.contains(&data(&b, "k"))).unwrap_or(true) { cls(&b, "lysee", false); } }
    if let Some((p, ks)) = &now { if let Some(s) = sheet_of(*p) { cls(&s, "lyiso", true); } for k in ks { if let Some(b) = blk(k) { cls(&b, "lysee", true); } } }
    let bar = q("#lyOnly").or_else(|| {
        now.as_ref()?;
        let b = create("div", ""); b.set_id("lyOnly"); b.set_attribute("role", "status").ok();
        b.set_inner_html(&format!(r#"<span>{}</span><button type="button">{}</button>"#, w::ONLY_BAR, w::ONLY_X));
        doc().body()?.append_child(&b).ok()?;
        listen::<MouseEvent>(&b, "click", None, |e| if closest(&e.target(), "button").is_some() { act("only-end"); });
        Some(b)
    });
    if let Some(b) = bar { cls(&b, "on", now.is_some()); }
}

// ───────────────────────── 바꾸기 (한 번 = 되돌리기 한 번) ─────────────────────────
/// 투명도 100은 값을 지움. 칸 스타일이 정한 투명도가 있으면 100이라고 적어 덮음
fn put_cop(a: &mut App, k: &str, v: f64) {
    kan::sty_set(a, k, "cop", if v < 100.0 { json!(v) } else { Value::Null });
    if v >= 100.0 && cop(&v269::sty(a, k)) < 100.0 { kan::sty_set(a, k, "cop", json!(100)); }
}
/// 잠기지 않은 칸의 꾸밈만 바꿈. 바뀐 칸 수
fn change(a: &mut App, ks: &[String], mut f: impl FnMut(&mut App, &str)) -> usize {
    let ok: Vec<String> = ks.iter().filter(|k| free(a, k)).cloned().collect();
    if ok.is_empty() { if !ks.is_empty() { toast(w::LOCKED); } soon(); return 0; }
    let was: Vec<Option<Value>> = ok.iter().map(|k| a.s.sty.get(k).cloned()).collect();
    a.snap();
    for k in &ok { f(a, k); }
    let n = ok.iter().zip(&was).filter(|(k, w)| a.s.sty.get(*k) != w.as_ref()).count();
    if n == 0 { a.undo.pop(); soon(); return 0; }
    a.commit(); kan::draw_prop(a);
    if ok.len() < ks.len() { toast(w::LOCKED); }
    n
}
fn set_op(ks: &[String], v: f64) {
    if !v.is_finite() { soon(); return; }
    with(|a| { change(a, ks, |a, k| put_cop(a, k, v.clamp(0.0, 100.0).round())); });
}
fn set_blend(ks: &[String], on: bool) { with(|a| { change(a, ks, |a, k| kan::sty_set(a, k, "mul", if on { json!(true) } else { Value::Null })); }); }
fn show(ks: &[String], on: bool) {
    with(|a| {
        let todo: Vec<String> = ks.iter().filter(|k| hidden(a, k) == on).cloned().collect();
        let mut was = None;
        let n = change(a, &todo, |a, k| {
            let t = was_key(a, k);
            if on { let v = WAS.with(|w| w.borrow_mut().remove(&t)).unwrap_or(100.0); put_cop(a, k, v); }
            else { let v = cop(&v269::sty(a, k)); if v < 100.0 { was = Some(v); } WAS.with(|w| w.borrow_mut().insert(t, v)); put_cop(a, k, 0.0); }
        });
        if n > 0 && n == todo.len() { toast(&if on { w::shown(n) } else { w::hid(n, was) }); }
    });
}
fn set_lock(ks: &[String], lv: &str) {
    with(|a| {
        let Some(k0) = ks.first() else { return };
        if a.s.lock.contains_key(&format!("p{}", a.page_of(k0))) { toast(w::LOCK_PAGE); return; }
        if ks.iter().all(|k| lock(a, k) == lv) { return; }
        a.snap();
        for k in ks { if lv == "자유" { a.s.lock.remove(k); } else { a.s.lock.insert(k.clone(), lv.into()); } }
        a.commit(); kan::draw_prop(a);
        toast(ws::lock_row(lv).3);
    });
}
/// 앞뒤 차례를 바꿈 (되돌리기 자리는 부르는 쪽이 잡음). 잠긴 이웃 때문에 안 되면 None, 바뀐 것이 있으면 Some(true)
fn arrange(a: &mut App, p: usize, moved: &[String], at: &At) -> Option<bool> {
    let st = stack(a, p);
    let names: Vec<String> = st.iter().map(|x| x.0.clone()).collect();
    let new = reorder(&names, moved, at);
    if new == names { return Some(false); }
    let dom: HashMap<&String, usize> = st.iter().map(|x| (&x.0, x.1)).collect();
    let v: Vec<It> = new.iter().map(|k| It { z: a.z_of(k), dom: dom.get(k).copied().unwrap_or(0), moved: moved.contains(k), free: free(a, k) }).collect();
    let z = restack(&v)?;
    for (k, z) in new.iter().zip(z) { if a.z_of(k) != z { kan::sty_set(a, k, "z", if z == 0 { Value::Null } else { json!(z) }); } }
    Some(true)
}
/// 끌어 놓기: 앞뒤 차례 + 그룹 안팎. gp = Some(그룹 이름 또는 밖) 이면 그룹도 바꿈
fn drop_at(ks: &[String], at: At, gp: Option<Option<String>>) {
    with(|a| {
        let Some(p) = ks.first().map(|k| a.page_of(k)) else { return };
        if ks.iter().any(|k| !free(a, k)) { toast(w::LOCKED); return; }
        a.snap();
        let Some(mut done) = arrange(a, p, ks, &at) else { a.undo.pop(); toast(w::LOCKED_NEAR); return };
        if let Some(g) = gp {
            let left: HashSet<String> = ks.iter().filter_map(|k| grp::name_of(a, k)).filter(|x| Some(x) != g.as_ref()).collect();
            for k in ks { if grp::name_of(a, k) != g { grp::set_name(a, k, g.as_deref()); done = true; } }
            // 하나만 남은 그룹은 그룹이 아님
            for x in left {
                let rest: Vec<String> = stack(a, p).into_iter().map(|s| s.0).filter(|k| grp::name_of(a, k).as_deref() == Some(x.as_str())).collect();
                if rest.len() == 1 && free(a, &rest[0]) { grp::set_name(a, &rest[0], None); }
            }
        }
        if !done { a.undo.pop(); return; }
        a.commit(); kan::draw_prop(a); toast(w::MOVED);
    });
}
fn copy_here() {
    with(|a| {
        let ks = multi::targets(a);
        let Some(p) = ks.first().map(|k| a.page_of(k)) else { toast(w::PICK); return };
        if a.s.lock.contains_key(&format!("p{}", p)) { toast(w::LOCK_PAGE); return; }
        let clip = a.clip_many(&ks);
        let (Some(c), Some(r)) = (clip["g0"][0].as_i64(), clip["g0"][1].as_i64()) else { return };
        a.snap();
        let new = a.place_any(&clip, p, c, r);
        a.commit(); // 새 칸이 화면에 놓인 뒤라야 쌓인 차례를 셀 수 있음
        // 원래 칸 바로 위로 (잠긴 칸이 막으면 맨 앞에 둠)
        if let Some(top) = stack(a, p).into_iter().rev().map(|x| x.0).find(|k| ks.contains(k)) { if arrange(a, p, &new, &At::Above(top)) == Some(true) { a.commit(); } }
        if let Some(last) = new.last().cloned() { multi::set_in(a, new, &last); }
        toast(w::COPIED);
    });
}
fn rename(id: &str, val: &str) {
    let t = val.trim().to_string();
    with(|a| {
        if let Some(g) = id.strip_prefix(G) {
            if t == g { return; }
            let p = PAGE.with(|p| p.get());
            let ks = keys_of(a, id);
            if t.is_empty() || t.chars().count() > 40 || stack(a, p).iter().any(|(k, _)| grp::name_of(a, k).as_deref() == Some(t.as_str())) { toast(w::G_BAD); return; }
            if ks.iter().any(|k| !free(a, k)) { toast(w::LOCKED); return; }
            a.snap();
            for k in &ks { grp::set_name(a, k, Some(&t)); }
            OPEN.with(|o| { let mut o = o.borrow_mut(); if o.remove(&(p, g.to_string())) { o.insert((p, t.clone())); } });
            a.commit(); toast(w::G_NAME);
            return;
        }
        if a.s.tag.get(id) == Some(&t) || !a.live(id) { return; }
        if pas_core::doc::tag_ok(&t).is_err() || a.live(&t) || is_orig(&t) { toast(ws::TAG_BAD); return; }
        if a.s.tag.iter().any(|(k, x)| *x == t && k != id && a.live(k)) { toast(ws::TAG_SAME); return; }
        WAS.with(|w| { let mut w = w.borrow_mut(); if let Some(v) = w.remove(&was_key(a, id)) { w.insert(t.clone(), v); } });
        a.snap(); a.s.tag.insert(id.into(), t); a.save(); kan::draw_prop(a); toast(ws::TAG_OK);
    });
}

// ───────────────────────── 고르기 ─────────────────────────
fn ids() -> Vec<String> { qa("#lyBody .lyrow[data-lr]").iter().map(|r| data(r, "lr")).collect() }
fn pick(id: &str, add: bool, range: bool) {
    let last = with(|a| {
        let ks = keys_of(a, id);
        let last = ks.first()?.clone();
        if range {
            let (l, from) = (ids(), FROM.with(|f| f.borrow().clone()));
            let at = |x: &str| l.iter().position(|y| y == x);
            let (i, j) = (from.as_deref().and_then(at).or_else(|| at(id))?, at(id)?);
            let mut v: Vec<String> = vec![];
            for x in &l[i.min(j)..=i.max(j)] { for k in keys_of(a, x) { if !v.contains(&k) { v.push(k); } } }
            multi::set_in(a, v, &last);
            return Some(last);
        }
        FROM.with(|f| *f.borrow_mut() = Some(id.to_string()));
        if add {
            let mut v = multi::targets(a);
            if ks.iter().all(|k| v.contains(k)) { v.retain(|k| !ks.contains(k)); } else { for k in &ks { if !v.contains(k) { v.push(k.clone()); } } }
            match v.last().cloned() { Some(l) => { let l = if v.contains(&last) { last.clone() } else { l }; multi::set_in(a, v, &l); } None => { multi::clear(); a.sel = None; return None; } }
            return Some(last);
        }
        if id.starts_with(G) { multi::set_in(a, ks, &last); } else { grp::step_in(a, id); }
        Some(last)
    }).flatten();
    let Some(k) = last else { multi::none(); return };
    // 화면에 안 보이는 칸이면 그 자리로
    if let (Some(e), Some(b)) = (blk(&k), view::board()) { let (r, b) = (e.get_bounding_client_rect(), b.get_bounding_client_rect()); if r.bottom() < b.top() + 8.0 || r.top() > b.bottom() - 8.0 || r.width() < 1.0 { pics::go_to(&e); } }
}
fn start_name(id: &str) {
    let Some(r) = qa("#lyBody .lyrow[data-lr]").into_iter().find(|r| data(r, "lr") == id) else { return };
    let Some(n) = r.query_selector(".lyn").ok().flatten() else { return };
    let now = n.query_selector("b").ok().flatten().and_then(|b| b.text_content()).unwrap_or_default();
    let Ok(i) = create("input", "lyin").dyn_into::<HtmlInputElement>() else { return };
    i.set_value(&now); i.set_max_length(40); i.set_attribute("aria-label", w::M_NAME).ok();
    n.set_inner_html(""); n.append_child(&i).ok();
    let id = id.to_string();
    let done = Rc::new(Cell::new(false));
    let end: Rc<dyn Fn(bool)> = { let (i, id, now) = (i.clone(), id, now); Rc::new(move |ok: bool| {
        if done.replace(true) { return; }
        let v = i.value();
        // 다시 그릴 수 있게 쓰던 칸을 먼저 치움
        SIG.with(|s| s.borrow_mut().clear()); i.remove();
        if ok && v != now { rename(&id, &v); }
        soon();
    }) };
    let e2 = end.clone();
    listen::<KeyboardEvent>(&i, "keydown", None, move |e| { if e.is_composing() { return; } e.stop_propagation(); match e.key().as_str() { "Enter" => { e.prevent_default(); e2(true); } "Escape" => { e.prevent_default(); e2(false); } _ => {} } });
    listen::<web_sys::FocusEvent>(&i, "blur", None, move |_| { let e = end.clone(); later(0, move || e(true)); });
    let _ = i.focus(); i.select();
}

// ───────────────────────── 오른쪽 클릭 메뉴 (모양 · 닫기는 menu.rs, 동작은 메뉴표) ─────────────────────────
/// 고른 칸들에 할 수 있는 일
fn menu_items() -> Vec<Item> {
    use Item::{Act, Line, Slot, Sub};
    vec![Act("ly.name"), Act("ly.eye"), Act("ly.only"), Line,
        Sub(w::M_LOCK, vec![Act("lk.0"), Act("lk.1"), Act("lk.2"), Act("lk.3")]),
        Sub(w::OP, vec![Slot("레이어 투명도")]), Sub(w::BLEND, vec![Slot("레이어 섞기")]),
        Sub(w::M_Z, vec![Act("or.f"), Act("or.u"), Act("or.d"), Act("or.b")]), Line,
        Act("gp.do"), Act("gp.un"), Act("ly.dup"), Act("edit.del"), Line, Act("pn.all")]
}
/// 메뉴에 저절로 채우는 줄 (cx::rows가 물음): (하는 일, 이름, 지금 값인지)
pub fn rows(slot: &str) -> Option<Vec<(String, String, bool)>> {
    if !slot.starts_with("레이어 ") { return None; }
    let ss: Vec<Value> = with(|a| multi::targets(a).iter().map(|k| v269::sty_opt(a, k).unwrap_or(Value::Null)).collect()).unwrap_or_default();
    Some(if slot == "레이어 투명도" {
        let op = same(ss.iter().map(|s| cop(s).round() as i64));
        [100i64, 75, 50, 25].iter().map(|n| (format!("ly:op:{}", n), format!("{}%", n), op == Some(*n))).collect()
    } else {
        let mul = same(ss.iter().map(|s| s["mul"] == true));
        w::BLENDS.iter().map(|b| (format!("ly:mul:{}", u8::from(b.0)), b.1.to_string(), mul == Some(b.0))).collect()
    })
}
/// 메뉴의 ✓ — 고른 칸이 모두 보이는지 · 「이것만 보기」 중인지
pub fn all_shown() -> bool { with(|a| multi::targets(a).iter().all(|k| !hidden(a, k))).unwrap_or(true) }
pub fn only_on() -> bool { ONLY_SEE.with(|o| o.borrow().is_some()) }
fn open_menu(x: f64, y: f64, id: &str) {
    ROW.with(|r| *r.borrow_mut() = Some(id.to_string()));
    let Some((n, nm)) = with(|a| { let t = multi::targets(a); (t.len(), match id.strip_prefix(G) { Some(g) => g.to_string(), None => name(a, id) }) }) else { return };
    let small = if n > 1 { w::picked(n) } else { String::new() };
    let t = acts::table();
    let (c, d) = t.zone("칸").map(|z| (z.color, z.dark)).unwrap_or(("var(--acc)", "var(--acc)"));
    menu::open_at(x, y, &menu_items(), &nm, &small, c, d);
}
/// 「ly:…」 — 메뉴 · 단추가 부르는 일. 대상은 고른 칸들
pub fn act(x: &str) {
    let ks = with(|a| multi::targets(a)).unwrap_or_default();
    let (what, val) = x.split_once(':').unwrap_or((x, ""));
    match what {
        "pane" => pane(),
        "only-end" => { ONLY_SEE.with(|o| *o.borrow_mut() = None); soon(); }
        "name" => {
            let Some(v) = ROW.with(|r| r.borrow_mut().take()).filter(|v| with(|a| { let k = keys_of(a, v); !k.is_empty() && k.iter().all(|k| ks.contains(k)) }).unwrap_or(false)).or_else(|| ks.first().cloned()) else { toast(w::PICK); return };
            dsplit::set_open(true); later(40, move || start_name(&v));
        }
        _ if ks.is_empty() => toast(w::PICK),
        "eye" => show(&ks, !all_shown()),
        "only" if only_on() => act("only-end"),
        "only" => { with(|a| ONLY_SEE.with(|o| *o.borrow_mut() = Some((a.page_of(&ks[0]), ks.clone())))); soon(); }
        "op" => set_op(&ks, val.parse().unwrap_or(f64::NAN)),
        "mul" => set_blend(&ks, val == "1"),
        "dup" => copy_here(),
        _ => {}
    }
}
/// 메뉴 「보기 → 레이어 창」 · F7
fn pane() {
    let hid = acts::on_body("sidehide") || with(|a| a.mode == Mode::View).unwrap_or(false);
    let was = dsplit::is_open();
    if hid { with(|a| if a.mode == Mode::View { a.set_mode(Mode::Blk); }); if acts::on_body("sidehide") { look::side_toggle(); } }
    dsplit::set_open(hid || !was);
}

// ───────────────────────── 누르기 · 끌기 ─────────────────────────
fn row_of(t: &Option<web_sys::EventTarget>) -> Option<(Element, String)> { closest(t, "#lyBody .lyrow[data-lr]").map(|r| { let id = data(&r, "lr"); (r, id) }) }
fn click(e: &MouseEvent) {
    let t = e.target();
    if DROPPED.with(|d| d.replace(false)) { return; }
    if closest(&t, "#lyHead").is_some() { dsplit::set_open(!dsplit::is_open()); return; }
    if let Some(b) = closest(&t, "[data-lyx]") {
        if data(&b, "lyx") == "go" { if let Some(k) = with(|a| all_hidden(a).into_iter().next()).flatten() { if let Some(el) = blk(&k) { pics::go_to(&el); } with(|a| a.select(&k)); } }
        else { let ks = with(|a| stack(a, PAGE.with(|p| p.get())).into_iter().map(|x| x.0).collect::<Vec<_>>()).unwrap_or_default(); show(&ks, true); }
        return;
    }
    if let Some(b) = closest(&t, "#lyFoot [data-lya]") { let x = data(&b, "lya"); if x == "dup" { copy_here(); } else { edit::act(&x); } return; }
    let Some((_, id)) = row_of(&t) else { if closest(&t, "#lyBody").is_some() { multi::none(); } return };
    let ks = with(|a| keys_of(a, &id)).unwrap_or_default();
    if closest(&t, "input").is_some() { return; }
    if closest(&t, "[data-lye]").is_some() {
        if e.alt_key() { let same = ONLY_SEE.with(|o| o.borrow().as_ref().map(|o| o.1 == ks).unwrap_or(false)); with(|a| ONLY_SEE.with(|o| *o.borrow_mut() = if same { None } else { ks.first().map(|k| (a.page_of(k), ks.clone())) })); soon(); return; }
        let any = with(|a| ks.iter().any(|k| !hidden(a, k))).unwrap_or(false);
        show(&ks, !any);
    } else if closest(&t, "[data-lyl]").is_some() {
        let all = with(|a| ks.iter().all(|k| lock(a, k) != "자유")).unwrap_or(false);
        set_lock(&ks, if all { "자유" } else { "잠김" });
    } else if closest(&t, "[data-lyg]").is_some() {
        let x = (PAGE.with(|p| p.get()), id[G.len().min(id.len())..].to_string());
        OPEN.with(|o| { let mut o = o.borrow_mut(); if !o.remove(&x) { o.insert(x); } });
        soon();
    } else { pick(&id, e.ctrl_key() || e.meta_key(), e.shift_key()); }
}
/// 놓을 자리: (어디, 그 자리의 그룹) + 표시할 줄과 모양
fn target(a: &App, y: f64, whole: bool) -> Option<(At, Option<String>, Option<(Element, &'static str)>)> {
    let rows = qa("#lyBody .lyrow[data-lr]");
    let last = rows.last()?.clone();
    if y > last.get_bounding_client_rect().bottom() { return Some((At::Bottom, None, Some((last, "b")))); }
    let r = rows.iter().find(|r| y < r.get_bounding_client_rect().bottom())?.clone();
    let b = r.get_bounding_client_rect();
    let f = ((y - b.top()) / b.height().max(1.0)).clamp(0.0, 1.0);
    let id = data(&r, "lr");
    let g = if id.starts_with(G) { Some(id[G.len()..].to_string()) } else { grp::name_of(a, &id).filter(|_| has(&r, "in")) };
    if let Some(g) = g.clone().filter(|_| id.starts_with(G) || whole) {
        let ks = keys_of(a, &format!("{}{}", G, g)); // 아래 → 위
        let (lo, hi) = (ks.first()?.clone(), ks.last()?.clone());
        if whole { return Some(if f < 0.5 || has(&r, "in") { (At::Above(hi), None, Some((qa("#lyBody .lyrow.grp").into_iter().find(|x| data(x, "lr") == format!("{}{}", G, g))?, "t"))) } else { (At::Below(lo), None, Some((r, "b"))) }); }
        let open = r.query_selector(".lyg.open").ok().flatten().is_some();
        return Some(if f < 0.3 { (At::Above(hi), None, Some((r, "t"))) } else if open || f < 0.75 { (At::Above(hi), Some(g), Some((r, "i"))) } else { (At::Below(lo), None, Some((r, "b"))) });
    }
    Some(if f < 0.5 { (At::Above(id), g, Some((r, "t"))) } else { (At::Below(id), g, Some((r, "b"))) })
}
fn marks_off() { for c in ["lydt", "lydb", "lydi"] { for e in by_class(c) { cls(&e, c, false); } } }
fn drag_move(e: &PointerEvent) {
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    let go = GRAB.with(|g| { let mut g = g.borrow_mut(); let g = g.as_mut()?; let start = !g.on; if start && (x - g.x).hypot(y - g.y) < 5.0 { return None; } g.on = true; Some((start, g.id.clone())) });
    let Some((start, id)) = go else { return };
    e.stop_propagation(); e.prevent_default();
    let Some(b) = q("#lyBody") else { return };
    if start { b.set_pointer_capture(e.pointer_id()).ok(); cls(&b, "drag", true); }
    let r = b.get_bounding_client_rect();
    if y < r.top() + 18.0 { b.set_scroll_top(b.scroll_top() - 8); } else if y > r.bottom() - 18.0 { b.set_scroll_top(b.scroll_top() + 8); }
    marks_off();
    let t = with(|a| target(a, y, id.starts_with(G))).flatten();
    if let Some((_, _, Some((el, how)))) = &t { cls(el, match *how { "t" => "lydt", "b" => "lydb", _ => "lydi" }, true); }
    GRAB.with(|g| if let Some(g) = g.borrow_mut().as_mut() { g.to = t.map(|t| (t.0, t.1)); });
}
fn drag_end(put: bool) -> bool {
    let Some(g) = GRAB.with(|g| g.borrow_mut().take()) else { return false };
    if !g.on { return false; }
    marks_off();
    if let Some(b) = q("#lyBody") { cls(&b, "drag", false); }
    DROPPED.with(|d| d.set(true)); later(0, || DROPPED.with(|d| d.set(false)));
    let whole = g.id.starts_with(G);
    if let (true, Some((at, gp))) = (put, g.to) {
        // 고른 줄들 가운데 하나를 끌면 함께
        let ks = with(|a| { let ks = keys_of(a, &g.id); let t = multi::targets(a); if ks.iter().all(|k| t.contains(k)) && t.len() > ks.len() { t.into_iter().filter(|k| a.page_of(k) == PAGE.with(|p| p.get())).collect() } else { ks } }).unwrap_or_default();
        // 그룹째 · 여러 그룹에 걸친 것은 그룹을 그대로 둠
        let mixed = with(|a| { let s: HashSet<Option<String>> = ks.iter().map(|k| grp::name_of(a, k).filter(|_| !grp::members(a, k).is_empty())).collect(); let full = ks.iter().any(|k| { let m = grp::members(a, k); !m.is_empty() && m.iter().all(|x| ks.contains(x)) }); s.len() > 1 && full }).unwrap_or(false);
        drop_at(&ks, at, if whole || mixed { None } else { Some(gp) });
    }
    soon();
    true
}
fn num_of(e: &web_sys::Event) -> Option<(HtmlInputElement, f64)> { let i = e.target()?.dyn_into::<HtmlInputElement>().ok()?; let v = i.value().trim().parse::<f64>().ok()?; Some((i, v.clamp(0.0, 100.0))) }
pub fn wire() {
    let (Some(low), Some(body)) = (q("#sdLow"), doc().body()) else { return };
    let s = create("style", ""); s.set_id("lycss"); s.set_text_content(Some(include_str!("lyr.css"))); body.append_child(&s).ok();
    let f = |a: &str, ic: &str, tip: &str| btn("lyb", &format!(r#"data-lya="{}""#, a), tip, false, &look::svg(ic)).replace(r#" aria-pressed="false""#, "");
    low.set_inner_html(&format!(r##"<div id="lyHead"><button type="button" data-lyf title="{}">{}<b>{}</b><small></small></button></div>
<div id="lyTop"><label for="lyOp">{}</label><input type="range" id="lyOp" min="0" max="100" step="1" value="100" aria-label="{}"><span class="lypc"><input type="number" id="lyOpN" min="0" max="100" step="5" aria-label="{}"><i>%</i></span><select id="lyBl" title="{}" aria-label="{}">{}</select></div>
<div id="lyBody" role="listbox" aria-multiselectable="true" aria-label="{}"></div><div id="lyNote"></div>
<div id="lyFoot">{}{}<i></i>{}{}{}{}<i></i>{}{}</div>"##,
        w::FOLD, look::svg("chevr"), w::TITLE, w::OP, w::OP, w::OP, w::BLEND, w::BLEND, w::BLENDS.iter().map(|b| format!(r#"<option value="{}" title="{}">{}</option>"#, u8::from(b.0), b.2, b.1)).collect::<String>(), w::TITLE,
        f("group", "group", w::B_GROUP), f("ungroup", "ungroup", w::B_UNGROUP), f("front", "tofront", w::ZS[0].2), f("up", "up1", w::ZS[1].2), f("down", "down1", w::ZS[2].2), f("back", "toback", w::ZS[3].2), f("dup", "copy", w::B_DUP), f("del", "trash", w::B_DEL)));
    listen::<MouseEvent>(&low, "click", None, |e| click(&e));
    listen::<MouseEvent>(&low, "dblclick", None, |e| { let t = e.target(); if closest(&t, ".lyn").is_none() || closest(&t, "input").is_some() || e.ctrl_key() || e.shift_key() { return; } if let Some((_, id)) = row_of(&t) { start_name(&id); } });
    listen::<MouseEvent>(&low, "contextmenu", None, |e| {
        let t = e.target();
        if closest(&t, "input").is_some() { return; }
        e.prevent_default(); e.stop_propagation();
        let Some((_, id)) = row_of(&t) else { return };
        let mine = with(|a| { let t = multi::targets(a); keys_of(a, &id).iter().all(|k| t.contains(k)) }).unwrap_or(false);
        if !mine { pick(&id, false, false); }
        open_menu(e.client_x() as f64, e.client_y() as f64, &id);
    });
    // 끌기
    listen::<PointerEvent>(&low, "pointerdown", None, |e| {
        let t = e.target();
        if e.button() != 0 || e.ctrl_key() || e.shift_key() || closest(&t, "button, input").is_some() { return; }
        if let Some((_, id)) = row_of(&t) { GRAB.with(|g| *g.borrow_mut() = Some(Grab { x: e.client_x() as f64, y: e.client_y() as f64, id, on: false, to: None })); }
    });
    listen::<PointerEvent>(&low, "pointermove", None, |e| drag_move(&e));
    listen::<PointerEvent>(&low, "pointerup", None, |e| if drag_end(true) { e.stop_propagation(); });
    listen::<PointerEvent>(&low, "pointercancel", None, |_| { drag_end(false); });
    hub::cap::<PointerEvent>("pointerup", |e| if closest(&e.target(), "#sdLow").is_none() { drag_end(false); });
    hub::cap::<KeyboardEvent>("keydown", |e| if e.key() == "Escape" && drag_end(false) { e.prevent_default(); e.stop_propagation(); });
    // 투명도 · 섞기
    listen::<web_sys::Event>(&low, "input", None, |e| {
        let Some((i, v)) = num_of(&e).filter(|x| x.0.id() == "lyOp") else { return };
        if let Some(n) = input("#lyOpN") { n.set_value(&i.value()); }
        // 끄는 동안은 화면만 (놓으면 한 번에 적음)
        with(|a| for k in multi::targets(a) { if free(a, &k) { if let Some(b) = blk(&k) { css(&b, "opacity", &format!("{}", v / 100.0)); } } });
    });
    listen::<web_sys::Event>(&low, "change", None, |e| {
        if let Some(s) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) { act(&format!("mul:{}", s.value())); let _ = s.blur(); return; }
        let Some((i, v)) = num_of(&e) else { SIG.with(|s| s.borrow_mut().clear()); soon(); return };
        match row_of(&e.target()) { Some((_, id)) if has(&i, "lyo") => { let ks = with(|a| keys_of(a, &id)).unwrap_or_default(); SIG.with(|s| s.borrow_mut().clear()); set_op(&ks, v); } _ => { let _ = i.blur(); act(&format!("op:{}", v)); with(|a| for k in multi::targets(a) { if let Some(b) = blk(&k) { kan::apply_sty(a, &k, &b); } }); } }
    });
    // 다른 페이지로 굴러가면 그 페이지의 줄로
    if let Some(b) = view::board() {
        let wait = Rc::new(Cell::new(false));
        listen::<web_sys::Event>(&b, "scroll", Some(true), move |_| { if wait.replace(true) { return; } let w = wait.clone(); later(180, move || { w.set(false); soon(); }); });
    }
    if let Some(t) = q("#tabs") { listen::<MouseEvent>(&t, "click", None, |_| later(120, soon)); }
    for id in ["#mView", "#mImg", "#mBlk", "#sideTog"] { if let Some(b) = q(id) { listen::<MouseEvent>(&b, "click", None, |_| later(30, soon)); } }
    dsplit::lay_out(); soon();
}
