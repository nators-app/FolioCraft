//! v2.6.21 칸 크기를 바꿀 때 안의 표 · 글도 함께 · 표 간격 한 번에 고치기
//! 작가 12-25: 「표가 같이 줄어들지는 않네. 혹시 이것도 옵션으로 표가 같이 줄게끔 설정할 수 있는지」 「사이간격 조정도 되나? 표처럼 작용」
//! - 고르는 값 셋: 그대로 · 표 간격만(처음 값) · 글자까지. 문서가 아니라 이 컴퓨터에 기억함 (문서 형식은 그대로)
//! - 늘 처음 크기에서 셈하므로 끄는 동안 값이 조금씩 틀어지지 않음. 도형은 칸을 따라 저절로 늘고 줄어 손대지 않음
use super::*;
use super::words as w;
use super::mover::At;
use pas_core::follow as f;

const KEY: &str = "pas-inner";
fn mode() -> String { view::get(KEY, "간격") }

/// 안의 내용까지 담은 처음 자리
pub fn at(a: &App, k: &str) -> At {
    let mut o = mover::at(a, k);
    o.dat = a.s.dat.get(k).filter(|d| goes(d)).cloned();
    o.rt = a.s.rt.get(k).cloned();
    o
}
pub fn hold(a: &App, ks: &[String]) -> Vec<At> { ks.iter().map(|k| at(a, k)).collect() }
/// 크기를 따라가는 자료: 그대로 그리는 표 · 복합 칸 · 글자 크기를 정한 자료
fn goes(d: &Value) -> bool { !v2614::is_shape(d) && !note::is_lead(d) && d["종류"].is_string() }
fn flat(d: &Value) -> bool { tbl::is_flat(d["종류"].as_str().unwrap_or("")) }
/// 칸 r 안에서 표가 놓이는 너비 · 높이 (이름 자리를 뺌)
fn room(a: &App, k: &str, d: &Value, r: [f64; 4]) -> [f64; 2] { [r[2], (r[3] - kan::lab_h(a, k, d["종류"].as_str().unwrap_or(""))).max(0.5)] }

