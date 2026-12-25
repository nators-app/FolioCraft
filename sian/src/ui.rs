//! 위 줄 버튼 이름 · 도움말(U2) · 「처음으로」 확인 · 바탕 파일 이름(S2) · 통합정보 차례(D7) · 화면 안 확인 창
use super::*;

thread_local! { static CFM: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None); }

/// 화면 안 확인 창 (window.confirm 대신) — 「ok」를 누르면 f
pub fn confirm(title: &str, msg: &str, ok: &str, danger: bool, f: impl FnOnce() + 'static) {
    let w = q("#cfm").unwrap_or_else(|| {
        let w = create("div", "");
        w.set_id("cfm");
        doc().body().unwrap().append_child(&w).ok();
        listen::<MouseEvent>(&w, "click", None, |e| {
            let t = e.target();
            if closest(&t, "#cfmOk").is_some() { close_cfm(true); }
            else if closest(&t, "#cfmNo").is_some() || closest(&t, ".cfmbox").is_none() { close_cfm(false); }
        });
        listen::<KeyboardEvent>(&doc().into(), "keydown", None, |e| {
            if q("#cfm.on").is_none() { return; }
            if e.key() == "Escape" { e.prevent_default(); e.stop_immediate_propagation(); close_cfm(false); }
        });
        w
    });
    w.set_inner_html(&format!(r#"<div class="cfmbox" role="dialog"><div class="cfmh">{}</div><div class="cfmm">{}</div><div class="cfmb"><button id="cfmNo">취소</button><button id="cfmOk" class="{}">{}</button></div></div>"#,
        esc(title), esc(msg).replace('\n', "<br>"), if danger { "warn" } else { "pri" }, esc(ok)));
    CFM.with(|c| *c.borrow_mut() = Some(Box::new(f)));
    cls(&w, "on", true);
    if let Some(b) = q(if danger { "#cfmNo" } else { "#cfmOk" }) { let _ = he(&b).focus(); }
}
fn close_cfm(ok: bool) {
    if let Some(w) = q("#cfm") { cls(&w, "on", false); }
    let f = CFM.with(|c| c.borrow_mut().take());
    if ok { if let Some(f) = f { f(); } }
}

