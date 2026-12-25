//! 판 규칙 (v2.6.4) — 머리 띠 · 전체 줄 수 · 쪽번호 (통합정보 2-1)
//!
//! 머리도 칸 줄로 본다: 머리 = 12열 × (1|2)줄. 판 설정 `머리띠`가 있으면 pas_core::layout::derive가
//! 본문 줄 수 · 칸 영역 위를 다시 셈. 머리 틀(칸프리셋 폴더의 종류 「머리」)은 머리 안을 12×줄 격자로 나눠
//! 대제목 · 작은 줄 · 쪽 이름 · 칩 · 쪽번호 · 색 띠를 놓는다. 틀이 없으면 예전 머리 그대로.
use super::*;
use pas_core::layout;
use kan::fmt_mm;

thread_local! { static PE: RefCell<Value> = RefCell::new(Value::Null); }
/// 다 그리기 전에 지금 판 값을 남김 (쪽번호는 App을 빌리지 않고 이것을 씀)
pub fn pan_now() -> Value { PE.with(|x| x.borrow().clone()) }
pub fn remember(a: &App) {
    v2614::set_foot(a.s.hd.iter().filter(|(_, v)| v["바닥"].is_object()).map(|(k, v)| (k.clone(), v["바닥"].clone())).collect());
    let pe = a.pan_eff(); PE.with(|x| *x.borrow_mut() = pe); }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
fn ck(b: bool) -> &'static str { if b { " checked" } else { "" } }
fn sel(b: bool) -> &'static str { if b { " selected" } else { "" } }

