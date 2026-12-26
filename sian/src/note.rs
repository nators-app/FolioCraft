//! v2.6.14 꺾쇠 주기 — 글 칸에서 ㄱ · ㄴ 꼴 선이 나와 도면의 한 곳을 가리킴
//! 작가 12-24: 「주기는 ㄱ ㄴ 꺽쇠로 연결할수 있게 도구 만들어 주면 내용하고 같이 내가 채워줄게」
//! - 글은 보통 글 칸 그대로(두 번 눌러 쓰기 · 글자 모양 · 색). 선은 칸 자료 {종류:"꺾쇠", 끝:[[x,y],…](쪽 위 mm), 꼴, 색, 굵기, 머리, 밑줄}
//! - 글 칸을 옮겨도 가리키는 곳은 그 자리. 끝 점을 끌면 가리키는 곳이 바뀜. 끝은 여럿일 수 있음
//! 자리 셈은 core::lead (명령줄 · 화면이 같은 식)
use super::*;
use super::words as w;

pub const KIND: &str = "꺾쇠";
pub fn is_lead(d: &Value) -> bool { d["종류"].as_str() == Some(KIND) }
/// 꺾쇠를 뺀 칸 자료 (꺾쇠는 글 칸으로 다룸)
pub fn dat<'a>(a: &'a App, k: &str) -> Option<&'a Value> { a.s.dat.get(k).filter(|d| !is_lead(d)) }

#[derive(Clone)]
enum St8 { Pick, Box { p: usize, t: [f64; 2] } }
thread_local! {
    static ON: RefCell<Option<St8>> = const { RefCell::new(None) };
    /// 끝 점 끌기: 칸, 몇 번째, 쪽
    static HD: RefCell<Option<(String, usize, Element, bool)>> = const { RefCell::new(None) };
    /// 새 꺾쇠가 이어받을 모양 (마지막에 고른 것)
    static LOOK: RefCell<Value> = const { RefCell::new(Value::Null) };
}

