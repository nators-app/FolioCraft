//! 설정 창 — 왼쪽에 여덟 갈래, 오른쪽에 그 갈래의 줄. 바꾸면 바로 적용되고 확인 단추는 없음 (API 키만 「키 넣기」)
//! 값은 있던 자리를 그대로 씀: 화면 = view.rs, 저장 = save.rs, 글꼴과 색 = setfont.rs, AI = aiset.rs, 앱 = aiconn.rs · ext.rs,
//! 윈도우 연결 = winlink.rs, 단축키 = keyset.rs, 버전 = report_page.js. 이 PC에 남는 것은 모두 화면설정.json (src/uiset.rs)
use super::*;
use std::cell::Cell;

/// (이름표, 보이는 이름). acts.rs의 set… 이 이 이름표로 부름
pub const PARTS: [(&str, &str); 8] = [("view", "화면"), ("save", "저장"), ("font", "글꼴과 색"), ("ai", "AI와 API 키"), ("apps", "앱과 플러그인"), ("link", "윈도우 연결"), ("keys", "단축키"), ("ver", "버전 정보")];
const LAST: &str = "pas-set";
const CSS: &str = include_str!("setwin.css");
/// 불러오는 동안의 회색 줄
pub const SKEL: &str = r#"<div class="skel" aria-hidden="true"><i></i><i></i><i></i></div>"#;
pub const NEED: &str = r#"<p class="off">PAS 프로그램으로 열었을 때 바꿀 수 있습니다.</p>"#;
thread_local! {
    /// 이번에 연 동안 이미 물어 온 갈래 (AI · 앱 · 윈도우 연결은 본체에 물어보므로 한 번만)
    static ASKED: RefCell<Vec<&'static str>> = const { RefCell::new(vec![]) };
    static CHECK: Cell<bool> = const { Cell::new(false) };
}

