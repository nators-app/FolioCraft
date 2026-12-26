//! v2.6.27 내보내기 · 인쇄 창 — 왼쪽에 나올 용지 그대로의 미리보기, 오른쪽에 설정, 아래에 단추
//! 용지와 방향은 열 때마다 편집 화면을 따름(가로로 편집하면 가로). 나머지 설정은 지난 것을 기억함(conv.rs의 KEPT)
//! 미리보기와 PDF는 같은 셈(pas_core::outlay)을 씀. 창의 글은 시안틀 #outPop, 모양은 메뉴.css
use super::*;
use pas_core::{outlay::{self, Lay}, paper as core};
use std::cell::Cell;

thread_local! {
    static AT: Cell<usize> = const { Cell::new(0) }; // 보고 있는 장
    static DIR: Cell<&'static str> = const { Cell::new("auto") };
}
pub fn val(id: &str) -> String { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default() }
fn pick(id: &str, v: &str) { if let Some(s) = q(id).and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { s.set_value(v); } }
fn num(id: &str) -> f64 { out::selv(id).parse().unwrap_or(0.0) }
/// 편집 중인 용지 (mm)
pub fn doc_mm() -> (f64, f64) {
    let (w, h) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"])) }).unwrap_or((0.0, 0.0));
    (if w > 0.0 { w } else { 297.0 }, if h > 0.0 { h } else { 210.0 })
}
pub fn way(m: (f64, f64)) -> &'static str { if (m.0 - m.1).abs() < 0.05 { "정사각" } else if m.0 > m.1 { "가로" } else { "세로" } }
fn size(m: (f64, f64)) -> String {
    let n = core::name_of(m.0, m.1).unwrap_or("").trim_start_matches("정사각");
    format!("{} {} {}×{}mm", n, way(m), kan::fmt_mm(m.0), kan::fmt_mm(m.1)).trim_start().to_string()
}
/// 용지에 놓을 수 있는 형식 (나머지는 페이지 크기 그대로)
fn on_paper() -> bool { let f = out::selv("#oFmt"); f == "pdf" || f == "글자" && pg::server() }
/// 고른 용지 (문서와 같으면 없음)
fn paper(doc: (f64, f64)) -> Option<(f64, f64)> {
    let v = out::selv("#oPaper");
    let (a, b) = core::SIZES.iter().find(|s| s.0 == v).map(|s| (s.1, s.2)).unwrap_or((doc.0.min(doc.1), doc.0.max(doc.1)));
    let wide = match DIR.with(|d| d.get()) { "wide" => true, "tall" => false, _ => doc.0 >= doc.1 };
    let m = if wide { (b, a) } else { (a, b) };
    if (m.0 - doc.0).abs() < 0.05 && (m.1 - doc.1).abs() < 0.05 { None } else { Some(m) }
}
/// 엔진에 보낼 설정
pub fn setting() -> Value {
    if !on_paper() { return Value::Null; }
    let bleed = if out::selv("#oFmt") == "글자" { num("#oBleed") } else { 0.0 };
    outlay::set(paper(doc_mm()), out::selv("#oFit") != "그대로", num("#oUp") as u64, num("#oMargin"), num("#oDpi"), out::selv("#oMark") == "1", bleed)
}
pub fn lay_now() -> Lay { outlay::lay(doc_mm(), &setting()) }
fn sheets() -> Vec<Element> { out::sheets_of(&out::selv("#oScope"), with(|a| a.cur).unwrap_or(0)) }