fn svg_of(r: [f64; 4], d: &Value, edit: bool) -> String {
    let col = d["색"].as_str().filter(|c| pas_core::pal::ok(c)).map(pal::css).unwrap_or("#1B272B".into());
    let wd = d["굵기"].as_f64().unwrap_or(0.25).clamp(0.05, 3.0);
    let dash = if d["점선"] == true { format!(r#" stroke-dasharray="{:.2} {:.2}""#, wd * 5.0, wd * 3.0) } else { String::new() };
    let mut h = String::new();
    for (i, t) in pas_core::lead::ends(d).iter().enumerate() {
        let pts = pas_core::lead::path(r, *t, d);
        let loc: Vec<[f64; 2]> = pts.iter().map(|p| [p[0] - r[0], p[1] - r[1]]).collect();
        let s = loc.iter().map(|p| format!("{:.3},{:.3}", p[0], p[1])).collect::<Vec<_>>().join(" ");
        h += &format!(r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{:.3}"{} stroke-linejoin="miter"/>"#, s, col, wd, dash);
        let e = *loc.last().unwrap();
        let b = loc.iter().rev().find(|p| (p[0] - e[0]).hypot(p[1] - e[1]) > 0.01).copied().unwrap_or([e[0] - 1.0, e[1]]);
        h += &pas_core::lead::head_svg(d["머리"].as_str().unwrap_or("점"), b, e, wd, &col);
        if edit { h += &format!(r#"<circle class="lhd" data-i="{}" cx="{:.3}" cy="{:.3}" r="1.6"/>"#, i, e[0], e[1]); }
    }
    h
}
/// 그리기 (render_all 때 칸마다)
pub fn draw(a: &App) {
    let edit = a.mode == Mode::Blk && !super::vq::print_win();
    for e in lazy::passed().iter().flat_map(|s| qa_in(s, ".blk > svg.lead")) {
        let k = e.parent_element().map(|p| data(&p, "k")).unwrap_or_default();
        if !a.live(&k) || !a.s.dat.get(&k).map(is_lead).unwrap_or(false) { e.remove(); }
    }
    for (k, d) in a.s.dat.iter().filter(|(k, d)| is_lead(d) && a.live(k) && lazy::pass(a.page_of(k))) {
        let Some(el) = blk(k) else { continue };
        let ex = el.query_selector(":scope > svg.lead").ok().flatten();
        let g = svg_of(super::v269::rect(a, k), d, edit && a.sel.as_deref() == Some(k.as_str()));
        match ex {
            Some(s) => if s.inner_html().len() != g.len() || data(&s, "g") != g { s.set_inner_html(&g); s.set_attribute("data-g", &g).ok(); },
            None => {
                let _ = el.insert_adjacent_html("beforeend", &format!(r#"<svg class="lead" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{}</svg>"#, g));
                if let Some(s) = el.query_selector(":scope > svg.lead").ok().flatten() { s.set_attribute("data-g", &g).ok(); }
            }
        }
        cls(&el, "vis", true);
    }
}

// ───────────────────────── 새로 넣기 ─────────────────────────
pub fn on() -> bool { ON.with(|o| o.borrow().is_some()) }
fn set(s: Option<St8>) {
    let on = s.is_some();
    ON.with(|o| *o.borrow_mut() = s);
    if let Some(b) = doc().body() { cls(&b, "leading", on); }
    if let Some(b) = q("#bLead") { cls(&b, "on", on); }
    if !on { for g in qa(".leadghost") { g.remove(); } }
}
pub fn start() {
    if on() { set(None); return; }
    super::shp::stop();
    with(|a| if a.mode != Mode::Blk { a.set_mode(Mode::Blk); });
    set(Some(St8::Pick));
    toast(w::LEAD_1);
}
fn mm_at(a: &App, sh: &Element, x: f64, y: f64) -> [f64; 2] {
    let r = sh.get_bounding_client_rect();
    let s = a.mm_per_px(sh);
    let q = |v: f64| (v * 10.0).round() / 10.0;
    [q((x - r.left()) * s), q((y - r.top()) * s)]
}
fn sheet_at(x: f64, y: f64) -> Option<Element> { doc().element_from_point(x as f32, y as f32).and_then(|e| e.closest(".sheet[data-p]").ok().flatten()) }
fn look() -> Value {
    let l = LOOK.with(|l| l.borrow().clone());
    if l.is_object() { l } else { json!({"꼴": "자동", "색": "#1B272B", "굵기": 0.25, "머리": "점"}) }
}
const NW: f64 = 46.0;
const NH: f64 = 5.2;
/// 글 칸 자리: 누른 곳이 글의 가까운 쪽 끝이 되게
fn box_at(t: [f64; 2], m: [f64; 2], pw: f64, ph: f64) -> [f64; 4] {
    let x = if m[0] >= t[0] { m[0] } else { m[0] - NW };
    [x.clamp(0.0, (pw - NW).max(0.0)), (m[1] - NH / 2.0).clamp(0.0, (ph - NH).max(0.0)), NW, NH]
}
fn ghost(sh: &Element, t: [f64; 2], m: Option<[f64; 2]>) {
    let g = q(".leadghost").unwrap_or_else(|| { let g = create("div", "leadghost"); g });
    if g.parent_element().map(|p| !p.is_same_node(Some(sh))).unwrap_or(true) { sh.append_child(&g).ok(); }
    let (pw, ph) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"])) }).unwrap_or((420.0, 297.0));
    let mut l = look();
    l["끝"] = json!([t]);
    let r = m.map(|m| box_at(t, m, pw, ph)).unwrap_or([t[0], t[1], 0.0, 0.0]);
    let mut h = if m.is_some() { svg_of([0.0; 4], &json!({"끝": []}), false) + &{ let pts = pas_core::lead::path(r, t, &l); format!(r##"<polyline points="{}" fill="none" stroke="#2F6FDE" stroke-width=".35"/><rect x="{}" y="{}" width="{}" height="{}" fill="rgba(47,111,222,.08)" stroke="#2F6FDE" stroke-width=".2" stroke-dasharray="1 .8"/>"##, pts.iter().map(|p| format!("{:.2},{:.2}", p[0], p[1])).collect::<Vec<_>>().join(" "), r[0], r[1], r[2], r[3]) } } else { String::new() };
    h += &format!(r##"<circle cx="{}" cy="{}" r=".9" fill="#2F6FDE"/>"##, t[0], t[1]);
    g.set_inner_html(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">{}</svg>"#, pw, ph, h));
}
/// 새 꺾쇠 칸 (명령 · 화면이 같이 씀)
fn make(a: &mut App, p: usize, t: [f64; 2], r: [f64; 4]) -> String {
    a.snap();
    let g = super::v269::snap(a, r);
    let k = a.new_block(p, "txt", w::LEAD_NAME, g);
    a.s.mm.insert(k.clone(), r);
    let mut d = look();
    d["종류"] = json!(KIND); d["끝"] = json!([t]);
    a.s.dat.insert(k.clone(), d);
    let z = a.top_z(p, &k) + 1;
    let mut st = json!({"lb": "숨김", "bd": "없음", "nobg": true, "ov": true, "fs": 8.0, "pdl": [0.4, 0.8, 0.4, 0.8], "wb": true, "z": z});
    setfont::start(&mut st);
    a.s.sty.insert(k.clone(), st);
    a.render_all(); a.save(); a.select(&k);
    k
}
pub fn edit_text(k: &str) {
    let k = k.to_string();
    let c = Closure::once_into_js(move || {
        if let Some(t) = blk(&k).and_then(|b| b.query_selector(":scope > .tx").ok().flatten()) { t.set_attribute("contenteditable", "true").ok(); let _ = he(&t).focus(); }
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 30);
}
/// 글을 쓴 뒤: 칸 높이를 글 높이에 맞춤 (선이 글 가운데 · 아래에 붙게)
pub fn fit(a: &mut App, k: &str) {
    if !a.s.dat.get(k).map(is_lead).unwrap_or(false) { return; }
    let Some(el) = blk(k) else { return };
    let (Some(tx), Some(sh)) = (el.query_selector(":scope > .tx").ok().flatten(), el.closest(".sheet").ok().flatten()) else { return };
    let Ok(rg) = doc().create_range() else { return };
    if rg.select_node_contents(&tx).is_err() { return; }
    let r = rg.get_bounding_client_rect();
    if r.height() < 1.0 { return; }
    let h = ((r.height() * a.mm_per_px(&sh) + 0.8) * 10.0).round() / 10.0;
    let mut m = super::v269::rect(a, k);
    if (m[3] - h).abs() < 0.15 { return; }
    m[3] = h.max(2.0);
    let g = super::v269::snap(a, m);
    a.s.mm.insert(k.into(), m); a.s.geo.insert(k.into(), g);
    a.geo(k);
}

// ───────────────────────── 고른 칸 패널 ─────────────────────────
pub fn panel(a: &App, k: &str) -> String {
    let Some(d) = a.s.dat.get(k).filter(|d| is_lead(d)) else { return String::new() };
    let on = |c: bool| if c { " on" } else { "" };
    let mut h = format!(r#"<div class="kp-sec">{} <small>{}</small></div><div class="pg2 seg3 ldrow">"#, w::LEAD_TITLE, w::LEAD_NOTE);
    let f = d["꼴"].as_str().unwrap_or("자동");
    for (v, ic, tip) in w::LEAD_FORMS { h += &format!(r#"<button class="sdbtn{}" data-ld="꼴|{}" title="{}">{}</button>"#, on(f == *v), v, tip, look::svg(ic)); }
    h += r#"</div><div class="pg2 seg3 ldrow">"#;
    let m = d["머리"].as_str().unwrap_or("점");
    for (v, ic, tip) in w::LEAD_HEADS { h += &format!(r#"<button class="sdbtn{}" data-ld="머리|{}" title="{}">{}</button>"#, on(m == *v), v, tip, look::svg(ic)); }
    let c = d["색"].as_str().map(|c| pal::hex_now(c)).unwrap_or("#1B272B".into());
    h += &format!(r#"</div><div class="pg2"><label class="pf2">{}<input type="color" data-ldi="색" value="{}"></label><label class="pf2">{}<input type="number" min="0.05" max="3" step="0.05" data-ldi="굵기" value="{}"><i>mm</i></label></div>
<div class="pg2"><label class="pf2 chk1"><input type="checkbox" data-ldi="밑줄"{}><span>{}</span></label><label class="pf2 chk1"><input type="checkbox" data-ldi="점선"{}><span>{}</span></label></div>
<div class="pg2"><button class="sdbtn" data-ld="더|" title="{}">{}</button>{}</div>"#,
        w::LEAD_COL, c, w::LEAD_W, d["굵기"].as_f64().unwrap_or(0.25), if d["밑줄"] == true { " checked" } else { "" }, w::LEAD_UNDER, if d["점선"] == true { " checked" } else { "" }, w::LEAD_DASH,
        w::LEAD_MORE_TIP, w::LEAD_MORE, if pas_core::lead::ends(d).len() > 1 { format!(r#"<button class="sdbtn" data-ld="덜|">{}</button>"#, w::LEAD_LESS) } else { String::new() });
    h
}
fn change(key: &str, v: Value) {
    with(|a| {
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| a.s.dat.get(k).map(is_lead).unwrap_or(false)).collect();
        if ks.is_empty() { return; }
        a.snap();
        for k in &ks {
            let r = super::v269::rect(a, k);
            let d = a.s.dat.get_mut(k).unwrap();
            match key {
                "더" => { let mut e = pas_core::lead::ends(d); let l = e.last().copied().unwrap_or([r[0] - 20.0, r[1]]); e.push([l[0] + 8.0, l[1] + 8.0]); d["끝"] = json!(e); }
                "덜" => { let mut e = pas_core::lead::ends(d); if e.len() > 1 { e.pop(); } d["끝"] = json!(e); }
                _ => if v.is_null() || v == false { if let Some(o) = d.as_object_mut() { o.remove(key); } } else { d[key] = v.clone(); }
            }
            let mut l = d.clone();
            if let Some(o) = l.as_object_mut() { o.remove("끝"); o.remove("종류"); }
            LOOK.with(|x| *x.borrow_mut() = l);
        }
        a.render_all(); a.save(); kan::draw_prop(a);
    });
}

pub fn wire() {
    if super::vq::print_win() { return; }
    // 위 도구줄 단추 (도장 앞)
    if q("#bLead").is_none() {
        if let Some(c) = q("#bStamp") {
            let b = create("button", ""); b.set_id("bLead"); b.set_attribute("type", "button").ok(); b.set_text_content(Some(w::LEAD_NAME));
            if let Some(p) = c.parent_node() { p.insert_before(&b, Some(&c)).ok(); }
            look::deco(&b);
            listen::<MouseEvent>(&b, "click", None, |_| start());
        }
    }
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let t = e.target();
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        if let Some(h) = closest(&t, "circle.lhd") {
            let (Some(b), Some(sh)) = (h.closest(".blk[data-k]").ok().flatten(), h.closest(".sheet").ok().flatten()) else { return };
            e.prevent_default(); e.stop_propagation();
            let k = data(&b, "k");
            if with(|a| hub::lock_of(&a.s, &k, a.page_of(&k)) != "자유").unwrap_or(true) { return; }
            HD.with(|d| *d.borrow_mut() = Some((k, data(&h, "i").parse().unwrap_or(0), sh, false)));
            return;
        }
        let Some(st) = ON.with(|o| o.borrow().clone()) else { return };
        if closest(&t, "header, #side, #ftb, .pop").is_some() { return; }
        e.prevent_default(); e.stop_propagation();
        if e.button() != 0 { set(None); toast(w::LEAD_STOP); return; }
        let Some(sh) = sheet_at(x, y) else { return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        match st {
            St8::Pick => { let Some(t) = with(|a| mm_at(a, &sh, x, y)) else { return }; set(Some(St8::Box { p, t })); ghost(&sh, t, None); toast(w::LEAD_2); }
            St8::Box { p: p0, t } => {
                if p != p0 { toast(w::LEAD_SAME); return; }
                let k = with(|a| { let pe = a.pan_eff(); let m = mm_at(a, &sh, x, y); let r = box_at(t, m, fv(&pe["w"]), fv(&pe["h"])); make(a, p, t, r) });
                set(None);
                if let Some(k) = k { edit_text(&k); toast(w::LEAD_DONE); }
            }
        }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let hd = HD.with(|d| d.borrow().clone());
        if let Some((k, i, sh, moved)) = hd {
            e.stop_propagation();
            with(|a| {
                if !moved { a.snap(); HD.with(|d| if let Some(d) = d.borrow_mut().as_mut() { d.3 = true; }); }
                let mut m = mm_at(a, &sh, x, y);
                let r = super::v269::rect(a, &k);
                if let Some(d) = a.s.dat.get_mut(&k) {
                    // Shift = 글 가운데 높이에 맞춰 곧은 선
                    if e.shift_key() { m[1] = ((r[1] + r[3] / 2.0) * 10.0).round() / 10.0; }
                    d["끝"][i] = json!(m);
                }
                draw(a);
            });
            return;
        }
        if let Some(St8::Box { p, t }) = ON.with(|o| o.borrow().clone()) {
            let Some(sh) = sheet_of(p) else { return };
            if let Some(m) = with(|a| mm_at(a, &sh, x, y)) { ghost(&sh, t, Some(m)); }
        }
    });
    hub::cap::<PointerEvent>("pointerup", |e| {
        let Some((k, _, _, moved)) = HD.with(|d| d.borrow_mut().take()) else { return };
        e.stop_propagation();
        if moved { with(|a| { a.render_all(); a.save(); if let Some(el) = blk(&k) { cls(&el, "edited", a.edited(&k)); } }); }
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && on() { e.stop_propagation(); set(None); toast(w::LEAD_STOP); } });
    if let Some(side) = q("#side") {
        listen::<MouseEvent>(&side, "click", None, |e| {
            let Some(b) = closest(&e.target(), "[data-ld]") else { return };
            let v = data(&b, "ld");
            let Some((k, v)) = v.split_once('|') else { return };
            change(k, json!(v));
        });
        listen::<web_sys::Event>(&side, "change", None, |e| {
            let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let Some(k) = t.get_attribute("data-ldi") else { return };
            let v = match k.as_str() { "밑줄" | "점선" => json!(t.checked()), "굵기" => match t.value().parse::<f64>() { Ok(f) => json!(f.clamp(0.05, 3.0)), _ => return }, _ => json!(t.value()) };
            change(&k, v);
        });
    }
}
