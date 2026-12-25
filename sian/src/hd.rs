//! 머리 칸 (E1) — 쪽마다 머리(대제목 · 작은 줄(이름 · 경로) · 쪽 이름)를 칸처럼 고르고 고침
//! 편집.hd["쪽"] = {글, 부, 쪽, 높이, 맞춤(칸|겹침), 정렬, 바탕, 글색, 숨김, ts}
//! 높이를 바꾸면 「칸 맞추기」(그 쪽 칸 영역을 머리 아래부터 다시 나눔) 또는 「겹쳐 두기」(칸은 그대로)
use super::*;
use std::cell::Cell;

thread_local! { static HSEL: Cell<Option<usize>> = Cell::new(None); }
pub fn selected() -> Option<usize> { HSEL.with(|h| h.get()) }
pub fn unselect_quiet() { HSEL.with(|h| h.set(None)); for e in qa(".hdA.hsel") { cls(&e, "hsel", false); } }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
fn hv(s: &St, p: usize) -> Value { s.hd.get(&p.to_string()).cloned().unwrap_or(Value::Null) }

/// 쪽 머리 높이 · 칸 영역 위 (처음 판, 이 쪽 머리 반영)
fn tops(a: &App, p: usize) -> Option<(f64, f64, f64)> {
    if p == usize::MAX { return None; }
    // v2.6.4: 머리 없는 쪽(표지 등)은 머리 규칙이 켜져 있으면 칸을 머리 자리까지 늘림
    if !has_head(&a.s, p) {
        let pe = a.pan_eff();
        // 머리 없는 쪽(표지)은 기본 늘림 — 규칙이 켜져 있으면 머리띠.없는쪽, 꺼져 있으면 판 값 「없는쪽」 (v2.6.7: 꺼져 있어도 기본 늘림)
        let mode = if pas_core::layout::head_on(&pe) { pe["머리띠"]["없는쪽"].as_str().unwrap_or("늘림") } else { pe["없는쪽"].as_str().unwrap_or("늘림") };
        if mode != "늘림" { return None; }
        let (top, mt, bot) = (fv(&pe["hdrTop"]), fv(&pe["mt"]), fv(&pe["h"]) - fv(&pe["mb"]));
        if (mt - top).abs() < 0.01 || bot - top < 1.0 { return None; }
        return Some((mt, top, bot));
    }
    let h = hv(&a.s, p);
    if !h.is_object() || h["맞춤"].as_str() == Some("겹침") { return None; }
    let hidden = h["숨김"].as_bool().unwrap_or(false);
    if h["높이"].as_f64().is_none() && !hidden { return None; }
    let pe = a.pan_eff();
    if !has_head(&a.s, p) { return None; }
    let (top, hh, gap, mt) = (fv(&pe["hdrTop"]), fv(&pe["머리높이"]), fv(&pe["머리간격"]), fv(&pe["mt"]));
    let nh = if hidden { 0.0 } else { h["높이"].as_f64().unwrap_or(hh).max(0.0) };
    let mt2 = top + nh + if hidden { 0.0 } else { gap };
    let bot = fv(&pe["h"]) - fv(&pe["mb"]);
    if (mt2 - mt).abs() < 0.01 || bot - mt < 1.0 { return None; }
    Some((mt, mt2, bot))
}
/// 머리가 있는 쪽인가 — P-002가 그린 머리, 또는 v2.6.8 「이 쪽에 머리 넣기」
fn has_head(s: &St, p: usize) -> bool {
    if inserted(s, p) { return true; }
    sheet_of(p).and_then(|s| s.query_selector(".hdA:not([data-ins])").ok().flatten()).is_some()
}
fn inserted(s: &St, p: usize) -> bool { hv(s, p)["넣기"].as_bool() == Some(true) }
/// v2.6.8 머리 없는 쪽에 넣은 머리 — 판의 머리 자리(머리 위 여백 ~ 칸 영역 위)에 빈 머리를 만들거나, 넣기를 끄면 뺌
fn ensure_inserted(a: &App, pe: &Value, sheets: &[Element]) {
    for sh in sheets {
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let ex = sh.query_selector(".hdA").ok().flatten();
        let want = inserted(&a.s, p);
        match (&ex, want) {
            (Some(h), false) if h.has_attribute("data-ins") => { h.remove(); }
            (None, true) => {
                let (top, mt) = (fv(&pe["hdrTop"]), fv(&pe["mt"]));
                let hh = ((mt - top) * 0.86).max(4.0);
                let h = create("div", "hdA");
                h.set_attribute("data-ins", "1").ok();
                h.set_attribute("style", &format!("left:{}mm;right:{}mm;top:{}mm;height:{:.2}mm", r2(fv(&pe["ml"])), r2(fv(&pe["mr"])), r2(top), hh)).ok();
                h.set_inner_html(&format!(r#"<div class="r1" style="font-size:{}pt"><span class="hdl"></span><span class="bc"><span class="hdp"></span></span></div><div class="ttl" style="font-size:{}pt"></div>"#,
                    pe["머리"]["작은pt"].as_f64().unwrap_or(6.5), pe["머리"]["제목pt"].as_f64().unwrap_or(15.0)));
                sh.append_child(&h).ok();
            }
            _ => {}
        }
    }
}
/// v2.6.8 머리줄 선: 쪽 값 → 판 규칙(머리띠) 값 → 손대지 않음(머리 틀이 그린 그대로)
fn apply_line(a: &App, pe: &Value, p: usize, h: &Element, v: &Value, o: &Value) {
    let hb = if pas_core::layout::head_on(pe) { pe["머리띠"].clone() } else { Value::Null };
    let pick = |f: &str| -> Value { if !v[f].is_null() { v[f].clone() } else { hb[f].clone() } };
    let (pos, w, c) = (pick("선자리"), pick("선굵기"), v["선색"].clone());
    let hs = he(h);
    if pos.is_null() && w.is_null() && c.is_null() {
        if h.has_attribute("data-lnov") {
            let _ = h.remove_attribute("data-lnov");
            for pr in ["border-top", "border-bottom"] { let _ = hs.style().remove_property(pr); }
            let _ = h.remove_attribute("data-sig");
            rule::head_build(a, pe, p, h, v, o); // 머리 틀의 처음 선으로
        }
        return;
    }
    h.set_attribute("data-lnov", "1").ok();
    let col = c.as_str().filter(|s| s.starts_with('#')).map(|s| s.to_string())
        .or_else(|| hb["선"].as_str().filter(|s| s.starts_with('#')).map(|s| s.to_string())).unwrap_or("#1B272B".into());
    let line = format!("{:.2}mm solid {}", w.as_f64().unwrap_or(0.7).clamp(0.1, 3.0), col);
    let (t, b) = match pos.as_str().unwrap_or("아래") { "위" => (true, false), "위아래" => (true, true), "없음" => (false, false), _ => (false, true) };
    if t { css(h, "border-top", &line); } else { css(h, "border-top", "none"); }
    if b { css(h, "border-bottom", &line); } else { css(h, "border-bottom", "none"); }
    css(h, "box-sizing", "border-box");
}
/// 그 쪽 칸 높이 배율 (칸 맞추기면 ≠ 1)
pub fn hscale(a: &App, p: usize) -> f64 { tops(a, p).map(|(mt, mt2, bot)| ((bot - mt2) / (bot - mt)).max(0.2)).unwrap_or(1.0) }
/// 칸 위치 · 높이(mm) → 이 쪽 머리에 맞춘 위치 · 높이
pub fn yfix(a: &App, p: usize, y: f64, h: f64) -> (f64, f64) {
    match tops(a, p) { Some((mt, mt2, bot)) => { let s = ((bot - mt2) / (bot - mt)).max(0.2); (mt2 + (y - mt) * s, h * s) } None => (y, h) }
}
/// 화면 위치(mm) → 격자 계산용 위치 (yfix의 반대)
pub fn unfix_y(a: &App, p: usize, y: f64) -> f64 {
    match tops(a, p) { Some((mt, mt2, bot)) => { let s = ((bot - mt2) / (bot - mt)).max(0.2); mt + (y - mt2) / s } None => y }
}