/// 처음 자리 o에서 지금 크기로 바뀐 만큼 안의 내용을 맞춤. flip = Ctrl (글자까지 ↔ 표 간격만)
pub fn go(a: &mut App, o: &At, flip: bool) {
    let m = mode();
    let m = if !flip { m.as_str() } else if m == "모두" { "간격" } else { "모두" };
    let r = v269::seen(a, &o.k);
    let (fx, fy) = (ratio(o.r[2], r[2]), ratio(o.r[3], r[3]));
    let (mut dat, mut sty, mut rt) = (o.dat.clone(), o.sty.clone(), o.rt.clone());
    if m != "그대로" && (fx != 1.0 || fy != 1.0) {
        if let Some(d) = dat.as_mut().filter(|d| d["표꼴"].is_object()) { let (p, q) = (room(a, &o.k, d, o.r), room(a, &o.k, d, r)); f::shape(d, p, q); }
        // 한쪽만 바꾸면 줄어든 쪽에 맞춤 (한쪽만 키우면 글자는 그대로)
        if m == "모두" { letters(a, o, &mut dat, &mut sty, &mut rt, fx.min(fy)); }
    }
    let mut ch = false;
    if o.dat.is_some() && a.s.dat.get(&o.k) != dat.as_ref() { ch = true; a.s.dat.insert(o.k.clone(), dat.unwrap_or(Value::Null)); }
    if a.s.sty.get(&o.k) != sty.as_ref() { ch = true; put_or(&mut a.s.sty, &o.k, sty); }
    let rt_ch = a.s.rt.get(&o.k) != rt.as_ref();
    if rt_ch { put_or(&mut a.s.rt, &o.k, rt); }
    if ch || rt_ch { show(a, &o.k, rt_ch); }
}
fn ratio(p: f64, q: f64) -> f64 { if p > 0.0 && q > 0.0 && (p - q).abs() > 0.0005 { q / p } else { 1.0 } }
fn put_or(m: &mut std::collections::BTreeMap<String, Value>, k: &str, v: Option<Value>) { match v { Some(v) => { m.insert(k.into(), v); } None => { m.remove(k); } } }
fn letters(a: &App, o: &At, dat: &mut Option<Value>, sty: &mut Option<Value>, rt: &mut Option<Value>, r: f64) {
    if r == 1.0 { return; }
    // 글자 크기를 정하지 않은 칸은 지금 보이는 크기에서 (칸 글 · 그대로 그리는 표)
    let eff = style::effective(a, &o.k);
    let mut st = sty.take().filter(|s| s.is_object()).unwrap_or(json!({}));
    if st["fs"].is_null() {
        let base = eff["fs"].as_f64().or_else(|| match dat.as_ref() {
            Some(d) if flat(d) => if d["글크기"].is_number() { None } else { Some(6.5) }, // 시안틀 .dat 6.5pt
            Some(_) => None,
            None => blk(&o.k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).filter(|t| !t.text_content().unwrap_or_default().trim().is_empty()).map(|t| data(&t, "fs0").trim_end_matches("pt").parse().unwrap_or(7.5)),
        });
        if let Some(b) = base { st["fs"] = json!(b); }
    }
    f::style(&mut st, r);
    *sty = st.as_object().filter(|m| !m.is_empty()).map(|m| Value::Object(m.clone()));
    if let Some(d) = dat.as_mut() { f::text(d, r); }
    if let Some(x) = rt.as_mut() { f::runs(x, r); }
}
fn show(a: &App, k: &str, rt: bool) {
    if rt { a.render_some([k.to_string()].into_iter().collect()); return; }
    if let Some(el) = blk(k) { kan::render(a, k, &el); kan::apply_sty(a, k, &el); }
}
/// 여러 칸을 한 번에 (다시 그리기 · 저장은 부른 쪽이)
pub fn all(a: &mut App, os: &[At]) { for o in os { go(a, o, false); } }
/// 끌기를 취소할 때 안의 내용도 처음으로
pub fn back(a: &mut App, o: &At) {
    let mut ch = false;
    if let Some(d) = &o.dat { if a.s.dat.get(&o.k) != Some(d) { a.s.dat.insert(o.k.clone(), d.clone()); ch = true; } }
    let rt = o.rt.is_some() && a.s.rt.get(&o.k) != o.rt.as_ref();
    if rt { put_or(&mut a.s.rt, &o.k, o.rt.clone()); }
    if ch || rt { a.geo(&o.k); show(a, &o.k, rt); }
}
/// 안의 표가 칸이나 셀보다 큰지 (이미 그려진 화면에서 잼)
fn over(k: &str) -> bool {
    let Some(d) = blk(k).and_then(|e| e.query_selector(":scope > .dat").ok().flatten()) else { return false };
    let Some(t) = d.query_selector(":scope > table.e-mm").ok().flatten() else { return false };
    let (b, c) = (he(&d), he(&t));
    c.offset_height() > b.client_height() + 2 || c.offset_width() > b.client_width() + 2 || qa_in(&t, "td, th").iter().any(|x| x.scroll_width() > x.client_width() + 2)
}
/// 표가 함께 바뀌었는데 글이 넘치면 알림
pub fn tell(a: &App, os: &[At]) {
    if os.iter().any(|o| o.dat.is_some() && a.s.dat.get(&o.k) != o.dat.as_ref() && over(&o.k)) { toast(w::IN_OVER); }
}