fn set_btn(sel: &str, text: Option<&str>, title: &str) {
    let Some(b) = q(sel) else { return };
    if let Some(t) = text {
        // 안에 든 작은 글(폴더 이름 등)은 그대로 두고 앞 글만 바꿈
        match b.first_child().filter(|n| n.node_type() == 3) { Some(n) => n.set_text_content(Some(t)), None => b.set_text_content(Some(t)) }
    }
    b.set_attribute("title", title).ok();
}
/// 위 줄: 버튼 이름 · 도움말 · 바탕 파일 · 「처음으로」 확인 · 「제안」 단추 자리
pub fn wire_top(plan_name: &str) {
    set_btn("#b2", Some("2페이지씩"), "페이지를 두 장씩 나란히 보기");
    set_btn("#bl", Some("이름표"), "칸 왼쪽 위 이름표를 화면에서 보이기 · 숨기기 (출력은 이 단추대로)");
    set_btn("#bs", Some("빈칸 상태"), "자료 있음 · 준비 필요 같은 빈칸 표시를 보이기 · 숨기기");
    set_btn("#mView", None, "보기만 — 고치지 않고 넘겨 보기");
    set_btn("#mImg", None, "그림 손보기 — 그림을 끌어 보이는 범위 옮기기 · 휠로 확대 · 그림 서랍");
    set_btn("#mBlk", None, "칸 · 레이아웃 — 칸 옮기기 · 크기 · 견본 · 레이아웃 · 칸 꾸미기");
    set_btn("#bUndo", Some("되돌리기"), "방금 한 일 되돌리기 (Ctrl+Z)");
    set_btn("#bSave", Some("저장하기 ▾ "), "PAS 문서(.folc)로 저장 — 손본 것 · 통합정보 · 내 견본, 추가 그림은 옆 「그림」 폴더로 (Ctrl+S = 지금 폴더에 바로) · 배치표 내보내기도 여기");
    set_btn("#bLoad", Some("불러오기 ▾"), "PAS 문서(.folc · 예전 .pas.json) · 예전 저장 파일(배치표_저장_…) · 자동 저장 열기");
    set_btn("#bOut", Some("출력 ▾"), "페이지를 PDF · PNG · JPG 그림으로 — 범위: 이 페이지 · 이 묶음 · 전체(뺀 묶음 제외)");
    // 「인쇄」 → 인쇄용 PDF (글자 살아 있음)
    for b in qa("header.top #bPrintPage, header.top button[onclick]") {
        b.remove_attribute("onclick").ok();
        b.set_id("bPrint");
        b.set_text_content(Some("인쇄용 PDF"));
        b.set_attribute("title", "글자가 살아 있는 PDF — 누르면 바로 파일로 저장 (전체 · 뺀 묶음 제외)").ok();
        listen::<MouseEvent>(&b, "click", None, |_| pdfout::go("전체", 0, "PDF"));
    }
    // 바탕 · 문서 이름
    if let Some(v) = q("header.top .ver") {
        let s = create("span", "basenm");
        s.set_id("baseNm");
        s.set_attribute("title", "이 시안을 만든 배치표 파일(바탕). 저장하기 = 「이름_날짜.folc」(PAS 문서) · 배치표 내보내기 = 「배치표_손봄_날짜.json」").ok();
        s.set_inner_html(&format!("바탕 <b>{}</b>", esc(plan_name)));
        let d = create("span", "docnm");
        d.set_id("docNm");
        if let Some(p) = v.parent_node() { p.insert_before(&s, v.next_sibling().as_ref()).ok(); p.insert_before(&d, s.next_sibling().as_ref()).ok(); }
    }
    // 「처음으로」 — 화면 안에서 한 번 묻고 (예전 두 번 누르기 대신)
    if let Some(old) = q("#bReset") {
        if let Ok(n) = old.clone_node_with_deep(true) {
            let b: Element = n.dyn_into().unwrap();
            b.set_text_content(Some("처음으로"));
            b.set_attribute("title", "손본 칸 · 그림 · 글을 모두 버리고 이 시안의 처음 배치로 (묻고 나서 함 · 되돌리기 가능)").ok();
            if let Some(p) = old.parent_node() { p.replace_child(&b, &old).ok(); }
            listen::<MouseEvent>(&b, "click", None, |_| {
                confirm("처음 배치로 돌릴까요?", "이 시안에서 손본 칸 · 그림 · 글 · 페이지 설정을 모두 버리고 처음 배치로 돌립니다.\n서랍의 내 그림과 통합정보는 그대로 남고, 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", "처음으로 돌리기", true, || {
                    with(|a| { a.snap(); a.s = a.fresh(); a.g = G::new(&a.pan_eff()); kan::apply_pan_dom(a); a.render_all(); a.save(); kan::draw_prop(a); kan::draw_pan(a); });
                    log::push(json!({"명령": "처음으로"}));
                    toast("처음 배치로 돌렸습니다 (서랍의 내 그림 · 통합정보는 남음 · 되돌리기로 취소 가능)");
                });
            });
        }
    }
}
/// 문서 이름 표시 (저장 · 불러오기 뒤)
pub fn set_doc_name(t: &str) { if let Some(d) = q("#docNm") { d.set_text_content(Some(t)); d.set_attribute("title", "지금 문서 (마지막으로 저장하거나 연 PAS 문서)").ok(); } }

