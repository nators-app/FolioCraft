//! v2.6.14 — 30장 포트폴리오를 PAS 안에서 만들고 고치기 위한 것들 (그리기 쪽)
//! - 칸 꾸밈 더함: fw 숫자 굵기 · wb 낱말 단위 줄바꿈 · nw 한 줄로 · mul 겹쳐 비치기(곱하기) · ip 그림 안쪽 여백(mm) · cp 칸 모양
//!   · pdl 안쪽 여백 네 쪽(mm) · bs 쪽마다 다른 테두리 · rot 돌리기(도) · tsh 글자 그림자 · gp 묶음 이름 · cop 칸 전체 투명도(%)
//! - 자료 「도형」: {종류:"도형", vb:[x,y,w,h], par, svg} — 그림 칸이면 그림 위에, 글 칸이면 글 아래에 그림
//! - 서식 있는 글 조각의 줄마다 줄 간격 · 굵기 · 문단 사이 · 색 막대 · 번호 상자
use super::*;

/// 서식 조각에서 이 판이 더한 열쇠 (나머지는 rt.rs At)
pub const RUN_X: [&str; 12] = ["w", "lh", "ls", "g", "bar", "bx", "o", "ml", "mr", "bw", "bh", "va"];
fn num(v: &Value) -> Option<f64> { v.as_f64().filter(|x| x.is_finite()) }
fn col(v: &Value) -> Option<String> { v.as_str().filter(|c| pas_core::pal::ok(c) || *c == "강조").map(|c| if c == "강조" { "var(--pc)".into() } else { pal::css(c) }) }

/// 조각 추가 모양 → (열림 태그 앞부분 class, style)
pub fn run_css(x: &Value) -> (&'static str, String) {
    let mut s = String::new();
    if let Some(g) = num(&x["g"]) { return ("rg", format!("display:block;height:{:.3}mm;", g.clamp(0.0, 200.0))); }
    if let Some(w) = num(&x["w"]) { s += &format!("font-weight:{};", w.clamp(100.0, 900.0)); }
    if let Some(l) = num(&x["lh"]) { s += &format!("line-height:{:.4};", (l / 100.0).clamp(0.3, 5.0)); }
    if let Some(l) = num(&x["ls"]) { s += &format!("letter-spacing:{:.3}em;", l / 100.0); }
    if let Some(o) = num(&x["o"]) { s += &format!("opacity:{};", (o / 100.0).clamp(0.0, 1.0)); }
    if !x["bx"].is_object() { for (k, p) in [("ml", "margin-left"), ("mr", "margin-right")] { if let Some(n) = num(&x[k]) { s += &format!("{}:{:.3}mm;", p, n); } } }
    if x["bar"].is_string() || x["bar"] == true {
        s += &format!("background:{};", col(&x["bar"]).unwrap_or("var(--pc)".into()));
        for (k, p) in [("bw", "width"), ("bh", "height"), ("va", "vertical-align")] { if let Some(n) = num(&x[k]) { s += &format!("{}:{:.3}mm;", p, n); } }
        return ("rbar", s);
    }
    if let Some(b) = x["bx"].as_object() {
        let m = |k: &str| b.get(k).and_then(num);
        let v = Value::Object(b.clone());
        if v["inl"] == 1 { if let Some(c) = col(&v["bg"]) { s += &format!("background:{};", c); } for (k, p) in [("ml", "padding-left"), ("mr", "padding-right")] { if let Some(n) = num(&x[k]) { s += &format!("{}:{:.3}mm;", p, n); } } return ("", s); }
        s += if v["al"] == "l" { "display:inline-block;text-align:left;box-sizing:border-box;white-space:nowrap;" } else { "display:inline-block;text-align:center;box-sizing:border-box;white-space:nowrap;" };
        if v["vm"] == 1 { s += "vertical-align:middle;"; }
        if let Some(c) = col(&v["bg"]) { s += &format!("background:{};", c); }
        if let Some(c) = col(&v["bc"]) { s += &format!("border:{:.3}mm solid {};", m("bw").unwrap_or(0.2), c); }
        if let Some(h) = m("h") { s += &format!("height:{:.3}mm;line-height:{:.3}mm;", h, m("tlh").unwrap_or(h)); }
        for (k, p) in [("w", "min-width"), ("ml", "margin-left"), ("mr", "margin-right"), ("va", "vertical-align"), ("pl", "padding-left"), ("pr", "padding-right"), ("rd", "border-radius")] { if let Some(n) = m(k) { s += &format!("{}:{:.3}mm;", p, n); } }
        return ("rbx", s);
    }
    ("", s)
}