/// 창 열기. print = 인쇄 단추 · Ctrl+P (전체를 글자 PDF로 맞춰 둠)
pub fn open(print: bool) {
    let Some(p) = q("#outPop") else { return };
    for id in ["#savePop", "#loadPop"] { if let Some(e) = q(id) { cls(&e, "on", false); } }
    pdfout::quiet();
    let doc = doc_mm();
    if let Some(s) = q("#oPaper") {
        let mut h = format!(r#"<option value="">편집 중인 용지 그대로 · {}</option>"#, size(doc));
        for s in core::SIZES.iter().filter(|s| s.0 != "정사각") { h += &format!(r#"<option value="{0}">{0} ({1} × {2})</option>"#, s.0, kan::fmt_mm(s.1), kan::fmt_mm(s.2)); }
        s.set_inner_html(&h);
    }
    DIR.with(|d| d.set("auto"));
    conv::restore_out();
    pick("#oFit", "맞추기");
    if let Some(i) = q("#oOrig").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_checked(false); } // 언제나 꺼진 채로 열림
    if out::selv("#oScope") == "직접" { pick("#oScope", "전체"); }
    if print { pick("#oScope", "전체"); pick("#oFmt", "글자"); }
    let more = [("#oUp", "1"), ("#oMargin", "0"), ("#oMark", "0"), ("#oBleed", "0")].iter().any(|(id, d)| out::selv(id) != *d);
    if let Some(d) = q("#oMore") { if more { d.set_attribute("open", "").ok(); } else { d.remove_attribute("open").ok(); } }
    cls(&p, "on", true);
    // 지금 보던 페이지부터
    let cur = with(|a| a.cur).unwrap_or(0);
    AT.with(|a| a.set(sheets().iter().position(|s| data(s, "p").parse() == Ok(cur)).unwrap_or(0) / lay_now().at.len().max(1)));
    draw();
    chk2::line();
}
pub fn close() { if let Some(p) = q("#outPop") { cls(&p, "on", false); } if let Some(b) = q("#oPv") { b.set_inner_html(""); } }

/// 형식에 맞는 줄만 보이기 · 경고 · 미리보기
fn draw() {
    if q("#outPop.on").is_none() { return; }
    let f = out::selv("#oFmt");
    let (paper_on, live) = (on_paper(), pdfout::kind_of(&f).is_some());
    let up = num("#oUp") as usize;
    let show = |id: &str, on: bool| if let Some(e) = q(id).and_then(|e| e.closest(".row").ok().flatten()) { css(&e, "display", if on { "" } else { "none" }); };
    for (id, on) in [("#oPages", out::selv("#oScope") == "직접"), ("#oPaper", paper_on), ("#oDir", paper_on), ("#oUse", live), ("#oDpi", !live), ("#oQ", f == "pdf" || f == "jpg"),
        ("#oFit", paper_on && up < 2 && num("#oMargin") == 0.0 && paper(doc_mm()).is_some()), ("#oUp", paper_on), ("#oMargin", paper_on), ("#oMark", paper_on && up < 2), ("#oBleed", paper_on && f == "글자" && up < 2), ("#oClean", !live), ("#oOrig", live && f != "글자")] { show(id, on); }
    if let Some(e) = q("#oMore") { css(&e, "display", if paper_on || !live || f != "글자" { "" } else { "none" }); }
    if let Some(b) = q("#outPaper") { css(&b, "display", if f == "글자" { "" } else { "none" }); }
    let (doc, set) = (doc_mm(), setting());
    let l = outlay::lay(doc, &set);
    for b in qa("#oDir [data-od]") { let on = data(&b, "od") == DIR.with(|d| d.get()); cls(&b, "on", on); b.set_attribute("aria-pressed", if on { "true" } else { "false" }).ok(); }
    if let Some(b) = q("#oDir [data-od=auto]") { b.set_text_content(Some(&if way(doc) == "정사각" { "문서를 따름".to_string() } else { format!("화면과 같게 ({})", way(doc)) })); }
    let (dw, lw) = (way(doc), way((l.w, l.h)));
    let turned = paper_on && dw != "정사각" && lw != "정사각" && dw != lw;
    let warn = if turned { format!("화면은 {}인데 {} 용지로 나옵니다", dw, lw) } else if l.cut() { "용지가 페이지보다 작아 가장자리가 잘립니다".into() } else { String::new() };
    if let Some(w) = q("#oWarn") {
        w.set_inner_html(&if warn.is_empty() { String::new() } else { format!(r#"<span>{}</span><button type="button" class="osm" data-ow="{}">{}</button>"#, warn, if turned { "dir" } else { "fit" }, if turned { "화면과 같게" } else { "용지에 맞추기" }) });
        cls(&w, "on", !warn.is_empty());
    }
    let (all, n) = (sheets(), l.at.len());
    let pages = all.len().div_ceil(n);
    let at = AT.with(|a| { let v = a.get().min(pages.saturating_sub(1)); a.set(v); v });
    let bad = if out::selv("#oScope") == "직접" { let n = out::sheets_of("전체", 0).len(); outlay::picks(&val("#oPages"), n).err() } else { None };
    let say = |id: &str, t: &str| if let Some(e) = q(id) { e.set_text_content(Some(t)); };
    say("#oPn", &if pages == 0 { "0장".into() } else { format!("{} / {}장", at + 1, pages) });
    let k = l.k * 100.0;
    say("#oPs", &bad.clone().unwrap_or_else(|| format!("{}{}", size((l.w, l.h)), if (k - 100.0).abs() < 0.5 { String::new() } else { format!(" · 페이지 크기 {:.0}%", k) })));
    say("#oMoreN", if paper_on { "크기 맞춤 · 모아찍기 · 여백 · 재단선" } else if live { "그림 원본" } else { "" });
    for (id, off) in [("#oPrev", at == 0), ("#oNext", at + 1 >= pages), ("#outGo", pages == 0), ("#outPaper", pages == 0)] { if let Some(b) = q(id) { if off { b.set_attribute("disabled", "").ok(); } else { b.remove_attribute("disabled").ok(); } } }
    preview(&l, doc, all.iter().skip(at * n).take(n).cloned().collect());
    out::px_note();
}
/// 용지 한 장을 실제 비율로: 페이지를 복사해 자리에 놓음
fn preview(l: &Lay, doc_mm: (f64, f64), sheets: Vec<Element>) {
    let Some(b) = q("#oPv") else { return };
    b.set_inner_html("");
    if sheets.is_empty() { return; }
    lazy::some(&sheets);
    let (bw, bh) = (he(&b).client_width() as f64, he(&b).client_height() as f64);
    let z = ((bw - 28.0) / l.w).min((bh - 28.0) / l.h).max(0.01); // 화면 px / 용지 mm
    let p = create("div", "opaper");
    css(&p, "background", "#fff"); // 종이는 다크에서도 흼
    p.set_attribute("data-w", &kan::fmt_mm(l.w)).ok(); p.set_attribute("data-h", &kan::fmt_mm(l.h)).ok();
    let put = |e: &Element, r: [f64; 4]| for (k, v) in ["left", "top", "width", "height"].iter().zip(r) { css(e, k, &format!("{:.2}px", v)); };
    put(&p, [(bw - l.w * z) / 2.0, (bh - l.h * z) / 2.0, l.w * z, l.h * z]);
    let (kk, g) = (l.k * z * 25.4 / 96.0, l.bleed * z);
    for (s, r) in sheets.iter().zip(&l.at) {
        let Some(c) = s.clone_node_with_deep(true).ok().and_then(|n| n.dyn_into::<Element>().ok()) else { continue };
        pdfout::bare(&c);
        // 진짜 페이지로 잘못 잡히지 않게 이름표를 뗌
        for x in qa_in(&c, "[data-k],[id],[data-p]").into_iter().chain([c.clone()]) { for n in ["data-k", "id", "data-p"] { x.remove_attribute(n).ok(); } }
        let slot = create("div", "oslot");
        put(&slot, [r[0] * z - g, r[1] * z - g, r[2] * z + g * 2.0, r[3] * z + g * 2.0]);
        let st = he(&c).style();
        for (k, v) in [("left", format!("{:.2}px", g)), ("top", format!("{:.2}px", g)), ("width", format!("{}mm", doc_mm.0)), ("height", format!("{}mm", doc_mm.1)), ("transform", format!("scale({:.5})", kk)), ("overflow", if g > 0.0 { "visible" } else { "clip" }.to_string())] { let _ = st.set_property_with_priority(k, &v, "important"); }
        slot.append_child(&c).ok();
        p.append_child(&slot).ok();
    }
    if l.marks {
        let m = create("div", "");
        m.set_inner_html(&format!(r##"<svg viewBox="0 0 {} {}"><path d="{}" stroke="#000" stroke-width=".4" fill="none"/></svg>"##, l.w, l.h, l.lines().iter().map(|x| format!("M{:.2} {:.2}L{:.2} {:.2}", x[0], x[1], x[2], x[3])).collect::<String>()));
        p.append_child(&m).ok();
    }
    b.append_child(&p).ok();
}

/// 출력 전 점검: 용지 밖으로 나간 칸 · 숨긴 칸 · 빠진 그림 (chk2::line이 부름, l = 고른 범위의 검사 목록)
pub fn see(l: &[Value]) {
    let Some(b) = q("#oSee") else { return };
    let all = out::sheets_of("전체", 0);
    let no = |p: usize| all.iter().position(|s| data(s, "p").parse() == Ok(p)).map(|i| i + 1).unwrap_or(p + 1);
    let body: Element = doc().body().unwrap().into();
    let was = has(&body, "xp");
    if !was { cls(&body, "xp", true); } // 숨은 탭의 페이지도 잼
    let (mut off, mut hid, mut full) = (vec![], vec![], 0);
    for s in sheets() {
        let Ok(p) = data(&s, "p").parse::<usize>() else { continue };
        let r = s.get_bounding_client_rect();
        for e in qa_in(&s, ".blk[data-k]") {
            let k = data(&e, "k");
            let Some((live, hidden, name)) = with(|a| (a.live(&k), lyr::hidden(a, &k), chk::name_of(a, &k))) else { continue };
            if !live { continue; }
            if hidden { hid.push((k, format!("{}페이지 · {}", no(p), name))); continue; }
            let c = e.get_bounding_client_rect();
            let t = 1.0; // 「검사」의 페이지 밖과 같은 잣대
            if c.width() <= 0.0 || r.width() <= 0.0 { continue; }
            if c.right() <= r.left() + t || c.left() >= r.right() - t || c.bottom() <= r.top() + t || c.top() >= r.bottom() - t { full += 1; off.insert(full - 1, (k, format!("{}페이지 · {} (완전히 밖, 안 나옴)", no(p), name))); }
            else if c.left() < r.left() - t || c.top() < r.top() - t || c.right() > r.right() + t || c.bottom() > r.bottom() + t { off.push((k, format!("{}페이지 · {} (걸침, 밖은 잘림)", no(p), name))); }
        }
    }
    if !was { cls(&body, "xp", false); }
    let pic: Vec<(String, String)> = l.iter().filter(|x| x["종류"] == "그림못읽음").map(|x| (sv(&x["칸"]), format!("{}페이지 · {}", no((x["쪽"].as_u64().unwrap_or(1) as usize).saturating_sub(1)), sv(&x["말"])))).collect();
    let part = |t: String, l: &[(String, String)]| if l.is_empty() { String::new() } else { format!(r#"<details><summary>{}</summary><div class="osl">{}</div></details>"#, t, l.iter().map(|(k, m)| format!(r#"<button type="button" data-osee="{}">{}</button>"#, esc(k), esc(m))).collect::<String>()) };
    b.set_inner_html(&(part(format!("<b>용지 밖으로 나간 칸 {}개</b> (완전히 밖 {} · 걸침 {})", off.len(), full, off.len() - full), &off) + &part(format!("<b>숨긴 칸 {}개</b> (나오지 않음)", hid.len()), &hid) + &part(format!("<b>빠진 그림 {}개</b>", pic.len()), &pic)));
}

pub fn wire() {
    let Some(p) = q("#outPop") else { return };
    if let Some(b) = q("#bOut") { listen::<MouseEvent>(&b, "click", None, |_| if q("#outPop.on").is_some() { close() } else { open(false) }); }
    listen::<web_sys::Event>(&p, "change", None, |e| { if closest(&e.target(), "#oScope, #oPages").is_some() { AT.with(|a| a.set(0)); chk2::line(); } draw(); });
    listen::<web_sys::Event>(&p, "input", None, |e| if closest(&e.target(), "#oPages").is_some() { AT.with(|a| a.set(0)); draw(); });
    listen::<MouseEvent>(&p, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-od]") { DIR.with(|d| d.set(match data(&b, "od").as_str() { "wide" => "wide", "tall" => "tall", _ => "auto" })); draw(); }
        else if let Some(b) = closest(&t, "[data-ow]") { if data(&b, "ow") == "dir" { DIR.with(|d| d.set("auto")); } else { pick("#oFit", "맞추기"); } draw(); }
        else if closest(&t, "#oPrev").is_some() { AT.with(|a| a.set(a.get().saturating_sub(1))); draw(); }
        else if closest(&t, "#oNext").is_some() { AT.with(|a| a.set(a.get() + 1)); draw(); }
        else if closest(&t, "#oX").is_some() { close(); }
        else if closest(&t, "#outPaper").is_some() { pdfout::go(&out::selv("#oScope"), num("#oUse") as usize, "PDF", true); close(); }
        else if let Some(b) = closest(&t, "[data-osee]") { let k = data(&b, "osee"); close(); chk::go(&k); }
    });
    // 단축키 표가 받지 않는 Ctrl+P (한글을 쓰는 중 · 표에서 뺀 때)도 이 창으로. 다른 창이 떠 있으면 막기만
    if vq::print_win() { return; }
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if e.code() != "KeyP" || !(e.ctrl_key() || e.meta_key()) || e.alt_key() || e.repeat() || acts::covered() { return; }
        if e.is_composing() || !acts::has_key(&acts::key_name(&e)) { e.prevent_default(); e.stop_immediate_propagation(); open(true); }
    });
}