/// 처음 글 (P-002가 그린 그대로) — 처음 한 번 data-o에 남김
fn orig_of(h: &Element) -> Value {
    let o = data(h, "o");
    if let Ok(v) = serde_json::from_str::<Value>(&o) { return v; }
    let r1 = h.query_selector(".r1").ok().flatten();
    // 작은 줄 왼쪽 → .hdl, 오른쪽 쪽 이름 글 → .hdp
    if let Some(r1) = &r1 {
        if let Some(l) = r1.first_element_child() { if !has(&l, "bc") { cls(&l, "hdl", true); } }
        if let Some(bc) = r1.query_selector(".bc").ok().flatten() {
            if bc.query_selector(".hdp").ok().flatten().is_none() {
                let kids = bc.child_nodes();
                let txt: Vec<web_sys::Node> = (0..kids.length()).filter_map(|i| kids.item(i)).filter(|n| n.node_type() == web_sys::Node::TEXT_NODE).collect();
                let s = create("span", "hdp");
                let t: String = txt.iter().map(|n| n.text_content().unwrap_or_default()).collect();
                for n in txt { let _ = bc.remove_child(&n); }
                // 앞 빈칸은 글 마디로 남겨 화면 · 출력이 예전과 똑같게
                if t.starts_with(char::is_whitespace) { let _ = bc.insert_adjacent_text("beforeend", " "); }
                s.set_text_content(Some(t.trim_start()));
                bc.append_child(&s).ok();
            }
        }
    }
    let tx = |sel: &str| h.query_selector(sel).ok().flatten().and_then(|e| e.text_content()).unwrap_or_default();
    let v = json!({"글": tx(".ttl"), "부": tx(".hdl"), "쪽": tx(".hdp"), "칩": tx(".bc b")});
    h.set_attribute("data-o", &v.to_string()).ok();
    v
}
/// 머리 칸 그리기 (render_all 끝마다)
pub fn apply(a: &App) {
    let pe = a.pan_eff();
    let sheets = lazy::heads(a);
    ensure_inserted(a, &pe, &sheets);
    let sel = selected();
    let active = doc().active_element();
    for sh in sheets {
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let Some(h) = sh.query_selector(".hdA").ok().flatten() else { continue };
        let o = orig_of(&h);
        let v = hv(&a.s, p);
        let grid = rule::head_build(a, &pe, p, &h, &v, &o); // v2.6.4 머리 틀
        apply_line(a, &pe, p, &h, &v, &o); // v2.6.8 머리줄 선
        cls(&h, "hsel", sel == Some(p));
        for (sel_, f) in [(".ttl", "글"), (".hdl", "부"), (".hdp", "쪽")] {
            if let Some(e) = h.query_selector(sel_).ok().flatten() {
                if active.as_ref() == Some(&e) { continue; }
                let t = v[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o[f]));
                let t = info_fill(&t);
                if e.text_content().unwrap_or_default() != t { e.set_text_content(Some(&t)); }
            }
        }
        let hgt = v["높이"].as_f64().unwrap_or(fv(&pe["머리높이"]));
        css(&h, "height", &format!("{}mm", r2(hgt)));
        let hidden = v["숨김"].as_bool().unwrap_or(false);
        let hs = he(&h);
        if hidden { css(&h, "display", "none"); } else { let _ = hs.style().remove_property("display"); }
        let pal = pe["머리"]["정렬"].as_str().unwrap_or("오른쪽").to_string();
        let al = v["정렬"].as_str().map(|s| s.to_string()).unwrap_or(pal);
        if grid {} else if let Some(t) = h.query_selector(".ttl").ok().flatten() { css(&t, "text-align", match al.as_str() { "왼쪽" => "left", "가운데" => "center", _ => "right" }); }
        match v["바탕"].as_str().filter(|s| !s.is_empty()) { Some(c) => { css(&h, "background", c); cls(&h, "hdbox", true); } None => { let _ = hs.style().remove_property("background"); cls(&h, "hdbox", pe["색"]["머리바탕"].as_str().map(|s| !s.is_empty()).unwrap_or(false)); } }
        let r1 = h.query_selector(".r1").ok().flatten();
        match v["글색"].as_str().filter(|s| !s.is_empty()) {
            Some(c) => { css(&h, "color", c); if let Some(r) = &r1 { css(r, "color", c); } }
            None => { let _ = hs.style().remove_property("color"); if let Some(r) = &r1 { let _ = he(r).style().remove_property("color"); } }
        }
        // 글자 스타일 → 대제목 (머리 틀이면 틀의 글자 크기를 두고 스타일만)
        if let Some(t) = h.query_selector(".ttl").ok().flatten().filter(|_| !(grid && v["ts"].as_str().is_none())) {
            let st = v["ts"].as_str().and_then(style::find);
            let th = he(&t);
            for prop in ["font-family", "font-weight", "font-style", "color", "line-height"] { let _ = th.style().remove_property(prop); }
            if let Some(st) = st {
                if let Some(f) = st["글꼴"].as_str().filter(|s| !s.is_empty()) { css(&t, "font-family", &format!("'{}', sans-serif", f)); }
                if let Some(pt) = st["pt"].as_f64() { css(&t, "font-size", &format!("{}pt", pt)); }
                css(&t, "font-weight", if st["굵게"].as_bool().unwrap_or(false) { "800" } else { "400" });
                if st["기울임"].as_bool().unwrap_or(false) { css(&t, "font-style", "italic"); }
                if let Some(c) = st["색"].as_str().filter(|s| !s.is_empty()) { if v["글색"].as_str().is_none() { css(&t, "color", c); } }
            } else if let Some(pt) = pe["머리"]["제목pt"].as_f64() { css(&t, "font-size", &format!("{}pt", pt)); }
        }
        // 칸 맞추기: 격자 그림도 함께
        if let Some(ov) = sh.query_selector(".gridov").ok().flatten() {
            match tops(a, p) {
                Some((mt, mt2, bot)) => { let s = (bot - mt2) / (bot - mt); css(&ov, "transform-origin", &format!("0 {}mm", r2(mt))); css(&ov, "transform", &format!("translateY({}mm) scaleY({:.4})", r2(mt2 - mt), s)); }
                None => { let _ = he(&ov).style().remove_property("transform"); }
            }
        }
    }
}
/// 글 안 {키} 자리표는 통합정보 인적사항 값으로 (C의 끼워 넣기와 같은 규칙 — 값이 없으면 그대로)
fn info_fill(t: &str) -> String {
    if !t.contains('{') { return t.to_string(); }
    let set = info::set_now();
    let mut out = t.to_string();
    if let Some(o) = set["인적사항"].as_object() { for (k, v) in o { let s = sv(v); if !s.is_empty() { out = out.replace(&format!("{{{}}}", k), &s); } } }
    out
}