/// 칸 모양 (cp): "화살띠" 가운데 · "화살띠처음" · "화살띠끝" · "polygon(…)" — cpw = 화살 폭 mm
fn clip(st: &Value) -> Option<String> {
    let c = st["cp"].as_str()?;
    let a = st["cpw"].as_f64().unwrap_or(5.0);
    Some(match c {
        "화살띠" => format!("polygon(0 0,calc(100% - {a}mm) 0,100% 50%,calc(100% - {a}mm) 100%,0 100%,{a}mm 50%)"),
        "화살띠처음" => format!("polygon(0 0,calc(100% - {a}mm) 0,100% 50%,calc(100% - {a}mm) 100%,0 100%)"),
        "화살띠끝" => format!("polygon(0 0,100% 0,100% 100%,0 100%,{a}mm 50%)"),
        "동그라미" => "ellipse(50% 50% at 50% 50%)".into(),
        x if x.starts_with("polygon(") && x.ends_with(')') && x.chars().all(|c| c.is_ascii_alphanumeric() || " ()%.,-+".contains(c)) => x.into(),
        _ => return None,
    })
}
/// "0.2 #C9D0D2" → css 테두리
pub fn line_css(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    let mut it = s.split_whitespace();
    let w: f64 = it.next()?.parse().ok()?;
    let c = it.next().unwrap_or("#1B272B");
    if w <= 0.0 { return Some("none".into()); }
    if !pas_core::pal::ok(c) { return None; }
    Some(format!("{:.3}mm {} {}", w.min(10.0), if it.next() == Some("점선") { "dashed" } else { "solid" }, pal::css(c)))
}
/// kan::apply_sty 끝에서 — 이 판이 더한 꾸밈
pub fn apply(el: &Element, st: &Value) {
    let h = he(el);
    let put = |e: &HtmlElement, p: &str, v: Option<String>| { match v { Some(v) => { let _ = e.style().set_property(p, &v); } None => { let _ = e.style().remove_property(p); } } };
    let touched = |k: &str| el.get_attribute("data-v14").map(|s| s.split(' ').any(|x| x == k)).unwrap_or(false);
    let now: std::cell::RefCell<Vec<&str>> = Default::default();
    let set = |k: &'static str, e: &HtmlElement, p: &str, v: Option<String>| { if v.is_some() { now.borrow_mut().push(k); put(e, p, v); } else if touched(k) { put(e, p, None); } };
    set("cp", &h, "clip-path", clip(st));
    set("rot", &h, "transform", st["rot"].as_f64().filter(|r| *r != 0.0).map(|r| format!("rotate({}deg)", r)));
    set("cop", &h, "opacity", st["cop"].as_f64().filter(|o| *o < 100.0).map(|o| format!("{}", (o / 100.0).max(0.0))));
    cls(el, "lyoff", lyr::is_off(st)); // 다 비치는 칸 = 숨긴 칸 (화면에서 눌리지 않음)
    // 비운 바탕을 풀면 정한 바탕색이 다시 보이게
    if st["nobg"] != true && touched("nobg") { put(&h, "background", st["bg"].as_str().filter(|c| !c.is_empty()).map(pal::css)); }
    else { set("nobg", &h, "background", (st["nobg"] == true).then(|| "transparent".into())); }
    set("rnd", &h, "border-radius", st["rnd"].as_f64().filter(|r| *r > 0.0).map(|r| format!("{:.2}mm", r)));
    set("ring", &h, "box-shadow", st["ring"].as_str().and_then(|r| { let mut i = r.split_whitespace(); let w: f64 = i.next()?.parse().ok()?; let c = i.next().filter(|c| pas_core::pal::ok(c))?; Some(format!("0 0 0 {:.3}mm {}", w, pal::css(c))) }));
    // 바깥 선: "굵기mm 색 [띄움mm]" (칸 크기 · 이웃 칸에 영향 없음)
    let ol: Option<(f64, String, f64)> = st["ol"].as_str().and_then(|r| { let mut i = r.split_whitespace(); let w: f64 = i.next()?.parse().ok()?; let c = i.next().filter(|c| pas_core::pal::ok(c))?; Some((w, pal::css(c).to_string(), i.next().and_then(|x| x.parse().ok()).unwrap_or(0.0))) });
    set("ol", &h, "outline", ol.as_ref().map(|(w, c, _)| format!("{:.3}mm solid {}", w, c)));
    set("ol", &h, "outline-offset", ol.as_ref().map(|(_, _, o)| format!("{:.3}mm", o)));
    set("mul", &h, "mix-blend-mode", if st["mul"] == true { Some("multiply".into()) } else { None });
    if st["mul"] == true { put(&h, "background", Some(st["bg"].as_str().map(pal::css).unwrap_or("transparent".into()))); }
    if let Some(b) = st["bs"].as_object() {
        let v = Value::Object(b.clone());
        for (k, p) in [("t", "border-top"), ("r", "border-right"), ("b", "border-bottom"), ("l", "border-left")] { put(&h, p, line_css(&v[k]).or(Some("none".into()))); }
        put(&h, "box-sizing", Some("border-box".into()));
        now.borrow_mut().push("bs");
    } else if el.get_attribute("data-v14").map(|s| s.split(' ').any(|x| x == "bs")).unwrap_or(false) { for p in ["border-top", "border-right", "border-bottom", "border-left"] { put(&h, p, None); } kan::apply_border(el, st); }
    if let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() {
        let t = he(&tx);
        if let Some(w) = st["fw"].as_f64() { put(&t, "font-weight", Some(format!("{}", w.clamp(100.0, 900.0)))); }
        let mm = |v: &Value| v.as_array().filter(|a| a.len() == 4).map(|a| a.iter().map(|x| format!("{:.3}mm", fv(x).max(0.0))).collect::<Vec<_>>().join(" "));
        if let Some(p) = mm(&st["pdl"]) { put(&t, "padding", Some(p)); }
        set("wb", &t, "word-break", if st["wb"] == true { Some("keep-all".into()) } else { None });
        set("nw", &t, "white-space", if st["nw"] == true { Some("pre".into()) } else { None });
        set("tsh", &t, "text-shadow", if st["tsh"] == true { Some("0 0 6mm rgba(0,0,0,.35)".into()) } else { None });
        set("tw", &t, "text-wrap", st["tw"].as_str().filter(|t| ["pretty", "balance", "stable"].contains(t)).map(|t| t.to_string()));
        set("ov", &t, "overflow", (st["nw"] == true || st["tsh"] == true || st["ov"] == true).then(|| "visible".into()));
    }
    cls(el, "vis", st["nw"] == true || st["rot"].as_f64().is_some() || st["tsh"] == true || st["ov"] == true);
    let now = now.into_inner();
    if now.is_empty() { let _ = el.remove_attribute("data-v14"); } else { el.set_attribute("data-v14", &now.join(" ")).ok(); }
}

