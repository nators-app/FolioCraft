//! 인쇄 모드 — 주소 뒤 `#print=all | bundle:<이름> | page:<n,…>` (풀이는 코어 range)
//! 화면 도구를 모두 숨기고 쪽만 판 크기(w×h mm)로 한 장씩 · 고른 칸 표시 · 배지 · 글자 수 · 빈칸 안내는 빼고 그림
//! 다 그려지면 window.__printReady = true, 몸에 data-prt-ready (제목은 문서 이름만 — PDF 문서 정보에 그대로 들어가므로, v2.6.20)
use super::*;

pub fn maybe() {
    let h = Reflect::get(&win(), &"location".into()).and_then(|l| Reflect::get(&l, &"hash".into())).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let h = js_sys::decode_uri_component(&h).ok().and_then(|s| s.as_string()).unwrap_or(h);
    let Some(arg) = h.strip_prefix("#print=").map(|s| s.to_string()) else { return };
    let Some((keep, w, hh)) = with(|a| {
        if a.mode != Mode::View { a.set_mode(Mode::View); }
        a.sel = None;
        multi::clear();
        hd::unselect_quiet();
        let pe = a.pan_eff();
        (pas_core::range::pages(&a.plan, &info::set_now(), &arg), fv(&pe["w"]), fv(&pe["h"]))
    }) else { return };
    let keep = keep.unwrap_or_else(|e| { let _ = Reflect::set(&win(), &"__printError".into(), &e.clone().into()); toast(&e); vec![] });
    let body = doc().body().unwrap();
    cls(&body, "prt", true);
    for e in qa(".blk.sel") { cls(&e, "sel", false); }
    for e in qa(".sheet.cur") { cls(&e, "cur", false); }
    for w in qa(".pwrap") {
        let p: usize = w.query_selector(".sheet[data-p]").ok().flatten().map(|s| data(&s, "p")).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
        cls(&w, "prtoff", !keep.contains(&p));
    }
    let sheets: Vec<Element> = qa(".pwrap:not(.prtoff) .sheet[data-p]");
    if let Some(m) = with(|a| pdfx::plan(a, &sheets)) { for s in &sheets { pdfx::dress(s, data(s, "p").parse().unwrap_or(usize::MAX), &m); } }
    let st = q("#prtPage").unwrap_or_else(|| { let s = create("style", ""); s.set_id("prtPage"); q("head").unwrap().append_child(&s).ok(); s });
    let (w, hh) = (if w > 0.0 { w } else { 297.0 }, if hh > 0.0 { hh } else { 210.0 });
    st.set_text_content(Some(&format!("@page{{size:{}mm {}mm;margin:0}}\nbody.prt .sheet{{width:{}mm!important;height:{}mm!important}}", w, hh, w, hh)));
    let n = keep.len();
    spawn_local(async move {
        // 글꼴 · 그림이 다 들어오면
        if let Ok(f) = Reflect::get(&doc(), &"fonts".into()) { if let Ok(r) = Reflect::get(&f, &"ready".into()) { if let Ok(p) = r.dyn_into::<Promise>() { let _ = JsFuture::from(p).await; } } }
        for im in qa("body.prt .pwrap:not(.prtoff) img") {
            if let Ok(im) = im.dyn_into::<HtmlImageElement>() {
                if !im.complete() { let _ = JsFuture::from(im.decode()).await; }
            }
        }
        let _ = Reflect::set(&win(), &"__printReady".into(), &JsValue::TRUE);
        let _ = Reflect::set(&win(), &"__printPages".into(), &JsValue::from_f64(n as f64));
        doc().set_title(&pdfout::doc_title());
        if let Some(b) = doc().body() { b.set_attribute("data-prt-ready", &n.to_string()).ok(); }
    });
}
