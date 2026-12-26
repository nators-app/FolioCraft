//! v2.6.21 동작 하나로 — 메뉴 · 아이콘줄 · 단축키가 같은 길로 들어옴. 이름 · 단축키 · 조건은 v9/PAS_메뉴표.txt
//! - run(번호): 조건을 보고, 되면 하고 안 되면 까닭을 알림
//! - on_key: 단축키를 받는 한 곳. Esc · 화살표 · Enter처럼 자리마다 뜻이 다른 글쇠는 원래 자리에 그대로 둠
use super::*;
use pas_core::menutab::{self as mt, Act, Table};

thread_local! { static T: RefCell<Rc<Table>> = RefCell::new(Rc::new(keyset::table())); }
pub fn table() -> Rc<Table> { T.with(|t| t.borrow().clone()) }
/// 내 단축키를 바꾼 뒤
pub fn reload() { let n = Rc::new(keyset::table()); T.with(|t| *t.borrow_mut() = n); }
pub fn on_body(c: &str) -> bool { doc().body().map(|b| has(&b, c)).unwrap_or(false) }
pub fn on_pages() -> bool { doc().body().and_then(|b| b.get_attribute("data-tab")).map(|t| t != "info").unwrap_or(false) }
/// 지금 글을 쓰고 있는 자리 (칸 · 표 셀 · 머리)
pub fn writing() -> Option<Element> { doc().active_element().filter(|e| e.get_attribute("contenteditable").as_deref() == Some("true")) }
/// 도구줄이 다루는 글 칸에 쓰는 중인지
fn in_text() -> bool { writing().map(|e| has(&e, "tx") && e.closest(".blk[data-k]").ok().flatten().is_some()).unwrap_or(false) }
fn in_cell() -> Option<(String, usize, usize)> {
    let e = writing().filter(|e| e.get_attribute("data-r").is_some() && e.closest(".dat").ok().flatten().is_some())?;
    Some((data(&e.closest(".blk[data-k]").ok().flatten()?, "k"), data(&e, "r").parse().ok()?, data(&e, "c").parse().ok()?))
}
fn click(sel: &str) -> bool { q(sel).map(|b| he(&b).click()).is_some() }
fn sel() -> Option<String> { with(|a| multi::targets(a).into_iter().next()).flatten() }
pub(crate) fn later(ms: i32, f: impl FnOnce() + 'static) { let c = Closure::once_into_js(f); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }

/// AI 메뉴의 줄 → 그 창을 여는 이름
fn ai_win(x: &str) -> Option<&'static str> { Some(match x { "aiconn" => "__sianAi", "chat" => "__sianChat", "aibar" => "__sianAiBar", "aiext" => "__sianExt", _ => return None }) }
pub fn ai_open(x: &str) { if let Some(f) = ai_win(x).and_then(|w| Reflect::get(&win(), &w.into()).ok()).and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.call0(&JsValue::NULL); } }
/// 다른 곳에서 만드는 창이 이 프로그램에 들어 있는지 (없으면 메뉴에 안 보이고 단축키도 안 받음)
fn has_win(a: &Act) -> bool {
    if let ("do", Some(w)) = (a.verb, ai_win(a.arg)) { return Reflect::get(&win(), &w.into()).map(|f| f.is_function()).unwrap_or(false); }
    match (a.verb, a.arg) { ("act", x) if x.starts_with("dock:") => on_body("dk"), _ => true }
}
pub fn missing() -> Vec<&'static str> { table().acts.iter().filter(|a| a.off || !has_win(a)).map(|a| a.id).collect() }
/// 오른쪽 패널이 적어 둔 모양 (작업공간 이름 · 떼어 놓음 · 내 것)
fn dock_now() -> Value { serde_json::from_str(&view::get("pas-dock", "{}")).unwrap_or(Value::Null) }
pub fn mine() -> Vec<(String, bool)> {
    if !on_body("dk") { return vec![]; }
    let d = dock_now();
    d["mine"].as_object().map(|o| o.keys().map(|k| (k.clone(), d["ws"].as_str() == Some(k))).collect()).unwrap_or_default()
}

