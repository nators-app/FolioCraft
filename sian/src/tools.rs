//! v2.6.17 왼쪽 편집 도구 모음 — 작가 12-24: 「메뉴를 편집해서 포토샵이나 일러스트처럼 좌측에 편집 도구모음을 넣었으면함」
//! 단추 하나 = 명령어 하나 (cwords::TOOLS 표). 같은 일을 명령어 창에서도 그대로 함
use super::*;
use super::cwords as c;

const COLS: &[(&str, &str, &str)] = &[("bg", c::T_FILL, "COLOR"), ("fg", c::T_TEXT, "TEXTCOLOR"), ("ln", c::T_LINE, "STROKE")];
pub fn toggle() {
    let Some(b) = doc().body() else { return };
    let hide = !has(&b, "noltb");
    view::put("pas-ltb", if hide { "0" } else { "1" });
    // v2.6.28 떼어 둔 창이면 그 창을 여닫음
    if hide { detach::hide("ltb"); } else if detach::waiting("ltb") { detach::go("ltb", None); }
    show();
}
/// 적어 둔 대로 보이고 숨김 (떼어 두었는데 창이 닫혀 있으면 숨김)
pub fn show() { if let Some(b) = doc().body() { cls(&b, "noltb", view::get("pas-ltb", "1") == "0" || detach::waiting("ltb")); } }
/// 지금 하는 명령의 단추를 켬
pub fn sync(id: &str) {
    for b in qa(".ltb [data-cmd]") { let on = data(&b, "cmd").split(' ').next() == Some(id) && !id.is_empty(); cls(&b, "on", on); b.set_attribute("aria-pressed", if on { "true" } else { "false" }).ok(); }
    if let Some(s) = q(".ltb [data-act=\"select\"]") { cls(&s, "on", id.is_empty()); }
}
/// 색 견본 아이콘을 고른 칸의 색으로
pub fn draw(a: &App) {
    let st = multi::targets(a).first().map(|k| style::effective(a, k)).unwrap_or(Value::Null);
    let line = st["bs"].as_object().and_then(|o| o.values().find_map(|v| v.as_str())).and_then(|s| s.split_whitespace().nth(1).map(|x| x.to_string())).or(if matches!(st["bd"].as_str(), None | Some("없음")) { None } else { st["bc"].as_str().map(|x| x.to_string()).or(Some("#C9D0D2".into())) });
    for (k, v) in [("bg", if st["nobg"] == true { None } else { st["bg"].as_str().map(|x| x.to_string()) }), ("fg", st["fg"].as_str().map(|x| x.to_string())), ("ln", line)] {
        let Some(e) = q(&format!(".ltb [data-col=\"{}\"] i", k)) else { continue };
        let v = v.map(|v| pal::hex_now(&v)).filter(|v| !v.is_empty());
        cls(&e, "no", v.is_none());
        css(&e, "--c", v.as_deref().unwrap_or("transparent"));
    }
}
pub fn pop(b: &Element, kind: &str) {
    let p = q("#ltPop").unwrap_or_else(|| {
        let p = create("div", ""); p.set_id("ltPop"); doc().body().unwrap().append_child(&p).ok();
        listen::<MouseEvent>(&p, "click", None, |e| {
            let Some(s) = closest(&e.target(), "[data-lc]") else { return };
            apply(&q("#ltPop").map(|p| data(&p, "for")).unwrap_or_default(), &data(&s, "lc")); shut();
        });
        listen::<web_sys::Event>(&p, "change", None, |e| { if let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) { apply(&q("#ltPop").map(|p| data(&p, "for")).unwrap_or_default(), &i.value().to_uppercase()); shut(); } });
        p
    });
    if has(&p, "on") && data(&p, "for") == kind { shut(); return; }
    p.set_attribute("data-for", kind).ok();
    let name = COLS.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or("");
    let mut h = format!("<b>{}</b><div>", name);
    for i in pal::list() { h += &format!(r#"<button type="button" data-lc="${}" title="{}" style="background:{}"></button>"#, i.0, esc(&i.1), i.2); }
    h += "</div><div>";
    for o in c::O_COL { h += &format!(r#"<button type="button" data-lc="{}" title="{}" class="{}" style="background:{}"></button>"#, o.2, o.1, if o.2.is_empty() { "no" } else { "" }, if o.2.is_empty() { "transparent" } else { o.2 }); }
    h += &format!(r##"</div><label>{} <input type="color" value="#2F6FDE"></label>"##, c::T_MORE);
    p.set_inner_html(&h); detach::home(&p, b); cls(&p, "on", true);
    let r = b.get_bounding_client_rect();
    let ph = p.get_bounding_client_rect().height();
    css(&p, "left", &format!("{}px", (r.right() + 8.0).min(detach::size_at(b).0 - p.get_bounding_client_rect().width() - 4.0).max(4.0))); css(&p, "top", &format!("{}px", (r.top() - 20.0).min(detach::size_at(b).1 - ph - 8.0).max(4.0)));
}
pub fn shut() { if let Some(p) = q("#ltPop") { cls(&p, "on", false); } }
fn apply(kind: &str, col: &str) {
    if with(|a| multi::targets(a).is_empty()).unwrap_or(true) { toast(c::PICK); return; }
    match kind { "bg" => draw::fill(col), "fg" => draw::text_color(col), _ => draw::stroke(if col.is_empty() { Some(0.0) } else { None }, Some(col)) }
}
pub fn wire() {
    let Some(b) = q("#board") else { return };
    let e = create("div", "ltb"); e.set_attribute("role", "toolbar").ok(); e.set_attribute("aria-label", c::T_BAR).ok(); e.set_attribute("aria-orientation", "vertical").ok();
    let mut h = String::new();
    for (act, ic, name, cmd) in c::TOOLS {
        if act.is_empty() { h += "<hr>"; continue; }
        let id = cmd.split(' ').next().unwrap_or("");
        let key = cline::base().into_iter().find(|k| k.id == id).and_then(|k| k.keys.first().cloned()).map(|k| format!(" ({})", k)).unwrap_or_default();
        h += &format!(r#"<button type="button" data-act="{}"{} title="{}{}" aria-label="{}">{}</button>"#, act, if cmd.is_empty() { String::new() } else { format!(r#" data-cmd="{}""#, cmd) }, name, key, name, look::svg(ic));
    }
    h += "<hr>";
    for (k, n, _) in COLS { h += &format!(r#"<button type="button" data-col="{}" title="{}" aria-label="{}"><i class="{} no"></i></button>"#, k, n, n, k); }
    h += &format!(r#"<button type="button" class="ltf" data-act="fold" title="{}" aria-label="{}">{}</button>"#, c::T_HIDE, c::T_HIDE, look::svg("chevl"));
    e.set_inner_html(&h);
    let t = create("button", ""); t.set_id("ltOpen"); t.set_attribute("type", "button").ok(); t.set_attribute("title", c::T_SHOW).ok(); t.set_attribute("aria-label", c::T_SHOW).ok(); t.set_inner_html(&look::svg("chevr"));
    let body = doc().body().unwrap();
    b.before_with_node_1(&e).ok(); body.append_child(&t).ok();
    listen::<MouseEvent>(&t, "click", None, |_| toggle());
    listen::<MouseEvent>(&e, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-col]") { pop(&b, &data(&b, "col")); return; }
        let Some(b) = closest(&t, "[data-act]") else { return };
        match data(&b, "act").as_str() {
            "cmd" => { let c = data(&b, "cmd"); if cline::running().is_some() && cline::running().as_deref() == c.split(' ').next() { cline::stop(true); } else { cline::start(&c); } }
            "select" => { cline::stop(true); with(|a| if a.mode != Mode::Blk { a.set_mode(Mode::Blk); }); }
            "snap" => snapto::act("t"),
            "fold" => toggle(),
            _ => {}
        }
    });
    snapto::draw(); sync("");
    show();
}
