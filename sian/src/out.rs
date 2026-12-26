//! 출력: 쪽을 PDF · PNG · JPG로 (해상도 dpi 고름)
//! 쪽 화면을 그대로 SVG(foreignObject)에 담아 캔버스에 그린 뒤, PNG/JPG는 그대로, PDF는 쪽마다 JPG를 넣은 PDF를 Rust로 만든다.
//! 그림은 출력 해상도에 맞춰 다시 그려 넣고(원본보다 크게는 안 함), 편집용 표시(손잡이 · 격자 · 이름표 · 빈칸 표시)는 고를 수 있다.
use super::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};
use std::rc::Rc;

const XP_CSS: &str = r#"
body.xpw{display:block!important;margin:0!important;padding:0!important;overflow:visible!important;background:#fff!important;color:#1B272B;font:14px/1.55 "Pretendard","Noto Sans KR","Malgun Gothic","Apple SD Gothic Neo",system-ui,sans-serif}
.xpw .sheet{transform:none!important;box-shadow:none!important;outline:none!important;margin:0!important}
.xpw .swap,.xpw .rzh,.xpw .kill,.xpw .gridov,.xpw .ghost{display:none!important}
.xpw .blk.edited::before{display:none!important}
.xpw .blk.sel{box-shadow:none!important}
.xpw .blk.empty-now,.xpw .blk.newblk.k-img:not(.hasimg):not(.hasdat),.xpw .blk.newblk.k-dwg:not(.hasimg):not(.hasdat){background:#fff}
.xpw .blk.newblk{border-style:solid}
.xpw.clean .blk .src,.xpw.clean .blk .slot-tag,.xpw.clean .ttlsrc,.xpw.clean .blk.chk::after,.xpw.clean .dnote{display:none!important}
.xpw.clean .blk .state{display:none!important}
.xpw .blk .cc{display:none!important}
.xpw .blk .tx:empty::before{content:none!important}
.xpw.clean .blk.st-have,.xpw.clean .blk.st-need{background:#F1F3F3;border:.25mm solid #DDE2E2}
.xpw.clean .blk.slot{outline:none}
.xpw.clean .hdA .ttl.slot-ttl{color:inherit}
.xpw .pv0{display:none!important}
.xpw .pv{color:inherit!important;background:none!important;outline:none!important}
"#;

pub(crate) fn selv(id: &str) -> String { q(id).and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| s.value()).unwrap_or_default() }
pub(crate) fn checked(id: &str) -> bool { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false) }

pub fn wire_out() {
    pdfout::wire();
    chk2::wire();
    outwin::wire();
    if let Some(b) = q("#outGo") {
        listen::<MouseEvent>(&b, "click", None, |_| {
            outwin::close();
            if let Some(k) = pdfout::kind_of(&selv("#oFmt")) { pdfout::go(&selv("#oScope"), selv("#oUse").parse().unwrap_or(0), k, false); return; }
            spawn_local(async { if let Err(e) = run().await { toast(&format!("출력하지 못했습니다: {}", e.as_string().unwrap_or_else(|| format!("{:?}", e)))); } });
        });
    }
}
/// 메뉴 「내보내기」의 한 줄: 형식을 고른 채 내보내기 창을 엶 (창 안은 모름 — 여는 단추와 형식 칸에 값만)
pub fn open_with(fmt: &str) {
    let Some(b) = q("#bOut") else { return };
    if q("#outPop.on").is_none() { he(&b).click(); }
    let Some(s) = q("#oFmt").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) else { return };
    s.set_value(fmt);
    keypg::fire(&s, "change"); // 창이 위에서 듣고 형식에 맞는 줄만 다시 보임
    let _ = s.focus();
}
pub(crate) fn px_note() {
    let dpi: f64 = selv("#oDpi").parse().unwrap_or(300.0);
    let (w, h) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"])) }).unwrap_or((297.0, 210.0));
    if let Some(n) = q("#oPx") { n.set_text_content(Some(&format!("{} × {} px", (w / 25.4 * dpi).round(), (h / 25.4 * dpi).round()))); }
}