pub fn select(p: usize) {
    HSEL.with(|h| h.set(Some(p)));
    multi::clear();
    with(|a| {
        a.sel = None;
        for x in qa(".blk.sel") { cls(&x, "sel", false); }
        if a.cur != p { a.set_cur(p); }
        for e in qa(".hdA.hsel") { cls(&e, "hsel", false); }
        if let Some(h) = sheet_of(p).and_then(|s| s.query_selector(".hdA").ok().flatten()) { cls(&h, "hsel", true); }
        kan::draw_prop(a);
        edit::side_tab("sel");
        edit::update_ftb(a);
    });
}
fn set(a: &mut App, p: usize, f: &str, v: Value) {
    a.snap();
    let key = p.to_string();
    let mut o = a.s.hd.get(&key).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
    if v.is_null() { o.as_object_mut().unwrap().remove(f); } else { o[f] = v; }
    if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { a.s.hd.remove(&key); } else { a.s.hd.insert(key, o); }
    a.render_all(); a.save();
    draw_panel(a, p);
}
/// 고른 칸 패널 — 머리 칸
pub fn draw_panel(a: &App, p: usize) {
    let Some(box_) = q("#kanProp") else { return };
    let v = hv(&a.s, p);
    let pe = a.pan_eff();
    let o = sheet_of(p).and_then(|s| s.query_selector(".hdA").ok().flatten()).map(|h| orig_of(&h)).unwrap_or(Value::Null);
    let val = |f: &str| v[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o[f]));
    let on = |c: bool| if c { " on" } else { "" };
    let hgt = v["높이"].as_f64().unwrap_or(fv(&pe["머리높이"]));
    let fitm = v["맞춤"].as_str().unwrap_or("칸");
    let al = v["정렬"].as_str().map(|s| s.to_string()).unwrap_or(pe["머리"]["정렬"].as_str().unwrap_or("오른쪽").to_string());
    let col = |f: &str, lab: &str, def: &str| { let c = v[f].as_str().unwrap_or(""); format!(r#"<label class="pf2">{}<input type="color" data-hd="{}" value="{}"><button class="clr" data-hdv="{}|" title="처음대로">{}</button></label>"#, lab, f, if c.is_empty() { def } else { c }, f, if c.is_empty() { "기본" } else { "↺" }) };
    let (mt, bot) = (fv(&pe["mt"]), fv(&pe["h"]) - fv(&pe["mb"]));
    let note = match tops(a, p) {
        Some((_, mt2, _)) => format!("칸 영역 위: {:.1}mm → <b>{:.1}mm</b> · 칸 높이 ×{:.2} (이 페이지 칸이 {}로 밀림)", mt, mt2, (bot - mt2) / (bot - mt), if mt2 > mt { "아래" } else { "위" }),
        None => if fitm == "겹침" && (hgt - fv(&pe["머리높이"])).abs() > 0.01 { format!("칸은 그대로 — 머리가 칸 위에 {:.1}mm {}", (hgt - fv(&pe["머리높이"])).abs(), if hgt > fv(&pe["머리높이"]) { "겹침" } else { "비켜 남" }) } else { format!("칸 영역 위: {:.1}mm (페이지 설정 그대로)", mt) },
    };
    let mut so = String::from(r#"<option value="">(없음)</option>"#);
    for s in style::list() { let n = sv(&s["이름"]); so += &format!(r#"<option{}>{}</option>"#, if v["ts"].as_str() == Some(n.as_str()) { " selected" } else { "" }, esc(&n)); }
    let pno = sheet_of(p).and_then(|s| s.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(".pcap b").ok().flatten()).and_then(|b| b.text_content()).unwrap_or_default();
    let h = format!(r#"<div class="kp-h"><b>머리 칸</b><small>{} 쪽 · {} — 대제목 · 작은 줄 · 페이지 이름</small></div>
<section class="kps"><div class="pg2"><button class="sdbtn pri" data-hed="enter">머리말 편집</button></div></section>
<section class="kps"><div class="kp-sec">글 <small>머리에서 두 번 눌러 바로 써도 됨</small></div>
<label class="pf2 wide">대제목<input data-hd="글" value="{}"></label>
<label class="pf2 wide">작은 줄 (이름 · 경로)<input data-hd="부" value="{}"></label>
<label class="pf2 wide">쪽 이름<input data-hd="쪽" value="{}"></label></section>
<section class="kps"><div class="kp-sec">높이 · 칸</div>
<div class="pg2"><label class="pf2">머리 높이<input type="number" step="0.5" min="0" max="80" data-hd="높이" value="{}"><i>mm</i></label></div>
<div class="pg2 seg3"><span class="sl">칸은</span><button class="sdbtn{}" data-hdv="맞춤|칸" title="이 페이지 칸 영역을 머리 아래부터 다시 나눔">칸 맞추기</button><button class="sdbtn{}" data-hdv="맞춤|겹침" title="칸은 그대로 두고 머리만">겹쳐 두기</button></div>
<div class="hdnote">{}</div>
<div class="pg2 seg3"><span class="sl">정렬</span><button class="sdbtn{}" data-hdv="정렬|왼쪽">왼쪽</button><button class="sdbtn{}" data-hdv="정렬|가운데">가운데</button><button class="sdbtn{}" data-hdv="정렬|오른쪽">오른쪽</button></div>
<div class="pg2 chk"><label><input type="checkbox" data-hd="숨김"{}> 이 쪽 머리 숨기기</label></div>
<label class="pf2 wide">이 쪽 머리 틀<select data-hd="틀">{}</select></label></section>
{}
<section class="kps"><div class="kp-sec">색 · 글자</div><div class="pg2">{}{}</div>
<label class="pf2 wide">글자 스타일 (대제목)<select data-hd="ts">{}</select></label>
<div class="pg2"><button class="sdbtn" data-act="tsman">글자 스타일 관리…</button></div></section>
<section class="kps"><div class="kp-sec">잠금 <small>이 쪽 모든 칸 · 머리</small></div>{}</section>
<div class="pg2"><button class="sdbtn" data-hdv="reset|">이 페이지 머리 처음대로</button></div>"#,
        esc(&pno), esc(&sv(&a.plan["쪽"][p]["이름"])), esc(&val("글")), esc(&val("부")), esc(&val("쪽")), r2(hgt),
        on(fitm != "겹침"), on(fitm == "겹침"), note, on(al == "왼쪽"), on(al == "가운데"), on(al == "오른쪽"),
        if v["숨김"].as_bool().unwrap_or(false) { " checked" } else { "" }, rule::head_options(v["틀"].as_str().unwrap_or(""), true), line_html(&v, inserted(&a.s, p)),
        col("바탕", "바탕", "#FFFFFF"), col("글색", "글씨", "#1B272B"), so, hub::lock_html(&a.s, &format!("p{}", p), "이 페이지"));
    box_.set_inner_html(&h);
}

/// v2.6.8 머리줄 선 · 넣은 머리 빼기 (글은 words.rs)
fn line_html(v: &Value, ins: bool) -> String {
    use super::words as w;
    let cur = v["선자리"].as_str().unwrap_or("");
    let opts: String = w::LINE_POS.iter().map(|(k, t)| format!(r#"<option value="{}"{}>{}</option>"#, k, if *k == cur { " selected" } else { "" }, t)).collect();
    let c = v["선색"].as_str().unwrap_or("");
    format!(r#"<section class="kps"><div class="kp-sec">{}</div>
<div class="pg2"><label class="pf2">자리<select data-hd="선자리">{}</select></label><label class="pf2">{}<input type="number" step="0.1" min="0.1" max="3" data-hd="선굵기" value="{}" placeholder="0.7"><i>mm</i></label>
<label class="pf2">{}<input type="color" data-hd="선색" value="{}"><button class="clr" data-hdv="선색|" title="처음대로">{}</button></label></div>{}</section>"#,
        w::LINE_TITLE, opts, w::LINE_W, v["선굵기"].as_f64().map(|x| x.to_string()).unwrap_or_default(), w::LINE_C, if c.is_empty() { "#1B272B" } else { c }, if c.is_empty() { "기본" } else { "↺" },
        if ins { format!(r#"<div class="pg2"><button class="sdbtn" data-hdv="넣기|">{}</button></div>"#, w::HEAD_DEL_BTN) } else { String::new() })
}
/// v2.6.8 고른 것이 없을 때 패널의 「이 쪽에 머리 넣기」 (지금 쪽에 머리가 없을 때만)
pub fn add_btn(a: &App) -> String {
    let p = a.cur;
    if has_head(&a.s, p) { return String::new(); }
    format!(r#"<div class="pg2" style="margin-top:8px"><button class="sdbtn" id="kpHdAdd" title="{}">{}</button></div>"#, super::words::HEAD_ADD_TIP, super::words::HEAD_ADD_BTN)
}
/// 지금 쪽에 머리를 넣고 고름
pub fn add_head(a: &mut App) -> usize {
    let p = a.cur;
    set(a, p, "넣기", json!(true));
    toast(super::words::HEAD_ADD_TOAST);
    p
}
fn field_of(e: &Element) -> Option<&'static str> {
    if has(e, "ttl") { Some("글") } else if has(e, "hdl") { Some("부") } else if has(e, "hdp") { Some("쪽") } else { None }
}
pub fn wire() {
    let w: web_sys::EventTarget = win().into();
    // 머리 누르기 = 고르기 (칸 · 레이아웃 / 그림 손보기 모드)
    listen::<PointerEvent>(&w, "pointerdown", None, |e| {
        if e.button() != 0 { return; }
        let t = e.target();
        if closest(&t, "[contenteditable=\"true\"]").is_some() { return; }
        let Some(h) = closest(&t, ".hdA") else {
            // 다른 곳(쪽 안 · 칸)을 누르면 머리 고르기를 풂
            if selected().is_some() && closest(&t, "#side, .mn, #dlg, #bdlg, header.top, #ftb, #rtb").is_none() { unselect_quiet(); with(|a| kan::draw_prop(a)); }
            return;
        };
        if with(|a| a.mode == Mode::View).unwrap_or(true) { return; }
        let Some(sh) = h.closest(".sheet[data-p]").ok().flatten() else { return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        select(p);
    });
    // 두 번 누르기 = 글 고치기 (어느 모드든)
    listen::<MouseEvent>(&w, "dblclick", Some(false), |e| {
        let t = e.target();
        let Some(h) = closest(&t, ".hdA") else { return };
        let Some(el) = closest(&t, ".ttl, .hdl, .hdp") else { return };
        let Some(sh) = h.closest(".sheet[data-p]").ok().flatten() else { return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        e.stop_propagation();
        if with(|a| a.s.lock.get(&format!("p{}", p)).map(|x| x == "잠김").unwrap_or(false)).unwrap_or(false) { toast("잠긴 쪽이라 머리를 고칠 수 없습니다"); return; }
        // 자리표({키})가 보이게 처음 글로 바꿔 놓고 고침
        if let Some(f) = field_of(&el) { if let Some(raw) = with(|a| hv(&a.s, p)[f].as_str().map(|s| s.to_string())).flatten() { el.set_text_content(Some(&raw)); } }
        el.set_attribute("contenteditable", "true").ok();
        let _ = he(&el).focus();
        if let Ok(Some(s)) = win().get_selection() { let _ = s.select_all_children(&el); }
    });
    listen::<KeyboardEvent>(&w, "keydown", Some(false), |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("contenteditable").as_deref() == Some("true") && t.closest(".hdA").ok().flatten().is_some() && e.key() == "Enter" { e.prevent_default(); let _ = he(&t).blur(); }
        if e.key() == "Escape" && selected().is_some() && q("[contenteditable=\"true\"]").is_none() { unselect_quiet(); with(|a| kan::draw_prop(a)); }
    });
    listen::<web_sys::FocusEvent>(&w, "focusout", Some(false), |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(h) = t.closest(".hdA").ok().flatten() else { return };
        let Some(f) = field_of(&t) else { return };
        e.stop_propagation();
        t.set_attribute("contenteditable", "false").ok();
        let v = he(&t).inner_text().replace('\n', " ").trim().to_string();
        let o = orig_of(&h);
        let Some(sh) = h.closest(".sheet[data-p]").ok().flatten() else { return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        spawn_local(async move {
            with(|a| {
                let cur = hv(&a.s, p)[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&o[f]));
                if cur == v { a.render_all(); return; }
                set(a, p, f, if v == sv(&o[f]) { Value::Null } else { json!(v) });
                if selected() != Some(p) { kan::draw_prop(a); }
            });
        });
    });
    let Some(side) = q("#side") else { return };
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(f) = t.get_attribute("data-hd") else { return };
        let Some(p) = selected() else { return };
        let inp = t.clone().dyn_into::<HtmlInputElement>().ok();
        let val = inp.as_ref().map(|i| i.value()).or_else(|| t.clone().dyn_into::<web_sys::HtmlSelectElement>().ok().map(|s| s.value())).unwrap_or_default();
        let v = match f.as_str() {
            "높이" => val.parse::<f64>().ok().map(|x| json!(r2(x.clamp(0.0, 80.0)))).unwrap_or(Value::Null),
            "숨김" => if inp.map(|i| i.checked()).unwrap_or(false) { json!(true) } else { Value::Null },
            "ts" | "틀" | "선자리" => if val.is_empty() { Value::Null } else { json!(val) },
            "선굵기" => val.parse::<f64>().ok().map(|x| json!(r2(x.clamp(0.1, 3.0)))).unwrap_or(Value::Null),
            _ => json!(val),
        };
        let f2 = f.clone();
        with(|a| {
            // 글은 처음 글과 같으면 지움
            let o = sheet_of(p).and_then(|s| s.query_selector(".hdA").ok().flatten()).map(|h| orig_of(&h)).unwrap_or(Value::Null);
            let v = if matches!(f2.as_str(), "글" | "부" | "쪽") && v.as_str() == Some(sv(&o[f2.as_str()]).as_str()) { Value::Null } else { v.clone() };
            set(a, p, &f2, v);
        });
    });
    listen::<MouseEvent>(&side, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-hdv]") else { return };
        let Some(p) = selected() else { return };
        let s = data(&b, "hdv");
        let (f, v) = s.split_once('|').unwrap_or((&s, ""));
        let (f, v) = (f.to_string(), v.to_string());
        with(|a| {
            if f == "reset" { a.snap(); a.s.hd.remove(&p.to_string()); a.render_all(); a.save(); draw_panel(a, p); toast("이 페이지 머리를 처음대로 돌렸습니다"); return; }
            let pal = a.pan_eff()["머리"]["정렬"].as_str().unwrap_or("오른쪽").to_string();
            let val = if v.is_empty() || (f == "맞춤" && v == "칸") || (f == "정렬" && v == pal) { Value::Null } else { json!(v) };
            set(a, p, &f, val);
            if f == "넣기" { unselect_quiet(); kan::draw_prop(a); toast(super::words::HEAD_DEL_TOAST); }
        });
    });
}