// ───────────────────────── 조건 · 켜짐 ─────────────────────────
fn met(n: &str) -> bool {
    let any = |f: &dyn Fn(&App, &str) -> bool| with(|a| multi::targets(a).iter().any(|k| f(a, k))).unwrap_or(false);
    let free = |no: [&str; 2]| with(|a| !multi::targets(a).iter().any(|k| no.contains(&hub::lock_of(&a.s, k, a.page_of(k))))).unwrap_or(true);
    let sels = || with(|a| if a.mode == Mode::View { 0 } else { multi::targets(a).len() }).unwrap_or(0);
    match n {
        "페이지" => on_pages(),
        "칸1" => sels() > 0,
        "칸2" => sels() > 1,
        "글" => any(&|a, k| !is_pick(&a.kind_of(k)) || blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).is_some()),
        "쓰는중" => in_text(),
        "그림" => any(&|a, k| a.img_of(k).is_some() || matches!(a.kind_of(k).as_str(), "img" | "dwg") || a.s.dat.get(k).and_then(|d| d["칸"].as_array()).map(|v| v.iter().any(|p| p["src"].is_string())).unwrap_or(false)),
        "사진" => any(&|a, k| a.img_of(k).is_some() || a.s.dat.get(k).and_then(|d| d["칸"].as_array()).map(|v| v.iter().any(|p| p["src"].is_string())).unwrap_or(false)),
        "바꾼그림" => q("#side [data-vwo]").is_some(),
        "도형" => any(&|a, k| a.s.dat.get(k).map(v2614::is_shape).unwrap_or(false)),
        "표" => any(&|a, k| a.kind_of(k) == "tbl" || a.s.dat.get(k).and_then(tbl::grid_of).is_some()),
        "셀" => in_cell().is_some(),
        "그리기" => shp::on().is_some(),
        "도형속" => shp::picked(),
        "그룹" => any(&|a, k| !grp::members(a, k).is_empty()),
        "이음" => with(|a| comp::has(a)).unwrap_or(false),
        "조각" => any(&|a, k| a.s.dat.get(k).and_then(|d| d["칸"].as_array()).map(|v| v.len() > 1).unwrap_or(false)),
        "모양" => fitx::has_look(),
        "담음" => with(|a| a.clip.is_some()).unwrap_or(false),
        "변형" => cline::can_again(),
        "되돌림" => with(|a| !a.undo.is_empty()).unwrap_or(false),
        "다시" => rec::can_redo(),
        "견본" => with(|a| a.cat.iter().any(|p| p.user.is_some())).unwrap_or(false),
        "도장" => with(|a| !a.s.stamp.is_empty()).unwrap_or(false),
        "풀림" => free(["잠김", "글만"]),
        "글풀림" => free(["잠김", "꾸밈만"]),
        "머리없음" => with(|a| { a.cur_visible(); !hd::add_btn(a).is_empty() }).unwrap_or(false),
        "머리말" => hed::has(here()),
        "머리정렬" => hed::can_align(here()),
        "머리따로" => { let p = here(); with(|a| hed::apart(a, p)).unwrap_or(false) }
        "머리고침" => { let p = here(); with(|a| hed::touched(a, p)).unwrap_or(false) }
        "꼬리글" => with(|a| foot::has_text(a)).unwrap_or(false),
        "엑셀" => any(&|a, k| a.s.dat.get(k).map(|d| d["파일"].is_string()).unwrap_or(false)),
        "실행" => pg::server(),
        "저장본" => save::saved_name().is_some(),
        _ => true,
    }
}
/// 지금 다루는 페이지: 오른쪽 클릭 메뉴면 누른 페이지, 아니면 보고 있는 페이지
fn here() -> usize { cx::page().unwrap_or_else(|| with(|a| { a.cur_visible(); a.cur }).unwrap_or(0)) }
/// 고른 것의 종류에 맞는 동작인지 (오른쪽 클릭 메뉴가 맞지 않는 묶음을 숨길 때)
pub fn fits(id: &str) -> bool { table().act(id).map(|a| a.need.iter().filter(|n| ["칸1", "글", "그림", "사진", "도형", "표", "엑셀", "실행"].contains(*n)).all(|n| met(n))).unwrap_or(false) }
/// 지금 못 하는 까닭 (할 수 있으면 빈 글)
pub fn why(a: &Act) -> &'static str { if (a.arg == "mem" && memweb::on()) || (["chat", "aibar"].contains(&a.arg) && a.verb == "do" && memweb::ai()) { return ""; } a.need.iter().find(|n| !met(n)).and_then(|n| table().why.get(n).copied()).unwrap_or("") }
fn is_on(s: &str) -> bool {
    let pages = |c: &str| q("#pages").map(|p| has(&p, c)).unwrap_or(false);
    let look = |key: &str| sel().and_then(|k| with(|a| style::effective(a, &k)[key].clone())).map(|v| v.as_bool().unwrap_or(false) || v.as_f64().map(|n| n >= 600.0).unwrap_or(false)).unwrap_or(false);
    match s {
        "snap" => snapto::now().on, "snob" => snapto::now().ob,
        "grid2" => pages("grid2"), "lab" => !pages("nolab"), "state" => !pages("nostate"),
        "stpv" => !on_body("stamp-hide"), "stamping" => on_body("stamping"),
        "ltb" => !on_body("noltb"), "side" => !on_body("sidehide"), "outside" => detach::on("side"), "outltb" => detach::on("ltb"),
        "float" => dock_now()["float"].is_array(), "layer" => on_body("dklow") && rtabs::shown("side"), "lyeye" => lyr::all_shown(), "lyonly" => lyr::only_on(),
        "cldock" => q("#cl.fl").is_none(), "cllog" => q("#cl.big").is_some(),
        "hdhide" => { let p = here(); with(|a| hed::val(a, p, "숨김") == true).unwrap_or(false) }
        "fthide" => { let p = here(); with(|a| foot::hidden(a, p)).unwrap_or(false) }
        "ftnone" => with(|a| foot::all_hidden(a)).unwrap_or(false),
        "shp" => shp::on().is_some(), "lead" => note::on(),
        "b" => look("fw"), "i" => look("fi"), "u" => look("fu"),
        _ => false,
    }
}
fn value(s: &str) -> String {
    let st = |key: &str| sel().and_then(|k| with(|a| sv(&style::effective(a, &k)[key]))).unwrap_or_default();
    match s {
        "sec" => if on_pages() { String::new() } else { q(".intro .itabs button.on").map(|b| data(&b, "sec")).unwrap_or_default() },
        "snlv" => { let n = snapto::now(); if n.on { n.lv.to_string() } else { String::new() } }
        "sndv" => snapto::now().div.to_string(),
        "mode" => with(|a| match a.mode { Mode::View => "view", Mode::Img => "img", Mode::Blk => "blk" }).unwrap_or("").into(),
        "q" => q("#vqSeg button.on").map(|b| data(&b, "q")).unwrap_or_default(),
        "pas-theme" => view::theme(), "pas-wheel" => view::wheel(), "pas-ui" => view::get("pas-ui", "m"),
        "lock" => sel().and_then(|k| with(|a| a.s.lock.get(&k).cloned().unwrap_or("자유".into()))).unwrap_or_default(),
        "plock" => if on_pages() { with(|a| a.s.lock.get(&format!("p{}", a.cur)).cloned().unwrap_or("자유".into())).unwrap_or_default() } else { String::new() },
        "fit" => st("fit"), "ta" => st("ta"), "va" => st("va"),
        "sht" => shp::tool(),
        "hdal" => { let p = here(); with(|a| hed::align(a, p)).unwrap_or_default() }
        "ws" => dock_now()["ws"].as_str().unwrap_or("간단").to_string(),
        _ => String::new(),
    }
}
/// 켜고 끄는 것이면 지금 켜졌는지
pub fn marked(a: &Act) -> Option<bool> {
    match a.mark? { (false, s) => Some(is_on(s)), (true, s) => { let (k, v) = s.rsplit_once(':')?; Some(value(k) == v) } }
}
/// 풍선에 뜰 설명 (비어 있으면 명령어 표의 것)
pub fn desc(a: &Act) -> String {
    let c = if a.verb == "cmd" { cline::about(a.arg.split(' ').next().unwrap_or("")) } else { None };
    let d = if a.desc.is_empty() { c.as_ref().map(|c| c.0.clone()).unwrap_or_default() } else { a.desc.to_string() };
    // 명령어 표의 설명 끝 「(Ctrl+Z)」는 메뉴에 이미 보임
    let d = match d.rfind(" (") { Some(p) if d.ends_with(')') && ["Ctrl", "Alt", "Delete", "Esc"].iter().any(|k| d[p + 2..].starts_with(k)) => d[..p].to_string(), _ => d };
    match c.filter(|c| !c.1.is_empty()) { Some(c) => format!("{}{}명령어 창: {}", d, if d.is_empty() { "" } else { " · " }, c.1), None => d }
}