// ───────────────────────── 칸 설정 ─────────────────────────
pub fn mode_html() -> String {
    let m = mode();
    let b: String = w::IN_MODES.iter().map(|(v, t, tip)| format!(r#"<button class="{}" data-in="{}" aria-pressed="{}" title="{}">{}</button>"#, if *v == m { "on" } else { "" }, v, *v == m, tip, t)).collect();
    format!(r#"<div class="v9note">{}</div><div class="gdsw" role="group" title="{}">{}</div>"#, w::IN_TITLE, w::IN_NOTE, b)
}
/// 「표」 부분의 표 간격 (종류가 표인 칸)
pub fn tbl_html(d: &Value) -> String {
    if d["종류"] != "표" { return String::new(); }
    let mm = d["표꼴"].is_object();
    let mut h = format!(r#"<div class="kp-sec">{}</div>"#, w::TG_TITLE);
    if mm {
        h += r#"<div class="pg2 seg3">"#;
        for (v, t, tip) in [("fit", w::TG_FIT, w::TG_FIT_TIP), ("열", w::TG_COL, w::TG_COL_TIP), ("줄", w::TG_ROW, w::TG_ROW_TIP)] { h += &format!(r#"<button class="sdbtn" data-tg="{}" title="{}">{}</button>"#, v, tip, t); }
        h += "</div>";
    } else { h += &format!(r#"<div class="v9note">{}</div>"#, w::TG_AUTO); }
    h += r#"<div class="pg2 mmr">"#;
    for (v, t) in w::TG_FIELDS {
        let side = v == "좌우";
        let now = match v { "열" | "줄" if !mm => continue, "열" | "줄" => f::same(d, v), _ => f::pad_same(d, side) };
        h += &format!(r#"<label class="pf2">{}<input type="number" min="0" step="0.5" data-tgi="{}" value="{}" placeholder="{}"><i>mm</i></label>"#, t, v, now.map(kan::fmt_mm).unwrap_or_default(), w::TG_MIX);
    }
    h + "</div>"
}
/// 고른 표들에 고침 하나 (바뀐 것이 없으면 되돌리기에 남기지 않음)
fn edit(a: &mut App, op: &str, v: Option<f64>) {
    let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| a.s.dat.get(k).map(|d| d["종류"] == "표").unwrap_or(false)).collect();
    if let Some(lv) = ks.iter().map(|k| hub::lock_of(&a.s, k, a.page_of(k))).find(|l| *l == "잠김" || *l == "글만") { toast(w::lock_move_toast(lv)); kan::draw_prop(a); return; }
    let was = hold(a, &ks);
    let mut new = vec![];
    for o in &was {
        let (mut dat, mut sty, mut rt) = (o.dat.clone(), o.sty.clone(), o.rt.clone());
        let Some(d) = dat.as_mut() else { continue };
        let none = if d["표꼴"].is_object() { [0.0; 4] } else if d["원래"] == "엑셀 붙여넣기" { [0.7, 1.1, 0.7, 1.1] } else { [0.6, 0.8, 0.6, 0.8] };
        match op {
            "fit" => { let to = room(a, &o.k, d, o.r); let r = f::fit(d, to); if mode() == "모두" { letters(a, o, &mut dat, &mut sty, &mut rt, r); } }
            "열" | "줄" => f::even(d, op, v),
            _ => if let Some(v) = v { f::pad(d, op == "좌우", v, none) },
        }
        if dat != o.dat || sty != o.sty || rt != o.rt { new.push((o.k.clone(), dat, sty, rt)); }
    }
    if new.is_empty() { kan::draw_prop(a); return; }
    a.snap();
    for (k, dat, sty, rt) in new { if let Some(d) = dat { a.s.dat.insert(k.clone(), d); } put_or(&mut a.s.sty, &k, sty); put_or(&mut a.s.rt, &k, rt); }
    a.render_all(); a.save(); kan::draw_prop(a);
    tell(a, &was);
}
pub fn wire() {
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-in]") { view::put(KEY, &data(&b, "in")); with(|a| kan::draw_prop(a)); return; }
        if let Some(b) = closest(&t, "[data-tg]") { let op = data(&b, "tg"); with(|a| edit(a, &op, None)); }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(op) = t.get_attribute("data-tgi") else { return };
        let v = t.value().trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
        with(|a| if v.is_some() { edit(a, &op, v) } else { kan::draw_prop(a) });
    });
}
