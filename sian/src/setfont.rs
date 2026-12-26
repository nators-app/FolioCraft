//! 설정 창 「글꼴과 색」 — 이 PC의 모든 문서에 걸치는 것: 대표 글꼴 · 자주 쓰는 글꼴 · 새 문서의 색
//! pas-fonts = {"대표": 이름(빈 글 = 기본), "자주": [이름…]} · pas-pal = 색 프리셋 하나. 둘 다 화면설정.json으로 남고 문서에는 안 들어감.
//! 대표 글꼴은 「새로 만드는 글 칸」의 꾸밈에만 적음. 이미 만든 칸 · 저장본에서 가져온 칸은 건드리지 않음
use super::*;
use pas_core::pal as cp;
use setwin::{btn, note, row};

const FONTS: &str = "pas-fonts";
const PAL: &str = "pas-pal";
const BASE: &str = "Pretendard";
const FIRST: [&str; 6] = [BASE, "Noto Sans KR", "맑은 고딕", "나눔고딕", "나눔명조", "바탕"];

fn clean(n: &str) -> String { n.chars().filter(|c| !c.is_control() && !"\"'\\;{}<>".contains(*c)).collect::<String>().trim().chars().take(80).collect() }
fn read() -> Value { serde_json::from_str::<Value>(&view::get(FONTS, "{}")).ok().filter(|v| v.is_object()).unwrap_or(json!({})) }
fn write(v: &Value) { view::put(FONTS, &v.to_string()); }
/// 대표 글꼴 (정하지 않았으면 빈 글)
pub fn rep() -> String { clean(read()["대표"].as_str().unwrap_or("")) }
/// 이 PC의 자주 쓰는 글꼴
pub fn often() -> Vec<String> { often_of(&read()) }
fn often_of(v: &Value) -> Vec<String> {
    let Some(a) = v["자주"].as_array() else { return FIRST.iter().map(|s| s.to_string()).collect() };
    let mut o: Vec<String> = vec![];
    for n in a.iter().filter_map(|x| x.as_str()).map(clean) { if !n.is_empty() && !o.contains(&n) { o.push(n); } }
    o
}
pub fn set_rep(n: &str) { let mut v = read(); let n = clean(n); v["대표"] = json!(if n == BASE { "" } else { &n }); write(&v); changed(); }
pub fn often_add(n: &str) { let n = clean(n); let mut l = often(); if n.is_empty() || l.contains(&n) { return; } l.push(n); put_often(l); }
pub fn often_drop(n: &str) { let mut l = often(); l.retain(|x| x != n); put_often(l); }
fn put_often(l: Vec<String>) { let mut v = read(); v["자주"] = json!(l); write(&v); changed(); }
fn changed() { setwin::again("font"); with(|a| kan::draw_prop(a)); }

/// 새 글 칸의 꾸밈에 대표 글꼴을 적음 (글꼴이나 글자 스타일이 이미 있으면 그대로)
pub fn start(st: &mut Value) { start_with(st, &rep()); }
fn start_with(st: &mut Value, rep: &str) {
    if rep.is_empty() || !st["ff"].is_null() || !st["ts"].is_null() { return; }
    if !st.is_object() { *st = json!({}); }
    st["ff"] = json!(rep);
}
/// 이 PC에 깔려 있는지 — 글자 너비를 재어 봄 (목록을 받지 못하는 때에도 됨). 문서에 든 Pretendard는 늘 있음
fn have(n: &str) -> bool {
    if n.is_empty() || n == BASE { return true; }
    let Some(b) = doc().body() else { return true };
    let s = create("span", ""); s.set_text_content(Some("가나다라마 mmmWWWiil 0123"));
    for (k, v) in [("position", "absolute"), ("visibility", "hidden"), ("white-space", "nowrap"), ("font-size", "72px"), ("left", "0"), ("top", "0")] { css(&s, k, v); }
    if b.append_child(&s).is_err() { return true; }
    let w = |f: &str| { css(&s, "font-family", f); he(&s).offset_width() };
    let r = ["monospace", "serif", "sans-serif"].iter().any(|g| w(&format!("\"{}\",{}", n, g)) != w(g));
    s.remove(); r
}