pub(crate) async fn wait_img(im: &HtmlImageElement) -> Result<(), JsValue> {
    if im.complete() && im.natural_width() > 0 { return Ok(()); }
    let im2 = im.clone();
    let p = Promise::new(&mut |res, rej| {
        let r2 = res.clone();
        let ok = Closure::once_into_js(move || { let _ = r2.call0(&JsValue::NULL); });
        let bad = Closure::once_into_js(move || { let _ = rej.call1(&JsValue::NULL, &"그림을 그리지 못함".into()); });
        im2.set_onload(Some(ok.unchecked_ref()));
        im2.set_onerror(Some(bad.unchecked_ref()));
    });
    let r = JsFuture::from(p).await.map(|_| ());
    // 한 번만 부를 수 있는 함수라 떼어 둠 (화면의 그림이 주소를 바꾸면 다시 불려 오류가 남)
    im.set_onload(None); im.set_onerror(None);
    r
}
pub(crate) fn canvas(w: u32, h: u32) -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), JsValue> {
    let c: HtmlCanvasElement = doc().create_element("canvas")?.dyn_into()?;
    c.set_width(w); c.set_height(h);
    let ctx: CanvasRenderingContext2d = c.get_context("2d")?.ok_or("캔버스 없음")?.dyn_into()?;
    Ok((c, ctx))
}
/// v2.6.20 투명한 곳이 있는 그림인가 (작게 그려 보고 판단) — 있으면 흰 바탕을 깔지 않고 PNG로
fn see_through(src: &HtmlImageElement) -> bool {
    (|| -> Option<bool> {
        let (_c, ctx) = canvas(128, 128).ok()?;
        ctx.draw_image_with_html_image_element_and_dw_and_dh(src, 0.0, 0.0, 128.0, 128.0).ok()?;
        let d = ctx.get_image_data(0.0, 0.0, 128.0, 128.0).ok()?.data();
        Some(d.0.chunks(4).any(|p| p.get(3).map(|a| *a < 250).unwrap_or(false)))
    })().unwrap_or(false)
}
/// 그림 하나를 출력 크기에 맞춰 JPG data URL로 (원본보다 크게는 안 함)
pub(crate) fn img_data(src: &HtmlImageElement, mm_w: f64, mm_h: f64, dpi: f64, png: bool, qual: f64) -> Result<String, JsValue> {
    let (nw, nh) = (src.natural_width().max(1) as f64, src.natural_height().max(1) as f64);
    let want = (mm_w / 25.4 * dpi).max(mm_h / 25.4 * dpi * nw / nh).max(16.0);
    let s = (want / nw).min(1.0);
    let (w, h) = ((nw * s).round().max(1.0) as u32, (nh * s).round().max(1.0) as u32);
    let (c, ctx) = canvas(w, h)?;
    if !png { ctx.set_fill_style_str("#fff"); ctx.fill_rect(0.0, 0.0, w as f64, h as f64); }
    ctx.draw_image_with_html_image_element_and_dw_and_dh(src, 0.0, 0.0, w as f64, h as f64)?;
    c.to_data_url_with_type_and_encoder_options(if png { "image/png" } else { "image/jpeg" }, &JsValue::from_f64(qual))
}
/// 지금 화면 몸의 클래스에서 화면 전용(어두움 · 보기 품질 · 일하는 방식 …)을 뺀 것 + 덧붙일 것
pub(crate) fn out_classes(add: &str) -> String {
    let now = doc().body().map(|b| b.class_name()).unwrap_or_default();
    let keep = |c: &&str| !c.starts_with("m-") && !c.starts_with("q-") && !c.starts_with("out-") && !["dark", "lz", "xp", "prt", "sidehide", "stamping", "hand", "handon", "stamp-hide", "clean", "xpw", "skstill"].contains(c);
    now.split_whitespace().filter(keep).chain([add]).collect::<Vec<_>>().join(" ")
}
/// 고른 범위(쪽 · 묶음 · 탭 · 전체)의 페이지들 — 지운 묶음은 언제나 빠지고, 뺀 묶음은 「묶음」과 「뺀 묶음」 탭에서만
pub(crate) fn sheets_of(scope: &str, cur: usize) -> Vec<Element> {
    let live = |sel: &str| qa(sel).into_iter().filter(|s| s.closest(".pwrap").ok().flatten().map(|w| !has(&w, "bdel")).unwrap_or(true)).collect::<Vec<_>>();
    match scope {
        "쪽" => sheet_of(cur).into_iter().collect(),
        "묶음" => match bundle::of_page(cur) { Some(b) => b.pages.iter().filter_map(|p| sheet_of(*p)).collect(), None => sheet_of(cur).into_iter().collect() },
        "탭" => { let t = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or("all".into()); if t == "info" || t == "all" { live(".pwrap:not(.bout) .sheet[data-p]") } else if t == "out" { live(".pwrap.bout .sheet[data-p]") } else { live(&format!(".pwrap[data-b=\"{}\"] .sheet[data-p]", t)) } }
        "직접" => { let l = live(".pwrap:not(.bout) .sheet[data-p]"); pas_core::outlay::picks(&outwin::val("#oPages"), l.len()).unwrap_or_default().into_iter().map(|i| l[i].clone()).collect() }
        _ => live(".pwrap:not(.bout) .sheet[data-p]"),
    }
}
async fn render_sheet(sh: &Element, css_text: &str, wmm: f64, hmm: f64, dpi: f64, clean: bool) -> Result<HtmlCanvasElement, JsValue> {
    let (wp, hp) = ((wmm / 25.4 * dpi).round() as u32, (hmm / 25.4 * dpi).round() as u32);
    lazy::some(std::slice::from_ref(sh));
    let mm_per_px = wmm / sh.get_bounding_client_rect().width().max(1.0);
    let clone: Element = sh.clone_node_with_deep(true)?.dyn_into()?;
    // 그림 짝은 무엇을 빼기 전에 맞춤 — 뺀 칸(.gone) 안 그림을 먼저 지우면 순서가 밀려 그림이 서로 바뀌어 나왔음
    let src_imgs = qa_in(sh, "img");
    let dst_imgs = qa_in(&clone, "img");
    for x in qa_in(&clone, ".gridov, .swap, .rzh, .kill, .blk.gone, .stamps, .gdr, .gdl") { x.remove(); }
    cls(&clone, "cur", false);
    let _ = he(&clone).style().remove_property("--z");
    css(&clone, "transform", "none"); css(&clone, "margin", "0");
    // 그림: 원래 쪽의 그림(불러온 것)을 출력 해상도로 다시 그려 data URL로
    for (s, d) in src_imgs.iter().zip(dst_imgs.iter()) {
        if !clone.contains(Some(d.as_ref())) { continue; } // 뺀 칸 안 그림
        let Ok(mut si) = s.clone().dyn_into::<HtmlImageElement>() else { continue };
        // v2.6.13 화면이 중 · 저품질 보기여도 출력은 원본으로
        if let Some(full) = super::vq::full_of(&si.src()) { let o = HtmlImageElement::new()?; o.set_src(&full); let _ = wait_img(&o).await; si = o; }
        if si.natural_width() == 0 { let _ = wait_img(&si).await; }
        if si.natural_width() == 0 { d.remove(); continue; }
        let r = s.get_bounding_client_rect();
        let (mw, mh) = (r.width() * mm_per_px, r.height() * mm_per_px);
        let png = si.src().starts_with("data:image/png") || see_through(&si);
        let (mw, mh) = if super::turn::odd(s) { (mh, mw) } else { (mw, mh) }; // 돌린 그림은 돌리기 전 크기로
        let url = img_data(&si, mw.max(5.0), mh.max(5.0), dpi, png, 0.9)?;
        d.set_attribute("src", &url)?;
        d.remove_attribute("data-blob").ok();
    }
    // v2.6.20 화면과 같은 글줄: body.클래스 로 거는 규칙(단어 단위 줄바꿈 · 옛 쪽번호 숨김 …)이 그림에서도 걸리게 <body>로 감쌈
    let mut kl = out_classes("xpw");
    if clean { kl += " clean nolab0"; }
    if let Some(p) = q("#pages") { if has(&p, "nolab") { kl += " nolab"; } if has(&p, "nostate") && !clean { kl += " nostate"; } }
    let scale = wp as f64 / (wmm / 25.4 * 96.0);
    let ser = web_sys::XmlSerializer::new()?;
    let st = create("style", "");
    st.set_text_content(Some(&format!("{}\n{}", css_text, XP_CSS)));
    let xml = format!(r#"<body xmlns="http://www.w3.org/1999/xhtml" class="{}" data-tab="all" style="width:{}mm;height:{}mm;transform:scale({});transform-origin:0 0">{}{}</body>"#,
        esc(&kl), wmm, hmm, scale, ser.serialize_to_string(&st)?, ser.serialize_to_string(&clone)?);
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><foreignObject x="0" y="0" width="100%" height="100%">{}</foreignObject></svg>"#, wp, hp, xml);
    let url = format!("data:image/svg+xml;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&svg)));
    let im = HtmlImageElement::new()?;
    im.set_src(&url);
    wait_img(&im).await?;
    let (c, ctx) = canvas(wp, hp)?;
    ctx.set_fill_style_str("#fff");
    ctx.fill_rect(0.0, 0.0, wp as f64, hp as f64);
    ctx.draw_image_with_html_image_element_and_dw_and_dh(&im, 0.0, 0.0, wp as f64, hp as f64)?;
    Ok(c)
}
fn b64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> { match c { b'A'..=b'Z' => Some((c - b'A') as u32), b'a'..=b'z' => Some((c - b'a' + 26) as u32), b'0'..=b'9' => Some((c - b'0' + 52) as u32), b'+' => Some(62), b'/' => Some(63), _ => None } };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut n) = (0u32, 0);
    for &c in s.as_bytes() { if let Some(v) = val(c) { buf = (buf << 6) | v; n += 6; if n >= 8 { n -= 8; out.push((buf >> n) as u8 & 0xFF); } } }
    out
}
pub(crate) fn data_bytes(url: &str) -> Vec<u8> { b64_decode(url.split_once(',').map(|x| x.1).unwrap_or("")) }
/// 그림 PDF: 페이지마다 JPG 한 장을 lay의 자리에 (용지 = lay의 크기, 자리 밖은 잘라 냄)
pub fn pdf_from_jpegs(pages: &[(Vec<u8>, u32, u32)], lay: &pas_core::outlay::Lay) -> Vec<u8> {
    let pt = |mm: f64| mm / 25.4 * 72.0;
    let (sheets, n) = (pages.chunks(lay.at.len().max(1)).collect::<Vec<_>>(), pages.len());
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs: Vec<usize> = vec![];
    let mut obj = |out: &mut Vec<u8>, body: &[u8]| { offs.push(out.len()); out.extend_from_slice(format!("{} 0 obj\n", offs.len()).as_bytes()); out.extend_from_slice(body); out.extend_from_slice(b"\nendobj\n"); };
    // 1 목록 · 2 페이지들 · 3.. 용지와 내용 · 그 뒤 그림
    let img0 = 3 + sheets.len() * 2;
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(&mut out, format!("<< /Type /Pages /Kids [{}] /Count {} >>", (0..sheets.len()).map(|i| format!("{} 0 R", 3 + i * 2)).collect::<Vec<_>>().join(" "), sheets.len()).as_bytes());
    let mut at = 0;
    for (i, sh) in sheets.iter().enumerate() {
        let xo: String = (0..sh.len()).map(|j| format!("/Im{} {} 0 R ", j, img0 + at + j)).collect();
        at += sh.len();
        obj(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /XObject << {}>> >> /Contents {} 0 R >>", pt(lay.w), pt(lay.h), xo, 4 + i * 2).as_bytes());
        let mut c: String = sh.iter().enumerate().map(|(j, _)| { let r = lay.at[j]; format!("q {:.3} 0 0 {:.3} {:.3} {:.3} cm /Im{} Do Q\n", pt(r[2]), pt(r[3]), pt(r[0]), pt(lay.h - r[1] - r[3]), j) }).collect();
        if lay.marks { c += "0.25 w\n"; for l in lay.lines() { c += &format!("{:.3} {:.3} m {:.3} {:.3} l S\n", pt(l[0]), pt(lay.h - l[1]), pt(l[2]), pt(lay.h - l[3])); } }
        obj(&mut out, format!("<< /Length {} >>\nstream\n{}\nendstream", c.len(), c).as_bytes());
    }
    for (jpg, w, h) in pages.iter().take(n) {
        let mut b = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", w, h, jpg.len()).into_bytes();
        b.extend_from_slice(jpg);
        b.extend_from_slice(b"\nendstream");
        obj(&mut out, &b);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs { out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes()); }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", offs.len() + 1, xref).as_bytes());
    out
}
pub(crate) fn blob(bytes: &[u8], mime: &str) -> Result<web_sys::Blob, JsValue> {
    let arr = Array::new();
    arr.push(&js_sys::Uint8Array::from(bytes));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&arr, &bag)
}
async fn run() -> Result<(), JsValue> {
    let scope = selv("#oScope");
    let fmt = selv("#oFmt");
    let dpi: f64 = selv("#oDpi").parse().unwrap_or(300.0);
    let qual: f64 = selv("#oQ").parse::<f64>().unwrap_or(90.0) / 100.0;
    let clean = checked("#oClean");
    let (wmm, hmm, cur) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"]), a.cur) }).ok_or("시안 준비 전")?;
    let lay = pas_core::outlay::lay((wmm, hmm), &outwin::setting());
    let body = doc().body().unwrap();
    cls(&body, "xp", true); // 숨은 탭의 쪽도 잠깐 보이게 해서 그림 크기를 잼
    bundle::renumber();
    let sheets: Vec<Element> = sheets_of(&scope, cur);
    if sheets.is_empty() { cls(&body, "xp", false); return Err("내보낼 페이지가 없습니다".into()); }
    let mut css_text = String::new();
    for s in qa("style").into_iter().filter(|s| !theme::is_css(s)) { css_text += &s.text_content().unwrap_or_default(); css_text.push('\n'); }
    let names: Vec<String> = sheets.iter().map(|s| {
        let p: usize = data(s, "p").parse().unwrap_or(0);
        let nm = with(|a| sv(&a.plan["쪽"][p]["이름"])).unwrap_or_default();
        safe_name(&format!("{:02}_{}", p + 1, nm)).replace(' ', "")
    }).collect();
    let d = js_sys::Date::new_0();
    let stamp = format!("{}{:02}{:02}-{:02}{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds());
    let files = Array::new();
    let mut pdf_pages: Vec<(Vec<u8>, u32, u32)> = vec![];
    let total = sheets.len();
    let res: Result<(), JsValue> = async {
        for (i, sh) in sheets.iter().enumerate() {
            toast(&format!("내보내는 중 {}/{} · {}dpi", i + 1, total, dpi));
            let c = render_sheet(sh, &css_text, wmm, hmm, dpi, clean).await?;
            match fmt.as_str() {
                "png" => { let u = c.to_data_url_with_type("image/png")?; let o = js_sys::Object::new(); Reflect::set(&o, &"name".into(), &format!("{}.png", names[i]).into())?; Reflect::set(&o, &"blob".into(), &JsValue::from(blob(&data_bytes(&u), "image/png")?))?; files.push(&o); }
                "jpg" => { let u = c.to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(qual))?; let o = js_sys::Object::new(); Reflect::set(&o, &"name".into(), &format!("{}.jpg", names[i]).into())?; Reflect::set(&o, &"blob".into(), &JsValue::from(blob(&data_bytes(&u), "image/jpeg")?))?; files.push(&o); }
                _ => { let u = c.to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(qual))?; pdf_pages.push((data_bytes(&u), c.width(), c.height())); }
            }
        }
        Ok(())
    }.await;
    cls(&body, "xp", false);
    res?;
    if fmt == "pdf" {
        let bytes = pdf_from_jpegs(&pdf_pages, &lay);
        let o = js_sys::Object::new();
        Reflect::set(&o, &"name".into(), &format!("포트폴리오_{}_{}페이지_{}dpi.pdf", stamp, total, dpi).into())?;
        Reflect::set(&o, &"blob".into(), &JsValue::from(blob(&bytes, "application/pdf")?))?;
        files.push(&o);
    }
    // 같은 초에 두 번 내보내도 앞의 것을 덮지 않게
    thread_local! { static LAST: RefCell<(String, usize)> = const { RefCell::new((String::new(), 1)) }; }
    let n = LAST.with(|l| { let mut l = l.borrow_mut(); let n = if l.0 == stamp { l.1 + 1 } else { 1 }; *l = (stamp.clone(), n); n });
    let sub = if n > 1 { format!("출력_{}_{}", stamp, n) } else { format!("출력_{}", stamp) };
    let r = call("saveFiles", &[sub.clone().into(), files.clone().into()]).await?;
    let how = r.as_string().unwrap_or_default();
    toast(&match how.as_str() { "download" => format!("{} 파일 {}개를 내려받았습니다", fmt.to_uppercase(), files.length()), "" => "출력을 취소했습니다".into(), "blocked" => "자료소스에는 저장하지 않습니다".into(), w => format!("「{}\\{}」에 {} {}개 저장", w, sub, fmt.to_uppercase(), files.length()) });
    Reflect::set(&win(), &"__outDone".into(), &files.length().into()).ok();
    Ok(())
}