/// 통합정보 차례 (D7): 쪽배분 · 인적사항 → 프로젝트 정보 → 손보기 · 생성 근거 → 아키텍처 · 칸 읽는 법(접힘)
pub fn arrange_info() {
    let Some(intro) = q(".intro") else { return };
    if q("#i-proj").is_some() { return; }
    // h2 마다 다음 h2 앞까지를 한 덩어리로
    let mut secs: Vec<(String, Vec<web_sys::Node>)> = vec![];
    let kids = intro.child_nodes();
    let nodes: Vec<web_sys::Node> = (0..kids.length()).filter_map(|i| kids.item(i)).collect();
    let mut nav: Option<Element> = None;
    for n in nodes {
        if let Some(el) = n.dyn_ref::<Element>() {
            if has(el, "infonav") { nav = Some(el.clone()); continue; }
            if el.tag_name() == "H2" { secs.push((el.id(), vec![n.clone()])); continue; }
        }
        if let Some(s) = secs.last_mut() { s.1.push(n); }
    }
    let take = |id: &str, secs: &mut Vec<(String, Vec<web_sys::Node>)>| secs.iter().position(|s| s.0 == id).map(|i| secs.remove(i).1).unwrap_or_default();
    let set = take("i-set", &mut secs);
    let person = take("i-person", &mut secs);
    let arch = take("i-arch", &mut secs);
    let read = take("i-read", &mut secs);
    let edit = take("i-edit", &mut secs);
    let why = take("i-why", &mut secs);
    let rest: Vec<web_sys::Node> = secs.into_iter().flat_map(|s| s.1).collect();
    // 프로젝트 정보 (원래 쪽배분 표 아래에 있던 것을 따로)
    let ph = create("h2", "");
    ph.set_id("i-proj");
    ph.set_inner_html("프로젝트 정보 <small>그림 설명 띠(번호 · 제목 · 설명 · 결과)에 들어가는 값</small>");
    let pc = create("div", "card0");
    pc.set_id("pinfoEd");
    let proj: Vec<web_sys::Node> = vec![ph.into(), pc.into()];
    // v2.6.11: 한 줄로 길게 늘어놓지 않고 번호 단추(탭)마다 한 판씩 보임
    let rest_set: Vec<web_sys::Node> = set.into_iter().chain(rest.into_iter()).collect();
    // v2.6.13: 8번 색상 프리셋 (작가 결정 12-20 23:12)
    let pal_h = create("h2", ""); pal_h.set_id("i-pal");
    pal_h.set_inner_html("색상 프리셋 <small>프로젝트마다 고르는 열 색 묶음 · 색 제한 · AI 테마 시안</small>");
    let pal_c = create("div", "card0"); pal_c.set_inner_html(r#"<div id="palEd"></div>"#);
    let pal_n: Vec<web_sys::Node> = vec![pal_h.into(), pal_c.into()];
    let parts: Vec<(&str, &str, Vec<web_sys::Node>)> = vec![
        ("i-set", "페이지 배분", rest_set), ("i-pages", "페이지 구성", super::pedit::info_nodes()), ("i-person", "인적사항", person), ("i-proj", "프로젝트 정보", proj),
        ("i-edit", "페이지 시안 손보기", edit), ("i-why", "생성 근거 · 점검", why), ("i-arch", "아키텍처", arch), ("i-read", "칸 읽는 법", read), ("i-pal", "색상 프리셋", pal_n), ("i-view", super::words::VIEW_TITLE, view::info_nodes().into_iter().chain(aiset::nodes()).collect())];
    let nav = nav.unwrap_or_else(|| create("div", "infonav"));
    nav.set_class_name("infonav itabs");
    let mut nh = String::new();
    let mut k = 0;
    for (id, nm, part) in parts.into_iter() {
        if part.is_empty() { continue; }
        k += 1;
        let pane = create("section", "ipane");
        pane.set_attribute("data-sec", id).ok();
        for n in part { pane.append_child(&n).ok(); }
        intro.append_child(&pane).ok();
        if let Some(h) = q(&format!("#{}", id)) {
            if let Some(t) = h.first_child().filter(|n| n.node_type() == 3) {
                let s = t.text_content().unwrap_or_default();
                let body = match s.split_once(". ") { Some((a, b)) if a.chars().all(|c| c.is_ascii_digit()) => b.to_string(), _ => s.clone() };
                t.set_text_content(Some(&format!("{}. {}", k, body)));
            }
        }
        nh += &format!(r##"<button type="button" data-sec="{}" data-tip="{} 보기"><b>{}</b>{}</button>"##, id, nm, k, nm);
    }
    nav.set_inner_html(&nh);
    intro.insert_before(&nav, intro.first_child().as_ref()).ok();
    let first = web_sys::window().and_then(|w| w.session_storage().ok().flatten()).and_then(|s| s.get_item("pas.infoSec").ok().flatten())
        .filter(|id| q(&format!(r#".ipane[data-sec='{}']"#, id)).is_some()).unwrap_or_else(|| "i-set".into());
    show_sec(&first, false);
    listen::<MouseEvent>(&nav, "click", None, |e| {
        let Some(b) = closest(&e.target(), "button[data-sec]") else { return };
        show_sec(&b.get_attribute("data-sec").unwrap_or_default(), true);
    });
    // 다른 곳의 #i-… 고리도 그 판으로
    listen::<MouseEvent>(&intro, "click", None, |e| {
        let Some(a) = closest(&e.target(), r##"a[href^="#i-"]"##) else { return };
        e.prevent_default();
        show_sec(a.get_attribute("href").unwrap_or_default().trim_start_matches('#'), true);
    });
    pal::draw_editor();
    sticky_h();
    listen::<web_sys::Event>(&web_sys::window().unwrap(), "resize", None, |_| sticky_h());
    listen::<web_sys::Event>(&web_sys::window().unwrap(), "scroll", Some(true), |_| sticky_h());
    // 위 머리는 뒤에 단추가 묶이며 높이가 바뀜 → 조금 뒤에 다시 잼
    for ms in [0, 200, 800, 2000] {
        let c = Closure::once_into_js(|| sticky_h());
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms);
    }
}

/// 통합정보 판 하나만 보이기
pub fn show_sec(id: &str, scroll: bool) {
    let all = doc().query_selector_all(".intro .ipane").unwrap();
    for i in 0..all.length() {
        if let Some(e) = all.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
            let on = e.get_attribute("data-sec").as_deref() == Some(id);
            if on { e.class_list().add_1("on").ok(); } else { e.class_list().remove_1("on").ok(); }
        }
    }
    let bs = doc().query_selector_all(".intro .itabs button").unwrap();
    for i in 0..bs.length() {
        if let Some(e) = bs.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
            if e.get_attribute("data-sec").as_deref() == Some(id) { e.class_list().add_1("on").ok(); e.set_attribute("aria-selected", "true").ok(); }
            else { e.class_list().remove_1("on").ok(); e.set_attribute("aria-selected", "false").ok(); }
        }
    }
    if let Some(s) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) { s.set_item("pas.infoSec", id).ok(); }
    if id == "i-view" { aiset::shown(); }
    sticky_h();
    if scroll {
        if let Some(n) = q(".intro .itabs") {
            let w = web_sys::window().unwrap();
            let top = n.get_bounding_client_rect().top();
            let hh = q("header.top").map(|h| h.get_bounding_client_rect().height()).unwrap_or(0.0);
            if top < hh - 1.0 || top > hh + 4.0 { let y = w.scroll_y().unwrap_or(0.0); let intro_top = q(".intro").map(|i| i.get_bounding_client_rect().top()).unwrap_or(0.0); w.scroll_to_with_x_and_y(0.0, (y + intro_top - hh - 8.0).max(0.0)); }
        }
    }
}

/// 위 머리(도구줄 + 묶음 탭) 높이 → 번호 단추줄이 그 아래 붙게
fn sticky_h() {
    if let (Some(h), Some(r)) = (q("header.top"), doc().document_element()) {
        let px = h.get_bounding_client_rect().height();
        let v = format!("{}px", px.round());
        if let Ok(r) = r.dyn_into::<web_sys::HtmlElement>() {
            if r.style().get_property_value("--hdrH").unwrap_or_default() != v { r.style().set_property("--hdrH", &v).ok(); }
        }
    }
}