// ───────────────────────── 하기 ─────────────────────────
pub fn run(id: &str) {
    let t = table();
    let Some(a) = t.act(id).cloned() else { return };
    let w = why(&a);
    if !w.is_empty() { toast(w); return; }
    note(a.id);
    // 글을 쓰던 중이면 쓴 것을 먼저 칸에 넣고 (글 모양은 쓰던 자리에 바로)
    let keep = a.verb == "rt" || a.arg == "fontpick" || a.arg == "ltb" || a.arg == "cllog";
    if let (Some(e), false) = (writing(), keep) {
        let cell = in_cell();
        let _ = he(&e).blur();
        later(50, move || exec(&a, cell));
        return;
    }
    exec(&a, None);
}
/// 문제 알리기에 담을 동작 「번호」
pub fn note(id: &str) { if let Some(f) = Reflect::get(&win(), &"__pasNote".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.call1(&JsValue::NULL, &id.into()); } }
/// 단추 아래로 펴지는 창 (열기 · 저장 · 내보내기)을 접음. own = 그 창을 여는 단추를 누르려는 때는 그대로
pub fn close_pops(own: &str) {
    for (b, p) in [("#bSave", "#savePop.on"), ("#bLoad", "#loadPop.on"), ("#bOut", "#outPop.on")] { if b != own { if let Some(p) = q(p) { cls(&p, "on", false); } } }
    if own != "#bOut" { outwin::close(); }
}
fn exec(a: &Act, cell: Option<(String, usize, usize)>) {
    let x = a.arg;
    close_pops(x);
    match a.verb {
        "cmd" => cline::start(x),
        "act" => { if x == "prop" { open_side(); } edit::act(x) }
        "click" => { if !click(x) { toast("지금은 할 수 없습니다"); } }
        "look" => if x == "off" { theme::plain() } else { theme::open() },
        "snap" => snapto::act(x),
        "q" => { click(&format!("#vqSeg button[data-q=\"{}\"]", x)); }
        "set" => { let Some((k, v)) = x.split_once(':') else { return }; if k == "pas-ui" { click(&format!("#uiSeg button[data-vset=\"{}\"]", x)); } else { view::put(k, v); view::apply_theme(); view::draw(); } }
        "rt" => if in_text() { rt::act(x) } else { match x { "b" => cline::start("BOLD"), "i" => cline::start("ITALIC"), "u" => cline::start("UNDERLINE"), "pt+" => edit::act("fs+"), "pt-" => edit::act("fs-"), _ => {} } },
        "lockp" => { with(|a| { a.cur_visible(); let t = format!("p{}", a.cur); hub::set_lock(a, &t, x); }); }
        "info" => { let (sec, at) = x.split_once('#').unwrap_or((x, "")); info::show_tab("info"); ui::show_sec(sec, true); if !at.is_empty() { if let Some(e) = q(&format!("#{}", at)) { let r = e.get_bounding_client_rect().top() - q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0) - 70.0; win().scroll_by_with_x_and_y(0.0, r); } } }
        "side" => side(x),
        "page" => {
            let p = with(|a| { a.cur_visible(); a.cur }).unwrap_or(0);
            let end = match x { "up" if p == 0 => "맨 앞 페이지입니다", "down" if p + 1 >= qa(".sheet[data-p]").len() => "맨 뒤 페이지입니다", _ => "" };
            if !end.is_empty() { toast(end); return; }
            if let Some(b) = sheet_of(p).and_then(|s| s.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(&format!(".pgops [data-pg=\"{}\"]", x)).ok().flatten()) { he(&b).click(); }
        }
        "shp" => if words::SHP_TOOLS.iter().any(|r| r.0 == x) { shp::set_tool(x) } else { shp::cmd(x) },
        "stamp" => { with(|a| stamp::bar(a)); click(&format!("#stampBar [data-sb=\"{}\"]", x)); if !on_body("stamping") { if let Some(b) = q("#stampBar") { cls(&b, "on", false); } } }
        "tbl" => match (x, cell) {
            ("edit" | "raw", _) => if let Some(k) = sel() { tbl::start_edit(&k) },
            ("reread", _) => { click("#side [data-tb=\"reread\"]"); }
            (_, Some((k, r, c))) => tbl::do_op(x, &k, r, c),
            _ => {}
        },
        "out" => out::open_with(x),
        "do" => match x {
            "undo" => undo(), "redo" => rec::redo(), "again" => cline::again(), "place" => draw::paste_in_place(), "find" => find::open(), "undos" => keypg::undos(),
            "save" => save::quick_save(), "newdoc" => opens::new_doc(), "home" => opens::home(), "openas" => opens::open_as(), "revert" => save::revert(), "reveal" => winlink::reveal(), "info" => info::show_tab("info"),
            "newimg" => { multi::none(); cline::start("IMAGE"); } // 고른 그림이 있으면 IMAGE는 그 그림을 바꾸므로
            "zin" => view::step(1), "zout" => view::step(-1), "zfit" => view::fit_page(),
            "ltb" => tools::toggle(), "side" => look::side_toggle(), "outside" => detach::toggle("side"), "outltb" => detach::toggle("ltb"), "dock" => cline::toggle_dock(), "cllog" => cline::big(),
            "headedit" => hed::enter(here()),
            "head-one" => hed::enter_as(here(), "one"), "head-same" => hed::enter_as(here(), "same"), "head-all" => hed::enter_as(here(), "all"),
            "head-hide" => hed::hide(here()), "head-common" => hed::common(here()), "head-reset" => hed::reset(here()),
            "head-l" => hed::put_align(here(), "왼쪽"), "head-c" => hed::put_align(here(), "가운데"), "head-r" => hed::put_align(here(), "오른쪽"),
            "footedit" => foot::enter(here()), "foot-hide" => foot::hide(here()), "foot-none" => foot::hide_all(),
            "head" => { if let Some(p) = with(|a| hd::add_head(a)) { hd::select(p); } }
            "fontpick" => if in_text() { rt::act("more") } else { style::font_browser("kp") },
            "tsman" => style::style_manager(),
            "setwin" | "setview" | "setsave" | "setfont" | "setcolor" | "setai" | "setapps" | "setlink" | "setkeys" | "setver" | "update" => { setwin::run(x); }
            "paper" => paper::open(),
            "report" => { if let Some(f) = Reflect::get(&win(), &"__pasReport".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.call0(&JsValue::NULL); } }
            "aiconn" | "chat" | "aibar" | "aiext" => ai_open(x),
            "smart" => smart::save_sel(), "ved" => ved::open_sel(),
            "how" => howto::open(), "keys" => howto::keys(), "about" => howto::about(),
            "pack" => packw::open(), "html" => htmlout::open(), "dmap" => dmapw::open(), "mem" => memow::open(),
            _ => {}
        },
        _ => {}
    }
}
fn open_side() {
    rtabs::pick("side");
}
/// 오른쪽 패널을 펴고 그 자리로 (「sel#제목 꾸밈」 = 고른 칸 탭의 그 제목)
fn side(x: &str) {
    let (tab, at) = x.split_once('#').unwrap_or((x, ""));
    open_side();
    edit::side_tab(tab);
    if at.is_empty() { return; }
    let find = || if at.starts_with("kp") { q(&format!("#{}", at)) } else { qa("#side summary, #side .kp-sec").into_iter().find(|e| e.text_content().unwrap_or_default().trim_start().starts_with(at)) };
    // 묶음으로 접히는 패널이면 그 묶음을 먼저 폄 (누르면 패널을 다시 그리므로 다시 찾음)
    for (shut, btn) in [(".dksec.dkoff", "#side .dkmore"), (".dksec:not(.open)", ".dktog")] {
        let Some(s) = find().and_then(|e| e.closest(shut).ok().flatten()) else { continue };
        if let Some(b) = if btn == ".dktog" { s.query_selector(btn).ok().flatten() } else { q(btn) } { he(&b).click(); }
    }
    let Some(mut e) = find() else { toast("이 칸에는 없는 항목입니다"); return };
    // 제목 줄을 숨긴 패널이면 그 묶음 제목이나 바로 다음 줄로
    if e.tag_name() != "SUMMARY" && he(&e).offset_parent().is_none() { if let Some(x) = e.closest(".dksec").ok().flatten().and_then(|s| s.query_selector(".dkt").ok().flatten()).or_else(|| e.next_element_sibling()) { e = x; } }
    let mut p = e.parent_element();
    while let Some(x) = p { if x.id() == "side" { break; } if x.tag_name() == "DETAILS" { x.set_attribute("open", "").ok(); } p = x.parent_element(); }
    if let Some(s) = q("#sdUp").or_else(|| q("#side")) {
        let z = view::uiz();
        s.set_scroll_top(s.scroll_top() + ((e.get_bounding_client_rect().top() - s.get_bounding_client_rect().top()) / z - 60.0) as i32);
    }
    cls(&e, "mflash", true);
    let e2 = e.clone(); later(1200, move || cls(&e2, "mflash", false));
    if at.starts_with("kp") { let _ = he(&e).focus(); }
}