// ───────────────────────── 새 문서의 색 ─────────────────────────
fn norm(p: &Value) -> Option<Value> {
    if p["색"].as_array().map(|a| a.len()) != Some(cp::N) { return None; }
    let name = p["이름"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("프리셋 1");
    Some(json!({"이름": name, "색": cp::colors(p), "역할": cp::roles(p), "제한": p["제한"].as_u64().unwrap_or(0).min(10), "기준": sv(&p["기준"])}))
}
/// 이 PC에 정해 둔 새 문서 색 (없으면 처음 색)
pub fn pal() -> Option<Value> { serde_json::from_str::<Value>(&view::get(PAL, "null")).ok().and_then(|p| norm(&p)) }
/// 프리셋 하나를 새 문서의 색으로
pub fn pal_keep(p: &Value) { if let Some(p) = norm(p) { view::put(PAL, &p.to_string()); toast(&format!("이제 새 문서는 「{}」 색으로 시작합니다", sv(&p["이름"]))); setwin::again("font"); } }

// ───────────────────────── 갈래 ─────────────────────────
fn dots(p: &Value) -> String { format!(r#"<span class="pals">{}<em>{}</em></span>"#, cp::colors(p).iter().take(cp::usable(p)).map(|c| format!(r#"<i style="background:{}"></i>"#, c)).collect::<String>(), esc(&sv(&p["이름"]))) }
fn only_here() -> Vec<String> { let pc = often(); style::doc_fav().into_iter().filter(|f| !pc.contains(f)).collect() }
pub fn draw() {
    let Some(host) = q("#setq-font .setin") else { return };
    let at = doc().active_element().filter(|a| host.contains(Some(a))).map(|a| a.id()).filter(|i| !i.is_empty());
    let (r, l) = (rep(), often());
    let shown = if r.is_empty() { BASE.to_string() } else { r.clone() };
    let mut opts = vec![shown.clone()]; for f in std::iter::once(BASE.to_string()).chain(l.iter().cloned()) { if !opts.contains(&f) { opts.push(f); } }
    let opts: String = opts.iter().map(|f| format!(r#"<option value="{}"{}>{}{}</option>"#, esc(f), if *f == shown { " selected" } else { "" }, esc(f), if f == BASE { " (기본)" } else { "" })).collect();
    let fam = |f: &str| format!("font-family:'{}',sans-serif", esc(f));
    let mut h = row("대표 글꼴", &format!(r#"<select id="setRep" aria-label="대표 글꼴">{}</select>{}"#, opts, btn("frep", "글꼴 고르기")), &format!(r#"<p class="fsm" style="{}">가나다라 ABC 0123</p>{}{}"#, fam(&shown),
        if have(&r) { "" } else { r#"<p class="er" role="alert">이 PC에 없는 글꼴이라 다른 글꼴로 보입니다. 글꼴을 깔거나 다른 글꼴을 골라 주세요.</p>"# }, note("앞으로 새로 만드는 글 칸이 이 글꼴로 시작합니다. 이미 만든 칸은 그대로입니다.")));
    let li: String = l.iter().map(|f| format!(r#"<li><span style="{}">{}</span><button type="button" data-set="fdrop" data-f="{}" aria-label="{} 빼기">빼기</button></li>"#, fam(f), esc(f), esc(f), esc(f))).collect();
    h += &row("자주 쓰는 글꼴", &if li.is_empty() { "<span>아직 없습니다. 추가하면 글꼴 고르기에 먼저 보입니다.</span>".to_string() } else { format!(r#"<ul class="fl">{}</ul>"#, li) }, &format!(r#"<div class="line mt">{}</div>{}"#, btn("fadd", "글꼴 추가"), note("이 PC의 모든 문서에서 보입니다.")));
    let here = only_here();
    if !here.is_empty() { h += &row("이 문서에만", &format!("<span>{}</span>{}", esc(&here.join(", ")), btn("fpc", "이 PC에도 추가")), ""); }
    let (new, now) = (pal(), pal::preset_for(&pal::cur_bundle()));
    h += r#"<h4 id="setColor">색 프리셋</h4>"#;
    h += &row("새 문서 색", &format!("{}{}{}", dots(&new.clone().unwrap_or_else(|| cp::fresh("처음 색"))), if new.is_some() { btn("pal0", "처음 색으로") } else { String::new() }, btn("palnew", "지금 문서 색으로 바꾸기")), &note("앞으로 새로 만드는 문서가 이 색으로 시작합니다."));
    h += &row("이 문서 색", &format!("{}{}{}", dots(&now), btn("paladd", "새 문서 색 가져오기"), btn("pal", "프리셋 고치기")), &note("가져오면 이 문서의 프리셋 목록에 하나 더해집니다. 칸 색은 그대로입니다."));
    host.set_inner_html(&h);
    if let Some(e) = at.and_then(|i| q(&format!("#{}", i))) { let _ = he(&e).focus(); }
}
pub fn to_color() { if let Some(h) = q("#setColor") { h.scroll_into_view(); } }
/// 이 갈래의 단추
pub fn act(x: &str, b: &Element) {
    match x {
        "frep" => style::font_browser("rep"),
        "fadd" => style::font_browser("fav"),
        "fdrop" => often_drop(&data(b, "f")),
        "fpc" => for f in only_here() { often_add(&f); },
        "palnew" => pal_keep(&pal::preset_for(&pal::cur_bundle())),
        "pal0" => { view::put(PAL, "null"); draw(); }
        "paladd" => bring(),
        _ => {}
    }
}
/// 새 문서 색을 이 문서의 프리셋 하나로 더함
pub fn bring() { let n = pal::add_one(pal().unwrap_or_else(|| cp::fresh("처음 색"))); toast(&format!("이 문서의 색 프리셋에 「{}」을(를) 더했습니다", n)); setwin::again("font"); }
pub fn wire(d: &Element) {
    listen::<web_sys::Event>(d, "change", None, |e| {
        if let Some(s) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()).filter(|s| s.id() == "setRep") { set_rep(&s.value()); }
    });
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn new_box_takes_the_font() {
        let f = |mut st: Value, r: &str| { start_with(&mut st, r); st };
        assert_eq!(f(json!({"fs": 9}), "나눔명조"), json!({"fs": 9, "ff": "나눔명조"}));
        assert_eq!(f(Value::Null, "바탕"), json!({"ff": "바탕"}));
        assert_eq!(f(json!({"ts": "본문"}), "바탕"), json!({"ts": "본문"})); assert_eq!(f(json!({"ff": "돋움"}), "바탕"), json!({"ff": "돋움"})); assert_eq!(f(json!({}), ""), json!({}));
    }
    #[test] fn lists_and_presets_are_checked() {
        assert_eq!(often_of(&json!({})).len(), 6); assert!(often_of(&json!({"자주": []})).is_empty());
        assert_eq!(often_of(&json!({"자주": ["바탕", "바탕", "", 3, "나쁜';이름"]})), ["바탕", "나쁜이름"]);
        assert!(norm(&json!({"색": ["#111111"]})).is_none()); let p = norm(&cp::fresh("가")).unwrap(); assert_eq!(p["색"].as_array().unwrap().len(), cp::N); assert_eq!(p["이름"], "가");
    }
}
