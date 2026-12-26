//! v2.6.20 인쇄용 PDF를 단추 한 번으로 파일로 — 새 창 · 인쇄 창 · 이름 적기 없이
//! 지금 화면의 페이지를 그대로(저장하지 않은 고침 포함) 글자가 살아 있는 문서로 본체에 넘기면, 본체가 화면 없는 브라우저로 PDF를 뽑아 내보내기 폴더에 둔다.
//! 파일로 연 화면(본체 없음)이나 브라우저를 못 찾은 때는 예전처럼 새 창의 인쇄 창으로.
use super::*;
use std::cell::Cell;

/// 용도: (이름, 그림 dpi, JPG 품질) — dpi 0 = 원본 그대로
pub(crate) const USES: [(&str, f64, f64); 3] = [("인쇄용 · 그림 원본", 0.0, 0.0), ("제출용 · 그림 200dpi", 200.0, 0.85), ("메일용 · 그림 150dpi", 150.0, 0.75)];
/// 본체가 파일로 만드는 형식 — v2.6.26 파워포인트 · 인디자인 · SVG는 글자 · 도형 · 표가 고칠 수 있게 나감 (고른 값, 알림에 쓰는 이름)
const KINDS: [(&str, &str); 4] = [("글자", "PDF"), ("pptx", "파워포인트"), ("idml", "인디자인"), ("svg", "SVG")];
pub fn kind_of(v: &str) -> Option<&'static str> { KINDS.iter().find(|k| k.0 == v).map(|k| k.1) }
thread_local! { static NAME: Cell<&'static str> = const { Cell::new("PDF") }; }
fn nm() -> &'static str { NAME.with(|n| n.get()) }
thread_local! { static ON: Cell<bool> = Cell::new(false); }

/// 문서 이름 (꼬리 시각 · 확장자 없이) — PDF 제목 · 파일 이름
pub fn doc_title() -> String {
    let saved = q("#docNm").and_then(|e| e.text_content()).and_then(|t| t.split_once("문서 ").map(|x| x.1.rsplit_once(" (").map(|y| y.0).unwrap_or(x.1).to_string())).filter(|t| !t.trim().is_empty() && !t.starts_with("자동 저장")); // 자동 저장을 연 것이면 원래 문서 이름으로
    let n = saved.or_else(|| with(|a| a.plan_name.clone())).unwrap_or_default();
    let n = save::doc_name(n.rsplit(['/', '\\']).next().unwrap_or(&n));
    n[..n.rfind('_').unwrap_or(n.len())].to_string()
}

/// 내보내기 창의 화질 목록
pub fn wire() { if let Some(s) = q("#oUse") { s.set_inner_html(&USES.iter().enumerate().map(|(i, u)| format!(r#"<option value="{}">{}</option>"#, i, u.0)).collect::<String>()); } }

/// 알림 막대 (하는 중 · 끝남) — 단추는 (이름, 하는 일)
fn bar(text: &str, btns: &[(&str, &str)]) {
    let b = q("#pdfBar").unwrap_or_else(|| {
        let b = create("div", "");
        b.set_id("pdfBar");
        b.set_attribute("role", "status").ok();
        if let Some(d) = doc().body() { d.append_child(&b).ok(); }
        listen::<MouseEvent>(&b, "click", None, |e| {
            let Some(t) = closest(&e.target(), "button[data-pb]") else { return };
            match data(&t, "pb").as_str() {
                "stop" => { bar(&format!("{} 만들기를 취소하는 중", nm()), &[]); if let Some(b) = q("#pdfBar") { cls(&b, "busy", true); } spawn_local(async { let _ = call("pdfStop", &[]).await; }); }
                "old" => { bar("", &[]); toast(&format!("인쇄 창에서 용지 방향을 「{}」로 맞춰 주세요", outwin::way(outwin::doc_mm()))); out::print_mode(&LAST.with(|l| l.borrow().clone())); }
                w @ ("file" | "dir") => {
                    let (w, f) = (w.to_string(), q("#pdfBar").map(|b| data(&b, "file")).unwrap_or_default());
                    spawn_local(async move { if !call("pdfOpen", &[f.into(), w.into()]).await.map(|v| v.is_truthy()).unwrap_or(false) { toast("열지 못했습니다 — 내보내기 폴더에서 직접 열어 주세요"); } });
                }
                _ => bar("", &[]),
            }
        });
        b
    });
    // 하는 중의 글만 바뀔 때는 단추를 그대로 둠 (새로 그리면 누르는 사이에 눌림이 사라짐)
    let busy = btns.iter().any(|x| x.1 == "stop");
    if busy && b.query_selector(r#"button[data-pb="stop"]"#).ok().flatten().is_some() { if let Some(s) = b.query_selector("span").ok().flatten() { s.set_text_content(Some(text)); } return; }
    cls(&b, "busy", busy);
    b.set_inner_html(&format!("<span></span>{}", btns.iter().map(|(n, w)| format!(r#"<button type="button" data-pb="{}">{}</button>"#, w, n)).collect::<String>()));
    if let Some(s) = b.query_selector("span").ok().flatten() { s.set_text_content(Some(text)); }
    cls(&b, "on", !text.is_empty()); cls(&b, "warn", false);
}
/// 끝난 알림이 창 아래 단추를 가리지 않게 걷음 (만드는 중이면 그대로)
pub fn quiet() { if !ON.with(|o| o.get()) && q("#pdfBar.on").is_some() { bar("", &[]); } }
thread_local! { static LAST: RefCell<String> = RefCell::new("all".into()); }

/// 알림 막대를 거둠
pub(crate) fn hush() { bar("", &[]); }
/// 「패키지 만들기」가 부름: 전체 페이지를 PDF로 만들고 본체의 답을 돌려줌 (끝 알림 막대는 띄우지 않음)
pub(crate) async fn whole(sheets: Vec<Element>) -> Result<Value, JsValue> {
    if ON.with(|o| o.get()) { return Err(format!("{} 파일을 만드는 중입니다", nm()).into()); }
    NAME.with(|n| n.set("PDF"));
    ON.with(|o| o.set(true));
    let r = make(sheets, USES[0]).await;
    ON.with(|o| o.set(false));
    bar("", &[]);
    r
}
thread_local! { static PAPER: Cell<bool> = const { Cell::new(false) }; }
/// 단추: 범위(쪽 · 묶음 · 탭 · 전체)를 글자가 살아 있는 PDF로. paper = 만든 PDF를 바로 열어 종이로 인쇄하게
pub fn go(scope: &str, use_no: usize, kind: &'static str, paper: bool) {
    if ON.with(|o| o.get()) { toast(&format!("{} 파일을 만드는 중입니다", nm())); return; }
    let sheets = out::sheets_of(scope, with(|a| a.cur).unwrap_or(0));
    let ps: Vec<usize> = sheets.iter().filter_map(|s| data(s, "p").parse().ok()).collect();
    if ps.is_empty() { toast("내보낼 페이지가 없습니다"); return; }
    PAPER.with(|p| p.set(paper));
    let what = pas_core::range::as_pages(&ps);
    if !pg::server() { if kind == "PDF" { out::print_mode(&what); } else { toast("이 형식은 PAS 프로그램으로 연 화면에서만 만들 수 있습니다"); } return; }
    NAME.with(|n| n.set(kind));
    LAST.with(|l| *l.borrow_mut() = what);
    ON.with(|o| o.set(true));
    let u = USES.get(use_no).copied().unwrap_or(USES[0]);
    bar(&format!("{} 준비 중 — {}페이지", kind, ps.len()), &[]);
    spawn_local(async move {
        let r = make(sheets, u).await;
        ON.with(|o| o.set(false));
        match r {
            Ok(v) => done(&v),
            Err(e) => {
                let e = e.as_string().or_else(|| Reflect::get(&e, &"message".into()).ok().and_then(|m| m.as_string())).unwrap_or_else(|| "까닭을 알 수 없음".into());
                let _ = Reflect::set(&win(), &"__pdfDone".into(), &JsValue::from_str(&format!("오류: {}", e)));
                if e.contains("취소") { bar(&format!("{} 만들기를 취소했습니다", nm()), &[("닫기", "x")]); } else { bar(&format!("{} 파일을 만들지 못했습니다 — {}", nm(), e), if nm() == "PDF" { &[("브라우저로 종이에 인쇄", "old"), ("닫기", "x")] } else { &[("닫기", "x")] }); }
            }
        }
    });
}
fn done(v: &Value) {
    let _ = Reflect::set(&win(), &"__pdfDone".into(), &v.to_string().into());
    let mb = v["크기"].as_f64().unwrap_or(0.0) / 1_048_576.0;
    let k = nm();
    let mut t = format!("{} 파일을 저장했습니다 — {} ({}페이지 · {:.1}MB{})", k, sv(&v["보임"]), v["쪽수"], mb, v["파일수"].as_u64().filter(|n| *n > 1).map(|n| format!(" · 파일 {}개", n)).unwrap_or_default());
    for s in v["알림"].as_array().into_iter().flatten() { t += &format!("\n{}", sv(s)); }
    let chk: Vec<String> = v["확인필요"].as_array().into_iter().flatten().map(|x| format!("{}페이지 {}: {}", x["페이지"], sv(&x["이름"]), sv(&x["말"]))).collect();
    // 다른 곳이 있으면 저장됐다는 말보다 먼저
    if !chk.is_empty() { t = format!("확인이 필요합니다. 화면과 다르게 나온 곳: {}{}\n{}", chk.iter().take(4).cloned().collect::<Vec<_>>().join(" · "), if chk.len() > 4 { format!(" 외 {}곳", chk.len() - 4) } else { String::new() }, t); }
    else if k == "PDF" && v["비교함"].as_bool() != Some(true) { t += if v["검사함"].as_bool() == Some(true) { "\n페이지 수와 용지 크기를 확인했습니다. 화면과 견주지는 않았으니 한 번 열어 봐 주세요." } else { "\n화면과 같은지는 확인하지 못했습니다." }; }
    if PAPER.with(|p| p.replace(false)) && chk.is_empty() {
        t += &format!("\nPDF를 엽니다. 열린 창에서 인쇄(Ctrl+P)를 누르세요. 용지 방향은 {}입니다.", outwin::way({ let l = outwin::lay_now(); (l.w, l.h) }));
        let f = sv(&v["파일"]);
        spawn_local(async move { let _ = call("pdfOpen", &[f.into(), "file".into()]).await; });
    }
    bar(&t, &[("파일 열기", "file"), ("폴더 열기", "dir"), ("닫기", "x")]);
    if let Some(b) = q("#pdfBar") { cls(&b, "warn", !chk.is_empty()); b.set_attribute("data-file", &sv(&v["파일"])).ok(); }
}

async fn make(sheets: Vec<Element>, u: (&str, f64, f64)) -> Result<Value, JsValue> {
    let (w, h) = outwin::doc_mm();
    // 누른 그때의 설정으로 (만드는 동안 창을 바꿔도 그대로)
    let (set, plain) = if nm() == "PDF" { let mut s = outwin::setting(); s["해상도"] = json!(u.1); let p = pas_core::outlay::plain((w, h), &s); (s, p) } else { (Value::Null, true) };
    let name = doc_title();
    let parts = Array::new();
    parts.push(&head(&name, w, h).into());
    // 숨은 탭의 페이지도 그림 크기를 잴 수 있게 잠깐 펼침 (그림 내보내기와 같은 길)
    let body: Element = doc().body().ok_or("화면 준비 전")?.into();
    let small = u.1 > 0.0;
    if small { cls(&body, "xp", true); }
    let marks = with(|a| pdfx::plan(a, &sheets)).unwrap_or_default(); // v2.6.27 책갈피 · 링크
    let r = pages(&sheets, w, u, &parts, &marks, None).await;
    if small { cls(&body, "xp", false); }
    r?;
    parts.push(&TAIL.into());
    let prog = Closure::<dyn FnMut(String)>::new(|t: String| bar(&t, &[("취소", "stop")]));
    bar(&format!("{} 만드는 중", nm()), &[("취소", "stop")]);
    let r = call("pdfSave", &[name.into(), parts.into(), w.into(), h.into(), prog.as_ref().clone(), KINDS.iter().find(|k| k.1 == nm()).map(|k| k.0).unwrap_or("글자").into(), set.to_string().into(), plain.into()]).await?;
    serde_json::from_str(&r.as_string().unwrap_or_default()).map_err(|_| "본체의 답을 읽지 못했습니다".into())
}
const TAIL: &str = r#"</main></div><script>(async()=>{try{await document.fonts.ready}catch(e){}await Promise.all([...document.images].map(i=>i.decode().catch(()=>0)));window.__printReady=true;document.body.setAttribute('data-prt-ready','1')})()</script></body></html>"#;

fn attrs(e: &Element, skip: &[&str]) -> String {
    let l = e.get_attribute_names();
    l.iter().filter_map(|n| n.as_string()).filter(|n| !skip.contains(&n.as_str()) && !n.starts_with("on")).filter_map(|n| e.get_attribute(&n).map(|v| format!(r#" {}="{}""#, n, esc(&v)))).collect()
}
pub(crate) fn head(name: &str, w: f64, h: f64) -> String {
    let mut s = String::from("<!DOCTYPE html><html");
    if let Some(r) = doc().document_element() { s += &attrs(&r, &["class", "style"]); }
    s += &format!(r#"><head><meta charset="utf-8"><title>{}</title>"#, esc(name));
    for st in qa("style") { if st.id() != "prtPage" { s += &format!("<style>{}</style>\n", st.text_content().unwrap_or_default().replace("</style", "<\\/style")); } }
    s += &format!("<style>@page{{size:{w}mm {h}mm;margin:0}}\nbody.prt .sheet{{width:{w}mm!important;height:{h}mm!important}}</style></head>");
    s += &format!(r#"<body class="{}" data-tab="all""#, esc(&out::out_classes("prt")));
    if let Some(b) = doc().body() { s += &attrs(&b, &["class", "data-tab", "data-prt-ready"]); }
    s += "><div";
    if let Some(b) = q("#board") { s += &attrs(&b, &["style"]); }
    s += "><main";
    if let Some(p) = q("#pages") { s += &attrs(&p, &["style"]); }
    s + ">"
}
/// 복사한 페이지에서 편집 표시를 뺌 (미리보기도 같이 씀)
pub(crate) fn bare(clone: &Element) {
    for x in qa_in(clone, ".gridov, .swap, .rzh, .kill, .ghost, .blk.gone, .stamps, .gdr, .gdl, script") { x.remove(); }
    for x in qa_in(clone, "[contenteditable]") { x.remove_attribute("contenteditable").ok(); }
    for c in ["sel", "msel", "cur", "hsel", "psel", "over"] { cls(clone, c, false); for x in qa_in(clone, &format!(".{}", c)) { cls(&x, c, false); } }
    let _ = he(clone).style().remove_property("--z");
}
pub(crate) async fn pages(sheets: &[Element], wmm: f64, u: (&str, f64, f64), parts: &Array, marks: &pdfx::Marks, tidy: Option<&dyn Fn(&Element, &Element)>) -> Result<(), JsValue> {
    let n = sheets.len();
    let mut seen: HashMap<String, String> = HashMap::new(); // 같은 그림은 한 번만 읽음
    for (i, sh) in sheets.iter().enumerate() {
        if i % 5 == 0 { bar(&format!("{} 준비 중 — 페이지 {}/{}", nm(), i + 1, n), &[]); }
        lazy::some(std::slice::from_ref(sh));
        let clone: Element = sh.clone_node_with_deep(true)?.dyn_into()?;
        let mm_px = wmm / sh.get_bounding_client_rect().width().max(1.0);
        // 그림 짝은 무엇을 빼기 전에 맞춤
        for (s, d) in qa_in(sh, "img").iter().zip(qa_in(&clone, "img").iter()) {
            if d.closest(".gone").ok().flatten().is_some() { continue; }
            let Some(si) = s.dyn_ref::<HtmlImageElement>() else { continue };
            let src = vq::full_of(&si.src()).unwrap_or_else(|| si.src()); // 저품질 보기여도 원본으로
            if src.is_empty() { continue; }
            let url = if u.1 > 0.0 {
                let r = s.get_bounding_client_rect();
                let (mw, mh) = ((r.width() * mm_px).max(5.0), (r.height() * mm_px).max(5.0));
                let (mw, mh) = if turn::odd(s) { (mh, mw) } else { (mw, mh) };
                let o = HtmlImageElement::new()?;
                o.set_src(&src);
                if out::wait_img(&o).await.is_err() || o.natural_width() == 0 { data_url(&src, &mut seen).await? }
                else {
                    // 투명한 그림은 PNG 그대로 줄이고, 줄인 것이 더 크면 원본을 씀
                    let orig = data_url(&src, &mut seen).await?;
                    let png = !orig.starts_with("data:image/jpeg");
                    let small = out::img_data(&o, mw, mh, u.1, png, u.2)?;
                    if small.len() < orig.len() { small } else { orig }
                }
            } else { data_url(&src, &mut seen).await? };
            d.set_attribute("src", &url)?;
            d.remove_attribute("data-blob").ok();
            d.remove_attribute("loading").ok();
        }
        bare(&clone);
        pdfx::dress(&clone, data(sh, "p").parse().unwrap_or(usize::MAX), marks);
        if let Some(f) = tidy { f(sh, &clone); } // HTML로 내보내기: 검수 · 편집 흔적을 더 걷어냄
        let wrap = sh.closest(".pwrap").ok().flatten();
        parts.push(&format!("<div{}>{}</div>\n", wrap.map(|w| attrs(&w, &["style"])).unwrap_or_default(), clone.outer_html()).into());
    }
    Ok(())
}
async fn data_url(src: &str, seen: &mut HashMap<String, String>) -> Result<String, JsValue> {
    if src.starts_with("data:") { return Ok(src.to_string()); }
    if let Some(u) = seen.get(src) { return Ok(u.clone()); }
    let u = call("urlData", &[src.into()]).await?.as_string().filter(|u| u.starts_with("data:")).ok_or("그림을 읽지 못했습니다")?;
    seen.insert(src.to_string(), u.clone());
    Ok(u)
}
