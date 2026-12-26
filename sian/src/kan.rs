//! 칸 · 레이아웃 도구 (시안 v8)
//! - 판 설정: 칸 간격(가로 · 세로) · 여백 · 머리 칸(높이 · 글자 · 정렬 · 색) · 판 색 — 바꾸면 모든 쪽이 바로 다시 놓임
//! - 칸 속성: 이름 · 바탕 · 글씨 · 글자 크기 · 테두리 · 자료 칸(면적표 · 건축개요 · 타임라인 · 복합)
//! - 자료 칸은 엑셀에서 복사해 붙여 넣거나 .xlsx · .csv 파일을 읽어 표를 프로그램이 그림(합계 · 비율 · 건폐율 · 용적률 계산)
//! - 칸 견본 만들기(격자 위에 그려서 복합 칸 · 묶음 칸) · 내 견본 라이브러리(레이아웃 저장 · 분류 · 지우기 · 내보내기 · 불러오기)
use super::*;
#[path = "../../src/tabread.rs"] mod tabread;
pub use tabread::*;

pub const MINE: &str = "★ 내 견본";
const LCATS: [&str; 11] = ["공통", "오프닝", "콘셉트", "배치", "평면 · 단면", "특화", "단계 비교", "감리 · 타임라인", "도면 도서", "마무리", "기타"];
const LIB_KEY: &str = "pas-lib-v1";

fn inp(id: &str) -> Option<HtmlInputElement> { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) }
fn selv(id: &str) -> String { q(id).and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| s.value()).unwrap_or_default() }
fn inv(id: &str) -> String { inp(id).map(|i| i.value()).unwrap_or_default() }
pub fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
pub fn fmt_mm(x: f64) -> String { let s = format!("{:.2}", x); s.trim_end_matches('0').trim_end_matches('.').to_string() }