/// 줄 하나: 이름 · 조절 칸 · 그 아래 설명이나 오류
pub fn row(name: &str, line: &str, under: &str) -> String { format!(r#"<div class="sr"><div class="nm">{name}</div><div class="ct"><div class="line">{line}</div>{under}</div></div>"#) }
pub fn note(t: &str) -> String { format!(r#"<p class="nt">{}</p>"#, t) }
pub fn btn(set: &str, t: &str) -> String { format!(r#"<button type="button" class="sm" data-set="{set}">{t}</button>"#) }
fn off(b: String, on: bool) -> String { if on { b } else { b.replacen("<button ", "<button disabled ", 1) } }

fn js(name: &str) -> Option<Function> { Reflect::get(&win(), &name.into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) }
fn is_on() -> bool { q("#setDlg.on").is_some() }
fn now_part() -> &'static str { let k = q("#setDlg nav .on").map(|b| data(&b, "setp")).unwrap_or_default(); known(&k).unwrap_or("view") }
fn known(k: &str) -> Option<&'static str> { PARTS.iter().find(|p| p.0 == k).map(|p| p.0) }
pub fn hide() {
    let Some(d) = q("#setDlg.on") else { return };
    // 적다 만 API 키는 남겨 두지 않음
    for i in qa_in(&d, "input[type=password]") { if let Ok(i) = i.dyn_into::<HtmlInputElement>() { i.set_value(""); } }
    cls(&d, "on", false);
    if let Some(e) = doc().active_element() { let _ = he(&e).blur(); }
    cline::focus();
}

fn dlg() -> Option<Element> {
    if let Some(d) = q("#setDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("setDlg");
    let nav: String = PARTS.iter().map(|(k, n)| format!(r#"<button type="button" role="tab" id="setp-{k}" aria-controls="setq-{k}" data-setp="{k}">{n}</button>"#)).collect();
    let body: String = PARTS.iter().map(|(k, n)| format!(r#"<section role="tabpanel" id="setq-{k}" data-p="{k}" aria-labelledby="setp-{k}" hidden><h3>{n}</h3>{}</section>"#, match *k {
        "view" => r#"<div class="vsets"></div>"#.to_string(),
        "ai" => aiset::OWN.to_string(),
        "apps" => apps_html(),
        _ => r#"<div class="setin"></div>"#.to_string(),
    })).collect();
    d.set_inner_html(&format!(r#"<div class="bwin setw" role="dialog" aria-label="설정"><div class="bh"><b>설정</b><span class="sp"></span><button class="bclose" type="button">닫기</button></div><div class="setb"><nav role="tablist" aria-orientation="vertical" aria-label="설정 갈래">{nav}</nav><div class="setm">{body}</div></div></div>"#));
    let s = create("style", ""); s.set_text_content(Some(CSS)); d.append_child(&s).ok();
    doc().body()?.append_child(&d).ok()?;
    aiset::wire(); setfont::wire(&d);
    listen::<MouseEvent>(&d, "click", None, click);
    listen::<web_sys::Event>(&d, "change", None, |e| { save::auto_change(&e); });
    Some(d)
}
fn click(e: MouseEvent) {
    let t = e.target();
    // 창 바깥(어두운 자리)을 바로 누른 때만 닫음. 누르면서 줄이 다시 그려져도 닫히지 않게
    if closest(&t, ".bclose").is_some() || t.as_ref().and_then(|t| t.dyn_ref::<Element>()).map(|x| x.id() == "setDlg").unwrap_or(false) { hide(); return; }
    if let Some(b) = closest(&t, "[data-setp]") { if let Some(k) = known(&data(&b, "setp")) { show(k); } return; }
    let Some(b) = closest(&t, "[data-set]") else { return };
    match data(&b, "set").as_str() {
        // 화면을 쓰는 일은 설정 창을 닫고
        "aibar" => { hide(); acts::ai_open("aibar"); }
        "chat" => { hide(); acts::ai_open("chat"); }
        "prop" => { hide(); if let Some(x) = q("#bProp") { he(&x).click(); } }
        "folder" => { hide(); acts::run("file.saveas"); }
        "pal" => { hide(); info::show_tab("info"); ui::show_sec("i-pal", true); }
        // 위에 뜨는 창은 닫으면 여기로 돌아옴
        "keys" => howto::keys(),
        "keys0" => { keyset::reset_all(); draw("keys"); }
        "news" => howto::versions(),
        "reveal" => { if e.is_trusted() { winlink::reveal(); } }
        "home" => { if e.is_trusted() { spawn_local(async { if let Err(e) = winlink::ask("home/open", "", Some(Value::Null)).await { toast(&format!("폴더를 열지 못했습니다: {}", e)); } }); } }
        "homedir" => { if e.is_trusted() { home_to(""); } }
        "home0" => { if e.is_trusted() { home_to("처음"); } }
        "pick" => pick(""),
        "base" => pick("처음"),
        x => setfont::act(x, &b),
    }
}

/// part = 갈래 이름표 (빈 글 = 마지막에 본 갈래)
pub fn open(part: &str) {
    if dlg().is_none() { return; }
    if !is_on() { ASKED.with(|a| a.borrow_mut().clear()); }
    if let Some(d) = q("#setDlg") { cls(&d, "on", true); }
    show(known(part).or_else(|| known(&view::get(LAST, ""))).unwrap_or("view"));
    if let Some(b) = q("#setDlg nav .on") { let _ = he(&b).focus(); }
}
/// 메뉴 「업데이트 확인」: 버전 정보로 가서 바로 확인
pub fn check_update() { CHECK.with(|c| c.set(true)); open("ver"); }
/// 밖에서 부르는 이름 (메뉴표의 `do set…`)
pub fn run(x: &str) -> bool {
    match x { "setwin" => open(""), "setver" => open("ver"), "setfont" => open("font"), "setcolor" => { open("font"); setfont::to_color(); } "update" => check_update(),
        x => match x.strip_prefix("set").and_then(known) { Some(k) => open(k), None => return false } }
    true
}
fn show(k: &'static str) {
    for (p, _) in PARTS {
        let on = p == k;
        if let Some(b) = q(&format!("#setp-{p}")) { cls(&b, "on", on); b.set_attribute("aria-selected", if on { "true" } else { "false" }).ok(); b.set_attribute("tabindex", if on { "0" } else { "-1" }).ok(); if on { b.scroll_into_view_with_scroll_into_view_options(&{ let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Nearest); o }); } }
        if let Some(s) = q(&format!("#setq-{p}")) { if on { s.remove_attribute("hidden").ok(); } else { s.set_attribute("hidden", "").ok(); } }
    }
    if let Some(m) = q("#setDlg .setm") { m.set_scroll_top(0); }
    view::put(LAST, k);
    let first = ASKED.with(|a| { let mut a = a.borrow_mut(); let f = !a.contains(&k); if f { a.push(k); } f });
    if first || !matches!(k, "ai" | "apps" | "link") { draw(k); }
}
fn put(k: &str, h: &str) -> Option<Element> { let s = q(&format!("#setq-{k} .setin"))?; s.set_inner_html(h); Some(s) }
/// 갈래 하나를 다시 그림
fn draw(k: &str) {
    match k {
        "view" => view::draw(),
        "save" => draw_save(""),
        "font" => setfont::draw(),
        "ai" => aiset::shown(),
        "apps" => { if pg::server() { aiconn::open(); ext::open(); } }
        "link" => { put(k, winlink::BOX); winlink::fill(); }
        "keys" => draw_keys(),
        // 버전 판(report_page.js)은 프로그램이 내주는 화면에만 있음. 파일로만 연 때는 지금 버전만
        _ => match js("__pasUpdPanel") {
            Some(f) => { if let Some(h) = put("ver", "") { let _ = f.call3(&JsValue::NULL, &h, &CHECK.with(|c| c.replace(false)).into(), &pg::server().into()); } }
            None => {
                let v = q("header.top .ver").and_then(|e| e.text_content()).unwrap_or_default();
                put("ver", &format!(r#"<p class="off">새 버전 확인과 자동 업데이트는 PAS 프로그램으로 열었을 때 쓸 수 있습니다.</p>{}"#, row("지금 버전", &format!("<span>{}</span>{}", esc(v.trim()), btn("news", "바뀐 내용 보기")), "")));
            }
        },
    }
}

// ───────────────────────── 저장 ─────────────────────────
fn draw_save(err: &str) { draw_save2(err, "", true) }
/// home = 「설정과 기억」 줄 밑에 보일 말 (good = 잘됨)
fn draw_save2(err: &str, home: &str, good: bool) {
    let home = home.to_string();
    let srv = pg::server();
    let dir = q("#expDir").and_then(|e| e.text_content()).map(|t| t.trim_start_matches(['·', '→', ' ']).trim().to_string()).unwrap_or_default();
    let er = |t: &str| if t.is_empty() { String::new() } else { format!(r#"<p class="er" role="alert">{}</p>"#, esc(t)) };
    put("save", &format!("{}{}{}",
        save::auto_line(),
        row("저장 폴더", &format!(r#"<span class="path" id="setDir">{}</span><span id="setDir0"></span>{}{}"#, esc(&dir), btn("pick", "바꾸기"), off(btn("reveal", "폴더 열기"), srv)), &format!(r#"<div id="setDirEr">{}</div>{}"#, er(err), if srv { "" } else { r#"<p class="nt">폴더 열기는 PAS 프로그램으로 열었을 때 쓸 수 있습니다.</p>"# })),
        row("다른 이름으로", &format!("<span>파일 이름을 정해 저장합니다</span>{}", btn("folder", "저장 창 열기")), "")
            + &if srv { row("설정과 기억", &format!(r#"<span class="path" id="setHome">자리를 확인하는 중입니다</span><span id="setHome0"></span>{}{}"#, btn("homedir", "폴더 바꾸기"), btn("home", "폴더 열기")), r#"<p class="nt" id="setHomeNt">화면 설정, AI 회사와 모델과 한도, 모든 문서에 두루 쓰는 기억이 여기에 있습니다. API 키는 여기에 두지 않습니다.</p><div id="setHomeEr"></div><div id="setHomeSay"></div>"#) } else { String::new() }));
    if !srv { memweb::draw("draw", "#setq-save .setin"); return; }
    spawn_local(async move {
        if !home.is_empty() { if let Some(e) = q("#setHomeSay") { e.set_inner_html(&format!(r#"<p class="{}">{}</p>"#, if good { "nt ok" } else { "er" }, esc(&home))); e.set_attribute("role", if good { "status" } else { "alert" }).ok(); } }
        let v = winlink::ask("home", "", None).await.unwrap_or(Value::Null);
        let bad = |t: &str| if let Some(e) = q("#setHomeEr") { e.set_inner_html(&format!(r#"<p class="er" role="alert">{}</p>"#, esc(t))); };
        let show = |t: &str| if let Some(e) = q("#setHome") { e.set_text_content(Some(t)); e.set_attribute("title", t).ok(); };
        if v.is_null() { show("확인하지 못했습니다"); bad("검은 창이 켜져 있는지 봐 주세요."); return; }
        if v["바꿈"] == true { if let Some(e) = q("#setHome0") { e.set_inner_html(&btn("home0", "처음 자리로")); } }
        if v["됨"] == true { show(&sv(&v["길"])); let b = sv(&v["깨짐"]); if !b.is_empty() { bad(&b); } return; }
        show(&sv(&v["옛길"]));
        if let Some(e) = q("#setHomeNt") { e.set_text_content(Some("화면 설정과 AI 설정은 여기에, 기억은 문서 옆 「기억」 폴더에 있습니다.")); }
        let at = sv(&v["길"]); bad(&format!("Nators-app 폴더를 쓰지 못해 전에 쓰던 자리에 둡니다. {} {}", sv(&v["까닭"]), at));
    });
    let quiet = err.is_empty();
    spawn_local(async move {
        let v = call("dirNow", &[]).await.ok().and_then(|v| v.as_string()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        let bad = if v.is_null() { "저장 폴더를 확인하지 못했습니다. 검은 창이 켜져 있는지 봐 주세요." } else if v["있음"] == false { "이 폴더를 찾지 못했습니다. 「바꾸기」로 다른 폴더를 골라 주세요." } else { "" };
        if let (Some(e), false) = (q("#setDir"), v.is_null()) { let p = sv(&v["길"]); e.set_text_content(Some(&p)); e.set_attribute("title", &p).ok(); }
        if let (Some(e), true) = (q("#setDir0"), v["처음"] == false) { e.set_inner_html(&btn("base", "원래 폴더로")); }
        if let (Some(e), true) = (q("#setDirEr"), quiet && !bad.is_empty()) { e.set_inner_html(&format!(r#"<p class="er" role="alert">{}</p>"#, bad)); }
    });
}
fn home_to(to: &'static str) {
    spawn_local(async move {
        match winlink::ask("home/dir", to, Some(Value::Null)).await {
            Ok(v) if v["취소"] == true => {}
            Ok(v) => {
                aiset::load().await;
                let kept: Vec<String> = v["그대로"].as_array().into_iter().flatten().map(sv).collect();
                draw_save2("", &if kept.is_empty() { "이제 새 폴더를 씁니다. 앞 폴더는 지우지 않고 그대로 두었습니다.".to_string() } else { format!("이제 새 폴더를 씁니다. 거기에 이미 있던 {}은(는) 덮지 않고 그것을 씁니다.{} 앞 폴더도 그대로 두었습니다.", kept.join(", "), if kept.iter().any(|k| k == "설정.json") { " 화면 설정은 다음에 켤 때 바뀝니다." } else { "" }) }, true);
            }
            Err(e) => draw_save2("", &e, false),
        }
    });
}
fn pick(to: &'static str) {
    spawn_local(async move {
        let r = if pg::server() { save::pick_why(to).await } else { save::pick_web().await };
        draw_save(&r.err().unwrap_or_default());
    });
}

// ───────────────────────── 앱과 플러그인 ─────────────────────────
fn apps_html() -> String {
    let srv = pg::server();
    let b = |k: &str, t: &str| off(btn(k, t), srv);
    format!(r#"{}<div id="aiApps"></div><div id="aiExts"></div><h4>AI와 함께 일하기</h4>{}{}{}"#, if srv { "" } else { NEED },
        row("화면 맡기기", &format!("<span>물어보고 허락하면 움직입니다</span>{}", b("aibar", "AI에게 화면 맡기기")), ""),
        row("대화", &format!("<span>API 키로 AI와 바로 이야기합니다</span>{}", b("chat", "AI와 대화")), ""),
        row("AI 제안", &format!("<span>AI가 고친 것은 받기 전까지 문서에 들어가지 않습니다</span>{}", btn("prop", "AI 제안 보기")), ""))
}

// ───────────────────────── 단축키 ─────────────────────────
const OFTEN: [&str; 12] = ["file.save", "file.open", "edit.undo", "edit.redo", "edit.copy", "edit.paste", "edit.again", "edit.find", "v.fit", "v.side", "v.wfi", "file.export"];
fn draw_keys() {
    let n = keyset::changed();
    let t = acts::table();
    let l: String = OFTEN.iter().filter_map(|id| t.act(id)).filter(|a| !a.keys.is_empty()).map(|a| format!(r#"<div><span>{}</span><kbd>{}</kbd></div>"#, esc(a.label()), esc(a.keys[0].k))).collect();
    put("keys", &format!("{}{}<h4>자주 쓰는 단축키</h4><div class=\"kl\">{}</div>",
        row("모든 단축키", &format!("<span>찾아보고 내 손에 맞게 바꿉니다</span>{}", btn("keys", "단축키 모두 보기")), ""),
        row("내가 바꾼 것", &format!("<span>{}</span>{}", if n == 0 { "아직 없습니다".to_string() } else { format!("{}개", n) }, off(btn("keys0", "모두 처음대로"), n > 0)), ""), l));
}

pub fn wire() {
    // 이 창보다 위에 뜬 창(글꼴 · 도움말 …)이 있으면 그 창이 먼저 닫힘. 다른 창의 Esc보다 먼저 받아야 하므로 처음에 이음
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !is_on() || qa(".bld.on, #cfm.on, #dlg.on").iter().any(|x| x.id() != "setDlg") { return; }
        if e.key() == "Escape" && !e.is_composing() { e.prevent_default(); e.stop_immediate_propagation(); hide(); return; }
        // 갈래: 위아래 화살표로 다님
        let Some(b) = closest(&e.target(), "#setDlg [data-setp]") else { return };
        let i = PARTS.iter().position(|p| p.0 == data(&b, "setp")).unwrap_or(0);
        let n = match e.key().as_str() { "ArrowDown" | "ArrowRight" => (i + 1) % 8, "ArrowUp" | "ArrowLeft" => (i + 7) % 8, "Home" => 0, "End" => 7, _ => return };
        e.prevent_default(); e.stop_immediate_propagation();
        show(PARTS[n].0);
        if let Some(b) = q("#setDlg nav .on") { let _ = he(&b).focus(); }
    });
    // 단축키 창에서 바꾸고 돌아오면 수를 다시 · 다른 창에서 바꾼 것도 바로
    listen::<web_sys::StorageEvent>(win().as_ref(), "storage", None, |e| {
        if !is_on() { return; }
        let k = e.key().unwrap_or_default();
        let p = now_part();
        if matches!((p, k.as_str()), ("save", "pas-auto-on" | "pas-auto-min") | ("font", "pas-fonts" | "pas-pal") | ("keys", "pas-keys") | ("ver", "pas-upd")) { draw(p); }
    });
}
/// 열려 있는 갈래가 k이면 다시 그림 (다른 창에서 값이 바뀐 때)
pub fn again(k: &str) { if is_on() && now_part() == k { draw(k); } }