// ───────────────────────── 단축키 ─────────────────────────
/// 누른 글쇠 → 표에 적는 모양 (「Ctrl+Shift+]」). 한글 자판이어도 글쇠 자리로 읽음
pub fn key_name(e: &KeyboardEvent) -> String {
    let c = e.code();
    let k = if let Some(x) = c.strip_prefix("Key") { x.to_string() } else if let Some(x) = c.strip_prefix("Digit") { x.to_string() } else { match c.as_str() {
        "BracketLeft" => "[".into(), "BracketRight" => "]".into(), "Equal" | "NumpadAdd" => "+".into(), "Minus" | "NumpadSubtract" => "-".into(), "Numpad0" => "0".into(), "Comma" if e.shift_key() => "<".into(), "Period" if e.shift_key() => ">".into(), "Comma" => ",".into(), "Backspace" | "Delete" => "Delete".into(), _ => e.key() } };
    format!("{}{}{}{}", if e.ctrl_key() || e.meta_key() { "Ctrl+" } else { "" }, if e.alt_key() { "Alt+" } else { "" }, if e.shift_key() && k != "+" { "Shift+" } else { "" }, k)
}
/// 창이 떠 있어 뒤의 화면을 건드리면 안 되는지
pub fn covered() -> bool { opened(&["dlg", "gdlg", "cfm", "bdlg", "stHome", "ndDlg"], &["bld"]) }
/// 이 글쇠를 쓰는 동작이 표에 있는지
pub fn has_key(name: &str) -> bool { table().by_key(name).is_some() }
/// 단축키 하나. 여기서 받았으면 true (다른 듣기로 넘기지 않음)
pub fn on_key(e: &KeyboardEvent) -> bool {
    if !e.is_trusted() || e.is_composing() { return false; } // 명령어 창이 다시 보낸 글쇠는 원래 자리 것
    let name = key_name(e);
    let t = table();
    let Some((a, typing)) = t.by_key(&name) else { return false };
    if !has_win(a) { return false; }
    let id = a.id;
    if name == "F2" && !covered() && keys::edit_text() { e.prevent_default(); e.stop_immediate_propagation(); return true; } // 글이 든 칸을 골랐으면 그 글을 고침
    if id == "file.save" { return false; } // 저장 글쇠는 safe.rs 한 곳에서 (쓰던 글 · 값을 먼저 확정)
    let mine = |stop: bool| { e.prevent_default(); if stop { e.stop_immediate_propagation(); } stop };
    // 브라우저가 가로채는 글쇠 (열기 창 · 인쇄 창 · 찾기 줄 · 페이지 소스)는 우리가 안 쓸 때도 막음
    let chrome = matches!(name.as_str(), "Ctrl+O" | "Ctrl+P" | "Ctrl+E" | "Ctrl+F" | "Ctrl+H" | "Ctrl+U" | "Ctrl+D" | "F1" | "Ctrl+S" | "Ctrl+Shift+S");
    if covered() { return if chrome && id != "file.save" { mine(true) } else { false }; }
    let tgt = closest(&e.target(), "input:not([type=range]):not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable=\"true\"]");
    let cmdline = tgt.as_ref().map(|t| t.id() == "clIn").unwrap_or(false);
    if let (Some(x), false) = (&tgt, cmdline) {
        if !typing { return false; }
        if a.verb == "rt" { if !in_text() { return mine(true); } }
    }
    // 명령을 적는 중이면 글자를 다루는 글쇠는 그 줄 것
    if cmdline && !tgt.and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().is_empty()).unwrap_or(true) && matches!(name.as_str(), "Delete" | "Ctrl+A" | "Ctrl+C" | "Ctrl+X" | "Ctrl+V" | "Ctrl+Z" | "Ctrl+Y" | "Ctrl+Shift+Z") { return false; }
    if id == "edit.paste" { return false; } // 붙여넣기는 윈도우가 주는 내용으로
    if shp::on().is_some() && id == "edit.del" { return false; } // 도형 안의 점 · 선 지우기
    let picked = win().get_selection().ok().flatten().map(|s| !s.is_collapsed()).unwrap_or(false);
    if picked && id == "edit.copy" { return false; }
    let w = why(a);
    if !w.is_empty() {
        if matches!(id, "edit.copy" | "edit.cut" | "edit.del" | "sel.all" | "v.in" | "v.out" | "v.fit") { return false; }
        if !e.repeat() { toast(w); }
        return mine(true);
    }
    if e.repeat() {
        if !matches!(id, "edit.undo" | "edit.redo" | "or.u" | "or.d" | "v.in" | "v.out") { return mine(true); }
    }
    if matches!(id, "edit.undo" | "edit.redo") && !undo_ok(e) { return mine(true); }
    mine(true);
    run(id);
    true
}
#[wasm_bindgen]
pub fn debug_run(id: String) -> String { let t = table(); let Some(a) = t.act(&id) else { return "없음".into() }; let w = why(a).to_string(); if w.is_empty() { run(&id); } w }
/// 시험용: 모든 동작의 [번호, 이름, 못 하는 까닭, 켜짐]
#[wasm_bindgen]
pub fn debug_acts() -> String { json!(table().acts.iter().filter(|a| !a.off && has_win(a)).map(|a| json!([a.id, a.name, why(a), marked(a)])).collect::<Vec<_>>()).to_string() }