/// 머리 틀 목록 (칸프리셋 폴더의 종류 「머리」)
pub fn heads() -> Vec<Value> { preset::items().into_iter().filter(|p| p["종류"] == "머리").collect() }
fn head_def(id: &str) -> Option<Value> { if id.is_empty() || id == "기본" { return None; } heads().into_iter().find(|p| p["id"] == id) }
pub fn head_options(cur: &str, inherit: bool) -> String {
    let mut h = String::new();
    if inherit { h += &format!(r#"<option value=""{}>전체 설정 따름</option>"#, sel(cur.is_empty())); }
    h += &format!(r#"<option value="기본"{}>기본 (v2.6.3까지 머리)</option>"#, sel(cur == "기본" || (!inherit && cur.is_empty())));
    let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for p in heads() { groups.entry(sv(&p["분류"])).or_default().push(p); }
    for (g, ps) in groups {
        h += &format!(r#"<optgroup label="{}">"#, esc(&g));
        for p in ps { let id = sv(&p["id"]); h += &format!(r#"<option value="{}"{}>{} — {}</option>"#, esc(&id), sel(cur == id), esc(&sv(&p["이름"])), esc(&sv(&p["묶음"]).split(' ').next().unwrap_or("").to_string())); }
        h += "</optgroup>";
    }
    h
}

/// 색 값: @강조(프로젝트 색) · @진한 · @연한 · @흰 · #RRGGBB
fn color(v: &Value, hb: &Value, d: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    if s.is_empty() { return None; }
    Some(match s {
        "@강조" => "var(--pc,#C8102E)".into(),
        "@진한" => hb["진한색"].as_str().or(d["색"]["진한"].as_str()).unwrap_or("#3A3D40").into(),
        "@연한" => hb["연한색"].as_str().or(d["색"]["연한"].as_str()).unwrap_or("#ECECEC").into(),
        "@흰" => "#FFFFFF".into(),
        "없음" => return None,
        x if x.starts_with('#') && x.len() <= 9 && x[1..].chars().all(|c| c.is_ascii_hexdigit()) => x.into(),
        _ => return None,
    })
}

/// 머리 칸 하나를 머리 틀대로 다시 짬. 틀이 없으면 예전 머리로 되돌림. 돌려줌: 틀을 썼는지
pub fn head_build(a: &App, pe: &Value, p: usize, h: &Element, v: &Value, o: &Value) -> bool {
    let tid = v["틀"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string()).or_else(|| pe["머리띠"]["틀"].as_str().map(|s| s.to_string())).unwrap_or_default();
    if tid == v2614::HEAD_LINE { v2614::head_line(h, v, o, pe); return true; }
    if has(h, "hline") { cls(h, "hline", false); if let Some(leg) = h.get_attribute("data-leg") { h.set_inner_html(&leg); for at in ["data-leg", "data-sig"] { let _ = h.remove_attribute(at); } } }
    let Some(d) = head_def(&tid) else {
        if let Some(leg) = h.get_attribute("data-leg") {
            h.set_inner_html(&leg);
            for at in ["data-leg", "data-sig"] { let _ = h.remove_attribute(at); }
            cls(h, "hgrid", false);
            let st = he(h).style();
            for pr in ["grid-template-rows", "column-gap", "row-gap", "border-bottom", "padding"] { let _ = st.remove_property(pr); }
        }
        return false;
    };
    let hb = &pe["머리띠"];
    let nl = d["줄수"].as_i64().unwrap_or(2).clamp(1, 2) as usize;
    let tot = fv(&pe["머리높이"]).max(1.0);
    let lines: Vec<f64> = match pe["머리줄높이"].as_array() {
        Some(ls) if ls.len() == nl => ls.iter().map(fv).collect(),
        _ => if nl == 1 { vec![tot] } else { vec![r2(tot * 0.4), r2(tot * 0.6)] },
    };
    let span_mm = |r: usize, m: usize| -> f64 { lines.iter().skip(r).take(m).sum::<f64>() };
    let gl = a.plan["글자위계"].clone();
    let small = hb["윗줄pt"].as_f64().or(pe["머리"]["메타pt"].as_f64()).or(gl[1]["p"].as_f64()).unwrap_or(7.0);
    let big = hb["아랫줄pt"].as_f64().or(pe["머리"]["제목pt"].as_f64()).or(gl[0]["p"].as_f64()).unwrap_or(16.0);
    let fit = hb["글자맞춤"].as_bool().unwrap_or(false);
    let pno = sheet_of(p).map(|s| data(&s, "pno")).unwrap_or_default();
    let mut html = String::new();
    for pt in d["부분"].as_array().cloned().unwrap_or_default() {
        let w = sv(&pt["무엇"]);
        let g: Vec<i64> = pt["자리"].as_array().map(|x| x.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_default();
        if g.len() != 4 { continue; }
        let (c, n, r, m) = (g[0].clamp(0, 11), g[1].clamp(1, 12), (g[2].max(0) as usize).min(nl - 1), (g[3].max(1) as usize));
        let m = m.min(nl - r);
        let large = pt["크기"].as_str().map(|s| s == "큰").unwrap_or(w == "글");
        let mul = pt["배"].as_f64().unwrap_or(1.0).clamp(0.3, 3.0);
        let mut ptv = pt["pt"].as_f64().unwrap_or(if large { big } else { small }) * mul;
        if fit { let hmm = span_mm(r, m); ptv = (hmm * 2.835 * if large { 0.62 } else { 0.42 } * mul).clamp(4.0, 48.0); }
        let jc = match pt["정렬"].as_str() { Some("가운데") => "center", Some("오른쪽") => "flex-end", _ => "flex-start" };
        let ai = match pt["세로"].as_str() { Some("위") => "flex-start", Some("가운데") => "center", _ => "flex-end" };
        let mut st = format!("grid-column:{}/span {};grid-row:{}/span {};justify-content:{};align-items:{};font-size:{:.1}pt;", c + 1, n, r + 1, m, jc, ai, ptv);
        if pt["굵게"].as_bool().unwrap_or(large) { st += "font-weight:800;"; } else { st += "font-weight:400;"; }
        if pt["기울임"].as_bool().unwrap_or(false) { st += "font-style:italic;"; }
        if let Some(cl) = color(&pt["색"], hb, &d) { st += &format!("color:{};", cl); }
        let bg = color(&pt["바탕"], hb, &d);
        if let Some(b) = &bg { st += &format!("background:{};", b); }
        if let Some(l) = color(&pt["선"], hb, &d) { st += &format!("border-left:.8mm solid {};", l); }
        let txt = |f: &str| v[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o[f]));
        let (inner, k) = match w.as_str() {
            "글" => (format!(r#"<span class="ttl">{}</span>"#, esc(&txt("글"))), "hp-t"),
            "부" => (format!(r#"<span class="hdl">{}</span>"#, esc(&txt("부"))), "hp-s"),
            "쪽" => (format!(r#"<span class="hdp">{}</span>"#, esc(txt("쪽").trim_start_matches('|').trim())), "hp-p"),
            "칩" => {
                let t = v["칩"].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o["칩"]));
                if t.trim().is_empty() { continue; } // 칩 글이 없는 쪽(공통 · 마무리)은 칩 자리를 비움
                (format!(r#"<span class="hdc">{}</span>"#, esc(&t)), "hp-c")
            }
            "번호" => { if pno.is_empty() { continue; } (format!(r#"<span class="hdn">{}</span>"#, esc(&pno)), "hp-n") }
            "글자" => (format!("<span>{}</span>", esc(&sv(&pt["글자"]))), "hp-x"),
            _ => (String::new(), "hp-b"),
        };
        html += &format!(r#"<div class="hp {}{}" style="{}">{}</div>"#, k, if bg.is_some() { " bgd" } else { "" }, st, inner);
    }
    let rows_css = lines.iter().map(|x| format!("{}fr", r2(x.max(0.5)))).collect::<Vec<_>>().join(" ");
    let gap = fv(&pe["머리줄사이"]).max(0.0);
    let line = hb["선"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string()).or_else(|| d["선"].as_str().map(|s| s.to_string())).and_then(|s| color(&json!(s), hb, &d));
    let sig = format!("{}|{}|{}|{}|{:?}", tid, rows_css, gap, html, line);
    if h.get_attribute("data-sig").as_deref() == Some(sig.as_str()) { return true; }
    if h.get_attribute("data-leg").is_none() { h.set_attribute("data-leg", &h.inner_html()).ok(); }
    h.set_inner_html(&html);
    h.set_attribute("data-sig", &sig).ok();
    cls(h, "hgrid", true);
    css(h, "grid-template-rows", &rows_css);
    css(h, "column-gap", &format!("{}mm", fmt_mm(fv(&pe["gut"]))));
    css(h, "row-gap", &format!("{}mm", fmt_mm(gap)));
    css(h, "padding", "0");
    match line { Some(l) => css(h, "border-bottom", &format!(".7mm solid {}", l)), None => { let _ = he(h).style().remove_property("border-bottom"); } }
    true
}

// ───────────────────────── 쪽번호 ─────────────────────────
/// 쪽번호 설정이 있으면 그대로 번호를 매기고 true (없으면 예전 방식)
pub fn number_pages(order: &[(usize, bool)], hdr: &[bool]) -> bool {
    let pe = PE.with(|x| x.borrow().clone());
    let pn = pe["쪽번호"].clone();
    if !pn.is_object() {
        // 예전 방식으로 돌아갈 때: 손댄 꾸밈을 되돌림
        for f in qa(".sheet .foot[data-ost]") { let o = data(&f, "ost"); f.set_attribute("style", &o).ok(); let _ = f.remove_attribute("data-ost"); }
        for f in qa(".sheet .foot.made") { f.remove(); }
        return false;
    }
    let on = pn["켬"].as_bool().unwrap_or(true);
    let cm = pn["표지마무리"].as_str().unwrap_or("셈만").to_string();
    let shape = pn["모양"].as_str().unwrap_or("01").to_string();
    let start = pn["시작"].as_i64().unwrap_or(1).max(0) as usize;
    let is_cm = |p: usize| -> bool { !hdr.get(p).copied().unwrap_or(true) || bundle::of_page(p).map(|b| b.key == "마무리" || b.raw == "마무리" || b.label.contains("마무리")).unwrap_or(false) };
    // 셀 쪽
    let counted: Vec<usize> = order.iter().filter(|(p, out)| !*out && !(cm == "제외" && is_cm(*p))).map(|(p, _)| *p).collect();
    let total = counted.len() + start - 1;
    let mut n = start - 1;
    let mut run = 0;
    for (p, out) in order {
        let p = *p;
        let skip = cm == "제외" && is_cm(p);
        let no = if skip { None } else if *out { run += 1; Some(n + run) } else { run = 0; n += 1; Some(n) };
        if !*out { run = 0; }
        let Some(sh) = sheet_of(p) else { continue };
        let show = on && no.is_some() && !(cm != "표기" && is_cm(p));
        let t = no.map(|x| layout::pno_text(&shape, x, total)).unwrap_or_default();
        sh.set_attribute("data-pno", if show || no.is_some() { &t } else { "" }).ok();
        let f = match sh.query_selector(".foot").ok().flatten() {
            Some(f) => f,
            None => { if !show { continue; } let f = create("div", "foot made"); sh.append_child(&f).ok(); f }
        };
        if f.get_attribute("data-ost").is_none() { f.set_attribute("data-ost", &f.get_attribute("style").unwrap_or_default()).ok(); }
        if !show { css(&f, "display", "none"); continue; }
        let _ = he(&f).style().remove_property("display");
        if f.text_content().unwrap_or_default() != t { f.set_text_content(Some(&t)); }
        css(&f, "top", &format!("{}mm", fmt_mm(fv(&pe["footY"]))));
        css(&f, "font-size", &format!("{}pt", pn["pt"].as_f64().unwrap_or(7.0)));
        css(&f, "font-weight", if pn["굵게"].as_bool().unwrap_or(false) { "800" } else { "400" });
        css(&f, "font-style", if pn["기울임"].as_bool().unwrap_or(false) { "italic" } else { "normal" });
        css(&f, "text-decoration", if pn["밑줄"].as_bool().unwrap_or(false) { "underline" } else { "none" });
        match pn["색"].as_str().filter(|s| !s.is_empty()) { Some(c) => css(&f, "color", c), None => { let _ = he(&f).style().remove_property("color"); } }
        let side = match pn["가로"].as_str().unwrap_or("가운데") { "바깥" => if no.unwrap_or(0) % 2 == 0 { "왼쪽" } else { "오른쪽" }, x => x };
        let (ml, mr) = (fmt_mm(fv(&pe["ml"])), fmt_mm(fv(&pe["mr"])));
        css(&f, "left", &format!("{}mm", ml)); css(&f, "right", &format!("{}mm", mr)); css(&f, "width", "auto"); css(&f, "transform", "none");
        css(&f, "text-align", match side { "왼쪽" => "left", "오른쪽" => "right", _ => "center" });
    }
    true
}

// ───────────────────────── 통합정보 2-1 ─────────────────────────
pub fn draw() { with(|a| draw_with(a)); }
pub fn draw_with(a: &App) {
    let Some(host) = q("#ruleEd") else { return };
    let pe = a.pan_eff();
    let raw = a.s.pan.clone();
    let hon = raw["머리띠"].is_object();
    let hb = &pe["머리띠"];
    let same = hb["같게"].as_bool().unwrap_or(false);
    let nh = hb["줄수"].as_i64().unwrap_or(2);
    let tot = hb["전체줄"].as_i64().unwrap_or(pe["rows"].as_i64().unwrap_or(12) + nh);
    let ls: Vec<f64> = pe["머리줄높이"].as_array().map(|x| x.iter().map(fv).collect()).unwrap_or_default();
    let g = G::new(&pe);
    let lnum = |k: &str, i: usize, lab: &str| format!(r#"<label class="pf2">{}<input type="number" step="0.5" min="2" max="80" data-rl="머리띠.줄.{}" value="{}"{}><i>mm</i></label>"#, lab, i, ls.get(i).map(|x| fmt_mm(*x)).unwrap_or_default(), if same || !hon || (i as i64) >= nh { " disabled" } else { "" }).replace("{k}", k);
    let num = |key: &str, lab: &str, unit: &str, step: &str, v: String| format!(r#"<label class="pf2">{}<input type="number" step="{}" data-rl="{}" value="{}"{}><i>{}</i></label>"#, lab, step, key, v, if !hon && key.starts_with("머리띠") { " disabled" } else { "" }, unit);
    let pn = &pe["쪽번호"];
    let pon = raw["쪽번호"].is_object();
    let pv = |k: &str| pn[k].clone();
    let seg = |key: &str, opts: &[&str], cur: &str, dis: bool| { let mut h = format!(r#"<select data-rl="{}"{}>"#, key, if dis { " disabled" } else { "" }); for o in opts { h += &format!("<option{}>{}</option>", sel(*o == cur), o); } h + "</select>" };
    let h = format!(r#"<div class="rule">
<div class="rl-h"><label><input type="checkbox" data-rl="머리띠켬"{}> <b>머리도 칸 줄로 보기</b></label> <small>머리 = 12열 × {}줄. 끄면 v2.6.3까지와 똑같습니다.</small></div>
<div class="pg2">
 <label class="pf2">머리 줄<select data-rl="머리띠.줄수"{}><option value="2"{}>2줄 (상단바 + 타이틀)</option><option value="1"{}>1줄 (상단바만)</option><option value="0"{}>없음</option></select></label>
 {}
 <label class="pf2 chk"><input type="checkbox" data-rl="머리띠.같게"{}{}> 머리 줄도 칸과 같은 높이</label>
</div>
<div class="pg2">{}{}{}</div>
<div class="rl-note">지금: 전체 <b>{}줄</b> = 머리 {}줄 + 본문 <b>{}줄</b> · 본문 칸 높이 {:.1}mm{} · 칸 영역 위 {:.1}mm{}</div>
<div class="pg2">{}{}<label class="pf2 chk"><input type="checkbox" data-rl="머리띠.글자맞춤"{}{}> 글자 크기를 줄 높이에 맞춤</label></div>
<div class="pg2"><label class="pf2 wide">머리 틀 (전체)<select data-rl="머리띠.틀"{}>{}</select></label></div>
<div class="pg2"><label class="pf2">머리 없는 페이지(표지 등)<select data-rl="{}"><option value="늘림"{}>칸을 머리 자리까지 늘림</option><option value="빈자리"{}>머리 자리를 비워 둠</option></select></label>
 <label class="pf2">머리 아래 선<input type="color" data-rl="머리띠.선" value="{}"{}><button class="clr" data-rlx="머리띠.선"{}>없음</button></label>
 <label class="pf2">선 자리<select data-rl="머리띠.선자리"{dis}>{lpos}</select></label><label class="pf2">선 굵기<input type="number" step="0.1" min="0.1" max="3" data-rl="머리띠.선굵기" value="{lw}" placeholder="0.7"{dis}><i>mm</i></label>
 <label class="pf2">진한 색<input type="color" data-rl="머리띠.진한색" value="{}"{}></label><label class="pf2">연한 색<input type="color" data-rl="머리띠.연한색" value="{}"{}></label></div>
<div class="rl-note">페이지마다 다른 틀 · 숨기기는 그 페이지 머리를 눌러 오른쪽 「고른 칸」에서. 줄 수가 줄면 아래 칸이 페이지 밖으로 나갈 수 있습니다 — 위 「검사」가 알려 줍니다.</div>
<div class="rl-h" style="margin-top:10px"><label><input type="checkbox" data-rl="쪽번호켬"{}> <b>페이지 번호 직접 정하기</b></label> <small>끄면 예전처럼 (머리 있는 페이지만 01, 02 …)</small></div>
<div class="pg2">
 <label class="pf2 chk"><input type="checkbox" data-rl="쪽번호.켬"{}{}> 페이지 번호 넣기</label>
 <label class="pf2">표지 · 마무리{}</label>
 <label class="pf2">모양{}</label>
 <label class="pf2">자리{}</label>
 <label class="pf2">여백{}</label>
</div>
<div class="pg2">{}{}
 <label class="pf2 chk"><input type="checkbox" data-rl="쪽번호.굵게"{}{}> 굵게</label><label class="pf2 chk"><input type="checkbox" data-rl="쪽번호.기울임"{}{}> 기울임</label><label class="pf2 chk"><input type="checkbox" data-rl="쪽번호.밑줄"{}{}> 밑줄</label>
 <label class="pf2">색<input type="color" data-rl="쪽번호.색" value="{}"{}></label></div>
<div class="rl-note">표지 · 마무리: <b>표기</b> = 세고 적음 · <b>셈만</b> = 세지만 안 적음 · <b>제외</b> = 세지도 않음. 여백: <b>여백에</b> = 아래 여백 가운데 · <b>칸 안</b> = 칸 영역 아래를 번호 높이만큼 비움(번호가 여백을 넘지 않음).</div>
</div>"#,
        ck(hon), nh, if hon { "" } else { " disabled" }, sel(nh == 2), sel(nh == 1), sel(nh == 0),
        num("머리띠.전체줄", "전체 줄 수 (머리 포함)", "줄", "1", tot.to_string()),
        ck(same), if hon { "" } else { " disabled" },
        lnum("", 0, "윗줄 높이"), lnum("", 1, "아랫줄 높이"), num("머리띠.줄사이", "두 줄 사이", "mm", "0.5", fmt_mm(fv(&hb["줄사이"]))),
        tot, nh, g.rows, g.rh, if same { " (머리 줄과 같음)" } else { "" }, g.mt, if !hon { " — 머리 규칙 꺼짐" } else { "" },
        num("머리띠.윗줄pt", "윗줄 글자", "pt", "0.5", hb["윗줄pt"].as_f64().map(|x| x.to_string()).unwrap_or_default()),
        num("머리띠.아랫줄pt", "아랫줄(타이틀) 글자", "pt", "0.5", hb["아랫줄pt"].as_f64().map(|x| x.to_string()).unwrap_or_default()),
        ck(hb["글자맞춤"].as_bool().unwrap_or(false)), if hon { "" } else { " disabled" },
        if hon { "" } else { " disabled" }, head_options(hb["틀"].as_str().unwrap_or(""), false),
        if hon { "머리띠.없는쪽" } else { "없는쪽" }, sel(no_head_stretch(&pe, hon)), sel(!no_head_stretch(&pe, hon)),
        hb["선"].as_str().filter(|s| s.starts_with('#')).unwrap_or("#8A8F92"), if hon { "" } else { " disabled" }, if hon { "" } else { " disabled" },
        hb["진한색"].as_str().unwrap_or("#3A3D40"), if hon { "" } else { " disabled" }, hb["연한색"].as_str().unwrap_or("#ECECEC"), if hon { "" } else { " disabled" },
        ck(pon), ck(pv("켬").as_bool().unwrap_or(true)), if pon { "" } else { " disabled" },
        seg("쪽번호.표지마무리", &["표기", "셈만", "제외"], pv("표지마무리").as_str().unwrap_or("셈만"), !pon),
        seg("쪽번호.모양", &layout::PNO_SHAPES, pv("모양").as_str().unwrap_or("01"), !pon),
        seg("쪽번호.가로", &["가운데", "왼쪽", "오른쪽", "바깥"], pv("가로").as_str().unwrap_or("가운데"), !pon),
        seg("쪽번호.세로", &["여백에", "칸 안"], pv("세로").as_str().unwrap_or("여백에"), !pon),
        format!(r#"<label class="pf2">크기<input type="number" step="0.5" min="4" max="30" data-rl="쪽번호.pt" value="{}"{}><i>pt</i></label>"#, pv("pt").as_f64().unwrap_or(7.0), if pon { "" } else { " disabled" }),
        format!(r#"<label class="pf2">첫 번호<input type="number" step="1" min="0" max="999" data-rl="쪽번호.시작" value="{}"{}></label>"#, pv("시작").as_i64().unwrap_or(1), if pon { "" } else { " disabled" }),
        ck(pv("굵게").as_bool().unwrap_or(false)), if pon { "" } else { " disabled" }, ck(pv("기울임").as_bool().unwrap_or(false)), if pon { "" } else { " disabled" }, ck(pv("밑줄").as_bool().unwrap_or(false)), if pon { "" } else { " disabled" },
        pv("색").as_str().filter(|s| s.starts_with('#')).unwrap_or("#1B272B"), if pon { "" } else { " disabled" },
        dis = if hon { "" } else { " disabled" },
        lpos = super::words::LINE_POS.iter().map(|(k, t)| format!(r#"<option value="{}"{}>{}</option>"#, k, sel(hb["선자리"].as_str().unwrap_or("") == *k), if k.is_empty() { "아래 (처음)" } else { t })).collect::<String>(),
        lw = hb["선굵기"].as_f64().map(|x| x.to_string()).unwrap_or_default());
    host.set_inner_html(&h);
}

/// 값 하나 바꾸기 (key = "머리띠.줄수" 같은 길, v = null이면 지움)
pub fn set(a: &mut App, key: &str, v: Value) {
    a.snap();
    if !a.s.pan.is_object() { a.s.pan = json!({}); }
    let parts: Vec<&str> = key.split('.').collect();
    match parts.as_slice() {
        [top] => { if v.is_null() { a.s.pan.as_object_mut().unwrap().remove(*top); } else { a.s.pan[*top] = v; } }
        [top, k] => {
            if !a.s.pan[*top].is_object() { a.s.pan[*top] = json!({}); }
            if v.is_null() { a.s.pan[*top].as_object_mut().unwrap().remove(*k); } else { a.s.pan[*top][*k] = v; }
        }
        [top, k, i] => {
            if !a.s.pan[*top].is_object() { a.s.pan[*top] = json!({}); }
            let i: usize = i.parse().unwrap_or(0);
            let mut arr = a.s.pan[*top][*k].as_array().cloned().unwrap_or_default();
            // 비어 있으면 지금 보이는 높이로 채움
            let cur: Vec<Value> = a.pan_eff()["머리줄높이"].as_array().cloned().unwrap_or_default();
            while arr.len() <= i { let j = arr.len(); arr.push(cur.get(j).cloned().unwrap_or(json!(6.0))); }
            arr[i] = v;
            a.s.pan[*top][*k] = json!(arr);
        }
        _ => {}
    }
    a.regeom();
    a.save();
    remember(a);
    bundle::renumber();
    draw_with(a);
    kan::draw_pan(a);
}

/// 머리 없는 쪽(표지)을 머리 자리까지 늘리는지 — 기본 늘림 (v2.6.7), 「빈자리」로 고르면 비워 둠
fn no_head_stretch(pe: &Value, hon: bool) -> bool {
    if hon { pe["머리띠"]["없는쪽"].as_str() != Some("빈자리") } else { pe["없는쪽"].as_str() != Some("빈자리") }
}

pub fn wire() {
    let Some(host) = q("#ruleEd") else { return };
    listen::<web_sys::Event>(&host, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(key) = t.get_attribute("data-rl") else { return };
        let inp = t.clone().dyn_into::<HtmlInputElement>().ok();
        let checked = inp.as_ref().map(|i| i.checked()).unwrap_or(false);
        let val = inp.as_ref().map(|i| i.value()).or_else(|| t.clone().dyn_into::<web_sys::HtmlSelectElement>().ok().map(|s| s.value())).unwrap_or_default();
        let ty = inp.as_ref().map(|i| i.type_()).unwrap_or_default();
        with(|a| {
            match key.as_str() {
                "머리띠켬" => {
                    // 켤 때: 지금 모습 그대로에서 시작 (머리 두 줄 = 지금 머리 높이를 4:6으로)
                    if checked { let hh = fv(&a.pan_eff()["머리높이"]); set(a, "머리띠", json!({"줄수": 2, "줄": [r2(hh * 0.4), r2(hh * 0.6)], "전체줄": a.g.rows + 2})); } else { set(a, "머리띠", Value::Null); }
                    return;
                }
                "쪽번호켬" => { set(a, "쪽번호", if checked { json!({"켬": true, "표지마무리": "셈만", "모양": "01", "가로": "가운데", "세로": "여백에", "pt": 7}) } else { Value::Null }); return; }
                _ => {}
            }
            let v = if ty == "checkbox" { json!(checked) }
                else if ty == "number" || key.ends_with("줄수") { match val.parse::<f64>() { Ok(x) => if key.ends_with("전체줄") || key.ends_with("줄수") || key.ends_with("시작") { json!(x.round() as i64) } else { json!(r2(x)) }, Err(_) => Value::Null } }
                else if val.is_empty() || (key == "머리띠.틀" && val == "기본") { Value::Null } else { json!(val) };
            // 값 검사 (CLI와 같은 규칙)
            let (top, k) = key.split_once('.').unwrap_or((&key, ""));
            if !k.is_empty() && !k.contains('.') {
                let mut probe = a.s.pan[top].clone(); if !probe.is_object() { probe = json!({}); }
                probe[k] = v.clone();
                if let Err(m) = layout::check_set(top, &probe) { toast(&m); draw_with(a); return; }
            }
            set(a, &key, v);
        });
    });
    listen::<MouseEvent>(&host, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-rlx]") else { return };
        let k = data(&b, "rlx");
        with(|a| set(a, &k, json!("없음")));
    });
}