// ───────────────────────── 도형 (SVG) ─────────────────────────
use pas_core::shapes::{attr_keep, TAGS};
/// 위험한 것(스크립트 · 바깥 주소 · on…) 걸러 내고, 칸마다 안 겹치게 id를 바꿈
pub fn clean(svg: &str, pre: &str) -> String {
    let src = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">{}</svg>"#, svg);
    let Ok(p) = web_sys::DomParser::new() else { return String::new() };
    let Ok(d) = p.parse_from_string(&src, web_sys::SupportedType::ImageSvgXml) else { return String::new() };
    let Some(root) = d.document_element() else { return String::new() };
    if root.tag_name().to_lowercase() != "svg" || root.query_selector("parsererror").ok().flatten().is_some() { return String::new(); }
    let ids: HashSet<String> = qa_in(&root, "[id]").iter().map(|e| e.id()).collect();
    for e in qa_in(&root, "*") {
        if !TAGS.contains(&e.tag_name().to_lowercase().as_str()) { e.remove(); continue; }
        for n in e.get_attribute_names().iter().filter_map(|n| n.as_string()) {
            let l = n.to_lowercase();
            let v0 = e.get_attribute(&n).unwrap_or_default();
            let Some(v) = attr_keep(&n, &v0) else { let _ = e.remove_attribute(&n); continue };
            if v != v0 { let _ = e.set_attribute(&n, &v); }
            if l == "href" || l == "xlink:href" {
                if let Some(i) = v.strip_prefix('#') { if ids.contains(i) { let _ = e.set_attribute(&n, &format!("#{}{}", pre, i)); } }
                continue;
            }
            if l == "id" { e.set_id(&format!("{}{}", pre, v)); continue; }
            if v.contains("url(#") { let mut o = String::new(); let mut rest = v.as_str(); while let Some(i) = rest.find("url(#") { o += &rest[..i + 5]; o += pre; rest = &rest[i + 5..]; } o += rest; let _ = e.set_attribute(&n, &o); }
        }
    }
    no_ns(&root.inner_html())
}
/// 꺼낼 때 요소마다 붙는 이름공간 글을 뗌 (고칠 때마다 저장 글이 늘어나던 것)
pub fn no_ns(t: &str) -> String { t.replace(r#" xmlns="http://www.w3.org/2000/svg""#, "").replace(r#" xmlns:xlink="http://www.w3.org/1999/xlink""#, "") }
pub fn is_shape(d: &Value) -> bool { sv(&d["종류"]) == "도형" }
pub fn shape_html(d: &Value, k: &str) -> String {
    let vb: Vec<f64> = d["vb"].as_array().map(|a| a.iter().map(fv).collect()).filter(|v: &Vec<f64>| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0).unwrap_or(vec![0.0, 0.0, 100.0, 100.0]);
    let par: String = d["par"].as_str().unwrap_or("xMidYMid meet").chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
    // 번호표를 붙임: 페이지를 옮기면 칸 이름이 다른 칸에 가므로 안쪽 이름이 겹치지 않게 (v2.6.21)
    thread_local! { static SEQ: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    let seq = SEQ.with(|x| { x.set(x.get().wrapping_add(1)); x.get() });
    let pre: String = format!("q{}-{}-", k.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>(), seq);
    format!(r#"<svg class="shp{}" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{} {} {} {}" preserveAspectRatio="{}">{}</svg>"#, if d["넘침"] == true { " ovf" } else { "" }, vb[0], vb[1], vb[2], vb[3], par, clean(&pool::svg(d), &pre))
}

// ───────────────────────── 머리 틀 「가는선」 · 바닥글 ─────────────────────────
/// 붙박이 머리 틀 「가는선」: 칩 + 프로젝트 이름(왼쪽) · 쪽 이름(오른쪽) · 가는 선 · 대제목 + 작은 설명
pub const HEAD_LINE: &str = "가는선";
pub fn head_line(h: &Element, v: &Value, o: &Value, pe: &Value) {
    let tx = |f: &str| esc(&v[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o[f])));
    let m = &pe["머리"];
    let html = format!(r#"<div class="r1" style="font-size:{}pt"><span><b class="hdc">{}</b><span class="hdl">{}</span></span><span class="hdp">{}</span></div><div class="tl1"><span class="ttl" style="font-size:{}pt">{}</span><span class="hds">{}</span></div>"#,
        m["작은pt"].as_f64().unwrap_or(8.5), tx("칩"), tx("부"), tx("쪽"), m["제목pt"].as_f64().unwrap_or(25.0), tx("글"), tx("작은"));
    if h.get_attribute("data-sig").as_deref() != Some(html.as_str()) {
        if h.get_attribute("data-leg").is_none() { h.set_attribute("data-leg", &h.inner_html()).ok(); }
        cls(h, "hgrid", false);
        h.set_inner_html(&html);
        h.set_attribute("data-sig", &html).ok();
    }
    cls(h, "hline", true);
}
thread_local! { static FOOT: std::cell::RefCell<BTreeMap<String, Value>> = Default::default(); }
/// 쪽마다 바닥 값 (render_all 때 hd::apply가 넣어 줌)
pub fn set_foot(m: BTreeMap<String, Value>) { FOOT.with(|f| *f.borrow_mut() = m); }
/// 판 「바닥글」 {글, pt, 색, 번호pt, 번호색, 아래(mm)} — 왼쪽 글 · 오른쪽 굵은 쪽번호. 쪽마다 머리.바닥 {숨김, x(왼쪽 시작 mm)}
pub fn foot(order: &[(usize, bool)]) -> bool {
    let pe = rule::pan_now();
    let b = pe["바닥글"].clone();
    if !b.is_object() { for f in qa(".sheet .ft14") { f.remove(); } cls(&doc().body().unwrap().into(), "ft14on", false); return false; }
    cls(&doc().body().unwrap().into(), "ft14on", true);
    let mut n = 0;
    for (p, out) in order {
        let p = *p;
        // 글이 그대로면 다시 만들지 않음 (페이지가 많을 때)
        let old = sheet_of(p).and_then(|s| s.query_selector(":scope > .ft14").ok().flatten());
        if *out { if let Some(o) = old { o.remove(); } continue; }
        n += 1;
        let Some(sh) = sheet_of(p) else { continue };
        let pv = FOOT.with(|f| f.borrow().get(&p.to_string()).cloned()).unwrap_or(Value::Null);
        if pv["숨김"] == true { if let Some(o) = old { o.remove(); } continue; }
        let f = create("div", "ft14");
        f.set_attribute("style", &format!("left:{}mm;right:{}mm;bottom:{}mm;font-size:{}pt;color:{}", pv["x"].as_f64().unwrap_or(fv(&pe["ml"])), fv(&pe["mr"]), b["아래"].as_f64().unwrap_or(8.5), b["pt"].as_f64().unwrap_or(7.5), b["색"].as_str().filter(|c| pas_core::pal::ok(c)).map(pal::css).unwrap_or("#8C979B".into()))).ok();
        f.set_inner_html(&format!(r#"<span>{}</span><b style="font-size:{}pt;color:{}">{:02}</b>"#, esc(&sv(&b["글"])), b["번호pt"].as_f64().unwrap_or(9.0), b["번호색"].as_str().filter(|c| pas_core::pal::ok(c)).map(pal::css).unwrap_or("#1B272B".into()), n));
        let sig = f.outer_html();
        if old.as_ref().map(|o| data(o, "g") == sig).unwrap_or(false) { continue; }
        if let Some(o) = old { o.remove(); }
        f.set_attribute("data-g", &sig).ok();
        sh.append_child(&f).ok();
    }
    true
}
