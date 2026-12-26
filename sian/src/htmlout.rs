//! 파일 메뉴 「HTML로 내보내기」 — 고른 페이지를 웹 브라우저만 있으면 보이는 HTML 파일 하나로 (그림 · Pretendard가 안에 듦)
//! 넣지 않는 것: 검수 도장 · 작업 기록 · 메모 · 편집용 표시 · 숨긴 칸 · 용지 완전히 밖의 칸 · 스크립트 · 원본 파일 이름
//! 메뉴에서 부를 이름: `htmlout::open()` (메뉴표로는 「html」). 창 없이 바로: `htmlout::go(페이지들, 그림 0~2)`
use super::*;
use super::wpack as w;
use super::packw::{css_once, why};
use std::cell::Cell;

thread_local! { static BUSY: Cell<bool> = const { Cell::new(false) }; }
/// 화면에만 있는 것 (인쇄에서 가려지는 것은 가리지 않고 빼 버림)
const OFF: &str = ".src,.slot-tag,.ttlsrc,.state,.dnote,.cc,.lkic,.chkb,.rawh,.pgops,.pcap,.pv0,.part.poff,.osb,.lhd,.shpov,.leadghost,.ftmark,.cxz,.aibox,.aisay,.drawghost,.stghost,.stamps,.gridov,.swap,.rzh,.kill,.ghost,.blk.gone,.gdr,.gdl,.pdfh,script,noscript,input,button,textarea,select";

fn hit(a: &web_sys::DomRect, s: &web_sys::DomRect) -> bool { a.right() > s.left() + 0.5 && a.left() < s.right() - 0.5 && a.bottom() > s.top() + 0.5 && a.top() < s.bottom() - 0.5 }
/// 용지와 하나도 안 겹침 (칸 밖으로 뻗은 도형 · 글까지 봄)
fn outside(b: &Element, s: &web_sys::DomRect) -> bool {
    let r = b.get_bounding_client_rect();
    if r.width() <= 0.0 && r.height() <= 0.0 || hit(&r, s) { return false; }
    !qa_in(b, "img,.tx,.ptx,td,svg *").iter().any(|x| { let r = x.get_bounding_client_rect(); (r.width() > 0.0 || r.height() > 0.0) && hit(&r, s) })
}
fn uncomment(n: &web_sys::Node) {
    let l = n.child_nodes();
    for i in (0..l.length()).rev() { if let Some(c) = l.item(i) { if c.node_type() == 8 { n.remove_child(&c).ok(); } else { uncomment(&c); } } }
}
/// 스타일이 쓰는 data- 이름만 남김
fn plain(e: &Element, keep: &[String]) {
    for n in e.get_attribute_names().iter().filter_map(|n| n.as_string()) {
        if n.starts_with("on") || ["title", "tabindex", "draggable", "spellcheck", "aria-label", "contenteditable", "loading"].contains(&n.as_str()) || (n.starts_with("data-") && !keep.contains(&n)) { e.remove_attribute(&n).ok(); }
    }
    if e.tag_name() == "IMG" { e.set_attribute("alt", "").ok(); }
}
fn tidy(sh: &Element, clone: &Element, keep: &[String]) {
    let s = sh.get_bounding_client_rect();
    let drop: Vec<String> = with(|a| qa_in(sh, ".blk[data-k]").iter().filter(|b| lyr::is_off(&v269::sty(a, &data(b, "k"))) || outside(b, &s)).map(|b| data(b, "k")).collect()).unwrap_or_default();
    for b in qa_in(clone, ".blk[data-k]") { if drop.contains(&data(&b, "k")) { b.remove(); } }
    for x in qa_in(clone, OFF) { x.remove(); }
    uncomment(clone);
    plain(clone, keep);
    for x in qa_in(clone, "*") { plain(&x, keep); }
}
/// 스타일 글에서 설명(/* */)을 뺌 — 그림 주소(data:) 안은 건드리지 않음
fn lean(css: &str) -> String {
    let mut o = String::with_capacity(css.len());
    let mut r = css;
    while let Some(i) = r.find("/*") { o.push_str(&r[..i]); match r[i + 2..].find("*/") { Some(j) => r = &r[i + 2 + j + 2..], None => { r = ""; } } }
    o + r
}
fn data_names(css: &str) -> Vec<String> {
    let mut v: Vec<String> = css.split("[data-").skip(1).map(|x| format!("data-{}", x.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>())).collect();
    v.sort(); v.dedup(); v
}

