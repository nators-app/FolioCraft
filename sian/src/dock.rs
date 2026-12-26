//! v2.6.21 오른쪽 속성 패널의 묶음 (검수 10)
//! - kan::draw_prop이 그린 것을 그대로 받아(이름 · 단추 · 하는 일은 손대지 않음) 묶음으로 나눠 다시 놓음.
//!   모르는 덩이는 제 이름의 묶음이 되므로, 패널에 새 기능이 더해져도 사라지지 않음
//! - 고른 것의 종류마다 차례가 다름 · 접힘 · 고정 · 차례 · 작업공간 · 너비 · 떼어 놓기를 기억
//! - 기억하는 곳은 이 PC의 화면 설정뿐 (문서에는 넣지 않음)
use super::*;
use super::wdock as w;
use std::cell::Cell;

const KEY: &str = "pas-dock";
const W0: f64 = 288.0;
const TAIL: &str = "@끝";
const HEAD: &str = "@머리";
/// 종류마다 묶음 차례. 앞의 둘은 처음부터 펴 둠
const ORDER: &[(&str, &[&str])] = &[
    ("글", &[w::S_TXT, w::S_BOX, w::S_PAD, w::S_POS, w::S_TTL, w::S_CON]),
    ("그림", &[w::S_IMG, w::S_BOX, w::S_POS, w::S_CAP, w::S_TTL, w::S_SHP]),
    ("표", &[w::S_TBL, w::S_TXT, w::S_BOX, w::S_PAD, w::S_TTL, w::S_POS, w::S_CON]),
    ("복합", &[w::S_PRT, w::S_BOX, w::S_POS, w::S_TTL]),
    ("도형 고치기", &[w::S_SHP, words::SHP_SEL, art::T_PAINT, art::T_END, art::T_TURN, art::T_ALIGN]),
    ("도형", &[w::S_SHP, w::S_POS, w::S_BOX, w::S_TTL]),
    ("여러 칸", &[w::S_ALN, w::S_BOX, w::S_TXT, w::S_PAD, w::S_POS, w::S_TTL]),
];
const RARE: &[&str] = &[w::S_Z, w::S_TAG, w::S_DAT];
/// 묶음이 다루는 꾸밈 열쇠 (바뀐 표시 · 처음대로)
const KEYS: &[(&str, &[&str])] = &[
    (w::S_TXT, &["fs", "ff", "fg", "fw", "fi", "fu", "ts"]), (w::S_BOX, &["bg", "nobg", "bd", "bc", "bs"]),
    (w::S_PAD, &["pd", "pdl", "lh", "ls", "ti", "ta", "va"]), (w::S_IMG, &["fit", "rad", "op"]),
    (w::S_TTL, &["lb", "sub", "mk", "mkw", "mkg", "mkc", "lfs", "lff", "lfw", "lfc"]),
];
thread_local! { static D: RefCell<Option<Value>> = const { RefCell::new(None) }; static G: Cell<&'static str> = const { Cell::new("없음") }; }

fn fresh() -> Value { json!({"ws": w::WS[0], "w": W0, "float": null, "fold": {}, "pin": [], "order": {}, "more": false, "low": true, "split": dsplit::SHARE, "mine": {}}) }
/// 적어 둔 것 가운데 꼴이 맞는 것만 받음 (깨진 값은 처음 값으로)
fn clean(v: &Value) -> Value {
    let mut d = fresh();
    if let Some(x) = v["ws"].as_str() { d["ws"] = json!(x); }
    if let Some(x) = v["w"].as_f64().filter(|x| x.is_finite()) { d["w"] = json!(x.clamp(240.0, 480.0)); }
    if let (Some(x), Some(y)) = (v["float"][0].as_f64(), v["float"][1].as_f64()) { d["float"] = json!([x, y]); }
    for k in ["fold", "order", "mine"] { if v[k].is_object() { d[k] = v[k].clone(); } }
    if v["pin"].is_array() { d["pin"] = v["pin"].clone(); }
    if let Some(b) = v["more"].as_bool() { d["more"] = json!(b); }
    if let Some(b) = v["low"].as_bool() { d["low"] = json!(b); }
    if let Some(x) = v["split"].as_f64().filter(|x| x.is_finite()) { d["split"] = json!(x.clamp(0.1, 0.9)); }
    d
}
fn st<R>(f: impl FnOnce(&mut Value) -> R) -> R {
    D.with(|d| { let mut d = d.borrow_mut(); f(d.get_or_insert_with(|| clean(&serde_json::from_str(&view::get(KEY, "{}")).unwrap_or(Value::Null)))) })
}
fn keep() { let t = st(|d| d.to_string()); view::put(KEY, &t); }

// ───── 메뉴가 묻는 것 ─────
/// 지금 작업공간 이름
pub fn ws_name() -> String { st(|d| sv(&d["ws"])) }
/// 붙어 있을 때 패널이 덮는 너비 (화면 픽셀)
pub fn relay() { if q("#side").is_some() { lay_out(); } }
/// 화면 안에 띄워 둔 것을 도로 붙임 (따로 창으로 떼기 전에)
pub fn sink() { st(|d| d["float"] = Value::Null); keep(); }
pub fn width() -> f64 { st(|d| d["w"].as_f64().unwrap_or(W0)) * uiz() }
/// 패널을 떼어 놓았는지
pub fn is_float() -> bool { st(|d| d["float"].is_array()) }
/// 아래 영역(레이어)을 펴 두었는지 · 차지하는 몫 (dsplit.rs)
pub fn low() -> (bool, f64) { st(|d| (d["low"].as_bool().unwrap_or(true), d["split"].as_f64().unwrap_or(dsplit::SHARE))) }
pub fn set_low(open: Option<bool>, share: Option<f64>, save: bool) {
    st(|d| { if let Some(o) = open { d["low"] = json!(o); } if let Some(s) = share { d["split"] = json!((s * 1000.0).round() / 1000.0); } });
    if save { keep(); }
}
/// 「내 것」 이름들
pub fn mine_names() -> Vec<String> { st(|d| d["mine"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()) }

// ───── 묶음 나누기 ─────
/// 소제목 글 → 묶음 이름
fn sec_of(t: &str) -> String {
    match t {
        "칸 스타일" => HEAD, "바탕" | "테두리" => w::S_BOX, "앞뒤" | "잠금" => w::S_Z, "내용" => w::S_CON,
        words::TG_TITLE => w::S_TBL,
        t if t.starts_with("도형") && t != art::T_ALIGN => w::S_SHP,
        t => return t.to_string(),
    }.to_string()
}
fn first_text(e: &Element) -> String {
    let c = e.child_nodes();
    (0..c.length()).filter_map(|i| c.item(i)).find(|n| n.node_type() == 3).and_then(|n| n.text_content()).unwrap_or_default().trim().to_string()
}
fn home(e: &Element, cur: &str) -> String {
    let inner = |s: &str| e.matches(s).unwrap_or(false) || e.query_selector(s).ok().flatten().is_some();
    if has(e, "kp-h") || has(e, "cpl") || has(e, "vedb") { HEAD } else if has(e, "kpmulti") { w::S_ALN } else if has(e, "laylist") { TAIL }
    else if has(e, "v9tag") || inner("#kpSaveName") { w::S_TAG } else if has(e, "namer") || has(e, "ksub") || has(e, "kttl") { w::S_TTL }
    else if has(e, "v9mm") { w::S_POS } else if has(e, "shtx") { w::S_SHP } else if has(e, "kpre") || has(e, "kpart") || inner("#kpBld") { w::S_PRT }
    else if inner("#kpDk") { w::S_DAT } else { cur }.to_string()
}
fn els(p: &Element) -> Vec<Element> { let c = p.child_nodes(); (0..c.length()).filter_map(|i| c.item(i)).filter_map(|n| n.dyn_into::<Element>().ok()).collect() }
fn seg(attr: &str, vals: &[&str], cur: Option<&str>) -> String {
    vals.iter().map(|v| format!(r#"<button type="button" data-{}="{}" class="{}" aria-pressed="{}">{}</button>"#, attr, v, if cur == Some(*v) { "on" } else { "" }, cur == Some(*v), v)).collect()
}
/// 고른 칸들의 글 값: 모두 같으면 그 값
fn same_s(a: &App, f: impl Fn(&Value) -> String) -> Option<String> {
    let v: Vec<String> = multi::targets(a).iter().map(|k| f(&style::effective(a, k))).collect();
    v.first().cloned().filter(|x| v.iter().all(|y| y == x))
}
fn bd_of(st: &Value) -> String {
    if let Some(b) = st["bs"].as_object() {
        let v = b.values().find_map(|x| x.as_str()).and_then(|x| x.split_whitespace().next()).and_then(|x| x.parse::<f64>().ok());
        return match v { None => "없음", Some(x) if x <= 0.0 => "없음", Some(x) if x <= 0.26 => "얇게", Some(x) if x <= 0.6 => "보통", _ => "굵게" }.into();
    }
    match st["bd"].as_str() { Some("진하게") => "보통".into(), Some(x) => x.into(), None => "기본".into() }
}
/// 테두리 굵기. 면마다 선을 따로 정한 칸은 선이 있던 면만, 색은 그대로
pub fn border(a: &mut App, k: &str, v: &str) {
    let mm = match v { "얇게" => 0.25, "보통" => 0.5, "굵게" => 1.0, _ => 0.0 };
    let bs = v269::sty(a, k)["bs"].as_object().cloned();
    if let Some(mut b) = bs.filter(|_| mm > 0.0) {
        let mut any = false;
        for x in b.values_mut() { if let Some(t) = x.as_str() { any = true; let c = t.split_once(' ').map(|p| p.1.to_string()).unwrap_or("#1B272B".into()); *x = json!(format!("{} {}", mm, c)); } }
        if any { kan::sty_set(a, k, "bs", Value::Object(b)); return; }
    }
    kan::sty_set(a, k, "bs", Value::Null);
    kan::sty_set(a, k, "bd", if v == "기본" { Value::Null } else { json!(v) });
}
fn pad_html(a: &App) -> String {
    let one = |id: &str| {
        let Some(d) = vals::by_id(id) else { return String::new() };
        let v = vals::common(a, id);
        format!(r#"<label class="pf2">{}<input type="number" data-dkn="{}" min="{}" max="{}" step="{}" value="{}"><i>{}</i></label>"#, d.name, id, d.lo, d.hi, d.step, v.map(|v| v.to_string()).unwrap_or_default(), d.unit)
    };
    let va = same_s(a, |s| s["va"].as_str().unwrap_or("위").to_string());
    format!(r#"<div class="pg2">{}{}{}{}</div><div class="pg2 dkseg"><span class="sl">{}</span><div class="dks">{}</div></div>"#, one("pd"), one("lh"), one("ls"), one("ti"), w::VALIGN, seg("dkva", &w::VA, va.as_deref()))
}
fn note_of(a: &App, sec: &str) -> String {
    let st = a.sel.as_ref().map(|k| style::effective(a, k)).unwrap_or(Value::Null);
    let n = |id: &str| { let d = vals::by_id(id)?; vals::common(a, id).map(|v| format!("{}{}", v, d.unit)) };
    let mut v: Vec<String> = vec![];
    match sec {
        w::S_TXT => { v.extend(n("fs")); if st["fw"] == true { v.push("굵게".into()); } if let Some(f) = st["ff"].as_str().filter(|f| !f.is_empty()) { v.push(f.into()); } }
        w::S_BOX => { if let Some(b) = same_s(a, bd_of).filter(|b| b != "기본") { v.push(format!("선 {}", b)); } }
        w::S_PAD => { v.extend(n("pd")); v.push(st["ta"].as_str().unwrap_or("왼쪽").into()); }
        w::S_POS => if let (Some(x), Some(y)) = (vals::common(a, "w"), vals::common(a, "h")) { v.push(format!("{}×{}mm", x, y)); },
        w::S_IMG => v.extend(n("vz")),
        w::S_TTL => if st["sub"]["켬"] == true { v.push("부제 띠".into()); },
        _ => {}
    }
    v.join(" · ")
}
fn differs(a: &App, sec: &str) -> bool {
    let Some(ks) = KEYS.iter().find(|x| x.0 == sec).map(|x| x.1) else { return false };
    multi::targets(a).iter().any(|k| { let (n, o) = (a.s.sty.get(k), a.orig_sty.get(k)); ks.iter().any(|x| n.and_then(|v| v.get(*x)) != o.and_then(|v| v.get(*x))) })
}
fn list(v: &Value) -> Vec<String> { v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default() }
/// 보일 차례: 고정한 것 → 정해 둔 차례 → 처음 차례
fn arrange_names(g: &str, have: &[String], pin: &[String], order: &[String]) -> Vec<String> {
    let base = ORDER.iter().find(|x| x.0 == g).map(|x| x.1).unwrap_or(&[]);
    let mut v: Vec<String> = base.iter().filter(|n| have.iter().any(|h| h == *n)).map(|n| n.to_string()).collect();
    for h in have { if !v.contains(h) && !RARE.contains(&h.as_str()) { v.push(h.clone()); } }
    for h in RARE { if have.iter().any(|x| x == h) { v.push(h.to_string()); } }
    // 정해 둔 차례에 없는 묶음은 처음 차례의 바로 앞 묶음 뒤에
    if !order.is_empty() {
        let mut o: Vec<String> = order.iter().filter(|x| v.contains(x)).cloned().collect();
        for (i, n) in v.iter().enumerate() { if !o.contains(n) { let at = v[..i].iter().rev().find_map(|p| o.iter().position(|x| x == p)).map(|x| x + 1).unwrap_or(0); o.insert(at, n.clone()); } }
        v = o;
    }
    let (mut p, q): (Vec<String>, Vec<String>) = v.into_iter().partition(|n| pin.contains(n));
    p.extend(q);
    p
}
fn is_open(d: &Value, g: &str, n: &str) -> bool {
    if let Some(b) = d["fold"][g][n].as_bool() { return b; }
    if sv(&d["ws"]) == w::WS[1] || g == "도형 고치기" { return true; }
    ORDER.iter().find(|x| x.0 == g).map(|x| x.1.iter().take(2).any(|x| *x == n)).unwrap_or(false) || d["pin"].as_array().map(|p| p.iter().any(|x| x == n)).unwrap_or(false)
}
/// kan::draw_prop이 다 그린 뒤: 덩이들을 묶음으로
pub fn arrange(a: &App) {
    let Some(root) = q("#kanProp") else { return };
    let edit = shp::on().is_some() && shp::on() == a.sel;
    if !edit && root.query_selector(":scope > .namer").ok().flatten().is_none() { G.with(|g| g.set("없음")); return; } // 고른 칸 없음 · 머리 칸
    let g = if edit { "도형 고치기" } else { num::group(a) };
    G.with(|x| x.set(g));
    let mut cur = HEAD.to_string();
    let mut b: Vec<(String, Vec<Element>)> = vec![];
    for e in els(&root) {
        if has(&e, "kp-sec") {
            let t = first_text(&e);
            cur = sec_of(&t);
            if cur == t || cur == HEAD || cur == w::S_CON || t == "바탕" { cls(&e, "dkh", true); }
        }
        let to = home(&e, &cur);
        match b.iter_mut().find(|x| x.0 == to) { Some(x) => x.1.push(e), None => b.push((to, vec![e])) }
    }
    let get = |b: &Vec<(String, Vec<Element>)>, n: &str| b.iter().any(|x| x.0 == n);
    let texty = get(&b, w::S_TXT);
    // 쓰는 자리가 다른 묶음에 있던 것 옮기기
    if texty {
        if let Some(l) = root.query_selector("label.pf2 > [data-sk=fg]").ok().flatten().and_then(|e| e.parent_element()) {
            let r = create("div", "pg2"); r.append_child(&l).ok(); // 글씨 색 → 글자
            if let Some(x) = b.iter_mut().find(|x| x.0 == w::S_TXT) { x.1.push(r); }
        }
        if let Some(l) = root.query_selector("#kpFs").ok().flatten().and_then(|e| e.parent_element()) { let _ = l.insert_adjacent_text("afterbegin", w::SIZE); }
        let r = create("div", "dkpad"); r.set_inner_html(&pad_html(a));
        if let Some(s) = root.query_selector(":scope > .seg3:has([data-ta])").ok().flatten() { for x in b.iter_mut() { x.1.retain(|e| !e.is_same_node(Some(&s))); } let _ = r.insert_before(&s, r.first_child().as_ref()); }
        if let Some(p) = root.query_selector("[data-act=para]").ok().flatten() { let q = create("div", "pg2"); q.append_child(&p).ok(); r.append_child(&q).ok(); }
        b.push((w::S_PAD.into(), vec![r]));
    }
    if let Some(s) = root.query_selector("#kpBd").ok().flatten().and_then(|e| e.parent_element()) {
        cls(&s, "dkoff", true);
        let r = create("div", "pg2 dkseg"); r.set_inner_html(&format!(r#"<span class="sl">{}</span><div class="dks">{}</div>"#, w::LINE, seg("dkb", &w::LINES, same_s(a, bd_of).as_deref())));
        if let Some(p) = s.parent_element() { let _ = p.insert_adjacent_element("beforebegin", &r); if let Some(x) = b.iter_mut().find(|x| x.0 == w::S_BOX) { let i = x.1.iter().position(|e| e.is_same_node(Some(&p))).unwrap_or(0); x.1.insert(i, r); } }
    }
    let cw = colw::html(a);
    if !cw.is_empty() {
        let r = create("div", ""); r.set_inner_html(&cw);
        match b.iter_mut().find(|x| x.0 == w::S_TBL) { Some(x) => x.1.push(r), None => b.push((w::S_TBL.into(), vec![r])) }
    }
    let have: Vec<String> = b.iter().map(|x| x.0.clone()).filter(|n| n != HEAD && n != TAIL).collect();
    let d = st(|d| d.clone());
    let pin = list(&d["pin"]);
    let names = arrange_names(g, &have, &pin, &list(&d["order"][g]));
    let rare = |n: &str| RARE.contains(&n) && !pin.iter().any(|p| p == n) && !(n == w::S_DAT && q("#kpDk").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| !s.value().is_empty()).unwrap_or(false));
    let nr = names.iter().filter(|n| rare(n)).count();
    let more = d["more"].as_bool().unwrap_or(false);
    let head = create("div", "dkhead");
    if let Some(x) = b.iter().find(|x| x.0 == HEAD) { for e in &x.1 { head.append_child(e).ok(); } }
    root.append_child(&head).ok();
    let put = |n: &str| {
        let open = is_open(&d, g, n);
        let s = create("section", if open { "dksec open" } else { "dksec" });
        s.set_attribute("data-dk", n).ok();
        let on = pin.iter().any(|p| p == n);
        let sum = note_of(a, n);
        let dif = differs(a, n);
        s.set_inner_html(&format!(r#"<div class="dkt"><i class="dkmv" title="{}"></i><button type="button" class="dktog" data-dkt="{}" aria-expanded="{}" title="{}">{}<span>{}</span>{}<small>{}</small></button>{}<button type="button" class="dki{}" data-dkp="{}" aria-pressed="{}" title="{}" aria-label="{}">{}</button></div><div class="dkb"></div>"#,
            w::SEC_MOVE, esc(n), open, w::SEC_TIP, look::svg("chevr"), esc(n), if dif { format!(r#"<i class="dkdot" title="{}"></i>"#, w::SEC_DOT) } else { String::new() }, esc(&sum),
            if dif { format!(r#"<button type="button" class="dki" data-dkr="{}" title="{}" aria-label="{}">{}</button>"#, esc(n), w::SEC_RESET, w::SEC_RESET, look::svg("undo")) } else { String::new() },
            if on { " on" } else { "" }, esc(n), on, if on { w::UNPIN } else { w::PIN }, if on { w::UNPIN } else { w::PIN }, PIN));
        if let Some(body) = s.query_selector(".dkb").ok().flatten() { if let Some(x) = b.iter().find(|x| x.0 == n) { for e in &x.1 { body.append_child(e).ok(); } } }
        root.append_child(&s).ok();
        s
    };
    for n in names.iter().filter(|n| !rare(n)) { put(n); }
    if nr > 0 {
        let m = create("button", "dkmore"); m.set_attribute("type", "button").ok(); m.set_attribute("data-dkm", "1").ok(); m.set_attribute("aria-expanded", if more { "true" } else { "false" }).ok();
        m.set_text_content(Some(&if more { w::LESS.to_string() } else { w::more(nr) }));
        root.append_child(&m).ok();
        for n in names.iter().filter(|n| rare(n)) { let s = put(n); cls(&s, "dkoff", !more); }
    }
    if let Some(x) = b.iter().find(|x| x.0 == TAIL) { for e in &x.1 { root.append_child(e).ok(); } }
    if let Some(m) = root.query_selector(".v9mm").ok().flatten() { m.set_attribute("open", "").ok(); }
}
const PIN: &str = r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 17v4"/><path d="M8 4h8l-1 6 3 4H6l3-4z"/></svg>"#;

// ───── 바꾸기 ─────
fn redraw() { keep(); with(|a| kan::draw_prop(a)); }
fn shown() -> Vec<(String, bool)> { qa("#kanProp .dksec").iter().map(|s| (data(s, "dk"), has(s, "open"))).collect() }
fn fold(n: &str, only: bool) {
    let g = G.with(|g| g.get());
    let now = shown();
    st(|d| {
        if !d["fold"][g].is_object() { d["fold"][g] = json!({}); }
        if only { for (m, _) in &now { d["fold"][g][m] = json!(m == n); } }
        else { let o = now.iter().find(|x| x.0 == n).map(|x| x.1).unwrap_or(false); d["fold"][g][n] = json!(!o); }
    });
    redraw();
}
/// 묶음 펴기 (값 찾기에서 옮겨 갈 때)
pub fn open_sec(n: &str) {
    let g = G.with(|g| g.get());
    st(|d| { if !d["fold"][g].is_object() { d["fold"][g] = json!({}); } d["fold"][g][n] = json!(true); if RARE.contains(&n) { d["more"] = json!(true); } });
    redraw();
}
fn pin(n: &str) { st(|d| { let mut v = list(&d["pin"]); if v.iter().any(|x| x == n) { v.retain(|x| x != n); } else { v.push(n.into()); } d["pin"] = json!(v); }); redraw(); }
fn reset(n: &str) {
    let Some(ks) = KEYS.iter().find(|x| x.0 == n).map(|x| x.1) else { return };
    with(|a| {
        kan::prop_change(a, |a, k| {
            let o = a.orig_sty.get(k).cloned().unwrap_or(Value::Null);
            for x in ks {
                if a.s.sty.get(k).and_then(|v| v.get(*x)) == o.get(*x) { continue; }
                // 서식 든 글의 크기는 조각도 같은 비율로 돌아가게 먼저 맞춤
                if *x == "fs" { let b = o["fs"].as_f64().or_else(|| blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).and_then(|t| data(&t, "fs0").trim_end_matches("pt").parse().ok())); if let Some(b) = b { edfix::set_fs(a, k, b); } }
                kan::sty_set(a, k, x, o[*x].clone());
            }
        });
        kan::draw_prop(a);
    });
    toast(w::SEC_RESET_DONE);
}
/// 메뉴 · 단추: dock:간단 · dock:자세히 · dock:mine:<이름> · dock:float · dock:reset · dock:find · dock:save
pub fn act(t: &str) -> bool {
    let Some(t) = t.strip_prefix("dock:") else { return false };
    match t {
        "float" => { if detach::on("side") { detach::back("side"); } if is_float() { st(|d| d["float"] = Value::Null); } else { let (vw, _) = view::size(); st(|d| d["float"] = json!([(vw - d["w"].as_f64().unwrap_or(W0) - 40.0).max(8.0), top() + 14.0])); } keep(); lay_out(); }
        "reset" => { st(|d| { let m = d["mine"].take(); *d = fresh(); if m.is_object() { d["mine"] = m; } }); lay_out(); redraw(); toast(w::WS_RESET_DONE); }
        "find" => valfind::open(),
        "save" => save_mine(),
        t if w::WS.contains(&t) => { st(|d| { d["ws"] = json!(t); d["fold"] = json!({}); d["more"] = json!(t == w::WS[1]); }); lay_out(); redraw(); }
        t => {
            let Some(n) = t.strip_prefix("mine:") else { return false };
            let ok = st(|d| { let m = d["mine"][n].clone(); if !m.is_object() { return false; } let mut x = clean(&m); x["mine"] = d["mine"].take(); x["ws"] = json!(n); *d = x; true });
            if ok { lay_out(); redraw(); }
        }
    }
    true
}
fn save_mine() {
    let base = (1..).map(|i| format!("내 것 {}", i)).find(|n| !mine_names().contains(n)).unwrap_or_default();
    let Some(n) = win().prompt_with_message_and_default(w::WS_NAME, &base).ok().flatten() else { return };
    let n: String = n.trim().chars().take(20).collect();
    if n.is_empty() || w::WS.contains(&n.as_str()) { return; }
    let (g, now) = (G.with(|g| g.get()), shown());
    st(|d| {
        for (m, o) in &now { if !d["fold"][g].is_object() { d["fold"][g] = json!({}); } d["fold"][g][m] = json!(o); }
        let mut m = d.clone(); if let Some(o) = m.as_object_mut() { o.remove("mine"); }
        d["mine"][&n] = m; d["ws"] = json!(n);
    });
    keep(); lay_out(); toast(&w::ws_saved(&n));
}

// ───── 자리 · 너비 · 떼어 놓기 ─────
fn uiz() -> f64 { win().get_computed_style(&doc().document_element().unwrap_or_else(|| create("i", ""))).ok().flatten().and_then(|s| s.get_property_value("--uiz").ok()).and_then(|v| v.trim().parse().ok()).filter(|v: &f64| *v > 0.1).unwrap_or(1.0) }
fn top() -> f64 { q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(86.0) }
fn lay_out() {
    let Some(b) = doc().body() else { return };
    let z = uiz();
    let (wd, fl, name) = st(|d| (d["w"].as_f64().unwrap_or(W0), d["float"].clone(), sv(&d["ws"])));
    let root = doc().document_element();
    if let Some(r) = &root { css(r, "--pw", &format!("{}px", wd)); }
    cls(&b, "dkfl", fl.is_array());
    if let (Some(x), Some(y), Some(r)) = (fl[0].as_f64(), fl[1].as_f64(), &root) {
        let (vw, vh) = view::size();
        // 명령어 창이 아래에 붙어 있으면 그 위까지만
        let vh = q("#cl:not(.fl)").map(|c| c.get_bounding_client_rect()).filter(|c| c.height() > 0.0).map(|c| c.top().min(vh)).unwrap_or(vh);
        let (x, y) = (x.min(vw - wd * z - 4.0).max(4.0), y.min(vh - 160.0).max(top() + 4.0));
        css(r, "--dkx", &format!("{}px", x / z)); css(r, "--dky", &format!("{}px", y / z)); css(r, "--dkh", &format!("{}px", (vh - y - 10.0) / z));
    }
    if let Some(t) = q("#dkbar [data-dkw] span") { t.set_text_content(Some(&name)); }
    if let Some(t) = q("#dkbar [data-dkf]") { let l = if fl.is_array() { w::DOCK } else { w::FLOAT }; t.remove_attribute("data-tip").ok(); t.set_attribute("title", l).ok(); t.set_attribute("aria-label", l).ok(); }
    dsplit::lay_out(); rtabs::paint();
    with(|a| edit::update_ftb(a));
}
enum Mv { Edge(f64, f64), Pane(f64, f64), Sec(String, bool) }
thread_local! { static MV: RefCell<Option<Mv>> = const { RefCell::new(None) }; }
fn down(e: &PointerEvent) {
    if e.button() != 0 { return; }
    let t = e.target();
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    let m = if closest(&t, "#dkEdge").is_some() { Mv::Edge(x, st(|d| d["w"].as_f64().unwrap_or(W0))) }
        else if closest(&t, "#dkbar .dkgr").is_some() && !detach::on("side") { let r = q("#side").map(|s| { let r = s.get_bounding_client_rect(); (r.left(), r.top()) }).unwrap_or_default(); Mv::Pane(x - r.0, y - r.1) }
        else if let Some(s) = closest(&t, "#kanProp .dkmv").and_then(|e| e.closest(".dksec").ok().flatten()) { Mv::Sec(data(&s, "dk"), false) }
        else { return };
    e.prevent_default(); e.stop_propagation();
    MV.with(|v| *v.borrow_mut() = Some(m));
}
fn sec_at(y: f64) -> Option<Element> { qa("#kanProp .dksec:not(.dkoff)").into_iter().find(|s| { let r = s.get_bounding_client_rect(); y >= r.top() && y < r.bottom() }) }
fn moving(e: &PointerEvent) {
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    let on = MV.with(|v| {
        let mut v = v.borrow_mut();
        match v.as_mut() {
            None => return false,
            Some(Mv::Edge(x0, w0)) => { let n = (*w0 + (*x0 - x) / uiz()).clamp(240.0, 480.0).round(); st(|d| d["w"] = json!(n)); }
            Some(Mv::Pane(dx, dy)) => { let (nx, ny) = (x - *dx, y - *dy); if !is_float() && (nx - q("#side").map(|s| s.get_bounding_client_rect().left()).unwrap_or(nx)).hypot(ny - top()) < 8.0 { return true; } st(|d| d["float"] = json!([nx.round(), ny.round()])); }
            Some(Mv::Sec(_, go)) => { *go = true; for s in qa("#kanProp .dksec.dkover") { cls(&s, "dkover", false); } if let Some(s) = sec_at(y) { cls(&s, "dkover", true); } return true; }
        }
        lay_out(); true
    });
    if on { e.prevent_default(); e.stop_propagation(); }
}
fn up(e: &PointerEvent) {
    let Some(m) = MV.with(|v| v.borrow_mut().take()) else { return };
    e.stop_propagation();
    if let Mv::Sec(n, go) = &m {
        let (n, go) = (n.clone(), *go);
        let to = sec_at(e.client_y() as f64).map(|s| data(&s, "dk"));
        for s in qa("#kanProp .dksec.dkover") { cls(&s, "dkover", false); }
        let Some(to) = to.filter(|t| go && *t != n) else { return };
        let mut v: Vec<String> = shown().into_iter().map(|x| x.0).collect();
        let (Some(i), Some(j)) = (v.iter().position(|x| *x == n), v.iter().position(|x| *x == to)) else { return };
        let x = v.remove(i); v.insert(j.min(v.len()), x);
        let g = G.with(|g| g.get());
        st(|d| d["order"][g] = json!(v));
        redraw(); return;
    }
    keep();
    // v2.6.28 창 밖에 놓으면 그 자리에 따로 뜨는 창으로
    if let Mv::Pane(..) = m { let ((x, y), (vw, vh)) = ((e.client_x() as f64, e.client_y() as f64), view::size()); if x < 0.0 || y < 0.0 || x >= vw || y >= vh { detach::go("side", Some((e.screen_x() as f64, e.screen_y() as f64))); } }
}
fn menu(b: &Element) {
    if q("#dkMenu").map(|m| { m.remove(); true }).unwrap_or(false) { return; }
    let (now, mine) = (ws_name(), mine_names());
    let row = |act: &str, t: &str, on: bool| format!(r#"<button type="button" role="menuitemradio" aria-checked="{}" class="{}" data-dka="{}">{}</button>"#, on, if on { "on" } else { "" }, esc(act), esc(t));
    let mut h: String = w::WS.iter().map(|n| row(&format!("dock:{}", n), n, *n == now)).collect();
    if !mine.is_empty() { h += "<hr>"; for n in &mine { h += &format!(r#"<div>{}<button type="button" class="dki" data-dkx="{}" title="{}" aria-label="{}">×</button></div>"#, row(&format!("dock:mine:{}", n), n, *n == now), esc(n), w::WS_DEL, w::WS_DEL); } }
    h += "<hr>"; h += &row("dock:save", w::WS_SAVE, false); h += &row("dock:reset", w::WS_RESET, false);
    let m = create("div", ""); m.set_id("dkMenu"); m.set_attribute("role", "menu").ok(); m.set_inner_html(&h);
    detach::home(&m, b);
    let (r, mr) = (b.get_bounding_client_rect(), m.get_bounding_client_rect());
    css(&m, "left", &format!("{}px", r.left().min(detach::size_at(b).0 - mr.width() - 6.0))); css(&m, "top", &format!("{}px", r.bottom() + 3.0));
}
fn click(e: &MouseEvent) {
    let t = e.target();
    if let Some(m) = q("#dkMenu") {
        if let Some(x) = closest(&t, "[data-dkx]") { let n = data(&x, "dkx"); st(|d| { if let Some(o) = d["mine"].as_object_mut() { o.remove(&n); } if sv(&d["ws"]) == n { d["ws"] = json!(w::WS[0]); } }); keep(); lay_out(); m.remove(); toast(&w::ws_gone(&n)); return; }
        if let Some(x) = closest(&t, "#dkMenu [data-dka]") { let n = data(&x, "dka"); m.remove(); act(&n); return; }
    }
    let Some(b) = closest(&t, "#side button") else { return };
    let at = |n: &str| b.get_attribute(n);
    if at("data-dkw").is_some() { menu(&b); }
    else if at("data-dkf").is_some() { act("dock:float"); }
    else if at("data-dkq").is_some() { act("dock:find"); }
    else if let Some(n) = at("data-dkt") { fold(&n, e.alt_key()); }
    else if let Some(n) = at("data-dkp") { pin(&n); }
    else if let Some(n) = at("data-dkr") { reset(&n); }
    else if at("data-dkm").is_some() { st(|d| d["more"] = json!(!d["more"].as_bool().unwrap_or(false))); redraw(); }
    else if let Some(v) = at("data-dkb") { with(|a| { kan::prop_change(a, |a, k| border(a, k, &v)); kan::draw_prop(a); }); }
    else if let Some(v) = at("data-dkva") { with(|a| { kan::prop_change(a, |a, k| kan::sty_set(a, k, "va", if v == w::VA[0] { Value::Null } else { json!(v) })); kan::draw_prop(a); }); }
}
pub fn wire() {
    let (Some(side), Some(body)) = (q("#side"), doc().body()) else { return };
    let s = create("style", ""); s.set_id("dkcss"); s.set_text_content(Some(include_str!("dock.css"))); body.append_child(&s).ok();
    let bar = create("div", ""); bar.set_id("dkbar");
    bar.set_inner_html(&format!(r#"<i class="dkgr" title="{}"></i><button type="button" data-dkw title="{}" aria-haspopup="menu"><span></span>{}</button><b></b><button type="button" data-dkq title="{}" aria-label="{}">{}</button><button type="button" data-dkf>{}</button>"#,
        w::GRIP, w::WS_TIP, look::svg("chev"), w::FIND, w::FIND, look::svg("find"), r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v5H5V6h5"/></svg>"#));
    let _ = side.insert_before(&bar, side.first_child().as_ref());
    let e = create("div", ""); e.set_id("dkEdge"); e.set_attribute("title", w::EDGE).ok(); body.append_child(&e).ok();
    cls(&body, "dk", true);
    dsplit::wire(&side);
    lay_out();
    hub::cap::<PointerEvent>("pointerdown", |e| down(&e));
    hub::cap::<PointerEvent>("pointermove", |e| moving(&e));
    hub::cap::<PointerEvent>("pointerup", |e| up(&e));
    listen::<MouseEvent>(win().as_ref(), "click", None, |e| click(&e));
    listen::<MouseEvent>(&e, "dblclick", None, |_| { st(|d| d["w"] = json!(W0)); keep(); lay_out(); });
    listen::<MouseEvent>(&bar, "dblclick", None, |e| if closest(&e.target(), ".dkgr").is_some() && is_float() { act("dock:float"); });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| lay_out());
}
#[cfg(test)]
mod tests {
    use super::*;
    fn v(x: &[&str]) -> Vec<String> { x.iter().map(|s| s.to_string()).collect() }
    #[test] fn order_pin_unknown() {
        let have = v(&[w::S_POS, w::S_TTL, w::S_BOX, w::S_TXT, "새 기능", w::S_Z]);
        assert_eq!(arrange_names("글", &have, &[], &[]), v(&[w::S_TXT, w::S_BOX, w::S_POS, w::S_TTL, "새 기능", w::S_Z]));
        assert_eq!(arrange_names("글", &have, &v(&[w::S_POS]), &[])[0], w::S_POS);
        let o = arrange_names("글", &have, &[], &v(&[w::S_POS, w::S_TXT]));
        assert_eq!(o.len(), have.len()); assert_eq!(o[0], w::S_POS);
    }
    #[test] fn broken_settings() {
        let d = clean(&json!({"w": 9999, "float": "x", "fold": 3, "pin": {}, "mine": {"가": {}}}));
        assert_eq!(d["w"], 480.0); assert!(d["float"].is_null()); assert!(d["fold"].is_object()); assert!(d["pin"].is_array()); assert_eq!(d["low"], true); assert!(d["mine"]["가"].is_object());
        assert_eq!(clean(&Value::Null), fresh());
    }
}
