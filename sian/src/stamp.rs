//! v2.6.13 검수 도장 — 쪽 위에 도장을 찍고 메모를 달아 AI에게 「여기를 봐 달라」고 보냄 (작가 결정 12-21)
//! 작가의 말: 「저장 문서 안에 담아줘. 단 출력할때는 보이지 않게 해주고, ai 검수가 완료되고 내가 검수내용을 적용하면 화면에서 도장을 지워주는 식으로」
//! - 위 도구줄 「도장」 → 쪽을 누르면 점 도장 · 끌면 네모 도장 → 메모 풍선
//! - 도장은 칸에 붙여 저장(칸 안 비율) — 칸을 옮기거나 크기를 바꿔도 같은 자리. 칸 밖이면 쪽 위 mm
//! - 저장 자리: 편집.도장 (St.stamp) · 출력 · 내보내기 · 인쇄 창에는 안 나옴
//! - AI는 pas 「list_stamps」로 읽고, 고친 제안에 「도장.지움」을 함께 넣음 → 작가님이 제안을 받으면 도장이 사라짐
use super::*;
use super::words as w;

thread_local! {
    static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DRAG: RefCell<Option<(usize, f64, f64, Element)>> = const { RefCell::new(None) };
    /// v2.6.19 끌어 옮기는 도장: 번호 · 누른 자리 · 도장의 화면 자리 · 따라다니는 그림자
    static MOVE: RefCell<Option<Mv>> = const { RefCell::new(None) };
    static OPEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
struct Mv { no: u64, x: f64, y: f64, r: [f64; 4], el: Element, ghost: Option<Element> }
const CHIPS: [&str; 5] = ["그림으로 된 표를 읽어 SVG 표로 만들어 줘", "글을 다듬어 줘", "색을 프리셋에 맞춰 줘", "자리 · 크기를 맞춰 줘", "이건 왜 이래? (답만)"];

fn pan(a: &App) -> (f64, f64) { let p = a.pan_eff(); (fv(&p["w"]).max(1.0), fv(&p["h"]).max(1.0)) }
/// 도장의 쪽 위 자리(mm) — core stamp::page_rect 와 같은 식
fn page_rect(a: &App, s: &Value) -> Option<[f64; 4]> {
    let r: Vec<f64> = s["자리"].as_array()?.iter().filter_map(|x| x.as_f64()).collect();
    if r.len() != 4 { return None; }
    let k = sv(&s["칸"]);
    if k.is_empty() { return Some([r[0], r[1], r[2], r[3]]); }
    if !a.live(&k) { return None; }
    let b = super::v269::rect(a, &k);
    Some([b[0] + r[0] * b[2], b[1] + r[1] * b[3], r[2] * b[2], r[3] * b[3]])
}
fn page_of(a: &App, s: &Value) -> usize { let k = sv(&s["칸"]); if !k.is_empty() && a.live(&k) { a.page_of(&k) } else { s["쪽"].as_u64().unwrap_or(0) as usize } }

/// 그리기 (render_all 끝에서)
pub fn draw(a: &App) {
    let (pw, ph) = pan(a);
    // 도장은 가벼우니 먼 페이지의 것도 바로 맞춤 (받은 뒤 지워진 도장이 남아 보이지 않게). 화면이 넘어와 채우는 중에는 그 페이지만
    for sh in if lazy::filling() { lazy::passed() } else { qa("#pages .sheet[data-p]") } {
        let p: usize = data(&sh, "p").parse().unwrap_or(usize::MAX);
        if !lazy::pass_sheet(&sh) && !a.s.stamp.iter().any(|s| page_of(a, s) == p) && sh.query_selector(":scope > .stamps").ok().flatten().is_none() { continue; }
        let layer = match sh.query_selector(":scope > .stamps").ok().flatten() { Some(l) => l, None => { let l = create("div", "stamps"); sh.append_child(&l).ok(); l } };
        let mut h = String::new();
        for s in a.s.stamp.iter().filter(|s| page_of(a, s) == p) {
            let Some(r) = page_rect(a, s) else { continue };
            let pt = r[2] < 0.5 || r[3] < 0.5;
            let tip = format!("{}번 도장 — {}{}", s["번호"], sv(&s["메모"]), if s["답"].is_null() { String::new() } else { format!("\nAI 답: {}", sv(&s["답"])) });
            h += &format!(r#"<div class="stp{}{}" data-no="{}" title="{}" style="left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%"><b class="stpn">{}</b>{}</div>"#,
                if pt { " pt" } else { "" }, if s["답"].is_null() { "" } else { " ans" }, s["번호"], esc(&tip),
                r[0] / pw * 100.0, r[1] / ph * 100.0, r[2] / pw * 100.0, r[3] / ph * 100.0, s["번호"], match pics(s).len() { 0 => String::new(), n => format!(r#"<i class="stpc" title="{}">{}</i>"#, w::ST_PIC_N, n) });
        }
        if layer.inner_html() != h { layer.set_inner_html(&h); }
    }
    let n = a.s.stamp.len();
    if let Some(b) = q("#bStamp") { b.set_attribute("data-n", &n.to_string()).ok(); cls(&b, "has", n > 0); }
    if ON.with(|o| o.get()) { bar(a); }
}
/// 도장에 붙인 그림 파일 이름들
pub fn pics(s: &Value) -> Vec<String> { s["그림"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default() }
fn redraw() { with(|a| draw(a)); }

fn set_on(on: bool) {
    ON.with(|o| o.set(on));
    if let Some(b) = doc().body() { cls(&b, "stamping", on); }
    if let Some(b) = q("#bStamp") { cls(&b, "on", on); }
    if !on { if let Some(b) = q("#stampBar") { cls(&b, "on", false); } close_pop(); }
    else { with(|a| bar(a)); toast("도장 찍기: 페이지를 누르면 점 도장, 끌면 네모 도장, 찍은 도장을 끌면 옮기기 — 메모를 적어 두면 AI가 「도장 목록」으로 봅니다 (Esc = 끝)"); }
}
pub fn toggle() { set_on(!ON.with(|o| o.get())); }

/// 아래 띠: 도장 수 · 목록 · 보이기/숨기기 · 끝
pub fn bar(a: &App) {
    let b = q("#stampBar").unwrap_or_else(|| { let b = create("div", ""); b.set_id("stampBar"); doc().body().unwrap().append_child(&b).ok(); b });
    let hide = doc().body().map(|b| has(&b, "stamp-hide")).unwrap_or(false);
    let mut li = String::new();
    for s in &a.s.stamp {
        let k = sv(&s["칸"]);
        let where_ = if k.is_empty() { String::new() } else { format!(" · {}", esc(&super::chk::name_of(a, &k))) };
        li += &format!(r#"<li data-no="{}"><b>{}</b> {}페이지{} — {}{}</li>"#, s["번호"], s["번호"], page_of(a, s) + 1, where_, esc(&sv(&s["메모"]).chars().take(40).collect::<String>()), if s["답"].is_null() { "" } else { r#" <i>AI 답</i>"# });
    }
    if li.is_empty() { li = r#"<li class="mut">아직 도장이 없습니다 — 페이지를 눌러 찍어 보세요</li>"#.into(); }
    b.set_inner_html(&format!(r#"<span class="sbt">검수 도장 {}개</span><details class="sbl"><summary>목록</summary><ul>{}</ul></details><button type="button" data-sb="hist" title="처리한 도장과 AI 답 기록">지난 도장</button><button type="button" data-sb="eye">{}</button><button type="button" data-sb="all" title="{}"{}>{}</button><button type="button" data-sb="end" class="pri">끝</button>"#,
        a.s.stamp.len(), li, if hide { "도장 보이기" } else { "도장 숨기기" }, w::ST_ALL_TIP, if a.s.stamp.is_empty() { " disabled" } else { "" }, w::ST_ALL));
    cls(&b, "on", true);
}

fn close_pop() { OPEN.with(|o| o.set(0)); if let Some(p) = q("#stampPop") { cls(&p, "on", false); } }
fn open_pop(no: u64) {
    let Some((s, lab, pg)) = with(|a| a.s.stamp.iter().find(|s| s["번호"].as_u64() == Some(no)).cloned().map(|s| { let k = sv(&s["칸"]); (s.clone(), if k.is_empty() { String::new() } else { super::chk::name_of(a, &k) }, page_of(a, &s)) })).flatten() else { return };
    let p = q("#stampPop").unwrap_or_else(|| { let p = create("div", ""); p.set_id("stampPop"); doc().body().unwrap().append_child(&p).ok(); p });
    let chips: String = CHIPS.iter().map(|c| format!(r#"<button type="button" class="chip" data-chip="{}">{}</button>"#, esc(c), esc(c))).collect();
    let ans = if s["답"].is_null() { String::new() } else { format!(r#"<div class="sans"><b>AI 답</b> {}</div>"#, esc(&sv(&s["답"]))) };
    p.set_inner_html(&format!(r#"<div class="sph"><b class="stpn">{}</b> {}페이지{}<button type="button" class="x" data-sp="close" title="닫기 (Esc)">×</button></div><textarea id="stampMemo" rows="4" placeholder="AI에게 할 말 — 예) 이 부분은 그림으로 올렸는데 내용을 읽어 SVG 표로 만들어 줘">{}</textarea><div id="stampPics"></div><div class="chips">{}</div>{}<div class="spb"><button type="button" data-sp="del" class="dang">도장 지우기</button><button type="button" data-sp="save" class="pri">메모 저장</button></div><div class="spb"><button type="button" data-sp="all" class="dang" title="{}">{}</button></div><div class="mut">AI 앱에 「도장 봐 줘」라고 하면 도장 목록을 읽어 고친 것을 「AI 제안」으로 보냅니다. 제안을 받으면 이 도장은 사라집니다.</div>"#,
        no, pg + 1, if lab.is_empty() { String::new() } else { format!(" · {}", esc(&lab)) }, esc(&sv(&s["메모"])), chips, ans, w::ST_ALL_TIP, w::ST_ALL));
    // 도장 곁에
    let (mut x, mut y) = (win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0) / 2.0 - 140.0, 120.0);
    if let Some(e) = q(&format!(".stp[data-no=\"{}\"]", no)) { let r = e.get_bounding_client_rect(); x = r.right() + 12.0; y = r.top() - 10.0; }
    let vw = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0);
    let vh = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
    if x + 300.0 > vw { x = (x - 330.0).max(8.0); }
    y = y.clamp(8.0, (vh - 330.0).max(8.0));
    css(&p, "left", &format!("{}px", x)); css(&p, "top", &format!("{}px", y));
    super::look::hide_tip();
    draw_pics(no);
    cls(&p, "on", true);
    keep_in(&p);
    OPEN.with(|o| o.set(no));
    if let Some(t) = q("#stampMemo").and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) { let _ = t.focus(); let n = t.value().len() as u32; let _ = t.set_selection_range(n, n); }
}
fn memo_now() -> String { q("#stampMemo").and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()).map(|t| t.value()).unwrap_or_default() }

/// 도장 바꾸기 공통 (되돌리기 · 저장 · 기록)
fn change(cmd: Value, f: impl FnOnce(&mut Vec<Value>)) {
    let how = if sv(&cmd["명령"]) == "도장.지움" { with(|a| hist::watch(a)).flatten() } else { None };
    with(|a| { info::rec_snap(a); f(&mut a.s.stamp); a.save(); draw(a); });
    if let Some(w0) = how { hist::gone(w0, "직접 지움", "", "", &[]); }
    log::push(cmd);
}

/// 전체 도장 지우기 — 몇 개이고 답이 안 달린 것이 있는지 보이고 한 번 물음 (작가 12-26)
fn clear_all() {
    let (n, ans) = with(|a| (a.s.stamp.len(), a.s.stamp.iter().filter(|s| !s["답"].is_null()).count())).unwrap_or((0, 0));
    if n == 0 { return; }
    ui::confirm(&w::st_all_t(n), &w::st_all_b(n, ans), w::ST_ALL_OK, true, || {
        let n = with(|a| a.s.stamp.len()).unwrap_or(0);
        if n > 0 { change(json!({"명령": "도장.지움", "번호": "모두"}), |l| l.clear()); close_pop(); toast(&w::st_all_done(n)); }
    });
}

/// 쪽 위 자리(mm)에 놓기 — 가운데를 품은 가장 작은 칸에 붙이고, 칸 밖이면 쪽 위 mm로
fn anchor(a: &App, s: &mut Value, p: usize, m: [f64; 4]) {
    let [mx, my, mw, mh] = m;
    let (cx, cy) = (mx + mw / 2.0, my + mh / 2.0);
    let mut best: Option<(String, [f64; 4])> = None;
    for k in a.s.geo.keys().chain(a.s.add.keys()) {
        if !a.live(k) || a.page_of(k) != p { continue; }
        if blk(k).map(|e| has(&e, "gone")).unwrap_or(false) { continue; }
        let b = super::v269::rect(a, k);
        if cx >= b[0] && cx <= b[0] + b[2] && cy >= b[1] && cy <= b[1] + b[3] && best.as_ref().map(|(_, o)| b[2] * b[3] < o[2] * o[3]).unwrap_or(true) { best = Some((k.clone(), b)); }
    }
    s["쪽"] = json!(p);
    if let Some(o) = s.as_object_mut() { o.shift_remove("칸"); }
    match best {
        Some((k, b)) => {
            let fr = |v: f64, o: f64, l: f64| ((v - o) / l.max(0.01)).clamp(0.0, 1.0);
            let (fx, fy) = (fr(mx, b[0], b[2]), fr(my, b[1], b[3]));
            s["칸"] = json!(k);
            s["자리"] = json!([fx, fy, (mw / b[2].max(0.01)).min(1.0 - fx), (mh / b[3].max(0.01)).min(1.0 - fy)]);
        }
        None => { s["자리"] = json!([mx, my, mw, mh]); }
    }
}
// ───────────────────────── v2.6.19 도장 옮기기 ─────────────────────────
fn mv_end() -> Option<Mv> {
    let m = MOVE.with(|m| m.borrow_mut().take())?;
    if let Some(g) = &m.ghost { g.remove(); }
    cls(&m.el, "moving", false);
    Some(m)
}
fn mv_move(e: &web_sys::PointerEvent) -> bool {
    MOVE.with(|m| {
        let mut m = m.borrow_mut();
        let Some(m) = m.as_mut() else { return false };
        let (dx, dy) = (e.client_x() as f64 - m.x, e.client_y() as f64 - m.y);
        if m.ghost.is_none() {
            if dx.hypot(dy) < 5.0 { return true; }
            let pt = has(&m.el, "pt");
            let g = create("div", if pt { "stghost pt" } else { "stghost" });
            g.set_inner_html(&format!("<b>{}</b>", m.no));
            css(&g, "width", &format!("{}px", m.r[2])); css(&g, "height", &format!("{}px", m.r[3]));
            doc().body().unwrap().append_child(&g).ok();
            cls(&m.el, "moving", true);
            super::look::hide_tip();
            m.ghost = Some(g);
            close_pop();
        }
        if let Some(g) = &m.ghost { css(g, "left", &format!("{}px", m.r[0] + dx)); css(g, "top", &format!("{}px", m.r[1] + dy)); }
        true
    })
}
fn mv_drop(e: &web_sys::PointerEvent) -> bool {
    let Some(m) = mv_end() else { return false };
    if m.ghost.is_none() { open_pop(m.no); return true; }
    let (dx, dy) = (e.client_x() as f64 - m.x, e.client_y() as f64 - m.y);
    let sh = doc().element_from_point(e.client_x() as f32, e.client_y() as f32).and_then(|x| x.closest(".sheet[data-p]").ok().flatten());
    let Some(sh) = sh else { toast(w::ST_MOVE_OUT); return true };
    let r = sh.get_bounding_client_rect();
    if r.width() <= 0.0 { return true; }
    let p: usize = data(&sh, "p").parse().unwrap_or(0);
    let Some(c) = with(|a| {
        let i = a.s.stamp.iter().position(|s| s["번호"].as_u64() == Some(m.no))?;
        let old = page_rect(a, &a.s.stamp[i])?;
        let (pw, ph) = pan(a);
        let (mw, mh) = (old[2].min(pw), old[3].min(ph));
        let x = ((m.r[0] + dx - r.left()) * pw / r.width()).clamp(0.0, pw - mw);
        let y = ((m.r[1] + dy - r.top()) * ph / r.height()).clamp(0.0, ph - mh);
        let mut s = a.s.stamp[i].clone();
        anchor(a, &mut s, p, [x, y, mw, mh]);
        info::rec_snap(a);
        a.s.stamp[i] = s.clone();
        a.save(); draw(a);
        let mut c = json!({"명령": "도장.옮기기", "번호": m.no, "쪽": p, "자리": s["자리"]});
        if !s["칸"].is_null() { c["칸"] = s["칸"].clone(); }
        Some(c)
    }).flatten() else { return true };
    log::push(c);
    toast(&w::st_moved(m.no, p + 1));
    true
}
// ───────────────────────── v2.6.19 도장에 그림 붙이기 ─────────────────────────
/// 문서 폴더의 도장 그림 → 화면 주소 (한 번 읽은 것은 다시 읽지 않음)
pub async fn pic_src(f: &str) -> Option<String> {
    thread_local! { static SRC: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) }; }
    if let Some(u) = SRC.with(|s| s.borrow().get(f).cloned()) { return Some(u); }
    let v = call("readFile", &[format!("{}/{}", pas_core::stamp::PIC_DIR, f).into(), false.into()]).await.ok()?;
    let b: web_sys::Blob = v.dyn_into().ok()?;
    let u = web_sys::Url::create_object_url_with_blob(&b).ok()?;
    SRC.with(|s| s.borrow_mut().insert(f.to_string(), u.clone()));
    Some(u)
}
/// 그림 칸을 채움: data-pic 이 붙은 img 에 주소를
pub fn fill_pics(host: &Element) {
    let Ok(l) = host.query_selector_all("img[data-pic]") else { return };
    for i in 0..l.length() {
        let Some(e) = l.item(i).and_then(|n| n.dyn_into::<Element>().ok()) else { continue };
        let f = data(&e, "pic");
        spawn_local(async move { match pic_src(&f).await { Some(u) => { e.set_attribute("src", &u).ok(); } None => { e.set_attribute("alt", w::ST_PIC_LOST).ok(); } } });
    }
}
pub fn big(src: &str) {
    let b = create("div", ""); b.set_id("picBig");
    b.set_inner_html(&format!(r#"<img src="{}" alt="">"#, esc(src)));
    doc().body().unwrap().append_child(&b).ok();
    let x = b.clone();
    listen::<MouseEvent>(&b, "click", None, move |_| x.remove());
}
fn draw_pics(no: u64) {
    let Some(host) = q("#stampPics") else { return };
    let ps = with(|a| a.s.stamp.iter().find(|s| s["번호"].as_u64() == Some(no)).map(pics)).flatten().unwrap_or_default();
    let mut h: String = ps.iter().map(|f| format!(r#"<figure><img data-pic="{0}" alt=""><button type="button" data-pdel="{0}" title="{1}">×</button></figure>"#, esc(f), w::ST_PIC_DEL)).collect();
    if ps.len() < pas_core::stamp::PIC_MAX { h += &format!(r#"<button type="button" class="spadd" data-sp="pic">{}</button>"#, w::st_pic_add(ps.len(), pas_core::stamp::PIC_MAX)); }
    host.set_inner_html(&h);
    fill_pics(&host);
    if let Some(p) = q("#stampPop.on") { keep_in(&p); }
}
/// 그림이 늘어 길어져도 아래 단추가 화면 안에 남게 위로 올림
fn keep_in(p: &web_sys::Element) {
    let vh = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
    let r = p.get_bounding_client_rect();
    if r.bottom() > vh - 8.0 { css(p, "top", &format!("{}px", (vh - 8.0 - r.height()).max(8.0))); }
}
fn attach(no: u64, files: Vec<web_sys::Blob>) {
    if files.is_empty() { return; }
    spawn_local(async move {
        let have = with(|a| a.s.stamp.iter().find(|s| s["번호"].as_u64() == Some(no)).map(|s| pics(s).len())).flatten().unwrap_or(0);
        let room = pas_core::stamp::PIC_MAX.saturating_sub(have);
        let over = files.len() > room;
        let mut names = vec![];
        for (i, f) in files.into_iter().take(room).enumerate() {
            let b = call("shrink", &[f.clone().into()]).await.ok().and_then(|v| v.dyn_into::<web_sys::Blob>().ok()).unwrap_or(f);
            let ext = match b.type_().as_str() { "image/jpeg" => "jpg", "image/webp" => "webp", "image/gif" => "gif", _ => "png" };
            let n = format!("도장_{}_{}.{}", now_ms() as u64, i + 1, ext);
            if call("quietPut", &[format!("{}/{}", pas_core::stamp::PIC_DIR, n).into(), b.into()]).await.map(|v| v.is_truthy()).unwrap_or(false) { names.push(n); }
        }
        if names.is_empty() { toast(if over { w::ST_PIC_FULL } else { w::ST_PIC_FAIL }); return; }
        let add = names.clone();
        change(json!({"명령": "도장.그림", "번호": no, "넣기": names}), |l| if let Some(s) = l.iter_mut().find(|s| s["번호"].as_u64() == Some(no)) { let mut p = pics(s); p.extend(add); p.truncate(pas_core::stamp::PIC_MAX); s["그림"] = json!(p); });
        if OPEN.with(|o| o.get()) == no { draw_pics(no); }
        if over { toast(w::ST_PIC_FULL); }
    });
}
fn img_files(l: Option<web_sys::FileList>) -> Vec<web_sys::Blob> { file_list(l).into_iter().filter(|f| f.type_().starts_with("image/")).map(|f| f.into()).collect() }
fn wire_pics() {
    // 도장 풍선이 떠 있을 때 붙여 넣은 그림은 도장에 (글은 원래대로 메모에)
    hub::cap::<web_sys::ClipboardEvent>("paste", |e| {
        let no = OPEN.with(|o| o.get());
        if no == 0 { return; }
        let Some(dt) = e.clipboard_data() else { return };
        let f = img_files(dt.files());
        if f.is_empty() || !dt.get_data("text/html").unwrap_or_default().is_empty() && !dt.get_data("text/plain").unwrap_or_default().trim().is_empty() { return; }
        e.prevent_default(); e.stop_propagation();
        attach(no, f);
    });
    for ev in ["dragover", "drop", "dragleave"] {
        hub::cap::<web_sys::DragEvent>(ev, move |e| {
            let no = OPEN.with(|o| o.get());
            if no == 0 || closest(&e.target(), "#stampPop").is_none() { return; }
            e.prevent_default(); e.stop_propagation();
            if let Some(b) = q("#stampPics .spadd") { cls(&b, "over", ev == "dragover"); }
            if ev == "drop" { if let Some(dt) = e.data_transfer() { attach(no, img_files(dt.files())); } }
        });
    }
    listen::<MouseEvent>(&doc().into(), "click", None, |e| {
        let t = e.target();
        let no = OPEN.with(|o| o.get());
        if let Some(b) = closest(&t, "#stampPics [data-pdel]") {
            let f = data(&b, "pdel"); let g = f.clone();
            change(json!({"명령": "도장.그림", "번호": no, "빼기": f}), |l| if let Some(s) = l.iter_mut().find(|s| s["번호"].as_u64() == Some(no)) { let p: Vec<String> = pics(s).into_iter().filter(|x| *x != g).collect(); if p.is_empty() { s.as_object_mut().map(|o| o.shift_remove("그림")); } else { s["그림"] = json!(p); } });
            draw_pics(no);
        } else if closest(&t, "#stampPics .spadd").is_some() {
            let i: HtmlInputElement = create("input", "").unchecked_into();
            i.set_type("file"); i.set_accept("image/*"); i.set_multiple(true);
            let j = i.clone();
            listen::<web_sys::Event>(&i, "change", None, move |_| attach(no, img_files(j.files())));
            i.click();
        } else if let Some(i) = closest(&t, "#stampPics img, #histDlg .hsp img") { if let Some(s) = i.get_attribute("src") { big(&s); } }
    });
}

fn finish(p: usize, sh: &Element, x0: f64, y0: f64, x1: f64, y1: f64) {
    let r = sh.get_bounding_client_rect();
    if r.width() <= 0.0 { return; }
    let Some(no) = with(|a| {
        let (pw, ph) = pan(a);
        let (sx, sy) = (pw / r.width(), ph / r.height());
        let pt = (x1 - x0).abs() < 6.0 && (y1 - y0).abs() < 6.0;
        let (mx, my) = ((x0.min(x1) - r.left()) * sx, (y0.min(y1) - r.top()) * sy);
        let (mw, mh) = if pt { (0.0, 0.0) } else { ((x1 - x0).abs() * sx, (y1 - y0).abs() * sy) };
        let no = a.s.stamp.iter().filter_map(|s| s["번호"].as_u64()).max().unwrap_or(0) + 1;
        let mut s = json!({"번호": no, "쪽": p, "메모": "", "누가": "작가", "id": format!("d{}", now_ms() as u64)});
        anchor(a, &mut s, p, [mx, my, mw, mh]);
        info::rec_snap(a);
        a.s.stamp.push(s.clone());
        a.save(); draw(a);
        let mut c = s.clone(); c["명령"] = json!("도장.찍기"); c.as_object_mut().map(|o| { o.shift_remove("번호"); o.shift_remove("누가"); });
        log::push(c);
        Some(no)
    }).flatten() else { return };
    open_pop(no);
}

pub fn wire() {
    if super::vq::print_win() { return; }
    // 위 도구줄 단추 (검사 옆)
    if q("#bStamp").is_none() {
        if let Some(c) = q("#bChk") {
            let b = create("button", ""); b.set_id("bStamp"); b.set_attribute("type", "button").ok(); b.set_text_content(Some("도장"));
            if let Some(p) = c.parent_node() { p.insert_before(&b, c.next_sibling().as_ref()).ok(); }
            super::look::deco(&b);
            listen::<MouseEvent>(&b, "click", None, |_| toggle());
        }
    }
    wire_pics();
    hist::wire();
    hub::cap::<web_sys::PointerEvent>("pointerdown", |e| {
        if e.button() == 0 && !view::panning() {
            if let Some(sp) = closest(&e.target(), ".stp[data-no]") {
                e.prevent_default(); e.stop_propagation();
                let r = sp.get_bounding_client_rect();
                MOVE.with(|m| *m.borrow_mut() = Some(Mv { no: data(&sp, "no").parse().unwrap_or(0), x: e.client_x() as f64, y: e.client_y() as f64, r: [r.left(), r.top(), r.width(), r.height()], el: sp, ghost: None }));
                return;
            }
        }
        if !ON.with(|o| o.get()) || e.button() != 0 { return; }
        let t = e.target();
        if closest(&t, "#stampPop, #stampBar, header, #side").is_some() { return; }
        let Some(sh) = closest(&t, ".sheet[data-p]") else { return };
        e.prevent_default(); e.stop_propagation();
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let layer = match sh.query_selector(":scope > .stamps").ok().flatten() { Some(l) => l, None => { let l = create("div", "stamps"); sh.append_child(&l).ok(); l } };
        let tmp = create("div", "stp tmp"); layer.append_child(&tmp).ok();
        let r = sh.get_bounding_client_rect();
        css(&tmp, "left", &format!("{}%", (e.client_x() as f64 - r.left()) / r.width() * 100.0));
        css(&tmp, "top", &format!("{}%", (e.client_y() as f64 - r.top()) / r.height() * 100.0));
        close_pop();
        DRAG.with(|d| *d.borrow_mut() = Some((p, e.client_x() as f64, e.client_y() as f64, tmp)));
    });
    hub::cap::<web_sys::PointerEvent>("pointercancel", |_| { mv_end(); });
    hub::cap::<web_sys::PointerEvent>("pointermove", |e| {
        if mv_move(&e) { e.prevent_default(); e.stop_propagation(); return; }
        DRAG.with(|d| {
            let d = d.borrow();
            let Some((_, x0, y0, tmp)) = d.as_ref() else { return };
            let Some(sh) = tmp.closest(".sheet").ok().flatten() else { return };
            let r = sh.get_bounding_client_rect();
            let (x1, y1) = (e.client_x() as f64, e.client_y() as f64);
            css(tmp, "left", &format!("{}%", (x0.min(x1) - r.left()) / r.width() * 100.0));
            css(tmp, "top", &format!("{}%", (y0.min(y1) - r.top()) / r.height() * 100.0));
            css(tmp, "width", &format!("{}%", (x1 - x0).abs() / r.width() * 100.0));
            css(tmp, "height", &format!("{}%", (y1 - y0).abs() / r.height() * 100.0));
        });
        if DRAG.with(|d| d.borrow().is_some()) { e.prevent_default(); e.stop_propagation(); }
    });
    hub::cap::<web_sys::PointerEvent>("pointerup", |e| {
        if mv_drop(&e) { e.prevent_default(); e.stop_propagation(); return; }
        let Some((p, x0, y0, tmp)) = DRAG.with(|d| d.borrow_mut().take()) else { return };
        e.prevent_default(); e.stop_propagation();
        let sh = tmp.closest(".sheet").ok().flatten();
        tmp.remove();
        if let Some(sh) = sh { finish(p, &sh, x0, y0, e.client_x() as f64, e.client_y() as f64); }
    });
    // 찍는 중에는 누르기가 칸을 고르지 않게
    hub::cap::<MouseEvent>("click", |e| {
        if !ON.with(|o| o.get()) { return; }
        let t = e.target();
        if closest(&t, "#stampPop, #stampBar, header, #side").is_some() { return; }
        if closest(&t, ".sheet[data-p]").is_some() { e.prevent_default(); e.stop_propagation(); }
    });
    hub::cap::<MouseEvent>("dblclick", |e| { if ON.with(|o| o.get()) && closest(&e.target(), ".sheet[data-p]").is_some() { e.prevent_default(); e.stop_propagation(); } });
    // 보기 모드에서도 도장 풍선은 열림
    let d: web_sys::EventTarget = doc().into();
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".stp[data-no]").is_some() { e.stop_propagation(); } // 누르기 · 끌기는 위 pointerup에서
    });
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if let Some(c) = closest(&t, "#stampPop [data-chip]") {
            if let Some(ta) = q("#stampMemo").and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) { let v = ta.value(); let add = data(&c, "chip"); ta.set_value(&if v.trim().is_empty() { add } else { format!("{}\n{}", v.trim_end(), add) }); let _ = ta.focus(); }
            return;
        }
        if let Some(b) = closest(&t, "#stampPop [data-sp]") {
            let no = OPEN.with(|o| o.get());
            match data(&b, "sp").as_str() {
                "close" => close_pop(),
                "save" => { let m = memo_now(); change(json!({"명령": "도장.메모", "번호": no, "메모": m}), |l| { if let Some(s) = l.iter_mut().find(|s| s["번호"].as_u64() == Some(no)) { s["메모"] = json!(m); } }); close_pop(); toast(&format!("{}번 도장 메모를 저장했습니다", no)); }
                "all" => clear_all(),
                "del" => { change(json!({"명령": "도장.지움", "번호": no}), |l| l.retain(|s| s["번호"].as_u64() != Some(no))); close_pop(); toast(&w::st_deleted(no)); }
                _ => {}
            }
            return;
        }
        if let Some(li) = closest(&t, "#stampBar li[data-no]") {
            let no: u64 = data(&li, "no").parse().unwrap_or(0);
            if let Some(d) = q("#stampBar details") { d.remove_attribute("open").ok(); }
            if let Some(e) = q(&format!(".stp[data-no=\"{}\"]", no)) { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center); e.scroll_into_view_with_scroll_into_view_options(&o); }
            open_pop(no);
            return;
        }
        if let Some(b) = closest(&t, "#stampBar [data-sb]") {
            match data(&b, "sb").as_str() {
                "eye" => { if let Some(bd) = doc().body() { let h = !has(&bd, "stamp-hide"); cls(&bd, "stamp-hide", h); } with(|a| bar(a)); }
                "all" => clear_all(),
                "hist" => hist::open(),
                "end" => set_on(false),
                _ => {}
            }
        }
    });
    listen::<KeyboardEvent>(&d, "keydown", None, |e| {
        if e.key() != "Escape" { return; }
        if mv_end().is_some() { e.stop_propagation(); return; }
        if let Some(b) = q("#picBig") { b.remove(); e.stop_propagation(); return; }
        if OPEN.with(|o| o.get()) != 0 { close_pop(); e.stop_propagation(); return; }
        if ON.with(|o| o.get()) { set_on(false); }
    });
    // 메모 칸에서 Ctrl+Enter = 저장
    listen::<KeyboardEvent>(&d, "keydown", None, |e| {
        if e.key() == "Enter" && (e.ctrl_key() || e.meta_key()) && closest(&e.target(), "#stampMemo").is_some() {
            if let Some(b) = q("#stampPop [data-sp=\"save\"]") { he(&b).click(); }
        }
    });
    redraw();
}