/// 페이지들(0부터) → HTML 한 글
pub async fn make(ps: &[usize], pics: usize, say: &dyn Fn(usize, usize)) -> Result<Array, String> {
    let sheets: Vec<Element> = ps.iter().filter_map(|p| sheet_of(*p)).collect();
    if sheets.is_empty() { return Err(w::H_NONE.into()); }
    let (wd, ht) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"])) }).unwrap_or((297.0, 210.0));
    let (wd, ht) = (if wd > 0.0 { wd } else { 297.0 }, if ht > 0.0 { ht } else { 210.0 });
    let body: Element = doc().body().ok_or("화면 준비 전")?.into();
    let head = lean(&pdfout::head(&pdfout::doc_title(), wd, ht));
    let keep = data_names(&head);
    // 폭에 맞춰 보이고(휴대폰도. 큰 용지는 0.25배보다 더 줄여야 다 들어옴), 바깥에서 아무것도 불러오지 않음
    let px = (wd / 25.4 * 96.0).ceil() + 32.0;
    let meta = format!(r#"<head><meta charset="utf-8"><meta name="viewport" content="width={}, minimum-scale=0.1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; font-src data:; style-src 'unsafe-inline'">"#, px);
    let view = "<style>@media screen{html,body.prt{height:auto!important;overflow:auto!important}body.prt{background:#E7EAEA!important;padding:16px 0!important;box-sizing:border-box}body.prt .pwrap{width:max-content!important;margin:0 auto 16px!important}body.prt .sheet{box-shadow:0 2px 14px rgba(0,0,0,.18)!important}}</style></head>";
    let head = head.replacen(r#"<head><meta charset="utf-8">"#, &meta, 1).replacen("</head>", view, 1);
    let parts = Array::new();
    parts.push(&head.into());
    let u = pdfout::USES[pics.min(2)];
    cls(&body, "xp", true); // 숨은 탭의 페이지도 크기를 잴 수 있게 잠깐 펼침
    let marks = with(|a| pdfx::plan(a, &sheets)).unwrap_or_default();
    let f = |a: &Element, b: &Element| tidy(a, b, &keep);
    let mut r = Ok(());
    for (i, s) in sheets.iter().enumerate() {
        say(i + 1, sheets.len());
        packw::nap(0).await;
        r = pdfout::pages(std::slice::from_ref(s), wd, u, &parts, &marks, Some(&f)).await;
        if r.is_err() { break; }
    }
    cls(&body, "xp", false);
    pdfout::hush();
    r.map_err(why)?;
    parts.push(&"</main></div></body></html>".into());
    // 페이지에는 그림 주소만 있음 → 파일 하나로 보이도록 그림을 글 안에 넣음 (본체 주소와 원본 이름도 함께 사라짐)
    let far = parts.iter().filter_map(|p| p.as_string()).any(|p| [r#" src="http"#, r#" src="blob:"#].iter().any(|k| p.contains(k)));
    if !far { return Ok(parts); }
    call("embed", &[parts.into()]).await.map_err(why)?.dyn_into::<Array>().map_err(why)
}
/// 만들어 저장. 돌려줌 = (파일 이름, 저장한 폴더 이름 — 빈 글이면 내려받기)
pub async fn go(ps: &[usize], pics: usize, say: &dyn Fn(usize, usize)) -> Result<(String, String), String> {
    let parts = make(ps, pics, say).await?;
    let name = format!("{}_{}.html", save::doc_name(&pdfout::doc_title()).rsplit_once('_').map(|x| x.0.to_string()).unwrap_or_else(|| "포트폴리오".into()), save::stamp_s());
    let bag = web_sys::BlobPropertyBag::new(); bag.set_type("text/html");
    let b = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag).map_err(why)?;
    let (arr, o) = (Array::new(), js_sys::Object::new());
    Reflect::set(&o, &"name".into(), &name.as_str().into()).ok(); Reflect::set(&o, &"blob".into(), &b).ok(); arr.push(&o);
    match call("saveFiles", &["".into(), arr.into()]).await.map_err(why)?.as_string().unwrap_or_default().as_str() {
        "blocked" => Err("자료소스에는 저장하지 않습니다. 다른 폴더를 골라 주세요".into()),
        "download" => Ok((name, String::new())),
        d => Ok((name, d.to_string())),
    }
}
/// 파일에 넣지 못하는 글꼴 (Pretendard 말고 쓰는 것)
fn other_fonts(ps: &[usize]) -> Vec<String> {
    let mut v: Vec<String> = ps.iter().filter_map(|p| sheet_of(*p)).flat_map(|s| qa_in(&s, ".blk:not(.gone) .tx, .blk:not(.gone) .tx *, .blk:not(.gone) .ptx, .blk:not(.gone) .ptx *, .blk:not(.gone) td, .blk:not(.gone) text, .hdA *"))
        .filter(|e| !e.text_content().unwrap_or_default().trim().is_empty()).filter_map(|e| win().get_computed_style(&e).ok().flatten().and_then(|c| c.get_property_value("font-family").ok()))
        .map(|f| f.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string())
        .filter(|f| !f.is_empty() && f != "Pretendard" && !["sans-serif", "serif", "monospace", "system-ui"].contains(&f.as_str())).collect();
    v.sort(); v.dedup(); v
}

// ───────────────────────── 창 ─────────────────────────
fn val(id: &str) -> String { q(id).map(|e| e.dyn_ref::<HtmlInputElement>().map(|i| i.value()).unwrap_or_else(|| out::selv(id))).unwrap_or_default() }
fn note(t: &str, bad: bool) { if let Some(e) = q("#hxMsg") { e.set_text_content(Some(t)); cls(&e, "bad", bad); } }
fn hide() { if BUSY.with(|b| b.get()) { return; } if let Some(d) = q("#hxDlg") { cls(&d, "on", false); } cline::focus(); }
fn dlg() -> Option<Element> {
    if let Some(d) = q("#hxDlg") { return Some(d); }
    css_once();
    let d = create("div", "bld"); d.set_id("hxDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| { if let Some(b) = closest(&e.target(), "[data-hx]") { if data(&b, "hx") == "go" { start(); } else { hide(); } } });
    listen::<web_sys::Event>(&d, "change", None, |_| range());
    listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.key() == "Enter" && closest(&e.target(), "#hxNo").is_some() { e.prevent_default(); start(); } });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#hxDlg.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); hide(); } });
    Some(d)
}
fn range() { let on = val("#hxScope") == "골라"; if let Some(e) = q("#hxNo") { css(&e, "display", if on { "" } else { "none" }); } }
pub fn open() {
    if BUSY.with(|b| b.get()) { return; }
    let Some(d) = dlg() else { return };
    let opt = |l: Vec<(String, &str)>| l.iter().map(|(v, n)| format!(r#"<option value="{}">{}</option>"#, v, n)).collect::<String>();
    d.set_inner_html(&format!(r#"<div class="bwin pkw" role="dialog" aria-label="{t}"><div class="bh"><b>{t}</b></div><p>{}</p><div class="pkr"><label for="hxScope">페이지</label><span><select id="hxScope">{}</select> <input id="hxNo" type="text" placeholder="{}" aria-label="페이지 번호" autocomplete="off"></span><label for="hxPic">{}</label><span><select id="hxPic">{}</select></span></div><div class="pkn"><p>{}</p></div><p id="hxMsg" role="status"></p><div class="pkb"><button type="button" class="sm" data-hx="x">{}</button><button type="button" class="sm pri" data-hx="go">{}</button></div></div>"#,
        w::H_LEAD, opt(w::H_SCOPE.iter().map(|x| (x.0.to_string(), x.1)).collect()), w::H_RANGE, w::H_PICS, opt(w::H_USES.iter().enumerate().map(|(i, n)| (i.to_string(), *n)).collect()), w::H_NOTE, w::CLOSE, w::H_GO, t = w::H_TITLE));
    if let Some(s) = q("#hxPic").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { s.set_value("1"); }
    range();
    cls(&d, "on", true);
    if let Some(s) = q("#hxScope") { let _ = he(&s).focus(); }
}
fn start() {
    if BUSY.with(|b| b.get()) { return; }
    let scope = val("#hxScope");
    let ps: Vec<usize> = if scope == "골라" {
        let t: String = val("#hxNo").chars().filter(|c| !c.is_whitespace()).map(|c| if c == '~' { '-' } else { c }).collect();
        let r = with(|a| pas_core::range::pages(&a.plan, &info::set_now(), &format!("page:{}", t)));
        match r { Some(Ok(l)) if !t.is_empty() => l, _ => { note(w::H_BAD, true); return; } }
    } else { out::sheets_of(&scope, with(|a| a.cur).unwrap_or(0)).iter().filter_map(|s| data(s, "p").parse().ok()).collect() };
    if ps.is_empty() { note(w::H_NONE, true); return; }
    let pics = val("#hxPic").parse().unwrap_or(1);
    BUSY.with(|b| b.set(true));
    if let Some(b) = q("#hxDlg [data-hx=go]") { b.set_attribute("disabled", "").ok(); }
    spawn_local(async move {
        let r = go(&ps, pics, &|i, n| note(&w::h_at(i, n), false)).await;
        BUSY.with(|b| b.set(false));
        if let Some(b) = q("#hxDlg [data-hx=go]") { b.remove_attribute("disabled").ok(); }
        let _ = Reflect::set(&win(), &"__htmlDone".into(), &match &r { Ok(x) => x.0.clone(), Err(e) => format!("오류: {}", e) }.into());
        match r {
            Ok((name, dir)) => { let f = other_fonts(&ps); note(&format!("{}{}", w::h_done(&name, &dir), if f.is_empty() { String::new() } else { format!("\n{}", w::h_fonts(&f)) }), false); }
            Err(e) => note(&e, true),
        }
    });
}