// ───────────────────────── 꾸밈 (바탕 · 글씨 · 글자 · 테두리) ─────────────────────────
/// 글 모양(한글 프로그램의 「글자 모양 · 문단 모양」) — 칸 꾸밈 안에 같이 둠
/// fw 굵게 · fi 기울임 · fu 밑줄 · ls 자간(%) · ff 글꼴 · ta 정렬 · lh 줄 간격(%) · va 세로 정렬 · pd 안쪽 여백(mm) · ti 들여쓰기(mm)
pub const TXT_KEYS: [&str; 11] = ["fw", "fi", "fu", "ls", "ff", "ta", "lh", "va", "pd", "ti", "tp"];
/// v2.6.3: 그림 맞춤 · 둥글기 · 투명도 · 글자 스타일 → 배치표 「칸꾸밈」
pub const B_KEYS: [&str; 4] = ["fit", "rad", "op", "ts"];
pub fn sty_of_block(b: &Value) -> Option<Value> {
    let mut o = Map::new();
    for (pk, k) in [("배경", "bg"), ("글씨", "fg"), ("테두리", "bd")] { if let Some(v) = b.get(pk).filter(|v| v.is_string()) { o.insert(k.into(), v.clone()); } }
    if b.get("글자꾸밈").is_some() { if let Some(v) = b.get("글자").filter(|v| v.is_number()) { o.insert("fs".into(), v.clone()); } }
    if let Some(z) = b.get("순서").and_then(|v| v.as_i64()) { o.insert("z".into(), json!(z)); }
    if let Some(g) = b.get("글모양").and_then(|v| v.as_object()) { for k in TXT_KEYS { if let Some(v) = g.get(k).filter(|v| !v.is_null()) { o.insert(k.into(), v.clone()); } } }
    if let Some(v) = b.get("테두리색").filter(|v| v.is_string()) { o.insert("bc".into(), v.clone()); }
    if b.get("이름보이기").and_then(|v| v.as_bool()) == Some(false) { o.insert("lb".into(), json!("숨김")); }
    if b.get("이름보이기").and_then(|v| v.as_str()) == Some("자리만") { o.insert("lb".into(), json!("자리만")); } // v2.6.13
    if let Some(g) = b.get("그림설명").and_then(|v| v.as_object()) { for k in CAP_KEYS { if let Some(v) = g.get(k).filter(|v| !v.is_null()) { o.insert(k.into(), v.clone()); } } }
    if let Some(g) = b.get("칸꾸밈").and_then(|v| v.as_object()) { let _ = B_KEYS; for (k, v) in g { if !v.is_null() && !pas_core::doc::STY_NAMED.contains(&k.as_str()) { o.insert(k.clone(), v.clone()); } } }
    if o.is_empty() { None } else { Some(Value::Object(o)) }
}
pub fn dat_of_block(b: &Value, k: &str) -> Option<Value> {
    let mut d = b.get("자료").filter(|v| v.is_object())?.clone();
    if let Some(ps) = d.get_mut("칸").and_then(|v| v.as_array_mut()) {
        for (j, p) in ps.iter_mut().enumerate() { if p.get("그림").map(|g| g.is_object()).unwrap_or(false) { p["src"] = json!(format!("{}#{}", k, j)); } }
    }
    Some(d)
}
pub fn part_srcs(d: &Value) -> Vec<String> {
    d["칸"].as_array().map(|ps| ps.iter().filter_map(|p| p["src"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default()
}
/// 배치표로 내보낼 때: 꾸밈 → 배경 · 글씨 · 글자 · 테두리, 자료 → 자료(복합 칸 그림은 「그림」 지정으로)
pub fn put_sty_dat(a: &App, k: &str, o: &mut Map<String, Value>) {
    for pk in ["배경", "글씨", "테두리", "글자꾸밈", "순서", "글모양", "테두리색", "이름보이기", "그림설명", "칸꾸밈", "서식글", "잠금"] { o.remove(pk); }
    if let Some(r) = a.s.rt.get(k) { o.insert("서식글".into(), r.clone()); }
    if let Some(l) = a.s.lock.get(k) { o.insert("잠금".into(), json!(l)); }
    // 따로 이름이 없는 꾸밈(그림 맞춤 · 둥글기 · 투명도 · 글자 스타일 · 부제 띠 · 칸 스타일 …)은 모두 「칸꾸밈」 — 다시 만들어도 남음 (v2.6.9)
    if let Some(st) = a.s.sty.get(k) { let g: Map<String, Value> = st.as_object().map(|m| m.iter().filter(|(t, v)| !v.is_null() && !pas_core::doc::STY_NAMED.contains(&t.as_str()) && !TXT_KEYS.contains(&t.as_str()) && !CAP_KEYS.contains(&t.as_str())).map(|(t, v)| (t.clone(), v.clone())).collect()).unwrap_or_default(); if !g.is_empty() { o.insert("칸꾸밈".into(), Value::Object(g)); } }
    o.remove("mm");
    if let Some(m) = a.s.mm.get(k) { o.insert("mm".into(), json!(m)); }
    if let Some(st) = a.s.sty.get(k) {
        if let Some(z) = st.get("z").and_then(|v| v.as_i64()) { o.insert("순서".into(), json!(z)); }
        let g: Map<String, Value> = TXT_KEYS.iter().filter_map(|t| st.get(*t).filter(|v| !v.is_null()).map(|v| (t.to_string(), v.clone()))).collect();
        if !g.is_empty() { o.insert("글모양".into(), Value::Object(g)); }
        if let Some(v) = st.get("bg").filter(|v| v.is_string()) { o.insert("배경".into(), v.clone()); }
        if let Some(v) = st.get("fg").filter(|v| v.is_string()) { o.insert("글씨".into(), v.clone()); }
        if let Some(v) = st.get("bd").filter(|v| v.is_string()) { o.insert("테두리".into(), v.clone()); }
        if let Some(v) = st.get("bc").filter(|v| v.is_string()) { o.insert("테두리색".into(), v.clone()); }
        if st.get("lb").and_then(|v| v.as_str()) == Some("숨김") { o.insert("이름보이기".into(), json!(false)); }
        if st.get("lb").and_then(|v| v.as_str()) == Some("자리만") { o.insert("이름보이기".into(), json!("자리만")); }
        let c: Map<String, Value> = CAP_KEYS.iter().filter_map(|t| st.get(*t).filter(|v| !v.is_null()).map(|v| (t.to_string(), v.clone()))).collect();
        if !c.is_empty() { o.insert("그림설명".into(), Value::Object(c)); }
        if let Some(v) = st.get("fs").filter(|v| v.is_number()) { o.insert("글자".into(), v.clone()); o.insert("글자꾸밈".into(), json!(true)); }
    }
    match a.s.dat.get(k) {
        Some(d) => {
            let mut d = super::pool::lean(d);
            if let Some(ps) = d.get_mut("칸").and_then(|v| v.as_array_mut()) {
                for p in ps.iter_mut() {
                    let src = p.get("src").and_then(|v| v.as_str()).map(|s| s.to_string());
                    // 파일을 못 찾은 조각 그림(「쪽_칸#조각」)은 적혀 있던 정보를 그대로 둠 (v2.6.20)
                    let gone = src.as_deref().map(|s| s.contains('#') && !a.imgs.contains_key(s)).unwrap_or(false);
                    if let Some(o2) = p.as_object_mut() { o2.remove("src"); if !gone { o2.remove("그림"); } }
                    if let Some(s) = src { if let Some(im) = a.imgs.get(&s) { p["그림"] = im.spec.clone(); } }
                }
            }
            o.insert("자료".into(), d);
        }
        None => { o.remove("자료"); }
    }
}
/// 칸 테두리 (bd · bc) — v2.6.14: 쪽마다 다른 테두리(bs)를 풀 때도 다시 씀
pub fn apply_border(el: &Element, st: &Value) {
    let h = he(el);
    let set = |prop: &str, v: Option<&str>| { match v { Some(v) if !v.is_empty() => { let _ = h.style().set_property(prop, v); } _ => { let _ = h.style().remove_property(prop); } } };
    let bg_s = st["bg"].as_str().map(pal::css);
    let fg_s = st["fg"].as_str().map(pal::css);
    let bc_s = st["bc"].as_str().filter(|v| !v.is_empty()).map(pal::css);
    let bg = bg_s.as_deref();
    // 테두리: 없음은 선을 아예 빼서(투명 선이면 칸 바탕이 가는 선처럼 비쳤음) 그림이 칸 끝까지 · 굵기 3가지 · 선 색
    let bc = bc_s.as_deref();
    match st["bd"].as_str() {
        Some("없음") => { set("border-style", Some("none")); set("border-width", Some("0")); set("border-color", None); }
        Some(w @ ("얇게" | "보통" | "진하게" | "굵게")) => {
            set("border-style", Some("solid"));
            set("border-width", Some(match w { "얇게" => ".25mm", "굵게" => "1mm", _ => ".5mm" }));
            set("border-color", Some(bc.unwrap_or(fg_s.as_deref().unwrap_or("#1B272B"))));
        }
        _ => { set("border-style", None); set("border-width", None); set("border-color", bc.or(bg)); }
    }
}
pub fn apply_sty(a: &App, k: &str, el: &Element) {
    let st = super::style::effective(a, k); // 글자 스타일(ts) 반영 (v2.6.3)
    handles::mark_out(a, k, el);
    let h = he(el);
    let set = |prop: &str, v: Option<&str>| { match v { Some(v) if !v.is_empty() => { let _ = h.style().set_property(prop, v); } _ => { let _ = h.style().remove_property(prop); } } };
    // v2.6.13: 색은 「$n」(프리셋 n번 색)이면 var(--cn)
    let bg_s = st["bg"].as_str().map(pal::css);
    let fg_s = st["fg"].as_str().map(pal::css);
    let bg = bg_s.as_deref();
    set("background", bg);
    set("color", fg_s.as_deref());
    if !st["bs"].is_object() { apply_border(el, &st); }
    cls(el, "lbh", st["lb"].as_str() == Some("숨김"));
    cls(el, "lbk", st["lb"].as_str() == Some("자리만")); // v2.6.13 안 보이지만 자리는 둠
    apply_sub(el, &st);
    apply_ttl(el, &st);
    // 겹친 칸의 앞뒤 (z) — 숫자가 클수록 앞. PDF · 그림 출력도 화면 그대로 따라감
    let z = st["z"].as_i64().unwrap_or(0);
    let zs = (10 + z).clamp(5, 400).to_string();
    set("z-index", if z != 0 { Some(zs.as_str()) } else { None });
    // 세로 정렬은 칸을 세로 줄로 놓고 글 칸을 밀어 냄
    let va = st["va"].as_str().unwrap_or("");
    set("display", if va.is_empty() { None } else { Some("flex") });
    set("flex-direction", if va.is_empty() { None } else { Some("column") });
    if let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() {
        match st["fs"].as_f64() { Some(f) => css(&tx, "font-size", &format!("{}pt", f)), None => if data(&tx, "fs0").is_empty() { } else { css(&tx, "font-size", &data(&tx, "fs0")) } }
        if data(&tx, "fs0").is_empty() { let cur = he(&tx).style().get_property_value("font-size").unwrap_or_default(); tx.set_attribute("data-fs0", if cur.is_empty() { "7.5pt" } else { &cur }).ok(); }
        let th = he(&tx);
        let put = |prop: &str, v: Option<String>| { match v { Some(v) => { let _ = th.style().set_property(prop, &v); } None => { let _ = th.style().remove_property(prop); } } };
        put("font-weight", st["fw"].as_bool().map(|b| if b { "700".into() } else { "400".into() }));
        put("font-style", st["fi"].as_bool().filter(|b| *b).map(|_| "italic".into()));
        put("text-decoration", st["fu"].as_bool().filter(|b| *b).map(|_| "underline".into()));
        put("letter-spacing", st["ls"].as_f64().filter(|v| *v != 0.0).map(|v| format!("{}em", v / 100.0)));
        put("font-family", st["ff"].as_str().filter(|v| !v.is_empty()).map(|v| format!("'{}', sans-serif", v)));
        put("text-align", st["ta"].as_str().map(|v| match v { "가운데" => "center", "오른쪽" => "right", "양쪽" => "justify", _ => "left" }.to_string()));
        put("line-height", st["lh"].as_f64().map(|v| format!("{}", v / 100.0)));
        put("padding", st["pd"].as_f64().map(|v| format!("{}mm", v)));
        put("text-indent", st["ti"].as_f64().filter(|v| *v != 0.0).map(|v| format!("{}mm", v)));
        put("margin-top", match va { "가운데" | "아래" => Some("auto".into()), _ => None });
        put("margin-bottom", match va { "가운데" => Some("auto".into()), _ => None });
    }
    if let Some(d) = el.query_selector(":scope > .dat").ok().flatten() { match st["fs"].as_f64() { Some(f) => css(&d, "--tfs", &format!("{}pt", f)), None => { let g = data(&d, "gfs"); if g.is_empty() { let _ = he(&d).style().remove_property("--tfs"); } else { css(&d, "--tfs", &g); } } } }
    img_look(&st, el);
    v2614::apply(el, &st);
}
/// 그림 칸: 둥글기(rad mm) · 투명도(op %) — 맞춤(fit)은 그림 놓기 계산(base)에서 (v2.6.3 E10)
fn img_look(st: &Value, el: &Element) {
    match st["rad"].as_f64().filter(|v| *v > 0.0) { Some(r) => { css(el, "border-radius", &format!("{}mm", r)); css(el, "overflow", "hidden"); } None => { let _ = he(el).style().remove_property("border-radius"); let _ = he(el).style().remove_property("overflow"); } }
    if let Some(im) = el.query_selector(":scope > img.fill").ok().flatten() {
        match st["op"].as_f64().filter(|v| *v < 100.0) { Some(o) => css(&im, "opacity", &format!("{}", (o / 100.0).clamp(0.0, 1.0))), None => { let _ = he(&im).style().remove_property("opacity"); } }
    }
}
/// 그림 맞춤: 채우기(cover) · 다 보이기(contain) — 없으면 배치표대로
pub fn fit_of(a: &App, k: &str) -> Option<String> {
    match super::v269::sty_opt(a, k).as_ref().and_then(|s| s["fit"].as_str()) { Some("다 보이기") => Some("contain".into()), Some("채우기") => Some("cover".into()), _ => None }
}

// ───────────────────────── 판 (간격 · 여백 · 머리 · 색) ─────────────────────────
/// 격자 그림 (판 설정대로)
pub fn grid_html(a: &App, p: &Value, ov: &Element) {
    let mut h = String::new();
    for cc in 0..a.g.cols { for r in 0..a.g.rows { h += &format!(r#"<i style="left:{}mm;top:{}mm;width:{}mm;height:{}mm"></i>"#, a.g.x(cc), a.g.y(r), a.g.cw, a.g.rh); } }
    match p["머리줄높이"].as_array().filter(|x| !x.is_empty()) {
        // v2.6.4 머리 규칙: 머리도 12열 × 줄 칸으로 보여 줌
        Some(ls) => {
            let mut y = fv(&p["hdrTop"]);
            for l in ls { let lh = fv(l); for cc in 0..a.g.cols { h += &format!(r#"<i class="hc" style="left:{}mm;top:{}mm;width:{}mm;height:{}mm"></i>"#, a.g.x(cc), fmt_mm(y), a.g.cw, fmt_mm(lh)); } y += lh + fv(&p["머리줄사이"]); }
        }
        None => h += &format!(r#"<b class="hdov" style="left:{}mm;right:{}mm;top:{}mm;height:{}mm"></b>"#, fmt_mm(fv(&p["ml"])), fmt_mm(fv(&p["mr"])), fmt_mm(fv(&p["hdrTop"])), fmt_mm(fv(&p["머리높이"]))),
    }
    // v2.6.18 그리드가 그대로면 다시 만들지 않음 (30페이지 × 144칸)
    if ov.get_attribute("data-gk").as_deref() != Some(h.as_str()) { ov.set_inner_html(&h); ov.set_attribute("data-gk", &h).ok(); }
}
pub fn apply_pan_dom(a: &App) {
    let p = a.pan_eff();
    let c = &p["색"];
    let hd = &p["머리"];
    // v2.6.25 편집용지: 종이 크기 · 인쇄 크기
    let (w, h) = (fmt_mm(fv(&p["w"])), fmt_mm(fv(&p["h"])));
    if fv(&p["w"]) > 0.0 && fv(&p["h"]) > 0.0 {
        let st = q("#paperCss").unwrap_or_else(|| { let s = create("style", ""); s.set_id("paperCss"); if let Some(b) = doc().body() { b.append_child(&s).ok(); } s });
        let t = format!("@media print{{@page{{size:{}mm {}mm;margin:0}}}}", w, h);
        if st.text_content().as_deref() != Some(&t) { st.set_text_content(Some(&t)); }
    }
    for sh in qa(".sheet[data-p]") {
        for (k, v) in [("width", &w), ("height", &h), ("--sw", &w), ("--sh", &h)] { css(&sh, k, &format!("{}mm", v)); }
        for (var, key) in [("--fg", "글씨"), ("--rolebg", "역할바탕"), ("--accbg", "강조바탕"), ("--hdbg", "머리바탕"), ("--hdfg", "머리글씨")] {
            match c[key].as_str().filter(|s| !s.is_empty()) { Some(v) => css(&sh, var, v), None => { let _ = he(&sh).style().remove_property(var); } }
        }
        if let Some(h) = sh.query_selector(".hdA").ok().flatten() {
            css(&h, "left", &format!("{}mm", fmt_mm(fv(&p["ml"])))); css(&h, "right", &format!("{}mm", fmt_mm(fv(&p["mr"]))));
            css(&h, "top", &format!("{}mm", fmt_mm(fv(&p["hdrTop"])))); css(&h, "height", &format!("{}mm", fmt_mm(fv(&p["머리높이"]))));
            if let Some(r1) = h.query_selector(".r1").ok().flatten() { if let Some(v) = hd["메타pt"].as_f64() { css(&r1, "font-size", &format!("{}pt", v)); } }
            if let Some(t) = h.query_selector(".ttl").ok().flatten().filter(|_| !has(&h, "hgrid")) {
                if let Some(v) = hd["제목pt"].as_f64() { css(&t, "font-size", &format!("{}pt", v)); }
                css(&t, "text-align", match hd["정렬"].as_str() { Some("왼쪽") => "left", Some("가운데") => "center", _ => "right" });
            }
            cls(&h, "hdbox", c["머리바탕"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        }
        if let Some(t) = sh.query_selector(".ttlsrc").ok().flatten() { css(&t, "top", &format!("{}mm", fmt_mm(fv(&p["mt"]) - 3.2))); css(&t, "right", &format!("{}mm", fmt_mm(fv(&p["mr"])))); }
        if let Some(f) = sh.query_selector(".foot").ok().flatten() { css(&f, "top", &format!("{}mm", fmt_mm(fv(&p["footY"])))); }
        if let Some(ov) = sh.query_selector(".gridov").ok().flatten() {
            grid_html(a, &p, &ov);
        }
    }
}
/// 간격을 바꾸면 n칸 너비가 얼마나 바뀌는지 (바깥 여백선은 그대로)
fn gap_effect(p0: &Value, p1: &Value) -> String {
    let w = |p: &Value, n: f64| { let cols = p["cols"].as_f64().unwrap_or(12.0); let cw = (fv(&p["w"]) - fv(&p["ml"]) - fv(&p["mr"]) - (cols - 1.0) * fv(&p["gut"])) / cols; n * cw + (n - 1.0) * fv(&p["gut"]) };
    let mut h = format!(r#"<table class="gef"><tr><th>칸 수</th><th>처음 {}mm</th><th>지금 {}mm</th><th>차이</th></tr>"#, fmt_mm(fv(&p0["gut"])), fmt_mm(fv(&p1["gut"])));
    for n in [1.0, 2.0, 3.0, 4.0, 6.0, 12.0] {
        let (a, b) = (w(p0, n), w(p1, n));
        h += &format!("<tr><td>{}칸</td><td>{:.1}</td><td>{:.1}</td><td class=\"{}\">{:+.2}</td></tr>", n, a, b, if (b - a).abs() > 0.005 { "ch" } else { "" }, b - a);
    }
    h + "</table>"
}
pub fn draw_pan(a: &App) {
    let h = super::num::hold(); // v2.6.20
    draw_pan_in(a);
    super::num::enhance(a);
    super::num::back(h);
}
fn draw_pan_in(a: &App) {
    let Some(box_) = q("#panSet") else { return };
    let p = a.pan_eff();
    let p0 = { let mut x = a.plan["판"].clone(); if !x.is_object() { x = json!({}); } for k in ["w", "ml", "mr"] { x[k] = p[k].clone(); } x };
    let num = |key: &str, lab: &str, step: &str| format!(r#"<label class="pf2">{}<input type="number" step="{}" data-pk="{}" value="{}"><i>mm</i></label>"#, lab, step, key, fmt_mm(fv(&p[key])));
    let hd = &p["머리"];
    let c = &p["색"];
    let col = |key: &str, lab: &str, def: &str| {
        let v = c[key].as_str().unwrap_or("");
        format!(r#"<label class="pf2">{}<input type="color" data-ck="{}" value="{}"><button class="clr" data-ck="{}" title="처음대로">{}</button></label>"#, lab, key, if v.is_empty() { def } else { v }, key, if v.is_empty() { "기본" } else { "↺" })
    };
    let al = hd["정렬"].as_str().unwrap_or("오른쪽");
    let h = format!(r#"<button type="button" class="sdbtn pap" id="panPaper" title="용지 크기 · 방향 · 여백을 한 창에서">편집용지 설정… <small>{}</small></button><div class="sd-note">간격을 바꿔도 바깥 여백선과 12칸 전체 너비는 그대로이고, 칸마다 (칸 수/12 − 1)×바꾼 값만큼만 변합니다.</div>
<div class="pg2">{}{}</div>{}
<div class="sd-k2">여백 · 머리 칸</div>
<div class="pg2">{}{}{}{}{}{}</div>
<div class="pg2"><label class="pf2">머리 윗줄<input type="number" step="0.5" data-hk="메타pt" value="{}"><i>pt</i></label><label class="pf2">대제목<input type="number" step="1" data-hk="제목pt" value="{}"><i>pt</i></label>
<label class="pf2">대제목 정렬<select data-hk="정렬"><option{}>왼쪽</option><option{}>가운데</option><option{}>오른쪽</option></select></label></div>
<div class="sd-note">칸 영역 위 = 위 여백 + 머리 높이 + 머리–칸 간격. 머리 칸은 격자(칸 · 레이아웃)에서 점선 띠로 보입니다. 머리를 칸 줄(12×2)로 보기 · 전체 줄 수 · 머리 틀 · 쪽번호는 <b>통합정보 2-1 판 규칙</b>에서.</div>
<div class="sd-k2">색</div>
<div class="pg2">{}{}{}{}{}</div>
<button id="panReset" class="sdbtn">페이지 설정 처음대로</button>"#,
        esc(&super::paper::now(a)), num("gut", "칸 간격 가로", "0.5"), num("rgut", "칸 간격 세로", "0.5"), gap_effect(&p0, &p),
        num("ml", "왼쪽 여백", "0.5"), num("mr", "오른쪽 여백", "0.5"), num("hdrTop", "위 여백", "0.5"), num("mb", "아래 여백", "0.5"), num("머리높이", "머리 높이", "0.5"), num("머리간격", "머리–칸 간격", "0.5"),
        hd["메타pt"].as_f64().map(|v| v.to_string()).unwrap_or(sv(&a.plan["글자위계"][1]["p"]).replace("null", "")),
        hd["제목pt"].as_f64().map(|v| v.to_string()).unwrap_or(sv(&a.plan["글자위계"][0]["p"]).replace("null", "")),
        if al == "왼쪽" { " selected" } else { "" }, if al == "가운데" { " selected" } else { "" }, if al == "오른쪽" { " selected" } else { "" },
        col("글씨", "판 글씨", "#1B272B"), col("역할바탕", "역할 칸 바탕", "#2B2F31"), col("강조바탕", "강조 칸 바탕", "#F4ECE4"), col("머리바탕", "머리 칸 바탕", "#FFFFFF"), col("머리글씨", "머리 칸 글씨", "#1B272B"));
    box_.set_inner_html(&h);
}
fn pan_set(a: &mut App, key: &str, sub: Option<&str>, v: Value) {
    a.snap();
    if !a.s.pan.is_object() { a.s.pan = json!({}); }
    match sub {
        Some(s) => { if !a.s.pan[s].is_object() { a.s.pan[s] = json!({}); } if v.is_null() { a.s.pan[s].as_object_mut().unwrap().remove(key); } else { a.s.pan[s][key] = v; } }
        None => { a.s.pan[key] = v; }
    }
    a.regeom(); a.save(); draw_pan(a);
}

// ───────────────────────── 자료 칸 그리기 ─────────────────────────
fn num(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    if t.is_empty() || t == "-" || t == "." { return None; }
    t.parse().ok()
}
fn fmt_area(x: f64) -> String {
    let s = format!("{:.2}", x);
    let (i, f) = s.split_once('.').unwrap_or((&s, "00"));
    let neg = i.starts_with('-');
    let digits: Vec<char> = i.trim_start_matches('-').chars().collect();
    let mut out = String::new();
    for (n, ch) in digits.iter().enumerate() { if n > 0 && (digits.len() - n) % 3 == 0 { out.push(','); } out.push(*ch); }
    format!("{}{}.{}", if neg { "-" } else { "" }, out, f)
}
fn table_of(d: &Value) -> Vec<Vec<String>> {
    d["표"].as_array().map(|rs| rs.iter().map(|r| r.as_array().map(|c| c.iter().map(sv).collect()).unwrap_or_default()).collect()).unwrap_or_default()
}
fn opt(d: &Value, k: &str, def: bool) -> bool { d["옵션"][k].as_bool().unwrap_or(def) }
fn src_note(d: &Value) -> String {
    let f = sv(&d["파일"]);
    if f.is_empty() { String::new() } else { format!(r#"<div class="dnote">자료: {}{}</div>"#, esc(&f), d["시트"].as_str().map(|s| format!(" · {}", esc(s))).unwrap_or_default()) }
}
fn area_html(d: &Value) -> String {
    let t = table_of(d);
    if t.is_empty() { return r#"<div class="dempty">면적표 — 엑셀에서 「구분 · 실명 · 면적」 칸을 복사해 오른쪽 칸 속성에 붙여 넣거나, .xlsx 파일을 불러오세요.</div>"#.into(); }
    let has_head = t[0].iter().all(|c| num(c).is_none() || c.trim().is_empty()) && t.len() > 1;
    let head: Vec<String> = if has_head { t[0].clone() } else { vec![] };
    let ncol = t.iter().map(|r| r.len()).max().unwrap_or(0);
    let (gi, ni, ai, bi) = if has_head {
        (find_col(&head, &["구분", "층", "존", "zone", "구역", "동"]), find_col(&head, &["실명", "실", "공간", "용도", "명칭", "시설", "name"]).or(Some(0)),
         find_col(&head, &["면적", "㎡", "m2", "area"]), find_col(&head, &["비고", "note"]))
    } else if ncol >= 3 { (Some(0), Some(1), Some(2), if ncol >= 4 { Some(3) } else { None }) } else { (None, Some(0), Some(1.min(ncol.saturating_sub(1))), None) };
    let ai = ai.unwrap_or(ncol.saturating_sub(1));
    let ni = ni.unwrap_or(0);
    let cell = |r: &Vec<String>, i: Option<usize>| i.and_then(|i| r.get(i)).cloned().unwrap_or_default();
    let mut groups: Vec<(String, Vec<(String, f64, String)>)> = vec![];
    for r in t.iter().skip(if has_head { 1 } else { 0 }) {
        let name = cell(r, Some(ni));
        let g = cell(r, gi);
        let low = format!("{}{}", g, name).replace(' ', "");
        if low.contains("합계") || low.contains("소계") || low.to_lowercase().contains("total") { continue; }
        let Some(ar) = num(&cell(r, Some(ai))) else { continue };
        if name.trim().is_empty() && g.trim().is_empty() { continue; }
        // 같은 구분이 이어지면(엑셀에서 값을 반복했거나 병합해 빈칸이거나) 한 묶음
        let same = groups.last().map(|l| g.trim().is_empty() || l.0 == g.trim()).unwrap_or(false);
        if !same { groups.push((g.trim().to_string(), vec![])); }
        groups.last_mut().unwrap().1.push((name.trim().to_string(), ar, cell(r, bi)));
    }
    let total: f64 = groups.iter().flat_map(|g| g.1.iter().map(|x| x.1)).sum();
    let (sub, rat, tot) = (opt(d, "소계", true), opt(d, "비율", true), opt(d, "합계", true));
    let has_g = groups.iter().any(|g| !g.0.is_empty());
    let has_b = bi.is_some() && groups.iter().any(|g| g.1.iter().any(|x| !x.2.trim().is_empty()));
    let unit = d["옵션"]["단위"].as_str().unwrap_or("㎡");
    let mut h = String::from(r#"<table class="atbl"><thead><tr>"#);
    if has_g { h += &format!("<th>{}</th>", esc(&head.get(gi.unwrap_or(0)).cloned().filter(|s| !s.is_empty() && has_head).unwrap_or("구분".into()))); }
    h += &format!("<th>{}</th><th class=\"n\">면적({})</th>", esc(&if has_head { head.get(ni).cloned().unwrap_or("실명".into()) } else { "실명".into() }), esc(unit));
    if rat { h += "<th class=\"n\">비율(%)</th>"; }
    if has_b { h += "<th>비고</th>"; }
    h += "</tr></thead><tbody>";
    for (g, rows) in &groups {
        let gs: f64 = rows.iter().map(|x| x.1).sum();
        let show_sub = sub && has_g && rows.len() > 1;
        for (i, (n, ar, b)) in rows.iter().enumerate() {
            h += "<tr>";
            if has_g && i == 0 { h += &format!(r#"<td class="g" rowspan="{}">{}</td>"#, rows.len() + if show_sub { 1 } else { 0 }, esc(g)); }
            h += &format!(r#"<td>{}</td><td class="n">{}</td>"#, esc(n), fmt_area(*ar));
            if rat { h += &format!(r#"<td class="n">{:.1}</td>"#, if total > 0.0 { ar / total * 100.0 } else { 0.0 }); }
            if has_b { h += &format!("<td class=\"b\">{}</td>", esc(b)); }
            h += "</tr>";
        }
        if show_sub {
            h += &format!(r#"<tr class="sub"><td>소계</td><td class="n">{}</td>"#, fmt_area(gs));
            if rat { h += &format!(r#"<td class="n">{:.1}</td>"#, if total > 0.0 { gs / total * 100.0 } else { 0.0 }); }
            if has_b { h += "<td></td>"; }
            h += "</tr>";
        }
    }
    if tot {
        h += &format!(r#"<tr class="tot"><td{}>합계</td><td class="n">{}</td>"#, if has_g { " colspan=\"2\"" } else { "" }, fmt_area(total));
        if rat { h += r#"<td class="n">100.0</td>"#; }
        if has_b { h += "<td></td>"; }
        h += "</tr>";
    }
    h + "</tbody></table>" + &src_note(d)
}
fn ovw_html(d: &Value) -> String {
    let t = table_of(d);
    if t.is_empty() { return r#"<div class="dempty">건축개요 — 엑셀에서 「항목 · 내용」 두 칸을 복사해 붙여 넣거나 .xlsx를 불러오세요. 대지면적 · 건축면적 · 연면적이 있으면 건폐율 · 용적률은 프로그램이 계산합니다.</div>"#.into(); }
    // v2.6.13: 원래 표의 줄 번호를 함께 (셀 꾸밈 자리)
    let mut ri: Vec<Option<usize>> = vec![];
    let mut rows: Vec<(String, String, bool)> = t.iter().enumerate().filter(|(_, r)| r.iter().any(|c| !c.trim().is_empty()))
        .map(|(i, r)| { ri.push(Some(i)); (r.first().cloned().unwrap_or_default().trim().to_string(), r.iter().skip(1).filter(|c| !c.trim().is_empty()).cloned().collect::<Vec<_>>().join(" "), false) }).collect();
    if rows.first().map(|r| r.0.contains("항목") && (r.1.contains("내용") || r.1.is_empty())).unwrap_or(false) { rows.remove(0); ri.remove(0); }
    if opt(d, "자동계산", true) {
        let get = |ws: &[&str], not: &[&str]| rows.iter().find(|r| { let k = r.0.replace(' ', ""); ws.iter().any(|w| k.contains(w)) && !not.iter().any(|w| k.contains(w)) }).and_then(|r| num(&r.1));
        let site = get(&["대지면적"], &[]);
        let bldg = get(&["건축면적"], &[]);
        let far = get(&["용적률산정", "지상연면적"], &[]).or(get(&["연면적"], &["용적률"]));
        // '용적률산정용연면적' 같은 줄을 '용적률' 줄로 잘못 보지 않게: 이름이 그 말로 시작하고 면적 줄이 아닐 때만
        let is_k = |name: &str, w: &str| { let k = name.replace(' ', ""); k.starts_with(w) && !k.contains("산정") && !k.contains("면적") };
        let empty = |w: &str| rows.iter().find(|r| is_k(&r.0, w)).map(|r| r.1.trim().is_empty()).unwrap_or(true);
        let mut add = vec![];
        if let (Some(s), Some(b)) = (site, bldg) { if s > 0.0 && empty("건폐율") { add.push(("건폐율".to_string(), format!("{:.2}%", b / s * 100.0))); } }
        if let (Some(s), Some(f)) = (site, far) { if s > 0.0 && empty("용적률") { add.push(("용적률".to_string(), format!("{:.2}%", f / s * 100.0))); } }
        for (k, v) in add {
            match rows.iter_mut().find(|r| is_k(&r.0, &k)) { Some(r) => { r.1 = v; r.2 = true; } None => { rows.push((k, v, true)); ri.push(None); } }
        }
    }
    let mut h = String::from(r#"<table class="otbl"><tbody>"#);
    for (i, (k, v, auto)) in rows.into_iter().enumerate() {
        let at = |c: usize| match ri.get(i).copied().flatten() { Some(r) => { let x = pas_core::pal::cell_css(d, r, c); format!(r#" data-sr="{}" data-sc="{}"{}"#, r, c, if x.is_empty() { String::new() } else { format!(r#" style="{}""#, x) }) } None => String::new() };
        h += &format!(r#"<tr><th{}>{}</th><td{}>{}{}</td></tr>"#, at(0), esc(&k), at(1), esc(&v), if auto { r#"<em class="auto">자동</em>"# } else { "" });
    }
    h + "</tbody></table>" + &src_note(d)
}
fn tl_html(d: &Value, pc: &str, w: f64, h: f64) -> String {
    let mut items: Vec<(i64, String, String, bool)> = d["항목"].as_array().map(|a| a.iter().filter(|x| !x["숨김"].as_bool().unwrap_or(false)).filter_map(|x| {
        let ds = sv(&x["날짜"]); Some((dnum(&ds)?, ds, sv(&x["제목"]), x["중요"].as_bool().unwrap_or(false)))
    }).collect()).unwrap_or_default();
    if items.is_empty() { return r#"<div class="dempty">타임라인 — 「날짜 · 제목 · 중요(O)」를 엑셀에서 복사해 붙여 넣으세요. 그래프에는 중요로 켠 분기점만 이름이 붙습니다.</div>"#.into(); }
    items.sort_by_key(|x| x.0);
    let (d0, d1) = (items[0].0, items.last().unwrap().0);
    let (m0y, m0m, _) = civil_from_days(d0);
    let start = days_from_civil(m0y, m0m, 1);
    let (e_y, e_m, _) = civil_from_days(d1);
    let end = if e_m == 12 { days_from_civil(e_y + 1, 1, 1) } else { days_from_civil(e_y, e_m + 1, 1) };
    let span = (end - start).max(1) as f64;
    let list = d["옵션"]["목록"].as_str().unwrap_or("모두");
    let small = opt(d, "작은점", true);
    let cols = d["옵션"]["열"].as_i64().unwrap_or(2).clamp(1, 4);
    let fs = 2.15; // mm (약 6pt)
    let band = if list == "없음" { (h - 6.0).max(18.0) } else { (h * 0.42).clamp(22.0, 46.0) };
    let pad = 4.0;
    let iw = (w - 2.0 * pad).max(10.0);
    let xof = |day: i64| pad + (day - start) as f64 / span * iw;
    let ay = band * 0.5;
    let mut svg = format!(r##"<svg class="tlsvg" viewBox="0 0 {w:.2} {band:.2}" style="height:{band:.2}mm" preserveAspectRatio="none"><line x1="{pad}" y1="{ay:.2}" x2="{:.2}" y2="{ay:.2}" stroke="#1B272B" stroke-width="0.35"/>"##, pad + iw);
    // 달 눈금 (달이 많으면 건너뜀)
    let months = { let (y1, m1, _) = civil_from_days(end); ((y1 - m0y) * 12 + (m1 - m0m)) as i64 };
    let step = if months > 36 { 6 } else if months > 18 { 3 } else if months > 9 { 2 } else { 1 };
    let (mut y, mut m) = (m0y, m0m);
    let mut idx = 0;
    loop {
        let day = days_from_civil(y, m, 1);
        if day > end { break; }
        let x = xof(day);
        let major = m == 1 || idx == 0;
        if idx % step == 0 || m == 1 {
            svg += &format!(r##"<line x1="{x:.2}" y1="{:.2}" x2="{x:.2}" y2="{:.2}" stroke="#7C8B8F" stroke-width="0.2"/><text x="{x:.2}" y="{:.2}" font-size="{:.2}" fill="{}" text-anchor="middle" font-weight="{}">{}</text>"##,
                ay - 0.8, ay + 0.8, ay + fs * 1.5, fs * 0.82, if major { "#1B272B" } else { "#7C8B8F" }, if major { 700 } else { 400 },
                if major { format!("{}.{:02}", y % 100, m) } else { format!("{:02}", m) });
        }
        idx += 1;
        if m == 12 { y += 1; m = 1 } else { m += 1 }
    }
    // 나머지 일정 = 작은 점
    if small { for it in items.iter().filter(|x| !x.3) { svg += &format!(r#"<circle cx="{:.2}" cy="{ay:.2}" r="0.75" fill="{}" opacity="0.55"/>"#, xof(it.0), pc); } }
    // 분기점 = 큰 점 + 이름표 (위아래 번갈아, 겹치면 한 칸 더 멀리)
    let keys: Vec<&(i64, String, String, bool)> = items.iter().filter(|x| x.3).collect();
    // 이름표 자리: 위 · 아래 각 3단. 글자 폭을 넉넉히 잡고, 어느 단에도 안 들어가면 제목을 줄여서 넣는다.
    let mut levels: Vec<Vec<(f64, f64)>> = vec![vec![]; 6]; // 위1 아래1 위2 아래2 위3 아래3
    let cw = |c: char| if c == ' ' { 0.32 } else if c.is_ascii() { 0.6 } else { 1.02 };
    for (i, it) in keys.iter().enumerate() {
        let x = xof(it.0);
        let dt = it.1[2..].replace('-', ".");
        let mut title = it.2.clone();
        let pref: [usize; 6] = if i % 2 == 0 { [0, 2, 4, 1, 3, 5] } else { [1, 3, 5, 0, 2, 4] };
        let mut pick = None;
        for cut in [usize::MAX, 16, 11, 7] {
            if cut != usize::MAX { let n = it.2.chars().count(); if n <= cut { continue; } title = it.2.chars().take(cut).collect::<String>() + "…"; }
            let tw = (dt.chars().map(cw).sum::<f64>() + 0.4 + title.chars().map(cw).sum::<f64>()) * fs;
            let l = (x - tw / 2.0).clamp(0.5, (w - 0.5 - tw).max(0.5));
            let r = l + tw;
            if let Some(lv) = pref.iter().copied().find(|lv| levels[*lv].iter().all(|(a, b)| r + 1.2 < *a || l - 1.2 > *b)) { pick = Some((lv, l, r)); break; }
        }
        let (lv, l0, r0) = pick.unwrap_or_else(|| { let tw = (dt.chars().map(cw).sum::<f64>() + 0.4 + title.chars().map(cw).sum::<f64>()) * fs; let l = (x - tw / 2.0).clamp(0.5, (w - 0.5 - tw).max(0.5)); (pref[0], l, l + tw) });
        levels[lv].push((l0, r0));
        let up = lv % 2 == 0;
        let dist = band * [0.15, 0.27, 0.39][lv / 2];
        let ty = if up { ay - dist } else { ay + dist + fs * 0.6 };
        svg += &format!(r##"<line x1="{x:.2}" y1="{ay:.2}" x2="{x:.2}" y2="{:.2}" stroke="{pc}" stroke-width="0.25"/><circle cx="{x:.2}" cy="{ay:.2}" r="1.55" fill="{pc}" stroke="#fff" stroke-width="0.35"/><text x="{:.2}" y="{ty:.2}" font-size="{fs:.2}" fill="#1B272B"><title>{} {}</title><tspan font-weight="700">{}</tspan> {}</text>"##,
            if up { ty + 0.8 } else { ty - fs }, l0, esc(&dt), esc(&it.2), esc(&dt), esc(&title));
    }
    svg += "</svg>";
    let mut lst = String::new();
    if list != "없음" {
        let shown: Vec<&(i64, String, String, bool)> = items.iter().filter(|x| list == "모두" || x.3).collect();
        lst = format!(r#"<ol class="tlist" style="columns:{}">"#, cols);
        for it in shown { lst += &format!(r#"<li class="{}"><b>{}</b> {}</li>"#, if it.3 { "k" } else { "" }, esc(&it.1[2..].replace('-', ".")), esc(&it.2)); }
        lst += "</ol>";
    }
    let tot = d["항목"].as_array().map(|a| a.len()).unwrap_or(0);
    format!(r#"{}{}<div class="dnote">일정 {}건 · 그래프 이름표 {}건 (칸 속성에서 켜고 끔) · {} ~ {}</div>"#, svg, lst, tot, keys.len(), items[0].1, items.last().unwrap().1)
}
/// 기간 「2019.06.24~2019.07.17」 → 「19.06–19.07」 (같은 해면 「19.06–07」) · 진행중은 그대로
fn short_period(s: &str) -> String {
    let parts: Vec<&str> = s.split(|c| c == '~' || c == '–' || c == '-' && s.contains('.')).map(|x| x.trim()).collect();
    let ym = |x: &str| -> Option<(String, String)> {
        let n: Vec<&str> = x.split(|c| c == '.' || c == '/').filter(|t| !t.is_empty()).collect();
        if n.len() >= 2 && n[0].chars().all(|c| c.is_ascii_digit()) && n[1].chars().all(|c| c.is_ascii_digit()) {
            let y = if n[0].len() == 4 { n[0][2..].to_string() } else { n[0].to_string() };
            Some((y, format!("{:0>2}", n[1])))
        } else { None }
    };
    if parts.len() == 2 {
        if let Some((y0, m0)) = ym(parts[0]) {
            return match ym(parts[1]) {
                Some((y1, m1)) => if y0 == y1 { format!("{}.{}–{}", y0, m0, m1) } else { format!("{}.{}–{}.{}", y0, m0, y1, m1) },
                None => format!("{}.{}–{}", y0, m0, parts[1]),
            };
        }
    }
    s.to_string()
}
/// 비고 짧게: 괄호 안 결과(당선 · 2등 · 납품 …)만, PM이면 앞에 「PM」 — 괄호가 없으면 그대로
fn short_note(s: &str) -> String {
    let mut res: Vec<String> = vec![];
    let mut rest = s;
    while let (Some(a), Some(b)) = (rest.find('('), rest.find(')')) { if b > a { res.push(rest[a + 1..b].trim().to_string()); rest = &rest[b + 1..]; } else { break; } }
    if res.is_empty() { return s.to_string(); }
    format!("{}{}", if s.contains("PM") { "PM · " } else { "" }, res.join(" · "))
}
/// 경력 표 글자 크기를 칸에 맞춤 — 화면 밖 재기 상자에 같은 표를 그려 넘치지 않을 때까지 줄임
fn fit_cv(x: &Element, w: f64, h: f64) {
    let m = q("#cvMeasure").unwrap_or_else(|| {
        let e = create("div", "dat d-cv");
        e.set_id("cvMeasure");
        for (k, v) in [("position", "absolute"), ("left", "-10000px"), ("top", "0"), ("bottom", "auto"), ("visibility", "hidden"), ("box-sizing", "border-box"), ("height", "auto")] { css(&e, k, v); }
        doc().body().unwrap().append_child(&e).ok();
        e
    });
    css(&m, "width", &format!("{}mm", w));
    m.set_inner_html(&x.inner_html());
    let Some(wr) = m.query_selector(".cvwrap").ok().flatten() else { return };
    let mut fs: f64 = he(&wr).style().get_property_value("--cvfs").unwrap_or_default().trim().trim_end_matches("pt").parse().unwrap_or(6.5);
    let hp = h * 96.0 / 25.4;
    // 넘치면 줄이고, 남으면 키움 (4pt ~ 9pt)
    for _ in 0..30 {
        if (he(&m).scroll_height() as f64) <= hp || fs <= 4.0 { break; }
        fs -= 0.25;
        css(&wr, "--cvfs", &format!("{:.2}pt", fs));
    }
    for _ in 0..30 {
        if fs >= 9.0 { break; }
        css(&wr, "--cvfs", &format!("{:.2}pt", fs + 0.25));
        if (he(&m).scroll_height() as f64) > hp * 0.94 { css(&wr, "--cvfs", &format!("{:.2}pt", fs)); break; }
        fs += 0.25;
    }
    if let Some(w2) = x.query_selector(".cvwrap").ok().flatten() {
        css(&w2, "--cvfs", &format!("{:.2}pt", fs));
        // 실제 칸에서 한 번 더: 조금이라도 넘치면 줄임 (화면에 보일 때만 잴 수 있음)
        let real = he(x);
        if real.client_height() > 0 {
            for _ in 0..12 {
                if real.scroll_height() <= real.client_height() + 1 || fs <= 4.0 { break; }
                fs -= 0.25;
                css(&w2, "--cvfs", &format!("{:.2}pt", fs));
            }
        }
    }
}
/// 경력 목록 — 연번 · 용도 · 수행 프로젝트명 · 수행기간 · 직위 · 담당업무 · 비고 · 수록(O)
/// 수록에 표시한 줄은 굵게 · 점으로 강조, 「수록만」이면 그 줄만, 칸이 넓고 줄이 많으면 두 단으로 나눔
fn cv_html(d: &Value, pc: &str, w: f64, h: f64) -> String {
    let t = table_of(d);
    if t.is_empty() { return r#"<div class="dempty">경력 목록 — 엑셀(경력목록.xlsx)의 「연번 · 용도 · 수행 프로젝트명 · 수행기간 · 직위 · 담당업무 · 비고 · 수록」을 복사해 붙여 넣거나 파일을 불러오세요. 수록에 O를 적은 줄이 강조됩니다.</div>"#.into(); }
    let head = t[0].clone();
    let has_head = find_col(&head, &["프로젝트", "연번", "기간", "용도"]).is_some();
    let col = |w: &[&str]| if has_head { find_col(&head, w) } else { None };
    let (no, use_, name, per, pos, job, note, pick) = if has_head {
        (col(&["연번", "번호", "no"]), col(&["용도", "구분", "분류"]), col(&["프로젝트", "명칭", "과업", "사업명", "name"]).or(Some(0)), col(&["기간", "period", "일자"]),
         col(&["직위", "직급", "직책"]), col(&["담당", "업무"]), col(&["비고", "결과", "note"]), col(&["수록", "선택", "포트폴리오"]))
    } else { (Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)) };
    let cell = |r: &Vec<String>, i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let is_on = |r: &Vec<String>| { let c = cell(r, pick).to_uppercase(); !c.is_empty() && !matches!(c.as_str(), "X" | "N" | "0" | "아니오" | "FALSE" | "-") };
    let rows: Vec<&Vec<String>> = t.iter().skip(if has_head { 1 } else { 0 }).filter(|r| !cell(r, name).is_empty()).collect();
    let n_on = rows.iter().filter(|r| is_on(r)).count();
    let only = opt(d, "수록만", false);
    let shown: Vec<&Vec<String>> = rows.iter().filter(|r| !only || is_on(r)).cloned().collect();
    let (hl, su, sj, sn, sp) = (opt(d, "수록강조", true), opt(d, "용도", true), opt(d, "담당업무", false), opt(d, "비고", true), opt(d, "기간짧게", true));
    let cols_n = match d["옵션"]["단"].as_i64().unwrap_or(0) { 1 => 1, 2 => 2, 3 => 3, _ => if w > 150.0 && shown.len() > 14 && !sj { 2 } else { 1 } };
    let per_col = (shown.len() + cols_n - 1) / cols_n.max(1);
    let lines = per_col as f64 + 2.4;
    let fs = (h / lines / 0.3528 / 1.32).clamp(4.5, 8.0); // 칸 높이에 맞춰 글자 크기 (사용자가 글자 크기를 정하면 그것)
    let mark = |r: &Vec<String>| if hl && is_on(r) { format!(r#"<i class="cvdot" style="background:{}"></i>"#, esc(pc)) } else { String::new() };
    let hot = |s: &str| { let mut x = esc(s); for w in ["당선", "2등", "3등", "가작", "우수"] { x = x.replace(w, &format!("<b>{}</b>", w)); } x };
    let mut hd = String::from("<tr><th class=\"no\">No.</th>");
    if su { hd += "<th>용도</th>"; }
    hd += "<th>수행 프로젝트</th><th>기간</th><th class=\"ps\">직위</th>";
    if sj { hd += "<th>담당업무</th>"; }
    if sn { hd += "<th>비고</th>"; }
    hd += "</tr>";
    let mut out = format!(r#"<div class="cvwrap" style="--cvfs:{:.2}pt;grid-template-columns:repeat({},1fr)">"#, fs, cols_n);
    for ch in shown.chunks(per_col.max(1)) {
        out += &format!(r#"<table class="cvt"><thead>{}</thead><tbody>"#, hd);
        for r in ch {
            out += &format!(r#"<tr class="{}"><td class="no">{}{}</td>"#, if hl && is_on(r) { "on" } else { "" }, mark(r), esc(&cell(r, no)));
            if su { out += &format!(r#"<td class="us">{}</td>"#, esc(&cell(r, use_))); }
            let p = cell(r, per);
            out += &format!(r#"<td class="nm">{}</td><td class="pd">{}</td><td class="ps">{}</td>"#, esc(&cell(r, name)), esc(&if sp { short_period(&p) } else { p }), esc(&cell(r, pos)));
            if sj { out += &format!(r#"<td class="jb">{}</td>"#, esc(&cell(r, job))); }
            if sn { let n = cell(r, note); out += &format!(r#"<td class="nt">{}</td>"#, hot(&if opt(d, "비고짧게", true) { short_note(&n) } else { n })); }
            out += "</tr>";
        }
        out += "</tbody></table>";
    }
    out += "</div>";
    out + &format!(r#"<div class="dnote">총 {}건{}{}</div>"#, rows.len(), if pick.is_some() { format!(" · <i class=\"cvdot\" style=\"background:{}\"></i> 포트폴리오 수록 {}건", esc(pc), n_on) } else { String::new() },
        if only { " (수록만 보임)" } else { "" }) + &src_note(d)
}
/// 칸의 글(내용) — 손본 글이 있으면 그것, 없으면 배치표의 글
pub fn text_of(a: &App, k: &str) -> String {
    if let Some(t) = a.s.txt.get(k) { return t.clone(); }
    if is_orig(k) { return sv(&a.ob(k)["text"]); }
    String::new()
}
/// 자료 칸(표 · 일정)과 함께 쓰는 글이 차지할 높이(mm) — 글자 크기 · 칸 너비로 줄 수를 어림
fn tx_reserve(a: &App, k: &str, w: f64) -> f64 {
    let t = text_of(a, k);
    if t.trim().is_empty() { return 0.0; }
    let st = super::v269::sty_opt(a, k).unwrap_or(Value::Null);
    let fs = st["fs"].as_f64().unwrap_or(7.5);
    let lh = st["lh"].as_f64().map(|v| v / 100.0).unwrap_or(1.38);
    let em = fs * 0.3528;
    let cpl = ((w - 2.8) / (em * 0.93)).max(4.0);
    let lines: f64 = t.trim_end().split('\n').map(|l| (l.chars().map(|c| if c.is_ascii() { 0.55 } else { 1.0 }).sum::<f64>() / cpl).ceil().max(1.0)).sum();
    lines * em * lh + 1.6
}
/// 자료 칸 글 자리: 표 위 / 표 아래 (보통 칸이면 글 상자를 원래대로)
fn place_tx(el: &Element, top: bool, tr: f64, on: bool) {
    let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() else { return };
    if !on || tr <= 0.0 {
        for p in ["position", "top", "bottom", "height", "left", "right"] { let _ = he(&tx).style().remove_property(p); }
        return;
    }
    css(&tx, "position", "absolute"); css(&tx, "left", "0"); css(&tx, "right", "0"); css(&tx, "height", &format!("{:.2}mm", tr));
    if top { css(&tx, "top", "5.4mm"); let _ = he(&tx).style().remove_property("bottom"); } else { css(&tx, "bottom", "0"); let _ = he(&tx).style().remove_property("top"); }
}
/// v2.6.8 이름표 자리 높이(mm): 부제 띠를 켜면 그 높이, 복합 칸에서 이름을 숨기면 0, 아니면 5.4
pub fn lab_h(a: &App, k: &str, kind: &str) -> f64 {
    let st = super::style::effective(a, k);
    // v2.6.13: 「숨김」(칸 늘려 채우기)은 모든 자료 칸에서 이름 자리를 비움 · 「자리만」은 자리를 둠
    let _ = kind;
    if st["lb"].as_str() == Some("숨김") { return 0.0; }
    if st["sub"]["켬"].as_bool() == Some(true) { return st["sub"]["높이"].as_f64().unwrap_or(5.4).clamp(2.0, 40.0); }
    5.4
}
/// v2.6.13 이름 안 보이기 두 갈래 — 작가님 「안 보이는데 그만큼 칸을 늘려 채우기(기존), 안 보이지만 자리는 놔두기(칸이 커지지 않음)」
fn lb_mode(st: &Value) -> String {
    let v = st["lb"].as_str().unwrap_or("");
    if v != "숨김" && v != "자리만" { return String::new(); }
    format!(r#"<div class="lbmode"><button class="sdbtn{}" data-lbm="숨김" title="이름 자리만큼 글 · 표가 위로 올라와 칸을 채웁니다">칸 늘려 채우기</button><button class="sdbtn{}" data-lbm="자리만" title="이름은 안 보이지만 그 자리는 비워 둡니다 — 글 · 표 자리가 그대로">자리는 두기</button></div>"#, if v == "숨김" { " on" } else { "" }, if v == "자리만" { " on" } else { "" })
}
/// v2.6.13 칸 제목 꾸밈: 제목 앞 표시 그림(mk) · 그림/막대 폭(mkw) · 사이(mkg) · 막대 색(mkc) · 제목 글자(lfs · lff · lfw · lfc)
fn apply_ttl(el: &Element, st: &Value) {
    let h = he(el);
    let put = |p: &str, v: Option<String>| { match v { Some(v) => { let _ = h.style().set_property(p, &v); } None => { let _ = h.style().remove_property(p); } } };
    let mk = st["mk"].as_str().filter(|s| s.starts_with("data:image/"));
    cls(el, "mkimg", mk.is_some());
    put("--mki", mk.map(|s| format!("url(\"{}\")", s.replace('"', "%22"))));
    put("--mkw", st["mkw"].as_f64().filter(|v| *v > 0.0).map(|v| format!("{}mm", v)));
    put("--mkg", st["mkg"].as_f64().map(|v| format!("{}mm", v)));
    put("--mkc", st["mkc"].as_str().filter(|c| !c.is_empty()).map(pal::css));
    if let Some(lab) = el.query_selector(":scope > .lab").ok().flatten() {
        let lh = he(&lab);
        let lput = |p: &str, v: Option<String>| { match v { Some(v) => { let _ = lh.style().set_property(p, &v); } None => { let _ = lh.style().remove_property(p); } } };
        lput("font-size", st["lfs"].as_f64().map(|v| format!("{}pt", v)));
        lput("font-family", st["lff"].as_str().filter(|v| !v.is_empty()).map(|v| format!("'{}', sans-serif", v)));
        lput("font-weight", st["lfw"].as_bool().map(|b| if b { "700".into() } else { "400".into() }));
        if let Some(lt) = lab.query_selector(".lt").ok().flatten() {
            match st["lfc"].as_str().filter(|c| !c.is_empty()) { Some(c) => css(&lt, "color", &pal::css(c)), None => { let _ = he(&lt).style().remove_property("color"); } }
        }
    }
}
/// v2.6.13 「제목 꾸밈」 패널
fn ttl_html(st: &Value) -> String {
    let mk = st["mk"].as_str().unwrap_or("");
    let num = |key: &str, lab: &str, ph: &str, unit: &str, mn: &str, mx: &str, stp: &str| format!(r#"<label class="pf2">{}<input type="number" data-tk="{}" min="{}" max="{}" step="{}" value="{}" placeholder="{}"><i>{}</i></label>"#, lab, key, mn, mx, stp, st[key].as_f64().map(|v| v.to_string()).unwrap_or_default(), ph, unit);
    let col = |key: &str, lab: &str, def: &str| { let c = st[key].as_str().unwrap_or(""); format!(r#"<label class="pf2">{}<input type="color" data-sk="{}" value="{}"><button class="clr" data-sk="{}" title="처음대로">{}</button></label>"#, lab, key, if c.is_empty() { def } else { c }, key, if c.is_empty() { "기본" } else { "↺" }) };
    let any = ["mk", "mkw", "mkg", "mkc", "lfs", "lff", "lfw", "lfc"].iter().any(|k| !st[*k].is_null());
    format!(r#"<details class="kdat kttl"{}><summary>제목 꾸밈{}</summary><div class="sd-note">칸 제목 앞 표시(막대 또는 그림)와 제목 글자 — 색은 위 동그라미(프리셋 번호 색)로 고르면 프리셋을 바꿀 때 함께 바뀝니다.</div>
<div class="pg2 mkrow"><span class="mkprev">{}</span><label class="sdbtn mkfile" title="svg · png · jpg 그림을 문서 안에 담습니다">표시 그림 넣기<input type="file" id="kpMk" accept=".svg,.png,.jpg,.jpeg,image/svg+xml,image/png,image/jpeg" hidden></label>{}</div>
<div class="pg2">{}{}</div>
<div class="pg2">{}</div>
<div class="pg2">{}<label class="pf2 chk1"><input type="checkbox" data-tk="lfw"{}><span>굵게</span></label></div>
<div class="pg2"><label class="pf2 wide">글꼴<select data-tk="lff">{}</select></label></div>
<div class="pg2">{}</div></details>"#,
        if any { " open" } else { "" }, if any { " · 바꿈" } else { "" },
        if mk.is_empty() { r#"<i class="mkbar"></i>"#.to_string() } else { format!(r#"<img src="{}" alt="">"#, esc(mk)) },
        if mk.is_empty() { String::new() } else { r#"<button class="sdbtn" data-tkx="mk">그림 빼기</button>"#.into() },
        num("mkw", "표시 폭", "", "mm", "0", "30", "0.1"), num("mkg", "글과 사이", "", "mm", "0", "30", "0.1"),
        col("mkc", "막대 색", "#1B272B"),
        num("lfs", "제목 글자", "8", "pt", "3", "60", "0.5"), if st["lfw"].as_bool() == Some(false) { "" } else { " checked" },
        super::style::font_options(st["lff"].as_str().unwrap_or("")).replace(r#"<option value="__more">글꼴 더 보기…</option>"#, ""),
        col("lfc", "제목 색", "#1B272B"))
}
/// 그림 파일 → data:image (base64)
pub fn data_url(name: &str, bytes: &[u8]) -> String {
    let low = name.to_lowercase();
    let mime = if low.ends_with(".svg") { "image/svg+xml" } else if low.ends_with(".png") { "image/png" } else { "image/jpeg" };
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(bytes.len() * 4 / 3 + 40);
    o += "data:"; o += mime; o += ";base64,";
    for c in bytes.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        o.push(T[(n >> 18) as usize & 63] as char); o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}
/// v2.6.8 부제 띠: 칸 이름표를 부제처럼 (글자 크기 · 모양 · 색 · 높이)
fn apply_sub(el: &Element, st: &Value) {
    let s = &st["sub"];
    let on = s["켬"].as_bool() == Some(true);
    cls(el, "subon", on);
    let shape = s["모양"].as_str().unwrap_or("막대");
    for (c, n) in [("sb-bar", "막대"), ("sb-band", "띠"), ("sb-ul", "밑줄"), ("sb-ol", "윗줄"), ("sb-txt", "글자만")] { cls(el, c, on && shape == n); }
    let h = he(el);
    let put = |p: &str, v: Option<String>| { match v { Some(v) => { let _ = h.style().set_property(p, &v); } None => { let _ = h.style().remove_property(p); } } };
    put("--subh", if on { Some(format!("{:.2}mm", s["높이"].as_f64().unwrap_or(5.4).clamp(2.0, 40.0))) } else { None });
    put("--subpt", if on { s["pt"].as_f64().map(|f| format!("{:.1}pt", f.clamp(3.0, 40.0))) } else { None });
    put("--subbg", if on { s["색"].as_str().filter(|c| !c.is_empty()).map(pal::css) } else { None });
    put("--subfg", if on { s["글색"].as_str().filter(|c| !c.is_empty()).map(pal::css) } else { None });
}
pub fn render(a: &App, k: &str, el: &Element) {
    let ex = el.query_selector(":scope > .dat").ok().flatten();
    let Some(d) = super::note::dat(a, k).filter(|d| a.live(k) && d.is_object()) else {
        if let Some(x) = ex { x.remove(); }
        cls(el, "hasdat", false);
        cls(el, "xmix", false);
        cls(el, "dsh", false);
        cls(el, "dtx", false);
        place_tx(el, true, 0.0, false);
        return;
    };
    let kind = sv(&d["종류"]);
    let g = a.s.geo[k];
    let (w, h0) = { let r = super::v269::rect(a, k); let _ = g; (r[2], r[3]) };
    // 표 · 일정과 함께 쓰는 글: 위 / 아래에 자리를 떼어 줌
    let shp = super::v2614::is_shape(d);
    cls(el, "dsh", shp);
    let tr = if kind == "복합" || shp { 0.0 } else { tx_reserve(a, k, w) };
    let top = super::v269::sty_opt(a, k).as_ref().and_then(|s| s["tp"].as_str()).map(|v| v != "아래").unwrap_or(true);
    cls(el, "dtx", tr > 0.0);
    place_tx(el, top, tr, tr > 0.0);
    let h = h0 - tr;
    let pc = he(el).style().get_property_value("--pc").ok().filter(|s| !s.is_empty()).unwrap_or("#2E6E79".into());
    let raw = super::tbl::raw_on(k) && !shp; // 계산 표의 「원래 표」 고치는 중 (v2.6.3)
    let lh = lab_h(a, k, &kind); // v2.6.8: 이름표(부제 띠) 높이
    let sig = format!("{}|{:.2}|{:.2}|{}|{}|{}|{}|{:.2}", serde_json::to_string(d).unwrap_or_default(), w, h, pc, a.imgs.values().filter(|i| i.added).count(), top, raw, lh); // 배치표 그림 수는 페이지 차례에 따라 달라지므로 넣지 않음 (v2.6.21)
    if let Some(x) = &ex {
        css(x, "top", &format!("{:.2}mm", lh + if top { tr } else { 0.0 }));
        css(x, "bottom", &format!("{:.2}mm", if top { 0.0 } else { tr }));
    }
    if ex.as_ref().map(|x| data(x, "sig") == sig).unwrap_or(false) { cls(el, "hasdat", true); cls(el, "xmix", kind == "복합"); super::draw::mir_dat(a, k, el); return; } // 새로 넣은 칸은 표시가 지워져 있을 수 있음 (v2.6.18)
    let html = if raw { super::tbl::raw_html(d) } else if super::tbl::is_flat(&kind) { super::tbl::html(d, &pc) } else { match kind.as_str() { "면적표" => area_html(d), "개요" => ovw_html(d), "타임라인" => tl_html(d, &pc, w, h - 6.5), "복합" => super::part::mix_html(a, d, w, h - lh), "경력" => cv_html(d, &pc, w, h - 9.0), "도형" => super::v2614::shape_html(d, k), _ => String::new() } };
    let x = ex.unwrap_or_else(|| { let x = create("div", "dat"); el.append_child(&x).ok(); x });
    x.set_class_name(&format!("dat d-{}{}", match kind.as_str() { "면적표" => "area", "개요" => "ovw", "타임라인" => "tl", "복합" => "mix", "경력" => "cv", "도형" => "shp", _ if d["표꼴"].is_object() => "etbl d-mm", _ if super::tbl::is_flat(&kind) => "etbl", _ => "x" }, if raw { " d-raw" } else { "" }));
    x.set_inner_html(&html);
    x.set_attribute("data-sig", &sig).ok();
    super::draw::mir_dat(a, k, el);
    css(&x, "top", &format!("{:.2}mm", lh + if top { tr } else { 0.0 }));
    css(&x, "bottom", &format!("{:.2}mm", if top { 0.0 } else { tr }));
    if !raw && kind == "경력" && super::v269::sty_opt(a, k).as_ref().and_then(|s| s["fs"].as_f64()).is_none() { fit_cv(&x, w, h - 5.4); }
    cls(el, "hasdat", true);
    cls(el, "xmix", kind == "복합"); // 어느 칸이든 안을 나누면 바탕은 비우고 부분 칸이 각자 그려짐
    if let Some(f) = super::v269::sty_opt(a, k).as_ref().and_then(|s| s["fs"].as_f64()) { css(&x, "--tfs", &format!("{}pt", f)); }
    else if let Some(f) = d["글크기"].as_f64() { css(&x, "--tfs", &format!("{}pt", f.clamp(4.0, 30.0))); } // v2.6.13 엑셀 붙여넣기 칸 맞춤
    match d["글크기"].as_f64() { Some(f) => { x.set_attribute("data-gfs", &format!("{}pt", f.clamp(4.0, 30.0))).ok(); } None => { x.remove_attribute("data-gfs").ok(); } }
}

// ───────────────────────── 표 읽기 (붙여 넣기 · xlsx · csv) ─────────────────────────
// ───────────────────────── 칸 속성 창 ─────────────────────────
/// 바탕 색 견본 (한 번 누르면 바로 바뀜 · 어두운 바탕이면 글씨는 흰색)
pub const PAL: [(&str, &str); 8] = [("#FFFFFF", "흰색"), ("#F2F4F4", "옅은 회색"), ("#DCE9EB", "옅은 청록"), ("#F4ECE4", "옅은 모래"), ("#2E6E79", "청록"), ("#2B2F31", "먹색"), ("#C98A12", "황토"), ("#C23B33", "빨강")];
pub fn is_dark(c: &str) -> bool {
    let c = &pal::hex_now(c);
    let h = c.trim_start_matches('#');
    if h.len() != 6 { return false; }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255) as f64;
    0.299 * p(0) + 0.587 * p(2) + 0.114 * p(4) < 140.0
}
pub fn swatches(cur: &str) -> String {
    // v2.6.13: 흰 종이 + 색 프리셋 열 색 (「$n」) — 제한 밖 색은 연하게 X
    let p = pal::preset_for(&pal::cur_bundle());
    let (cols, roles, u) = (pas_core::pal::colors(&p), pas_core::pal::roles(&p), pas_core::pal::usable(&p));
    format!(r##"<b class="sw{}" data-swbg="#FFFFFF" title="바탕 흰색 (종이)" style="background:#FFFFFF"></b>"##, if cur.eq_ignore_ascii_case("#FFFFFF") { " on" } else { "" })
        + &(0..pas_core::pal::N).map(|i| { let v = format!("${}", i + 1); let off = i >= u;
            format!(r#"<b class="sw{}{}" data-swbg="{}" title="{}" style="background:{}"></b>"#, if cur == v { " on" } else { "" }, if off { " off" } else { "" }, if off { String::new() } else { v.clone() },
                if off { format!("{}번 색 — 색 제한 밖", i + 1) } else { format!("바탕 {}번 색 ({}) — 프리셋을 바꾸면 같은 번호 색으로", i + 1, roles[i]) }, cols[i]) }).collect::<String>()
        + r#"<b class="sw none" data-swbg="" title="바탕 기본(배치표대로)">↺</b>"#
}
/// 「내용」: 보통 칸 · 자료 칸 모두 글을 채움 · 정렬 · (자료 칸이면) 표 위 / 아래
fn content_html(a: &App, k: &str, kind: &str, dk: &str, st: &Value) -> String {
    if dk == "복합" || matches!(kind, "img" | "dwg") { return String::new(); }
    let t = text_of(a, k);
    let ta = st["ta"].as_str().unwrap_or("왼쪽");
    let tp = st["tp"].as_str().unwrap_or("위");
    let on = |c: bool| if c { " on" } else { "" };
    let mut h = format!(r#"<div class="kp-sec">내용 <small>두 번 눌러 칸에서 바로 써도 됨</small></div>
<textarea id="kpTxt" class="kptxt" rows="4" placeholder="내용을 채워주세요">{}</textarea>
<div class="pg2 seg3"><span class="sl">정렬</span><button class="sdbtn{}" data-ta="왼쪽">왼쪽</button><button class="sdbtn{}" data-ta="가운데">가운데</button><button class="sdbtn{}" data-ta="오른쪽">오른쪽</button><button class="sdbtn{}" data-ta="양쪽">양쪽</button></div>"#,
        esc(&t), on(ta == "왼쪽"), on(ta == "가운데"), on(ta == "오른쪽"), on(ta == "양쪽"));
    if !dk.is_empty() {
        h += &format!(r#"<div class="pg2 seg3"><span class="sl">표와</span><button class="sdbtn{}" data-tp="위">표 위에</button><button class="sdbtn{}" data-tp="아래">표 아래에</button></div>"#, on(tp != "아래"), on(tp == "아래"));
    }
    h
}
pub fn draw_prop(a: &App) {
    let h = super::num::hold(); // v2.6.20 쓰던 자리 · 접힘을 되살림
    draw_prop_in(a);
    super::dock::arrange(a); // v2.6.21 묶음으로
    super::num::fold_back(a);
    super::num::enhance(a);
    super::num::back(h);
    super::lyr::soon(); // 레이어 창도 맞춤
}
fn draw_prop_in(a: &App) {
    super::tools::draw(a);
    let Some(box_) = q("#kanProp") else { return };
    if super::hed::on() { super::hed::panel(a, &box_); return; } // v2.6.23 머리말 편집
    if super::foot::on() { super::foot::panel(a, &box_); return; } // 꼬리말 편집
    if let Some(p) = super::hd::selected() { super::hd::draw_panel(a, p); return; } // 머리 칸 (v2.6.3)
    let Some(k) = a.sel.clone().filter(|k| a.live(k) && a.s.geo.contains_key(k)) else {
        box_.set_inner_html(&format!(r#"<div class="kp0">칸을 <b>한 번 누르면</b> 여기서 꾸밉니다.<br><small>오른쪽 클릭 = 메뉴(앞뒤 · 글자 모양 · 문단 모양 · 복사 · 붙여넣기)</small></div>{}"#, super::hd::add_btn(a) + &super::lay::html(a)));
        return;
    };
    let kind = a.kind_of(&k);
    let lab = if let Some(l) = a.s.lab.get(&k) { l.clone() } else if is_orig(&k) { sv(&a.ob(&k)["label"]) } else { a.s.add.get(&k).map(|x| x.label.clone()).unwrap_or_default() };
    let st = super::v269::sty_opt(a, &k).unwrap_or(Value::Null);
    let d = a.s.dat.get(&k).cloned().unwrap_or(Value::Null);
    let dk = if super::note::is_lead(&d) { String::new() } else { sv(&d["종류"]) };
    let g = a.s.geo[&k];
    let col = |key: &str, lab: &str, def: &str| {
        let v = st[key].as_str().unwrap_or("");
        format!(r#"<label class="pf2" title="{} 색 직접 고르기">{}<input type="color" data-sk="{}" value="{}"><button class="clr" data-sk="{}" title="배치표대로">{}</button></label>"#, lab, lab, key, if v.is_empty() { def } else { v }, key, if v.is_empty() { "기본" } else { "↺" })
    };
    let bd = st["bd"].as_str().unwrap_or("기본");
    let sel = |c: bool| if c { " selected" } else { "" };
    let z = st["z"].as_i64().unwrap_or(0);
    // v2.6.3 (E9): 칸 종류에 맞는 부분만 · 여러 칸이면 맨 위에 맞춤 · 잠금 줄
    let pick = is_pick(&kind);
    let texty = !pick && kind != "mix" && dk != "복합";
    let mut h = super::multi::panel_html(a);
    // v2.6.14 도형을 고치는 동안에는 도형 설정만 (아래로 굴려 찾지 않게)
    if super::shp::on().as_deref() == Some(k.as_str()) {
        h += &format!(r#"<div class="kp-h"><b>{}</b><small>{}</small></div>"#, esc(if lab.is_empty() { kn(&kind) } else { &lab }), kn(&kind));
        h += &super::shp::panel(a, &k);
        box_.set_inner_html(&h); box_.parent_element().map(|p| p.set_scroll_top(0));
        return;
    }
    h += &format!(r#"<div class="kp-h"><b>{}</b><small>{} · {}×{}칸 · {:.0}×{:.0}mm{}</small></div>
<div class="pg2 namer"><label class="pf2 wide">이름<input id="kpName" value="{}"></label><label class="pf2 chk1" title="칸 왼쪽 위 ■ 이름표를 보일지 (이름은 남음)"><input type="checkbox" id="kpLb"{}><span>보이기</span></label>{}</div>
{}
<div class="kp-sec">바탕</div><div class="swr">{}</div>
<div class="pg2">{}{}</div>"#,
        esc(if lab.is_empty() { kn(&kind) } else { &lab }), kn(&kind), g[1], g[3], super::v269::rect(a, &k)[2], super::v269::rect(a, &k)[3], if is_orig(&k) { "" } else { " · 새 칸" }, esc(&lab), if st["lb"].as_str().map(|v| v == "숨김" || v == "자리만").unwrap_or(false) { "" } else { " checked" }, lb_mode(&st), super::v269::panel_html(a, &k) + &sub_html(&st) + &ttl_html(&st),
        swatches(st["bg"].as_str().unwrap_or("")),
        col("bg", "바탕", if kind == "role" { "#2B2F31" } else { "#FFFFFF" }), col("fg", "글씨", if kind == "role" { "#FFFFFF" } else { "#1B272B" }));
    h += &super::note::panel(a, &k); h += &super::shp::panel(a, &k); // v2.6.14
    if pick || a.img_of(&k).is_some() { h += &super::hub::img_html(a, &k); h += &super::lay::view_html(a, &k); }
    if texty {
        h += &format!(r#"<div class="kp-sec">글자</div>
<div class="pg2 fsr"><button class="sdbtn ic" data-act="fs-" title="글자 작게">A−</button><label class="pf2 fsn"><input type="number" step="0.5" min="4" max="40" id="kpFs" value="{}" placeholder="기본"><i>pt</i></label><button class="sdbtn ic" data-act="fs+" title="글자 크게">A+</button>
</div>{}
<div class="pg2"><button class="sdbtn" data-act="font">글자 모양…</button><button class="sdbtn" data-act="para">문단 모양…</button></div>"#,
            st["fs"].as_f64().map(|v| v.to_string()).unwrap_or_default(), super::style::panel_html(a, &k));
    }
    h += &format!(r#"<div class="kp-sec">테두리 <small>없음 = 선을 아예 뺌</small></div>
<div class="pg2"><label class="pf2" title="칸 테두리 굵기">선<select id="kpBd"><option{}>기본</option><option{}>없음</option><option{}>얇게</option><option{}>보통</option><option{}>굵게</option></select></label>{}</div>
<div class="pg2"><button class="sdbtn" data-act="same" title="테두리 · 이름 보이기 · 그림 설명 모양을 같은 종류 칸 모두에 (글은 그대로)">이 모양을 같은 종류 칸 모두에</button></div>
<div class="kp-sec">앞뒤 <small>{}</small></div>
<div class="pg2 zr"><button class="sdbtn ic" data-act="front" title="맨 앞으로 (Ctrl+Shift+])">⤒</button><button class="sdbtn ic" data-act="up" title="앞으로 (Ctrl+])">↑</button><button class="sdbtn ic" data-act="down" title="뒤로 (Ctrl+[)">↓</button><button class="sdbtn ic" data-act="back" title="맨 뒤로 (Ctrl+Shift+[)">⤓</button>
<button class="sdbtn ic" data-act="copy" title="복사 (Ctrl+C)">⧉</button><button class="sdbtn ic" data-act="cut" title="잘라내기 (Ctrl+X)">✂</button><button class="sdbtn ic warn" data-act="del" title="빼기 (Delete)">×</button></div>
{}{}"#,
        sel(bd == "기본"), sel(bd == "없음"), sel(bd == "얇게"), sel(bd == "보통" || bd == "진하게"), sel(bd == "굵게"), col("bc", "선 색", "#1B272B"),
        if z == 0 { "배치표 순서".to_string() } else { format!("순서 {:+}", z) },
        cap_html(a, &k, &kind), content_html(a, &k, &kind, &dk, &st));
    h += &super::hub::tbl_html(a, &k);
    h += &super::hub::lock_rows(a, &k);
    let dsel = format!(r#"<select id="kpDk" class="sdsel" title="표 · 일정 · 경력을 엑셀에서 읽어 그리는 칸"><option value="">없음 (보통 칸)</option><option{}>면적표</option><option value="개요"{}>건축개요</option><option{}>타임라인</option><option{}>경력</option><option value="복합"{}>복합 (칸 안을 나눔)</option></select>"#,
        sel(dk == "면적표"), sel(dk == "개요"), sel(dk == "타임라인"), sel(dk == "경력"), sel(dk == "복합"));
    if pick && dk.is_empty() { h += &format!(r#"<details class="kdat"><summary>자료 칸으로 바꾸기</summary>{}</details>"#, dsel); }
    else { h += &format!(r#"<div class="kp-sec">자료 칸</div>{}"#, dsel); }
    if matches!(dk.as_str(), "면적표" | "개요" | "타임라인" | "경력") {
        h += r#"<div class="kdat"><div class="pg2"><label class="sdbtn file pri" title=".xlsx · .csv 파일을 읽어 표로 (시안을 새로 만들 때는 06\표자료\ 의 같은 파일을 다시 읽음)">엑셀 · CSV 불러오기<input type="file" id="kpFile" accept=".xlsx,.xlsm,.xls,.ods,.csv,.tsv,.txt" hidden></label></div>
<details class="kpaste"><summary>엑셀에서 복사해 붙여 넣기</summary><textarea id="kpTsv" rows="3" placeholder="엑셀에서 칸을 골라 Ctrl+C → 여기 Ctrl+V"></textarea><button id="kpTsvGo" class="sdbtn">붙여 넣은 표로 바꾸기</button></details>"#;
        if let Some(f) = d["파일"].as_str() { h += &format!(r#"<div class="kfile" title="시안을 새로 만들 때 06\표자료\ 에서 이 파일을 다시 읽습니다">연결: <b>{}</b>{}</div>"#, esc(f), d["시트"].as_str().map(|s| format!(" · {}", esc(s))).unwrap_or_default()); }
        let ck = |key: &str, lab: &str, def: bool| format!(r#"<label><input type="checkbox" data-ok="{}"{}> {}</label>"#, key, if opt(&d, key, def) { " checked" } else { "" }, lab);
        match dk.as_str() {
            "면적표" => h += &format!(r#"<div class="pg2 chk">{}{}{}</div>"#, ck("소계", "소계", true), ck("비율", "비율", true), ck("합계", "합계", true)),
            "개요" => h += &format!(r#"<div class="pg2 chk">{}</div>"#, ck("자동계산", "건폐율 · 용적률 자동 계산", true)),
            "경력" => {
                let c = d["옵션"]["단"].as_i64().unwrap_or(0);
                h += &format!(r#"<div class="pg2 chk">{}{}{}{}{}{}</div><label class="pf2 wide">단<select id="kpCvCol"><option value="0"{}>자동</option><option value="1"{}>1단</option><option value="2"{}>2단</option><option value="3"{}>3단</option></select></label>"#,
                    ck("수록강조", "수록 줄 강조", true), ck("수록만", "수록만 보기", false), ck("용도", "용도", true), ck("담당업무", "담당업무", false), ck("비고", "비고(결과)", true), ck("기간짧게", "기간 짧게", true) + &ck("비고짧게", "비고 짧게", true),
                    sel(c == 0), sel(c == 1), sel(c == 2), sel(c == 3));
            }
            _ => {
                let l = d["옵션"]["목록"].as_str().unwrap_or("모두");
                let c = d["옵션"]["열"].as_i64().unwrap_or(2);
                h += &format!(r#"<div class="pg2"><label class="pf2">아래 목록<select id="kpTlL"><option{}>모두</option><option{}>중요만</option><option{}>없음</option></select></label><label class="pf2">목록 열<select id="kpTlC"><option{}>1</option><option{}>2</option><option{}>3</option></select></label></div>
<div class="pg2 chk">{}<button id="kpAuto" class="sdbtn" title="처음 · 끝 · 착공/타설/준공/결정/변경 같은 말이 든 일정을 분기점으로">중요 자동 고르기</button></div>
<details class="tlev"><summary>그래프 이름표 고르기 (✓ 분기점 · 눈 숨김)</summary>"#,
                    sel(l == "모두"), sel(l == "중요만"), sel(l == "없음"), sel(c == 1), sel(c == 2), sel(c == 3), ck("작은점", "나머지는 작은 점", true));
                for (i, it) in d["항목"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    h += &format!(r#"<label class="ev{}"><input type="checkbox" data-ev="{}"{}><input type="checkbox" class="hid" data-eh="{}"{} title="숨김"><b>{}</b> {}</label>"#,
                        if it["숨김"].as_bool().unwrap_or(false) { " off" } else { "" }, i, if it["중요"].as_bool().unwrap_or(false) { " checked" } else { "" },
                        i, if it["숨김"].as_bool().unwrap_or(false) { " checked" } else { "" }, esc(&sv(&it["날짜"]).get(2..).unwrap_or("").replace('-', ".")), esc(&sv(&it["제목"])));
                }
                h += "</details>";
            }
        }
        h += "</div>";
    }
    if dk == "복합" && d["프리셋"].is_object() { h += &super::preset::panel_html(&d); }
    if dk == "복합" { h += &super::part::panel_html(&k, &d); }
    if dk == "복합" {
        h += &format!(r#"<div class="kdat"><div class="pg2"><button id="kpBld" class="sdbtn pri" title="칸 안의 작은 칸마다 글은 두 번 눌러 쓰고, 그림은 서랍에서 끌어 놓습니다">칸 안 나누기 편집</button><label class="pf2">안 간격<input type="number" step="0.5" id="kpGap" value="{}"><i>mm</i></label></div></div>"#, d["간격"].as_f64().unwrap_or(1.5));
    }
    h += &super::comp::panel_html(a, &k); // v2.6.29 등록한 칸에서 온 칸
    h += &format!(r#"<details class="kdat"><summary>이 칸을 내 견본으로</summary><div class="pg2"><input id="kpSaveName" placeholder="견본 이름" value="{}"><button id="kpSave" class="sdbtn">저장</button></div></details>"#, esc(&lab));
    h += &super::lay::html(a);
    box_.set_inner_html(&h);
}
/// 바탕 색 바꾸기 (견본 · 떠 있는 도구줄) — 어두운 바탕이면 글씨를 흰색으로, 밝은 바탕으로 돌아오면 자동 흰 글씨는 뺌
pub fn set_bg(a: &mut App, c: &str) {
    prop_change(a, |a, k| bg_in(a, k, c));
    draw_prop(a);
}
/// 칸 하나의 바탕 (미리 보기도 같이 씀)
pub fn bg_in(a: &mut App, k: &str, c: &str) {
    let fg = a.s.sty.get(k).and_then(|s| s["fg"].as_str().map(|x| x.to_string()));
    super::draw::set_fill(a, k, c); // v2.6.17 비워 둔 칸도 색이 보이게
    if !c.is_empty() && is_dark(c) && fg.is_none() { sty_set(a, k, "fg", json!("#FFFFFF")); }
    if (c.is_empty() || !is_dark(c)) && fg.as_deref() == Some("#FFFFFF") { sty_set(a, k, "fg", Value::Null); }
}
pub fn prop_change(a: &mut App, mut f: impl FnMut(&mut App, &str)) {
    // 여러 칸을 골랐으면 모두에 (v2.6.3)
    let ks = super::multi::targets(a);
    if ks.is_empty() { return; }
    // 모두 「잠김」이면 시작하지 않음 (고쳤다가 되돌리지 않게)
    if ks.iter().all(|k| super::hub::lock_of(&a.s, k, a.page_of(k)) == "잠김") { super::hub::barred(a, &ks[0], false); return; }
    a.snap();
    for k in &ks {
        f(a, k);
        if let Some(el) = blk(k) { if let Some(x) = el.query_selector(":scope > .dat").ok().flatten() { x.remove_attribute("data-sig").ok(); } }
    }
    a.render_all(); a.save();
}
/// v2.6.8 부제 띠 패널 (글은 words.rs 문구 표에서)
fn sub_html(st: &Value) -> String {
    use super::words as w;
    let s = &st["sub"];
    let on = s["켬"].as_bool() == Some(true);
    let shape = s["모양"].as_str().unwrap_or("막대");
    let mut btns = String::new();
    for (v, t) in w::SUB_SHAPES { btns += &format!(r#"<button class="sdbtn{}" data-subv="모양|{}"{}>{}</button>"#, if shape == v { " on" } else { "" }, v, if on { "" } else { " disabled" }, t); }
    let col = |key: &str, lab: &str, def: &str| { let c = s[key].as_str().unwrap_or(""); format!(r#"<label class="pf2">{}<input type="color" data-sub="{}" value="{}"{}><button class="clr" data-subv="{}|" title="처음대로">{}</button></label>"#, lab, key, if c.is_empty() { def } else { c }, if on { "" } else { " disabled" }, key, if c.is_empty() { "기본" } else { "↺" }) };
    format!(r#"<details class="kdat ksub"{}><summary>{}{}</summary><div class="sd-note">{}</div>
<div class="pg2 chk"><label><input type="checkbox" data-sub="켬"{}> {}</label></div>
<div class="pg2 seg3">{}</div>
<div class="pg2"><label class="pf2">{}<input type="number" data-sub="pt" min="3" max="40" step="0.5" value="{}" placeholder="8"{}><i>pt</i></label><label class="pf2">{}<input type="number" data-sub="높이" min="2" max="40" step="0.5" value="{}" placeholder="5.4"{}><i>mm</i></label></div>
<div class="pg2">{}{}</div></details>"#,
        if on { " open" } else { "" }, w::SUB_TITLE, if on { " · 켬" } else { "" }, w::SUB_NOTE, if on { " checked" } else { "" }, w::SUB_ON, btns,
        w::SUB_PT, s["pt"].as_f64().map(|v| v.to_string()).unwrap_or_default(), if on { "" } else { " disabled" },
        w::SUB_H, s["높이"].as_f64().map(|v| v.to_string()).unwrap_or_default(), if on { "" } else { " disabled" },
        col("색", w::SUB_BG, "#2E6E79"), col("글색", w::SUB_FG, "#1B272B"))
}
/// 부제 띠 값 하나 바꾸기 (null = 지움)
pub(crate) fn sub_set(a: &mut App, k: &str, f: &str, v: Value) {
    let mut s = a.s.sty.get(k).map(|x| x["sub"].clone()).filter(|x| x.is_object()).unwrap_or(json!({}));
    if v.is_null() { s.as_object_mut().unwrap().remove(f); } else { s[f] = v; }
    if f == "켬" && s["켬"].as_bool() == Some(true) && s["모양"].is_null() { s["모양"] = json!("막대"); }
    // v2.6.20 이름 자리를 숨긴 칸은 띠도 안 보이므로 함께 켬
    if f == "켬" && s["켬"].as_bool() == Some(true) && a.s.sty.get(k).map(|x| x["lb"].is_string()).unwrap_or(false) { sty_set(a, k, "lb", Value::Null); toast(super::wdock::SUB_LAB_ON); }
    sty_set(a, k, "sub", if s.as_object().map(|o| o.is_empty() || (o.len() == 1 && s["켬"] == json!(false))).unwrap_or(true) { Value::Null } else { s });
}
pub fn sty_set(a: &mut App, k: &str, key: &str, v: Value) {
    let mut st = a.s.sty.get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
    if v.is_null() { st.as_object_mut().unwrap().remove(key); } else { st[key] = v; }
    if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(k); } else { a.s.sty.insert(k.into(), st); }
}

// ───────────────────────── 내 견본 라이브러리 ─────────────────────────
pub fn load_lib(plan: &Value) -> Value {
    let mut lib = json!({"칸": [], "레이아웃": []});
    let mut add = |src: &Value| {
        for kind in ["칸", "레이아웃"] {
            for it in src[kind].as_array().cloned().unwrap_or_default() {
                let id = sv(&it["id"]);
                if id.is_empty() { continue; }
                let arr = lib[kind].as_array_mut().unwrap();
                if !arr.iter().any(|x| sv(&x["id"]) == id) { arr.push(it); }
            }
        }
    };
    if let Some(t) = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(LIB_KEY).ok().flatten()) { if let Ok(v) = serde_json::from_str::<Value>(&t) { add(&v); } }
    if let Some(t) = q("#libjson").and_then(|e| e.text_content()) { if let Ok(v) = serde_json::from_str::<Value>(&t) { add(&v); } }
    add(&plan["내견본"]);
    seen(&lib, &stored().unwrap_or_default());
    lib
}
// 창을 둘 켜면 견본 목록을 함께 씀: 적기 바로 앞에 다시 읽어 이 창이 고친 견본만 바꿔 넣음
type Sigs = BTreeMap<(String, String), String>;
thread_local! { /// (이 창의 목록, 저장된 목록)이 마지막으로 어땠나: (갈래, 견본 번호) → 지문
    static SEEN: RefCell<(Sigs, Sigs)> = const { RefCell::new((BTreeMap::new(), BTreeMap::new())) }; }
fn stored() -> Option<Value> { win().local_storage().ok().flatten()?.get_item(LIB_KEY).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).filter(|v: &Value| v.is_object()) }
fn sigs(lib: &Value) -> Sigs { ["칸", "레이아웃"].iter().flat_map(|k| lib[*k].as_array().into_iter().flatten().map(move |x| ((k.to_string(), sv(&x["id"])), super::safe::hash(&x.to_string())))).collect() }
fn seen(mine: &Value, disk: &Value) { SEEN.with(|s| *s.borrow_mut() = (sigs(mine), sigs(disk))); }
/// 이 PC의 견본 목록에 적음 → 다른 창도 고친 같은 견본들 (이 창의 것이 남음)
pub(crate) fn save_lib(a: &mut App) -> Vec<Value> {
    use pas_core::comp as c;
    let Ok(Some(ls)) = win().local_storage() else { return vec![] };
    let (mut both, mut alive, mut other) = (vec![], None, false);
    if let Some(disk) = stored() {
        let (m0, d0) = SEEN.with(|s| s.borrow().clone());
        let (m1, d1) = (sigs(&a.lib), sigs(&disk));
        for kind in ["칸", "레이아웃"] {
            let of = |x: &Value| (kind.to_string(), sv(&x["id"]));
            let mut dl: BTreeMap<String, Value> = BTreeMap::new(); let mut ord = vec![];
            for x in disk[kind].as_array().into_iter().flatten() { ord.push(sv(&x["id"])); dl.insert(sv(&x["id"]), x.clone()); }
            let mut out = vec![];
            for mut x in a.lib[kind].as_array().cloned().unwrap_or_default() {
                let k = of(&x);
                let (mine, theirs) = (m0.get(&k) != m1.get(&k), d0.get(&k) != d1.get(&k));
                match dl.remove(&k.1) {
                    Some(d) if theirs && !mine => { other = true; x = d; }
                    Some(d) if theirs && !c::same_def(&d, &x) => { if c::ready(&x) && c::ready(&d) && x["코드"] == d["코드"] { c::win(&mut x, &d); } both.push(d); }
                    None if theirs && !mine => { other = true; continue; } // 다른 창에서 지움
                    _ => {}
                }
                out.push(x);
            }
            for id in ord { if let Some(d) = dl.remove(&id) {
                let k = of(&d);
                if m0.contains_key(&k) { if d0.get(&k) == d1.get(&k) { continue; } alive = Some(sv(&d["name"])); } // 이 창에서 지움. 그 사이 다른 창에서 고친 것이면 남김
                other = true; out.push(d);
            } }
            a.lib[kind] = Value::Array(out);
        }
    }
    let t = serde_json::to_string(&a.lib).unwrap();
    if ls.set_item(LIB_KEY, &t).is_ok() { let l = a.lib.clone(); seen(&l, &l); } else { super::pool::full_warn(); }
    if other { add_lib_pats(a); }
    let say = if let Some(x) = both.first() { Some(super::words::cp_both(&sv(&x["name"]), both.len())) } else { alive.map(|n| super::words::cp_alive(&n)) };
    if let Some(s) = say { super::acts::later(1800, move || toast(&s)); } // 하던 일을 알리는 말 다음에
    both
}
impl App {
    pub(crate) fn lib_used(&self) -> bool { self.lib["칸"].as_array().map(|a| !a.is_empty()).unwrap_or(false) || self.lib["레이아웃"].as_array().map(|a| !a.is_empty()).unwrap_or(false) }
}
fn item_pat(it: &Value, page: bool) -> Pat {
    let slots: Vec<Slot> = it["slots"].as_array().cloned().unwrap_or_default().iter().filter_map(|s| { let s = s.as_array()?; Some((sv(&s[0]), s[1].as_i64()?, s[2].as_i64()?, s[3].as_i64()?, s[4].as_i64()?)) }).collect();
    let n = slots.len();
    let pick = |key: &str| -> Vec<Value> { let v: Vec<Value> = it[key].as_array().cloned().unwrap_or_default(); (0..n).map(|i| v.get(i).cloned().unwrap_or(Value::Null)).collect() };
    let base = cat_of(&slots);
    let arr = if page { format!("레이아웃 · {}", sv(&it["cat"])) } else { format!("칸 · {}", if slots.iter().any(|s| s.0 == "mix") { "복합" } else { base }) };
    Pat { name: sv(&it["name"]), slots, page, from: "내 견본".into(), cat: MINE, arr, dat: pick("dat"), sty: pick("sty"), user: Some(sv(&it["id"])), bundle: String::new(), pv: None, inner: it["속"].clone() }
}
pub fn add_lib_pats(a: &mut App) {
    a.cat.retain(|p| p.user.is_none());
    for (kind, page) in [("칸", false), ("레이아웃", true)] { for it in a.lib[kind].as_array().cloned().unwrap_or_default() { a.cat.push(item_pat(&it, page)); } }
}
pub fn refresh_lib(a: &mut App) -> Vec<Value> {
    let both = save_lib(a);
    add_lib_pats(a);
    if let Some(s) = q("#catSel") {
        let cur = selv("#catSel");
        let mut co = String::new();
        for c in CATS { let n = a.cat.iter().filter(|p| p.cat == c).count(); if c == super::preset::PRESET && n == 0 { continue; } co += &format!(r#"<option value="{}"{}>{} ({})</option>"#, c, if c == cur { " selected" } else { "" }, c, n); }
        s.set_inner_html(&co);
    }
    a.draw_pats(true);
    both
}
/// v2.6.16 「칸 넣기」를 열어 내 견본 목록을 보임 (방금 등록한 칸이 바로 보이게)
pub fn show_mine(a: &mut App) {
    if let Some(s) = q("#catSel").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { s.set_value(MINE); }
    a.draw_pats(true);
    edit::side_tab("add");
}
pub fn mine_head(a: &App) -> String {
    let mut co = String::new();
    for c in LCATS { co += &format!("<option>{}</option>", c); }
    format!(r#"<div class="mine">
<button id="lbNew" class="sdbtn pri">칸 견본 만들기 (그려서)</button>
<div class="sd-k2">지금 쪽(파란 테두리) → 내 레이아웃</div>
<div class="pg2"><input id="lbName" placeholder="레이아웃 이름"><select id="lbCat">{}</select></div>
<div class="pg2"><button id="lbSave" class="sdbtn">저장 (같은 이름이면 고침)</button><button id="lbClear" class="sdbtn">지금 쪽 비우기</button></div>
<div class="pg2"><button id="lbExp" class="sdbtn">라이브러리 내보내기</button><label class="sdbtn file">불러오기<input type="file" id="lbImp" accept=".json" hidden></label></div>
<div class="sd-note">내 견본 {}개 · 레이아웃 {}개 — 이 PC 브라우저에 저장되고, 내보낸 파일(레이아웃_라이브러리_….json)을 06 · 10 폴더에 두면 다음 시안에도 들어갑니다.</div></div>"#,
        co, a.lib["칸"].as_array().map(|x| x.len()).unwrap_or(0), a.lib["레이아웃"].as_array().map(|x| x.len()).unwrap_or(0))
}
fn stamp() -> String { let d = js_sys::Date::new_0(); format!("{}{:02}{:02}-{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes()) }
fn lib_put(a: &mut App, kind: &str, name: &str, cat: &str, slots: Vec<Slot>, dat: Vec<Value>, sty: Vec<Value>) -> bool {
    let item = json!({"id": format!("u{}{}", (now_ms() as u64) % 1_000_000_000, rand36()), "name": name, "cat": cat,
        "slots": slots.iter().map(|s| json!([s.0, s.1, s.2, s.3, s.4])).collect::<Vec<_>>(), "dat": dat, "sty": sty, "만든때": stamp()});
    let arr = a.lib[kind].as_array_mut().unwrap();
    match arr.iter().position(|x| sv(&x["name"]) == name && sv(&x["cat"]) == cat) {
        Some(i) => { let id = arr[i]["id"].clone(); arr[i] = item; arr[i]["id"] = id; true }
        None => { arr.push(item); false }
    }
}
/// 쪽 칸들 → 견본 칸 목록 (자료 칸은 종류 · 옵션 · 복합 나눔만 남기고 내용은 비움)
fn page_slots(a: &App, p: usize, keys: &[String]) -> (Vec<Slot>, Vec<Value>, Vec<Value>) {
    let (mut sl, mut dt, mut st) = (vec![], vec![], vec![]);
    let (c0, r0) = (keys.iter().map(|k| a.s.geo[k][0]).min().unwrap_or(0), keys.iter().map(|k| a.s.geo[k][2]).min().unwrap_or(0));
    let _ = p;
    for k in keys {
        let g = a.s.geo[k];
        let kind = a.kind_of(k);
        sl.push((kind, g[0] - c0, g[1], g[2] - r0, g[3]));
        dt.push(a.s.dat.get(k).map(|d| template_dat(d)).unwrap_or(Value::Null));
        let mut x = a.s.sty.get(k).cloned().unwrap_or(Value::Null);
        super::comp::strip(&mut x); // 코드는 붙일 때 새로 적음 (v2.6.29)
        st.push(x);
    }
    (sl, dt, st)
}
fn item_of(name: &str, cat: &str, slots: Vec<Slot>, dat: Vec<Value>, sty: Vec<Value>) -> Value {
    json!({"id": "", "name": name, "cat": cat, "slots": slots.iter().map(|s| json!([s.0, s.1, s.2, s.3, s.4])).collect::<Vec<_>>(), "dat": dat, "sty": sty, "만든때": stamp()})
}
/// 글 · mm 자리 없이 칸 모양만 담는 견본 (오른쪽 패널의 「이 칸을 내 견본으로」)
pub fn make_plain(a: &App, name: &str, keys: &[String]) -> Value {
    let (mut sl, dt, mut st) = page_slots(a, a.page_of(&keys[0]), keys);
    let dt: Vec<Value> = dt.iter().map(pool::full).collect();
    for (i, d) in dt.iter().enumerate() { if sv(&d["종류"]) == "복합" { sl[i].0 = "mix".into(); } if let Some(o) = st[i].as_object_mut() { o.remove("gp"); } }
    let cat = if sl.iter().any(|s| s.0 == "mix") { "복합".to_string() } else { cat_of(&sl).to_string() };
    item_of(name, &cat, sl, dt, st)
}
/// v2.6.16 칸 등록: 고른 칸들의 견본 정의 (그림 자리는 비움 · with_text면 글도). 담는 일은 comp::save_item
pub fn make_item(a: &App, name: &str, keys: &[String], with_text: bool) -> Value {
    let p = a.page_of(&keys[0]);
    let (mut sl, mut dt, mut st) = page_slots(a, p, keys);
    let g0 = [keys.iter().map(|k| a.s.geo[k][0]).min().unwrap_or(0), keys.iter().map(|k| a.s.geo[k][2]).min().unwrap_or(0)];
    let (x0, y0) = (a.g.x(g0[0]), a.g.y(g0[1]));
    let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let (mut mm, mut txt, mut lab, mut rt) = (vec![], vec![], vec![], vec![]);
    for (i, k) in keys.iter().enumerate() {
        if let Some(o) = st[i].as_object_mut() { o.remove("gp"); }
        if with_text { if let Some(d) = a.s.dat.get(k) {
            let mut d = pool::full(d);
            if let Some(ps) = d["칸"].as_array_mut() { for p in ps { if let Some(o) = p.as_object_mut() { o.remove("src"); o.remove("그림"); } } }
            dt[i] = d;
        } } else if !dt[i].is_null() { dt[i] = pool::full(&dt[i]); }
        if sv(&dt[i]["종류"]) == "복합" { sl[i].0 = "mix".into(); }
        mm.push(a.s.mm.get(k).map(|m| json!([r3(m[0] - x0), r3(m[1] - y0), m[2], m[3]])).unwrap_or(Value::Null));
        let own = a.s.txt.get(k).cloned().or_else(|| if is_orig(k) { a.ob(k)["text"].as_str().map(|t| t.to_string()) } else { None });
        txt.push(if with_text { json!(own) } else { Value::Null });
        rt.push(if with_text { a.s.rt.get(k).cloned().unwrap_or(Value::Null) } else { Value::Null });
        lab.push(json!(a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() })));
    }
    let cat = if sl.iter().any(|s| s.0 == "mix") { "복합".to_string() } else { cat_of(&sl).to_string() };
    let mut it = item_of(name, &cat, sl, dt, st);
    it["속"] = json!({"mm": mm, "txt": txt, "rt": rt, "lab": lab});
    it
}
fn template_dat(d: &Value) -> Value {
    let mut t = d.clone();
    match sv(&d["종류"]).as_str() {
        "면적표" | "개요" => { t["표"] = json!([]); if let Some(o) = t.as_object_mut() { o.remove("파일"); o.remove("시트"); } }
        "타임라인" => { t["항목"] = json!([]); }
        "복합" => { if let Some(ps) = t["칸"].as_array_mut() { for p in ps { if let Some(o) = p.as_object_mut() { o.remove("src"); o.remove("그림"); o.insert("text".into(), json!("")); } } } }
        _ => {}
    }
    t
}

// ───────────────────────── 칸 견본 만들기 (격자에 그려서) ─────────────────────────
/// 칸 안 조각 하나 (편집 창): 종류 · 자리(칸 안 비율 0~1) · 원래 조각 자료(글 · 그림 · 꾸밈 · 내 설정)
#[derive(Clone)]
struct BP { k: String, x: f64, y: f64, w: f64, h: f64, o: Value }
#[derive(Clone)]
struct Bld { n: i64, m: i64, sub: f64, parts: Vec<BP>, kind: String, mix: bool, gap: f64, target: Option<String>, down: Option<(i64, i64)>, name: String, bw: f64, bh: f64,
    /// v2.6.8 줄(위부터) · 열(왼쪽부터) 크기 — (방식 비율|mm|채움, 값). touched = 작가님이 손댐(저장함)
    rows: Vec<(String, f64)>, cols: Vec<(String, f64)>, touched: bool }
thread_local! { static BLD: RefCell<Option<Bld>> = RefCell::new(None); static BCUT: RefCell<Option<(char, usize)>> = RefCell::new(None);
    /// v2.6.13 칸 안 크기 줄 · 열 번호를 그림 위에 보임 (이 편집 창에서만)
    static BNUM: std::cell::Cell<bool> = std::cell::Cell::new(true); }
/// 편집 창의 안 자리 높이(mm) — 칸 높이에서 이름표 자리를 뺀 것
fn bld_dh(b: &Bld) -> f64 { (b.bh - 5.4).max(5.0) }
fn bld_dat(b: &Bld) -> Value {
    let mut d = json!({"종류": "복합", "간격": b.gap, "칸": bld_parts(b)});
    if b.touched {
        let t = |v: &Vec<(String, f64)>| Value::Array(v.iter().map(|(m, x)| json!({"방식": m, "값": (x * 100.0).round() / 100.0})).collect());
        d["줄"] = t(&b.rows); d["열"] = t(&b.cols);
    }
    d
}
/// 지금 조각들의 경계에서 줄 · 열 수를 다시 세고, 수가 바뀌면 모두 비율(지금 크기)로
fn bld_sync(b: &mut Bld) {
    let d = json!({"칸": bld_parts(b)});
    for ax in ['y', 'x'] {
        let c = pas_core::preset::cuts(&d, ax);
        let n = c.len().saturating_sub(1);
        let v = if ax == 'y' { &mut b.rows } else { &mut b.cols };
        if v.len() != n { *v = (0..n).map(|i| ("비율".to_string(), ((c[i + 1] - c[i]) * 10000.0).round() / 100.0)).collect(); }
    }
}
/// 줄 · 열 값대로 조각 자리를 다시 셈 (지금 칸 크기에서)
fn bld_solve(b: &mut Bld) {
    let t = b.touched; b.touched = true;
    let d = bld_dat(b);
    b.touched = t;
    let rs = pas_core::preset::resolve_parts(&d, b.bw, bld_dh(b));
    for (p, r) in b.parts.iter_mut().zip(rs) { p.x = r[0]; p.y = r[1]; p.w = r[2].max(0.005); p.h = r[3].max(0.005); }
}
fn bld_with<R>(f: impl FnOnce(&mut Bld) -> R) -> Option<R> { BLD.with(|b| b.borrow_mut().as_mut().map(f)) }
const BK: [&str; 9] = ["dwg", "img", "tbl", "txt", "role", "acc", "bar", "cap", "num"];
fn bkn(k: &str) -> &'static str { if k == "role" { "역할" } else { pas_core::preset::kind_name(k) } }
fn open_builder(target: Option<(String, Value, i64, i64)>) {
    let (cw, rh, gut, rgut) = with(|a| (a.g.cw, a.g.rh, a.g.gut, a.g.rgut)).unwrap_or((19.0, 12.0, 2.4, 3.0));
    let b = match &target {
        Some((k, d, n, m)) => {
            // v2.6.5: 이미 나눈 칸은 자리를 반올림하지 않고 그대로 (프리셋 모양 그대로 보임) · 새로 그리는 칸은 쪽 칸의 1/4 격자
            let (cn, rn) = ((*n).clamp(1, 12), (*m).clamp(1, 12));
            let parts = d["칸"].as_array().cloned().unwrap_or_default().iter().map(|p| BP { k: sv(&p["k"]), x: fv(&p["x"]), y: fv(&p["y"]), w: fv(&p["w"]).max(0.01), h: fv(&p["h"]).max(0.01), o: p.clone() }).collect();
            let mut b = Bld { n: cn * 4, m: rn * 4, sub: 4.0, parts, kind: "img".into(), mix: true, gap: d["간격"].as_f64().unwrap_or(1.5), target: Some(k.clone()), down: None, name: String::new(),
                bw: cn as f64 * cw + (cn - 1) as f64 * gut, bh: rn as f64 * rh + (rn - 1) as f64 * rgut, rows: vec![], cols: vec![], touched: false };
            // 적어 둔 줄 · 열 크기가 있으면 이어받고, 이 칸 크기에서의 자리로
            let (ty, tx) = (pas_core::preset::track_specs(d, 'y'), pas_core::preset::track_specs(d, 'x'));
            b.touched = ty.is_some() || tx.is_some();
            bld_sync(&mut b);
            if let Some(v) = ty { b.rows = v; }
            if let Some(v) = tx { b.cols = v; }
            if b.touched { bld_solve(&mut b); }
            b
        }
        None => Bld { n: 6, m: 4, sub: 2.0, parts: vec![], kind: "img".into(), mix: true, gap: 1.5, target: None, down: None, name: String::new(), bw: 3.0 * cw + 2.0 * gut, bh: 2.0 * rh + rgut, rows: vec![], cols: vec![], touched: false },
    };
    BLD.with(|x| *x.borrow_mut() = Some(b));
    let el = q("#bld").unwrap_or_else(|| { let e = create("div", "bld"); e.set_id("bld"); doc().body().unwrap().append_child(&e).ok(); wire_builder(&e); e });
    cls(&el, "on", true);
    draw_builder();
}
/// 편집 창 조각들 → 복합 칸 조각 자료 (원래 조각의 글 · 그림 · 꾸밈 · 내 설정은 이어받음)
fn bld_parts(b: &Bld) -> Vec<Value> {
    let pic = |k: &str| k == "img" || k == "dwg";
    let r4 = |v: f64| (v * 10000.0).round() / 10000.0;
    b.parts.iter().map(|p| {
        let mut o = if p.o.is_object() { p.o.clone() } else { json!({"label": bkn(&p.k), "text": ""}) };
        let ok = sv(&o["k"]);
        if p.o.is_object() && ok != p.k {
            if let Some(m) = o.as_object_mut() {
                if !(pic(&ok) && pic(&p.k)) { m.remove("src"); m.remove("그림"); }
                if pic(&p.k) { m.insert("text".into(), json!("")); }
                m.remove("st"); // 꾸밈은 그 종류의 것이라 뺌 (내 설정 my는 남김)
                if !m.get("손봄").and_then(|v| v.as_bool()).unwrap_or(false) { m.insert("label".into(), json!(bkn(&p.k))); }
            }
        }
        o["k"] = json!(p.k); o["x"] = json!(r4(p.x)); o["y"] = json!(r4(p.y)); o["w"] = json!(r4(p.w)); o["h"] = json!(r4(p.h));
        o
    }).collect()
}
fn draw_builder() {
    let Some(el) = q("#bld") else { return };
    bld_with(bld_sync);
    let Some(b) = BLD.with(|x| x.borrow().clone()) else { return };
    let mut kinds = String::new();
    for k in BK { kinds += &format!(r#"<button class="bk k-{}{}" data-bk="{}">{}</button>"#, k, if b.kind == k { " on" } else { "" }, k, bkn(k)); }
    let mut cells = String::new();
    for r in 0..b.m { for c in 0..b.n { cells += &format!(r#"<i data-c="{}" data-r="{}" style="left:{}%;top:{}%;width:{}%;height:{}%"></i>"#, c, r, c as f64 / b.n as f64 * 100.0, r as f64 / b.m as f64 * 100.0, 100.0 / b.n as f64, 100.0 / b.m as f64); } }
    // 실제 모양: 복합 칸을 그 크기(mm) 그대로 그려 창에 맞게 줄임 (v2.6.5)
    let look = if b.mix {
        let d = bld_dat(&b);
        let inner = with(|a| super::part::mix_html(a, &d, b.bw, bld_dh(&b))).unwrap_or_default();
        format!(r#"<div class="blook" id="bLook"><div class="dat d-mix" style="width:{:.2}mm;height:{:.2}mm">{}</div></div>"#, b.bw, bld_dh(&b), inner)
    } else { String::new() };
    let mut parts = String::new();
    for (j, p) in b.parts.iter().enumerate() {
        parts += &format!(r#"<div class="bp k-{}{}" data-j="{}" style="left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%"><span>{}</span><b class="bx" data-x="{}">×</b></div>"#,
            p.k, if b.mix { " lk" } else { "" }, j, p.x * 100.0, p.y * 100.0, p.w * 100.0, p.h * 100.0,
            if pas_core::preset::takes_image(&p.k) && p.o.is_object() { format!("{} · {}", bkn(&p.k), super::part::fit_name(&super::part::fit_of(&p.o, &super::part::eff(&p.o)))) } else { bkn(&p.k).to_string() }, j);
    }
    // v2.6.8 경계 끌기 손잡이 · 줄 · 열 크기 표
    let (mut handles, mut trk) = (String::new(), String::new());
    if b.mix && !b.parts.is_empty() {
        let d = json!({"칸": bld_parts(&b)});
        for (ax, len, specs, title) in [('y', bld_dh(&b), &b.rows, words::TRK_ROWS), ('x', b.bw, &b.cols, words::TRK_COLS)] {
            let c = pas_core::preset::cuts(&d, ax);
            for i in 1..c.len().saturating_sub(1) {
                handles += &format!(r#"<b class="bcut c{}" data-cut="{}:{}" style="{}:{:.3}%" title="{}"></b>"#, ax, ax, i, if ax == 'y' { "top" } else { "left" }, c[i] * 100.0, words::TRK_CUT_TIP);
            }
            trk += &format!(r#"<div class="btt">{}</div>"#, title);
            // v2.6.13 줄 · 열 번호와 띠 (칸 안 크기 표의 번호와 같음)
            for i in 0..c.len().saturating_sub(1) {
                let (a0, a1) = (c[i] * 100.0, c[i + 1] * 100.0);
                let (pos, lbl) = if ax == 'y' { (format!("top:{:.3}%;height:{:.3}%", a0, a1 - a0), format!("줄 {}", i + 1)) } else { (format!("left:{:.3}%;width:{:.3}%", a0, a1 - a0), format!("열 {}", i + 1)) };
                handles += &format!(r#"<i class="bband b{ax}" data-bb="{ax}:{i}" style="{pos}"></i><b class="bnum n{ax}" data-bb="{ax}:{i}" style="{pos}"><em>{lbl}</em></b>"#, ax = ax, i = i, pos = pos, lbl = lbl);
            }
            for (i, (m, v)) in specs.iter().enumerate() {
                let cur = (c.get(i + 1).unwrap_or(&1.0) - c.get(i).unwrap_or(&0.0)) * len;
                let sel = |o: &str| if m == o { " selected" } else { "" };
                let val = match m.as_str() { "mm" => format!("{:.1}", v), "채움" => String::new(), _ => format!("{:.1}", v) };
                let opts: String = words::TRK_MODES.iter().map(|(k, t)| format!(r#"<option value="{}"{}>{}</option>"#, k, sel(k), t)).collect();
                let dis = if m == "채움" { format!(r#" disabled placeholder="{}""#, words::TRK_AUTO) } else { String::new() };
                trk += &format!(r#"<div class="btr" data-bb="{}:{}"><span class="bti">{}</span><select data-tm="{}:{}">{}</select><input type="number" step="0.5" min="0.5" data-tv="{}:{}" value="{}"{}><em>{} {:.1}mm · {:.1}%</em></div>"#,
                    ax, i, i + 1, ax, i, opts, ax, i, val, dis, words::TRK_NOW, cur, cur / len * 100.0);
            }
        }
        let btns: String = words::TRK_BTNS.iter().map(|(id, t, tip, _)| format!(r#"<button class="sdbtn" id="{}" title="{}">{}</button>"#, id, tip, t)).collect();
        trk = format!(r#"<div class="btrk"><div class="btrh"><b>{}</b><span class="mut">{}</span></div>{}<div class="brow">{}</div></div>"#,
            words::TRK_TITLE, if b.touched { words::TRK_NOTE_ON } else { words::TRK_NOTE_OFF }, trk, btns);
    }
    let ratio = if b.mix { b.bw / bld_dh(&b) } else { b.n as f64 / b.m as f64 * with(|a| a.g.cw / a.g.rh).unwrap_or(1.5) };
    el.set_inner_html(&format!(r#"<div class="bwin">
<div class="bh"><b>칸 안 나누기 편집</b><span class="sp"></span><button class="sdbtn{}" id="bNum" title="「칸 안 크기」의 줄 · 열 번호를 그림 위에 보입니다 (이 창에서만 보이고, 닫으면 쪽에는 나오지 않음)">줄 · 열 번호</button><button class="bclose" id="bClose">닫기</button></div>
<div class="brow"><label class="pf2">만들 것<select id="bMode"><option value="mix"{}>한 칸 안에 나눔 (복합 칸)</option><option value="grp"{}>여러 칸 묶음 (쪽 격자)</option></select></label>
<label class="pf2">격자<input type="number" id="bN" min="1" max="48" value="{}"><i>×</i><input type="number" id="bM" min="1" max="48" value="{}"></label>
<label class="pf2">안 간격<input type="number" id="bGap" step="0.5" value="{}"><i>mm</i></label></div>
<div class="brow"><span class="mut">칸 종류</span>{}</div>
<div class="bgrid{}" id="bGrid" style="aspect-ratio:{:.4};width:min(100%, calc(58vh * {:.4}))">{}{}{}{}<div class="bprev" id="bPrev"></div></div>{}
<div class="sd-note">보이는 모양이 실제 칸 모양입니다(프리셋 자리 그대로). 빈 곳을 끌어 사각형을 그리면 고른 종류의 조각이 생깁니다 · 조각을 누르면 지금 고른 종류로 바뀜 · ×로 지움. {}</div>
<div class="brow"><input id="bName" placeholder="견본 이름 (예: 도면 + 면적표 + 설명)" value="{}">
<button class="sdbtn pri" id="bSave">내 견본으로 저장</button><button class="sdbtn" id="bPut">지금 페이지에 넣기</button>{}</div></div>"#,
        if BNUM.with(|c| c.get()) { " on" } else { "" }, if b.mix { " selected" } else { "" }, if b.mix { "" } else { " selected" }, b.n, b.m, b.gap, kinds, if BNUM.with(|c| c.get()) { " nums" } else { "" }, ratio, ratio, cells, look, parts, handles, trk,
        if b.mix { "새로 그리는 조각은 격자에 맞춥니다. 글 · 그림 · 꾸밈은 조각을 지우지 않는 한 그대로 남습니다." } else { "묶음은 페이지 격자 그대로 — 각 사각형이 쪽의 칸 하나가 됩니다." },
        esc(&b.name), if b.target.is_some() { r#"<button class="sdbtn" id="bApply">고른 칸에 적용</button>"# } else { "" }));
    // 실제 크기(mm)로 그린 모양을 창 너비에 맞게 줄임
    if let (Some(g), Some(lk)) = (q("#bGrid"), q("#bLook > .dat")) {
        let (gw, lw) = (g.get_bounding_client_rect().width(), lk.get_bounding_client_rect().width());
        if lw > 0.0 { css(&lk, "transform", &format!("scale({:.4})", gw / lw)); }
    }
}
/// 경계 i를 f(0~1)로 옮김 — 그 경계에 닿은 조각 끝을 함께 옮기고, 이웃 두 띠의 값(mm · 비율)을 새 크기로
fn bld_move_cut(b: &mut Bld, ax: char, i: usize, f: f64) {
    let d = json!({"칸": bld_parts(b)});
    let c = pas_core::preset::cuts(&d, ax);
    if i == 0 || i + 1 >= c.len() { return; }
    let (lo, hi) = (c[i - 1] + 0.02, c[i + 1] - 0.02);
    if lo >= hi { return; }
    let nf = f.clamp(lo, hi);
    let old = c[i];
    for p in b.parts.iter_mut() {
        let (s0, sz) = if ax == 'y' { (&mut p.y, &mut p.h) } else { (&mut p.x, &mut p.w) };
        let e0 = *s0 + *sz;
        if (*s0 - old).abs() <= 0.002 { *sz = e0 - nf; *s0 = nf; } else if (e0 - old).abs() <= 0.002 { *sz = nf - *s0; }
    }
    let len = if ax == 'y' { bld_dh(b) } else { b.bw };
    let v = if ax == 'y' { &mut b.rows } else { &mut b.cols };
    for (j, sz) in [(i - 1, nf - c[i - 1]), (i, c[i + 1] - nf)] {
        if let Some(s) = v.get_mut(j) {
            match s.0.as_str() { "mm" => s.1 = (sz * len * 10.0).round() / 10.0, "채움" => {}, _ => s.1 = (sz * 1000.0).round() / 10.0 }
        }
    }
    if b.touched { bld_solve(b); }
}
fn bld_cell(e: &PointerEvent) -> Option<(i64, i64)> {
    let g = q("#bGrid")?;
    let r = g.get_bounding_client_rect();
    let (n, m) = bld_with(|b| (b.n, b.m))?;
    let x = ((e.client_x() as f64 - r.left()) / r.width() * n as f64).floor() as i64;
    let y = ((e.client_y() as f64 - r.top()) / r.height() * m as f64).floor() as i64;
    Some((x.clamp(0, n - 1), y.clamp(0, m - 1)))
}
fn bld_pat(b: &Bld) -> Option<(Vec<Slot>, Vec<Value>)> {
    if b.parts.is_empty() { toast("먼저 격자에 칸을 그려 주세요"); return None; }
    if b.mix {
        let cols = ((b.n as f64 / b.sub).round() as i64).max(1);
        let rows = ((b.m as f64 / b.sub).round() as i64).max(1);
        Some((vec![("mix".into(), 0, cols, 0, rows)], vec![bld_dat(b)]))
    } else {
        let (n, m) = (b.n as f64, b.m as f64);
        Some((b.parts.iter().map(|p| (p.k.clone(), (p.x * n).round() as i64, (p.w * n).round().max(1.0) as i64, (p.y * m).round() as i64, (p.h * m).round().max(1.0) as i64)).collect(), vec![Value::Null; b.parts.len()]))
    }
}
fn wire_builder(el: &Element) {
    // v2.6.13 칸 안 크기 표의 줄 · 열에 마우스를 올리면 그 띠를 그림에서 밝힘 (번호를 올려도 같음)
    listen::<MouseEvent>(el, "mouseover", None, |e| {
        let hot = closest(&e.target(), "[data-bb]").map(|x| data(&x, "bb")).unwrap_or_default();
        for b in qa("#bld .bband, #bld .bnum, #bld .btr") { cls(&b, "hot", !hot.is_empty() && data(&b, "bb") == hot); }
    });
    listen::<PointerEvent>(el, "pointerdown", None, |e| {
        let t = e.target();
        if let Some(h) = closest(&t, ".bcut") {
            let v = data(&h, "cut");
            let mut it = v.split(':');
            let ax = it.next().and_then(|s| s.chars().next()).unwrap_or('y');
            let i: usize = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            BCUT.with(|c| *c.borrow_mut() = Some((ax, i)));
            e.prevent_default();
            return;
        }
        if let Some(x) = closest(&t, ".bx") { let j: usize = data(&x, "x").parse().unwrap_or(0); bld_with(|b| { if j < b.parts.len() { b.parts.remove(j); } }); draw_builder(); return; }
        if let Some(bp) = closest(&t, ".bp") { let j: usize = data(&bp, "j").parse().unwrap_or(0); bld_with(|b| { let k = b.kind.clone(); if let Some(p) = b.parts.get_mut(j) { p.k = k; } }); draw_builder(); return; }
        if closest(&t, "#bGrid").is_some() { if let Some(c) = bld_cell(&e) { bld_with(|b| b.down = Some(c)); e.prevent_default(); } }
    });
    listen::<PointerEvent>(el, "pointermove", None, |e| {
        if let Some((ax, i)) = BCUT.with(|c| *c.borrow()) {
            let Some(g) = q("#bGrid") else { return };
            let r = g.get_bounding_client_rect();
            let f = if ax == 'y' { (e.client_y() as f64 - r.top()) / r.height() } else { (e.client_x() as f64 - r.left()) / r.width() };
            bld_with(|b| bld_move_cut(b, ax, i, f));
            draw_builder();
            return;
        }
        let Some(Some(d)) = bld_with(|b| b.down) else { return };
        let Some(c) = bld_cell(&e) else { return };
        let (n, m) = bld_with(|b| (b.n, b.m)).unwrap_or((1, 1));
        if let Some(p) = q("#bPrev") {
            let (x0, x1, y0, y1) = (d.0.min(c.0), d.0.max(c.0) + 1, d.1.min(c.1), d.1.max(c.1) + 1);
            css(&p, "display", "block");
            css(&p, "left", &format!("{}%", x0 as f64 / n as f64 * 100.0)); css(&p, "width", &format!("{}%", (x1 - x0) as f64 / n as f64 * 100.0));
            css(&p, "top", &format!("{}%", y0 as f64 / m as f64 * 100.0)); css(&p, "height", &format!("{}%", (y1 - y0) as f64 / m as f64 * 100.0));
        }
    });
    listen::<PointerEvent>(el, "pointerup", None, |e| {
        if BCUT.with(|c| c.borrow_mut().take()).is_some() { return; }
        let Some(Some(d)) = bld_with(|b| b.down.take()) else { return };
        let Some(c) = bld_cell(&e) else { return };
        let ok = bld_with(|b| {
            let (n, m) = (b.n as f64, b.m as f64);
            let (x0, x1, y0, y1) = (d.0.min(c.0) as f64 / n, (d.0.max(c.0) + 1) as f64 / n, d.1.min(c.1) as f64 / m, (d.1.max(c.1) + 1) as f64 / m);
            let e = 0.002;
            if b.parts.iter().any(|p| x0 < p.x + p.w - e && p.x < x1 - e && y0 < p.y + p.h - e && p.y < y1 - e) { return false; }
            b.parts.push(BP { k: b.kind.clone(), x: x0, y: y0, w: x1 - x0, h: y1 - y0, o: Value::Null });
            true
        }).unwrap_or(false);
        if !ok { toast("이미 있는 칸과 겹칩니다 — 빈 곳에 그려 주세요"); }
        draw_builder();
    });
    listen::<MouseEvent>(el, "click", None, |e| {
        let t = e.target();
        if let Some(bk) = closest(&t, ".bk") { let k = data(&bk, "bk"); bld_with(|b| b.kind = k); draw_builder(); return; }
        let Some(tel) = t.as_ref().and_then(|t| t.dyn_ref::<Element>()).cloned() else { return };
        let tel = tel.closest("button[id]").ok().flatten().unwrap_or(tel); // 단추 안 그림표를 눌러도 그 단추
        match tel.id().as_str() {
            "bClose" => { if let Some(x) = q("#bld") { cls(&x, "on", false); } }
            "bNum" => { BNUM.with(|c| c.set(!c.get())); draw_builder(); }
            "bT100" | "bTfix" | "bTclr" => {
                let id = tel.id();
                bld_with(|b| {
                    let d = json!({"칸": bld_parts(b)});
                    let (cy, cx) = (pas_core::preset::cuts(&d, 'y'), pas_core::preset::cuts(&d, 'x'));
                    let pct = |c: &Vec<f64>| -> Vec<(String, f64)> { (0..c.len().saturating_sub(1)).map(|i| ("비율".to_string(), ((c[i + 1] - c[i]) * 10000.0).round() / 100.0)).collect() };
                    match id.as_str() {
                        "bT100" => { b.rows = pct(&cy); b.cols = pct(&cx); b.touched = true; }
                        "bTfix" => {
                            let dh = bld_dh(b);
                            b.rows = (0..cy.len().saturating_sub(1)).map(|i| {
                                let (y0, y1) = (cy[i], cy[i + 1]);
                                let pic = b.parts.iter().any(|p| (p.k == "img" || p.k == "dwg") && p.y < y1 - 0.002 && p.y + p.h > y0 + 0.002);
                                if pic { ("채움".to_string(), 0.0) } else { ("mm".to_string(), (((y1 - y0) * dh) * 10.0).round() / 10.0) }
                            }).collect();
                            if !b.rows.iter().any(|r| r.0 == "채움") { if let Some(l) = b.rows.iter_mut().max_by(|a, c| a.1.total_cmp(&c.1)) { *l = ("채움".into(), 0.0); } }
                            b.cols = pct(&cx); b.touched = true;
                        }
                        _ => { b.rows = pct(&cy); b.cols = pct(&cx); b.touched = false; }
                    }
                    bld_solve(b);
                });
                draw_builder();
                toast(words::TRK_BTNS.iter().find(|r| r.0 == id.as_str()).map(|r| r.3).unwrap_or(""));
            }
            "bSave" | "bPut" | "bApply" => {
                let id = tel.id();
                bld_with(|b| b.name = inv("#bName"));
                let Some(b) = BLD.with(|x| x.borrow().clone()) else { return };
                let Some((slots, dats)) = bld_pat(&b) else { return };
                let name = if b.name.trim().is_empty() { format!("내 칸 {}", stamp()) } else { b.name.trim().to_string() };
                with(|a| {
                    match id.as_str() {
                        "bSave" => {
                            let n = slots.len();
                            let cat = if b.mix { "복합".to_string() } else { cat_of(&slots).to_string() };
                            let item = item_of(&name, &cat, slots, dats, vec![Value::Null; n]);
                            super::comp::save_item(a, None, item, vec![], false, move |_, replaced, n| toast(&if n > 0 { super::words::cp_done(&name, n) } else { format!("내 견본 「{}」 {} — 오른쪽 「★ 내 견본」에 있습니다", name, if replaced { "을 고쳤습니다" } else { "을 저장했습니다" }) }));
                        }
                        "bPut" => {
                            let mut pat = mk_pat(name.clone(), slots, false, "내 견본");
                            pat.dat = dats;
                            let (bw, bh) = (pat.slots.iter().map(|x| x.1 + x.2).max().unwrap_or(1), pat.slots.iter().map(|x| x.3 + x.4).max().unwrap_or(1));
                            a.cur_visible(); let p = a.cur;
                            let (c, r) = a.free_spot(p, bw.min(a.g.cols), bh.min(a.g.rows));
                            a.cat.push(pat);
                            let i = a.cat.len() - 1;
                            a.snap(); a.insert_group(i, p, c, r); a.cat.pop();
                            a.render_all(); a.save();
                            toast(&format!("「{}」을 지금 페이지에 넣었습니다", name));
                        }
                        _ => {
                            let Some(k) = b.target.clone() else { return };
                            a.snap();
                            let old = a.s.dat.get(&k).cloned().unwrap_or(Value::Null);
                            // 원래 자료(프리셋 정보 등)는 두고 조각만 바꿈. 프리셋 나눔과 달라졌으면 표시
                            let mut d = if old["종류"] == "복합" { old.clone() } else { dats[0].clone() };
                            let changed = { let np = &dats[0]["칸"]; let op = &old["칸"]; np.as_array().map(|a| a.len()) != op.as_array().map(|a| a.len()) || np.as_array().unwrap_or(&vec![]).iter().zip(op.as_array().unwrap_or(&vec![]).iter()).any(|(x, y)| ["k", "x", "y", "w", "h"].iter().any(|f| (fv(&x[*f]) - fv(&y[*f])).abs() > 0.0005 || (*f == "k" && x["k"] != y["k"]))) };
                            d["칸"] = dats[0]["칸"].clone(); d["간격"] = dats[0]["간격"].clone();
                            // v2.6.8 줄 · 열 크기 (손대지 않았으면 지움 = 처음 비율)
                            if let Some(o) = d.as_object_mut() { for f in ["줄", "열"] { match dats[0].get(f) { Some(v) => { o.insert(f.into(), v.clone()); } None => { o.remove(f); } } } }
                            if d["프리셋"].is_object() && (changed || b.touched) { d["프리셋"]["나눔손봄"] = json!(true); }
                            a.s.dat.insert(k.clone(), d);
                            a.render_all(); a.save(); draw_prop(a);
                            toast("고른 칸의 나눔을 바꿨습니다");
                        }
                    }
                });
                if id != "bSave" { if let Some(x) = q("#bld") { cls(&x, "on", false); } }
            }
            _ => {}
        }
    });
    listen::<web_sys::Event>(el, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        match t.id().as_str() {
            "bMode" => { let mix = selv("#bMode") == "mix"; bld_with(|b| { b.mix = mix; }); }
            "bN" | "bM" => { let (n, m) = (inv("#bN").parse::<i64>().unwrap_or(6).clamp(1, 48), inv("#bM").parse::<i64>().unwrap_or(4).clamp(1, 48)); bld_with(|b| { if !b.mix { b.bw = b.bw * n as f64 / b.n as f64; b.bh = b.bh * m as f64 / b.m as f64; } else if b.target.is_none() { b.bw *= n as f64 / b.n as f64; b.bh *= m as f64 / b.m as f64; } b.n = n; b.m = m; }); }
            "bGap" => { let g = inv("#bGap").parse::<f64>().unwrap_or(1.5); bld_with(|b| b.gap = g); }
            "bName" => { let n = inv("#bName"); bld_with(|b| b.name = n); return; }
            _ => {
                // v2.6.8 줄 · 열 크기 표
                let (tm, tv) = (t.get_attribute("data-tm"), t.get_attribute("data-tv"));
                let Some(key) = tm.clone().or(tv.clone()) else { return };
                let mut it = key.split(':');
                let ax = it.next().and_then(|s| s.chars().next()).unwrap_or('y');
                let i: usize = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let val = t.dyn_ref::<web_sys::HtmlInputElement>().map(|x| x.value()).or_else(|| t.dyn_ref::<web_sys::HtmlSelectElement>().map(|x| x.value())).unwrap_or_default();
                bld_with(|b| {
                    let len = if ax == 'y' { bld_dh(b) } else { b.bw };
                    let d = json!({"칸": bld_parts(b)});
                    let c = pas_core::preset::cuts(&d, ax);
                    let cur = c.get(i + 1).zip(c.get(i)).map(|(x1, x0)| (x1 - x0) * len).unwrap_or(10.0);
                    let v = if ax == 'y' { &mut b.rows } else { &mut b.cols };
                    let Some(s) = v.get_mut(i) else { return };
                    if tm.is_some() {
                        s.0 = val.clone();
                        s.1 = match val.as_str() { "mm" => (cur * 10.0).round() / 10.0, "비율" => (cur / len * 1000.0).round() / 10.0, _ => 0.0 };
                    } else if let Ok(x) = val.parse::<f64>() {
                        s.1 = if s.0 == "mm" { x.clamp(0.5, 400.0) } else { x.clamp(0.5, 100.0) };
                    }
                    b.touched = true;
                    bld_solve(b);
                });
            }
        }
        draw_builder();
    });
}

// ───────────────────────── 이벤트 (오른쪽 창) ─────────────────────────
pub fn wire_tools() {
    let Some(side) = q("#side") else { return };
    // 「내용」 글 상자: 쓰기 시작할 때 한 번 되돌리기 자리, 쓰는 동안 칸에 바로 반영
    listen::<web_sys::FocusEvent>(&side, "focusin", None, |e| {
        if e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.id() == "kpTxt").unwrap_or(false) { with(|a| a.snap()); }
    });
    listen::<web_sys::Event>(&side, "input", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) else { return };
        if t.id() != "kpTxt" { return; }
        let v = t.value();
        with(|a| {
            let Some(k) = a.sel.clone() else { return };
            a.s.txt.insert(k.clone(), v.clone());
            a.s.rt.remove(&k); // 맨글로 고치면 서식은 뺌
            if let Some(el) = blk(&k) {
                if let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() { if v.trim().is_empty() { tx.set_inner_html(""); } else { tx.set_text_content(Some(&v)); } }
                render(a, &k, &el);
                apply_sty(a, &k, &el); edit::z_draw(a);
                cls(&el, "edited", a.edited(&k));
                super::char_count(&el);
            }
            a.save();
        });
    });
    listen::<MouseEvent>(&side, "click", None, |e| {
        let t = e.target();
        let Some(tel) = t.as_ref().and_then(|t| t.dyn_ref::<Element>()).cloned() else { return };
        if let Some(sw) = closest(&t, "[data-swbg]") { let c = data(&sw, "swbg"); with(|a| set_bg(a, &c)); return; }
        if let Some(b) = closest(&t, "[data-v9]") { let act = data(&b, "v9"); super::v269::click(&act); return; } // v2.6.9
        if let Some(b) = closest(&t, "[data-act]") { let act = data(&b, "act"); if act == "same" { with(|a| { same_all(a); draw_prop(a); }); return; } super::edit::act(&act); return; }
        if let Some(b) = closest(&t, "[data-sv]") {
            let sv3 = data(&b, "sv"); let p: Vec<String> = sv3.split('|').map(|x| x.to_string()).collect();
            if p.len() == 3 { with(|a| { prop_change(a, |a, k| { let v = if p[1] == p[2] { Value::Null } else if p[0] == "cfs" { json!(p[1].parse::<f64>().unwrap_or(100.0)) } else { json!(p[1]) }; sty_set(a, k, &p[0], v); }); draw_prop(a); }); }
            return;
        }
        if let Some(b) = closest(&t, "[data-pmb]") {
            let v = data(&b, "pmb"); let (key, val) = v.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
            with(|a| { super::part::set(a, &key, json!(val)); draw_prop(a); });
            return;
        }
        if let Some(b) = closest(&t, "[data-ta]") { let v = data(&b, "ta"); with(|a| { prop_change(a, |a, k| sty_set(a, k, "ta", if v == "왼쪽" { Value::Null } else { json!(v) })); draw_prop(a); }); return; }
        if let Some(b) = closest(&t, "[data-tp]") { let v = data(&b, "tp"); with(|a| { prop_change(a, |a, k| sty_set(a, k, "tp", if v == "위" { Value::Null } else { json!(v) })); draw_prop(a); }); return; }
        if let Some(b) = closest(&t, "[data-lbm]") { let v = data(&b, "lbm"); with(|a| { prop_change(a, |a, k| sty_set(a, k, "lb", json!(v))); draw_prop(a); }); return; }
        if let Some(b) = closest(&t, "[data-tkx]") { let f = data(&b, "tkx"); with(|a| { prop_change(a, |a, k| sty_set(a, k, &f, Value::Null)); draw_prop(a); }); return; }
        // v2.6.8 부제 띠 단추 (모양 · 색 처음대로)
        if let Some(b) = closest(&t, "[data-subv]") {
            let sv_ = data(&b, "subv");
            let (f, v) = sv_.split_once('|').map(|(f, v)| (f.to_string(), v.to_string())).unwrap_or_default();
            with(|a| { prop_change(a, |a, k| sub_set(a, k, &f, if v.is_empty() { Value::Null } else { json!(v) })); draw_prop(a); });
            return;
        }
        // 판 색 「기본」
        if has(&tel, "clr") {
            if let Some(ck) = tel.get_attribute("data-ck") { with(|a| pan_set(a, &ck, Some("색"), Value::Null)); return; }
            if let Some(sk) = tel.get_attribute("data-sk") { with(|a| { prop_change(a, |a, k| super::edfix::set_look(a, k, &sk, Value::Null)); draw_prop(a); }); return; }
        }
        if closest(&t, "#patReg").is_some() { super::acts::run("in.reg"); return; }
        if let Some(b) = closest(&t, "[data-pshow]") { let k = data(&b, "pshow"); with(|a| super::preset::show(a, &k)); return; }
        if let Some(rm) = closest(&t, ".lrm[data-h]") { let k = data(&rm, "h"); with(|a| super::preset::hide(a, &[k])); return; }
        // 묶음 제목의 ×: 그 아래 보이는 견본 모두
        if let Some(rm) = closest(&t, ".lrm[data-hg]") {
            let Some(g) = rm.parent_element().and_then(|p| p.next_element_sibling()) else { return };
            let ks: Vec<String> = qa_in(&g, ".lrm[data-h]").iter().map(|x| data(x, "h")).collect();
            if ks.is_empty() { toast("이 묶음은 내 견본이라 하나씩 지울 수 있습니다"); return; }
            with(|a| super::preset::hide(a, &ks));
            return;
        }
        if let Some(rm) = closest(&t, ".lrm") {
            let u = data(&rm, "u");
            super::libback::ask(&u);
            return;
        }
        match tel.id().as_str() {
            "panPaper" => super::paper::open(),
            // 용지 크기는 그대로 두고 여백 · 머리 · 색만 처음으로 (낱개 칸이 종이와 어긋나지 않게)
            "panReset" => with(|a| { a.snap(); let mut o = json!({}); for k in ["w", "h"] { if a.s.pan[k].is_number() { o[k] = a.s.pan[k].clone(); } } if o.get("h").is_some() { o["mb"] = a.plan["판"]["mb"].clone(); } a.s.pan = if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { Value::Null } else { o }; a.regeom(); a.save(); draw_pan(a); toast("페이지 설정을 배치표 처음 값으로 돌렸습니다"); }).unwrap_or(()),
            "kpTsvGo" => {
                let text = q("#kpTsv").and_then(|e| e.dyn_into::<web_sys::HtmlTextAreaElement>().ok()).map(|t| t.value()).unwrap_or_default();
                let rows = parse_tsv(&text);
                if rows.is_empty() { toast("붙여 넣은 표가 없습니다"); return; }
                let n = rows.len();
                with(|a| { prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { rows_into(d, rows.clone()); if let Some(o) = d.as_object_mut() { o.remove("파일"); o.remove("시트"); o.remove("손봄"); } } }); draw_prop(a); });
                toast(&format!("표 {}줄을 넣었습니다", n));
            }
            "kpAuto" => with(|a| { prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { if let Some(it) = d["항목"].as_array_mut() { auto_key(it); } } }); draw_prop(a); toast("처음 · 끝 · 착공/타설/준공/결정/변경 같은 말이 든 일정을 분기점으로 골랐습니다"); }).unwrap_or(()),
            "kpHdAdd" => { if let Some(p) = with(|a| super::hd::add_head(a)) { super::hd::select(p); } }
            "kpFitReset" => with(|a| { super::part::set_vals(a, json!({"fit": null, "px": null, "py": null, "zm": null})); draw_prop(a); toast("그림 맞춤을 처음대로 돌렸습니다"); }).unwrap_or(()),
            "kpPmReset" => with(|a| { super::part::reset(a); draw_prop(a); toast("고른 조각의 설정을 처음대로 돌렸습니다"); }).unwrap_or(()),
            "kpPvReset" => with(|a| { prop_change(a, |a, k| super::preset::set_val(a, k, "", "", false)); draw_prop(a); toast("프리셋 값을 처음대로 돌렸습니다"); }).unwrap_or(()),
            "kpBld" => {
                let tgt = with(|a| a.sel.clone().map(|k| { let g = a.s.geo[&k]; (k.clone(), a.s.dat.get(&k).cloned().unwrap_or(Value::Null), g[1], g[3]) })).flatten();
                open_builder(tgt);
            }
            "kpSave" => with(|a| {
                let Some(k) = a.sel.clone() else { return };
                let name = { let n = inv("#kpSaveName"); if n.trim().is_empty() { kn(&a.kind_of(&k)).to_string() } else { n.trim().to_string() } };
                let item = make_plain(a, &name, &[k.clone()]);
                super::comp::save_item(a, None, item, vec![k], false, move |_, rep, n| toast(&if n > 0 { super::words::cp_done(&name, n) } else { format!("「{}」을 내 견본에 {}", name, if rep { "고쳐 저장했습니다" } else { "저장했습니다" }) }));
            }).unwrap_or(()),
            "lbNew" => open_builder(None),
            "lbSave" => with(|a| {
                a.cur_visible(); let p = a.cur;
                let ks = a.page_keys(p);
                if ks.is_empty() { toast("지금 페이지에 칸이 없습니다"); return; }
                let name = { let n = inv("#lbName"); if n.trim().is_empty() { format!("{} 레이아웃", sv(&a.plan["쪽"][p]["이름"])) } else { n.trim().to_string() } };
                let cat = selv("#lbCat");
                let (mut sl, dt, st) = page_slots(a, p, &ks);
                // 레이아웃은 쪽 전체 자리 그대로 (왼쪽 위로 당기지 않음)
                for (i, k) in ks.iter().enumerate() { let g = a.s.geo[k]; sl[i].1 = g[0]; sl[i].3 = g[2]; }
                let rep = lib_put(a, "레이아웃", &name, &cat, sl, dt, st);
                refresh_lib(a);
                toast(&format!("내 레이아웃 「{}」({}) {}", name, cat, if rep { "을 고쳤습니다" } else { "을 저장했습니다" }));
            }).unwrap_or(()),
            "lbClear" => with(|a| {
                a.cur_visible(); let p = a.cur;
                let ks = a.page_keys(p);
                if ks.is_empty() { return; }
                a.snap();
                for k in &ks { a.remove_block(k); }
                a.render_all(); a.save();
                toast(&format!("지금 페이지의 칸 {}개를 비웠습니다 — 견본을 넣어 새로 짜고 「저장」하세요 (되돌리기로 복구)", ks.len()));
            }).unwrap_or(()),
            "lbExp" => {
                let Some(text) = with(|a| serde_json::to_string_pretty(&a.lib).unwrap()) else { return };
                let name = format!("레이아웃_라이브러리_{}.json", stamp());
                spawn_local(async move {
                    match call("exportPlan", &[name.clone().into(), text.into(), Array::new().into()]).await {
                        Ok(v) => match v.as_string().as_deref() { Some("") | None => {}, Some("blocked") => toast("자료소스에는 저장하지 않습니다 — 10_배치표 내보내기를 골라 주세요"), Some(w) => toast(&format!("{} → {}", name, w)) },
                        Err(_) => toast("내보내기에 실패했습니다"),
                    }
                });
            }
            _ => {}
        }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let val = t.clone().dyn_into::<HtmlInputElement>().map(|i| i.value()).or_else(|t| t.dyn_into::<web_sys::HtmlSelectElement>().map(|s| s.value())).unwrap_or_default();
        let checked = t.clone().dyn_into::<HtmlInputElement>().map(|i| i.checked()).unwrap_or(false);
        if let Some(pm) = t.get_attribute("data-pm") {
            let v = match pm.as_str() {
                "보임" | "이름" | "띠" => json!(checked),
                "fs" | "lh" | "px" | "py" | "zm" => val.parse::<f64>().map(|x| json!(x)).unwrap_or(Value::Null),
                _ => if val.is_empty() || val == "자동" { Value::Null } else { json!(val) },
            };
            with(|a| { super::part::set(a, &pm, v); draw_prop(a); });
            return;
        }
        if t.id() == "kpPart" { with(|a| { super::part::choose(a, &val); draw_prop(a); }); return; }
        if let Some(f) = t.get_attribute("data-v9i") { super::v269::change(&f, &val); return; } // v2.6.9
        if let Some(pv) = t.get_attribute("data-pv") { with(|a| { prop_change(a, |a, k| super::preset::set_val(a, k, &pv, &val, checked)); draw_prop(a); }); return; }
        if let Some(pk) = t.get_attribute("data-pk") { if let Ok(v) = val.parse::<f64>() { with(|a| pan_set(a, &pk, None, json!(r2(v.max(0.0))))); } return; }
        if let Some(hk) = t.get_attribute("data-hk") { let v = if hk == "정렬" { json!(val) } else { val.parse::<f64>().map(|v| json!(v)).unwrap_or(Value::Null) }; with(|a| pan_set(a, &hk, Some("머리"), v)); return; }
        if let Some(ck) = t.get_attribute("data-ck") { with(|a| pan_set(a, &ck, Some("색"), json!(val))); return; }
        if let Some(f) = t.get_attribute("data-tk") {
            let v = match f.as_str() { "lfw" => if checked { Value::Null } else { json!(false) }, "lff" => if val.is_empty() || val == "__more" { Value::Null } else { json!(val) }, _ => val.parse::<f64>().map(|x| json!(x)).unwrap_or(Value::Null) };
            with(|a| { prop_change(a, |a, k| sty_set(a, k, &f, v.clone())); draw_prop(a); });
            return;
        }
        if let Some(f) = t.get_attribute("data-sub") {
            let v = match f.as_str() { "켬" => json!(checked), "pt" | "높이" => val.parse::<f64>().map(|x| json!(x)).unwrap_or(Value::Null), _ => if val.trim().is_empty() { Value::Null } else { json!(val) } };
            with(|a| { prop_change(a, |a, k| sub_set(a, k, &f, v.clone())); draw_prop(a); });
            return;
        }
        if let Some(sk) = t.get_attribute("data-sk") { with(|a| { prop_change(a, |a, k| super::edfix::set_look(a, k, &sk, if val.trim().is_empty() { Value::Null } else { json!(val) })); draw_prop(a); }); return; }
        if let Some(sb) = t.get_attribute("data-sb") { with(|a| { prop_change(a, |a, k| sty_set(a, k, &sb, if checked { Value::Null } else { json!(false) })); draw_prop(a); }); return; }
        if let Some(ok) = t.get_attribute("data-ok") { with(|a| prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { if !d["옵션"].is_object() { d["옵션"] = json!({}); } d["옵션"][ok.as_str()] = json!(checked); } })); return; }
        if let Some(ev) = t.get_attribute("data-ev") { let i: usize = ev.parse().unwrap_or(0); with(|a| prop_change(a, |a, k| { if let Some(it) = a.s.dat.get_mut(k).and_then(|d| d["항목"].get_mut(i)) { it["중요"] = json!(checked); } })); return; }
        if let Some(eh) = t.get_attribute("data-eh") { let i: usize = eh.parse().unwrap_or(0); with(|a| { prop_change(a, |a, k| { if let Some(it) = a.s.dat.get_mut(k).and_then(|d| d["항목"].get_mut(i)) { it["숨김"] = json!(checked); } }); draw_prop(a); }); return; }
        match t.id().as_str() {
            "kpName" => with(|a| prop_change(a, |a, k| { a.s.lab.insert(k.into(), val.clone()); })).unwrap_or(()),
            "kpFs" => with(|a| { prop_change(a, |a, k| super::edfix::set_look(a, k, "fs", val.parse::<f64>().map(|v| json!(v)).unwrap_or(Value::Null))); if a.sel.as_ref().and_then(|k| a.s.sty.get(k)).map(|s| s["ts"].is_string()).unwrap_or(false) { draw_prop(a); } }).unwrap_or(()), // 글자 스타일 칸이면 「다름」 표시를 바로
            "kpLb" => with(|a| { prop_change(a, |a, k| sty_set(a, k, "lb", if checked { Value::Null } else { json!("숨김") })); draw_prop(a); }).unwrap_or(()),
            "kpCap" => with(|a| { prop_change(a, |a, k| { let root = card_root(a, k).is_some(); sty_set(a, k, "cap", if checked == root { Value::Null } else if checked { json!("켬") } else { json!("끔") }); }); draw_prop(a); }).unwrap_or(()),
            "kpCpc" => with(|a| { prop_change(a, |a, k| sty_set(a, k, "cpc", json!(val))); draw_prop(a); }).unwrap_or(()),
            "kpBd" => with(|a| { prop_change(a, |a, k| super::dock::border(a, k, &val)); draw_prop(a); }).unwrap_or(()),
            "kpGap" => with(|a| prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { d["간격"] = json!(val.parse::<f64>().unwrap_or(1.5)); } })).unwrap_or(()),
            "kpTlL" => with(|a| prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { d["옵션"]["목록"] = json!(val); } })).unwrap_or(()),
            "kpCvCol" => with(|a| prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { if !d["옵션"].is_object() { d["옵션"] = json!({}); } d["옵션"]["단"] = json!(val.parse::<i64>().unwrap_or(0)); } })).unwrap_or(()),
            "kpTlC" => with(|a| prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { d["옵션"]["열"] = json!(val.parse::<i64>().unwrap_or(2)); } })).unwrap_or(()),
            "kpDk" => with(|a| {
                prop_change(a, |a, k| {
                    if val.is_empty() { a.s.dat.remove(k); return; }
                    let cur = a.s.dat.get(k).map(|d| sv(&d["종류"])).unwrap_or_default();
                    if cur == val { return; }
                    let mut d = new_dat(&val);
                    // 감리일지처럼 이미 있는 목록은 살림
                    if val == "타임라인" { if let Some(old) = a.orig_dat.get(k).filter(|o| sv(&o["종류"]) == "타임라인") { d = old.clone(); } }
                    a.s.dat.insert(k.into(), d);
                });
                draw_prop(a);
            }).unwrap_or(()),
            "kpMk" => {
                let Some(f) = t.dyn_into::<HtmlInputElement>().ok().and_then(|i| { let f = i.files().and_then(|l| l.get(0)); i.set_value(""); f }) else { return };
                spawn_local(async move {
                    let name = f.name();
                    if f.size() > 450_000.0 { toast("그림이 너무 큽니다 — 450KB 안의 svg · png · jpg 로 넣어 주세요"); return; }
                    let Ok(b) = JsFuture::from(f.array_buffer()).await else { toast("그림을 읽지 못했습니다"); return };
                    let url = data_url(&name, &js_sys::Uint8Array::new(&b).to_vec());
                    with(|a| { prop_change(a, |a, k| sty_set(a, k, "mk", json!(url.clone()))); draw_prop(a); });
                    toast(&format!("제목 앞 표시 그림을 「{}」로 바꿨습니다 (문서 안에 담김)", name));
                });
            }
            "kpFile" => {
                let Some(f) = t.dyn_into::<HtmlInputElement>().ok().and_then(|i| { let f = i.files().and_then(|l| l.get(0)); i.set_value(""); f }) else { return };
                spawn_local(async move {
                    let name = f.name();
                    let low = name.to_lowercase();
                    let res: Result<Vec<(String, Vec<Vec<String>>)>, String> = if low.ends_with(".csv") || low.ends_with(".tsv") || low.ends_with(".txt") {
                        match JsFuture::from(f.text()).await { Ok(t) => Ok(vec![(String::new(), parse_tsv(&t.as_string().unwrap_or_default()))]), Err(_) => Err("읽기 실패".into()) }
                    } else {
                        match JsFuture::from(f.array_buffer()).await { Ok(b) => xlsx_sheets(js_sys::Uint8Array::new(&b).to_vec()), Err(_) => Err("읽기 실패".into()) }
                    };
                    match res {
                        Ok(sheets) => {
                            let Some((sheet, rows)) = sheets.into_iter().find(|s| !s.1.is_empty()) else { toast("파일에 표가 없습니다"); return };
                            let n = rows.len();
                            with(|a| { prop_change(a, |a, k| { if let Some(d) = a.s.dat.get_mut(k) { rows_into(d, rows.clone()); d["파일"] = json!(name); if !sheet.is_empty() { d["시트"] = json!(sheet); } if let Some(o) = d.as_object_mut() { o.remove("손봄"); } } }); draw_prop(a); });
                            toast(&format!("「{}」에서 {}줄을 읽었습니다", name, n));
                        }
                        Err(e) => toast(&format!("엑셀을 읽지 못했습니다: {}", e)),
                    }
                });
            }
            "lbImp" => {
                let Some(f) = t.dyn_into::<HtmlInputElement>().ok().and_then(|i| { let f = i.files().and_then(|l| l.get(0)); i.set_value(""); f }) else { return };
                spawn_local(async move {
                    let Ok(tv) = JsFuture::from(f.text()).await else { return };
                    let Ok(v) = serde_json::from_str::<Value>(&tv.as_string().unwrap_or_default()) else { toast("라이브러리 파일이 아닙니다"); return };
                    with(|a| {
                        let mut n = 0;
                        for kind in ["칸", "레이아웃"] { for it in v[kind].as_array().cloned().unwrap_or_default() {
                            let arr = a.lib[kind].as_array_mut().unwrap();
                            if !arr.iter().any(|x| x["id"] == it["id"]) { arr.push(it); n += 1; }
                        } }
                        refresh_lib(a);
                        toast(&format!("내 견본 {}개를 불러왔습니다", n));
                    });
                });
            }
            _ => {}
        }
    });
}

// ───────────────────────── 그림 설명 (번호 · 제목 · 설명 · 결과) ─────────────────────────
/// cap 켬/끔 · cpc 프로젝트 · cpos 자리 · cns 번호 모양 · cbg 바탕 · cal 정렬 · cfs 크기(%)
/// cvno/cvnm/cvrs/cvrz 보이기(false면 숨김) · ctno/ctnm/ctrs/ctrz 이 칸에서 직접 고친 글
/// 값 고르는 차례: 칸에서 고친 글 → 통합정보 「프로젝트 정보」 → 배치표(폴더 이름에서 읽은 값)
pub const CAP_KEYS: [&str; 15] = ["cap", "cpc", "cpos", "cns", "cbg", "cal", "cfs", "cvno", "cvnm", "cvrs", "cvrz", "ctno", "ctnm", "ctrs", "ctrz"];
/// 이 칸이 배치표에서 프로젝트 카드였나 (옮기거나 복사한 칸은 원래 칸을 봄)
fn card_root(a: &App, k: &str) -> Option<String> {
    let r = if is_orig(k) { Some(k.to_string()) } else { a.s.add.get(k).and_then(|x| x.from.clone()).filter(|f| is_orig(f)) };
    r.filter(|r| sv(&a.ob(r)["특수"]) == "프로젝트카드")
}
pub fn cap_on(a: &App, k: &str) -> bool {
    match super::v269::sty_opt(a, k).as_ref().and_then(|s| s["cap"].as_str().map(|x| x.to_string())).as_deref() { Some("켬") => true, Some("끔") => false, _ => card_root(a, k).is_some() }
}
fn cap_pc(a: &App, k: &str) -> String {
    if let Some(v) = super::v269::sty_opt(a, k).as_ref().and_then(|s| s["cpc"].as_str().map(|x| x.to_string())) { return v; }
    let r = if is_orig(k) { Some(k.to_string()) } else { a.s.add.get(k).and_then(|x| x.from.clone()).filter(|f| is_orig(f)) };
    r.map(|r| sv(&a.ob(&r)["pc"])).filter(|p| p.starts_with('P')).unwrap_or_default()
}
/// (번호, 제목, 설명, 결과, 색) — 칸 글 → 통합정보 → 배치표 차례. 둘째 값은 칸 글을 뺀 값(입력 칸 안내 글로 씀)
pub fn cap_vals(a: &App, k: &str) -> ([String; 4], [String; 4], String) {
    let st = super::v269::sty_opt(a, k).unwrap_or(Value::Null);
    let pc = cap_pc(a, k);
    let pr = if pc.is_empty() { Value::Null } else { a.plan["프로젝트"][&pc].clone() };
    let si = info::pinfo(&sv(&pr["연번"]));
    let nz = |v: String| if v.trim().is_empty() { None } else { Some(v) };
    let base = |sk: &str, b: &[&str]| -> String { nz(sv(&si[sk])).or_else(|| b.iter().find_map(|x| nz(sv(&pr[*x])))).unwrap_or_default() };
    let inh = [base("번호", &["번호", "연번"]), base("짧은이름", &["짧은이름", "이름"]), base("설명", &["설명", "선정이유"]), base("결과", &["결과"])];
    let mut v = inh.clone();
    for (i, ck) in ["ctno", "ctnm", "ctrs", "ctrz"].iter().enumerate() { if let Some(t) = st[*ck].as_str().filter(|t| !t.trim().is_empty()) { v[i] = t.to_string(); } }
    let col = nz(sv(&pr["색"])).unwrap_or_default();
    (v, inh, col)
}
fn cap_style(a: &App, k: &str) -> (String, String, String, String, f64, [bool; 4]) {
    let st = super::v269::sty_opt(a, k).unwrap_or(Value::Null);
    let s = |key: &str, d: &str| st[key].as_str().unwrap_or(d).to_string();
    let vis = [st["cvno"].as_bool().unwrap_or(true), st["cvnm"].as_bool().unwrap_or(true), st["cvrs"].as_bool().unwrap_or(true), st["cvrz"].as_bool().unwrap_or(true)];
    (s("cpos", "아래"), s("cns", "원"), s("cbg", "흰"), s("cal", "왼쪽"), st["cfs"].as_f64().unwrap_or(100.0) / 100.0, vis)
}
/// 「그림 밖 아래」 자리일 때 그림이 비켜 줄 높이 (mm)
pub fn cap_out_h(a: &App, k: &str) -> f64 {
    if !cap_on(a, k) { return 0.0; }
    let (pos, ns, _, _, cs, vis) = cap_style(a, k);
    if pos != "밖" { return 0.0; }
    let (v, _, _) = cap_vals(a, k);
    let pt = 0.3528;
    let mut lines: f64 = 0.0;
    if vis[1] && !v[1].is_empty() { lines += 7.0 * 1.2 * pt; }
    if vis[2] && !v[2].is_empty() { lines += 5.6 * 1.3 * pt; }
    if vis[3] && !v[3].is_empty() { lines += 5.6 * 1.3 * pt; }
    let no = if vis[0] && !v[0].is_empty() { if ns == "숫자" { 16.0 * pt } else { 6.4 } } else { 0.0 };
    (lines.max(no) + 2.8) * cs
}
pub fn render_card(a: &App, k: &str, el: &Element) {
    let old = el.query_selector(":scope > .card").ok().flatten();
    if !cap_on(a, k) {
        if let Some(c) = old { c.remove(); }
        cls(el, "capout", false);
        return;
    }
    let (v, _, col) = cap_vals(a, k);
    let (pos, ns, bg, al, cs, vis) = cap_style(a, k);
    let show_no = vis[0] && !v[0].is_empty();
    let mut inner = String::new();
    if show_no { inner += &format!(r#"<div class="no">{}</div>"#, esc(&v[0])); }
    if vis[1] && !v[1].is_empty() { inner += &format!(r#"<div class="nm">{}</div>"#, esc(&v[1])); }
    if vis[2] && !v[2].is_empty() { inner += &format!(r#"<div class="rs">{}</div>"#, esc(&v[2])); }
    if vis[3] && !v[3].is_empty() { inner += &format!(r#"<div class="rz">{}</div>"#, esc(&v[3])); }
    let class = format!("card cp-{} cn-{} cb-{} ca-{}{}{}", pos, ns, bg, al, if show_no { "" } else { " nono" }, if inner.is_empty() { " cempty" } else { "" });
    let oh = cap_out_h(a, k);
    let sig = format!("{}|{}|{}|{}|{:.2}", class, inner, col, cs, oh);
    let c = match old { Some(c) => c, None => { let c = create("div", "card"); el.append_child(&c).ok(); c } };
    if data(&c, "sig") != sig {
        c.set_class_name(&class);
        c.set_inner_html(&inner);
        c.set_attribute("data-sig", &sig).ok();
        if col.is_empty() { let _ = he(&c).style().remove_property("--cc"); } else { css(&c, "--cc", &col); }
        css(&c, "--cs", &format!("{}", cs));
        if oh > 0.0 { css(&c, "height", &format!("{:.2}mm", oh)); } else { let _ = he(&c).style().remove_property("height"); }
    }
    cls(el, "capout", oh > 0.0);
}
fn cap_html(a: &App, k: &str, kind: &str) -> String {
    let on = cap_on(a, k);
    if !on && !matches!(kind, "img" | "dwg") { return String::new(); }
    let mut h = format!(r#"<div class="kp-sec">그림 설명 <small>번호 · 제목 · 설명 · 결과</small></div><div class="pg2 chk"><label><input type="checkbox" id="kpCap"{}> 설명 띠 넣기</label></div>"#, if on { " checked" } else { "" });
    if !on { return h; }
    let st = super::v269::sty_opt(a, k).unwrap_or(Value::Null);
    let pc = cap_pc(a, k);
    let mut po = format!(r#"<option value=""{}>(프로젝트 없이 직접 쓰기)</option>"#, if pc.is_empty() { " selected" } else { "" });
    if let Some(o) = a.plan["프로젝트"].as_object() {
        for (pk, p) in o { if pk.starts_with('P') { po += &format!(r#"<option value="{}"{}>{} {}</option>"#, pk, if *pk == pc { " selected" } else { "" }, esc(&sv(&p["연번"])), esc(&sv(&p["짧은이름"]))); } }
    }
    h += &format!(r#"<label class="pf2 wide">프로젝트<select id="kpCpc">{}</select></label>"#, po);
    let (_, inh, _) = cap_vals(a, k);
    let (pos, ns, bg, al, cs, vis) = cap_style(a, k);
    h += r#"<div class="capt"><small>체크 = 보이기 · 칸에 적으면 이 칸만 바뀜, 비우면 통합정보 값</small>"#;
    for (i, (lab, vk, tk)) in [("번호", "cvno", "ctno"), ("제목", "cvnm", "ctnm"), ("설명", "cvrs", "ctrs"), ("결과", "cvrz", "ctrz")].iter().enumerate() {
        h += &format!(r#"<div class="caprow"><label><input type="checkbox" data-sb="{}"{}> {}</label><input data-sk="{}" value="{}" placeholder="{}"></div>"#,
            vk, if vis[i] { " checked" } else { "" }, lab, tk, esc(st[*tk].as_str().unwrap_or("")), esc(if inh[i].is_empty() { "(비어 있음)" } else { &inh[i] }));
    }
    h += "</div>";
    let seg = |key: &str, lab: &str, cur: &str, def: &str, opts: &[(&str, &str)]| -> String {
        let mut s = format!(r#"<div class="pg2 seg3"><span class="sl">{}</span>"#, lab);
        for (v, t) in opts { s += &format!(r#"<button class="sdbtn{}" data-sv="{}|{}|{}">{}</button>"#, if *v == cur { " on" } else { "" }, key, v, def, t); }
        s + "</div>"
    };
    let csn = format!("{}", (cs * 100.0).round() as i64);
    h += &seg("cpos", "자리", &pos, "아래", &[("아래", "아래 띠"), ("위", "위 띠"), ("밖", "그림 밖 아래"), ("상자", "작은 상자")]);
    h += &seg("cns", "번호", &ns, "원", &[("원", "동그라미"), ("네모", "네모"), ("숫자", "큰 숫자")]);
    h += &seg("cbg", "바탕", &bg, "흰", &[("흰", "흰 반투명"), ("검정", "어둡게"), ("색", "프로젝트 색"), ("없음", "없음")]);
    h += &seg("cal", "정렬", &al, "왼쪽", &[("왼쪽", "왼쪽"), ("오른쪽", "오른쪽")]);
    h += &seg("cfs", "크기", &csn, "100", &[("80", "작게"), ("100", "보통"), ("120", "크게"), ("150", "아주 크게")]);
    h
}
/// 이 칸의 테두리 · 이름 보이기 · 그림 설명 모양을 같은 종류 칸 모두에 (글 · 프로젝트는 그대로)
pub fn same_all(a: &mut App) {
    let Some(k) = a.sel.clone() else { return };
    let kind = a.kind_of(&k);
    let st = super::v269::sty_opt(a, &k).unwrap_or(Value::Null);
    let keys = ["bd", "bc", "lb"];
    let ckeys = ["cpos", "cns", "cbg", "cal", "cfs", "cvno", "cvnm", "cvrs", "cvrz"];
    let src_cap = cap_on(a, &k);
    a.snap();
    let ks: Vec<String> = a.s.geo.keys().filter(|x| **x != k && a.live(x) && a.kind_of(x) == kind).cloned().collect();
    for x in &ks {
        for key in keys { sty_set(a, x, key, st.get(key).cloned().unwrap_or(Value::Null)); }
        // 그림 설명 모양은 설명 띠가 있는 칸끼리만
        if src_cap && cap_on(a, x) { for key in ckeys { sty_set(a, x, key, st.get(key).cloned().unwrap_or(Value::Null)); } }
    }
    a.render_all(); a.save();
    toast(&format!("{} 칸 {}개에 테두리 · 이름 · 그림 설명 모양을 똑같이 맞췄습니다 (되돌리기 Ctrl+Z)", kn(&kind), ks.len()));
}