/// 인쇄용 PDF (글자 살아 있음) — 같은 시안을 새 창에 `#print=all|bundle:<이름>|page:<쪽>` 인쇄 모드로 열고,
/// 다 그려지면(window.__printReady) 그 창의 인쇄 창을 띄움. 인쇄 모드 화면은 시안틀의 #print 처리가 그림.
pub fn print_mode(what: &str) {
    let href = win().location().href().unwrap_or_default();
    let base = href.split('#').next().unwrap_or("").to_string();
    let url = format!("{}#print={}", base, String::from(js_sys::encode_uri_component(what)));
    Reflect::set(&win(), &"__printUrl".into(), &url.clone().into()).ok();
    let w = match win().open_with_url_and_target(&url, "_blank") { Ok(Some(w)) => w, _ => { toast("새 창이 막혔습니다 — 주소창 오른쪽에서 팝업을 허용하고 다시 눌러 주세요"); return; } };
    toast("새 창에서 인쇄 모드로 여는 중 — 다 그려지면 인쇄 창이 뜹니다");
    let n = Rc::new(RefCell::new(0u32));
    let id = Rc::new(RefCell::new(0i32));
    let (n2, id2) = (n.clone(), id.clone());
    let c = Closure::<dyn FnMut()>::new(move || {
        *n2.borrow_mut() += 1;
        let ready = Reflect::get(&w, &"__printReady".into()).ok().map(|v| v.is_truthy());
        let done = match ready {
            Some(true) => { if let Ok(f) = Reflect::get(&w, &"print".into()).and_then(|f| f.dyn_into::<Function>()) { let _ = f.call0(&w); } true }
            None => true, // 다른 창을 들여다볼 수 없음(파일 주소) — 그 창에서 Ctrl+P
            Some(false) => *n2.borrow() > 240,
        };
        if done { win().clear_interval_with_handle(*id2.borrow()); }
    });
    *id.borrow_mut() = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 500).unwrap_or(0);
    c.forget();
}
