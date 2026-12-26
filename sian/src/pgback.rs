//! 「처음으로 되돌리기」 — 작가 12-26: 「각페이지상단에 처음으로 되돌리기 버튼을 개별적으로 두고 CTRL+Z로 되돌리기 CTRL+Y로 다시하기 가능하게 해서 위험부담을 줄여주길」
//! - 처음 = 이 문서를 연 때. 문서를 새로 열면 파일의 내용, 화면 안에서 바꿔 연 문서면 그때 불러온 내용(보관 이름 뒤 「:연것」)
//! - 그 페이지만 · 통합정보의 그 자리만 되돌림. 연 시각을 보이고 한 번 물으며, 되돌리기 자리는 하나
//! - 바뀐 것이 없으면 흐리게 두고, 눌러도 까닭만 알림. 단추는 페이지 밖(윗줄)에 있어 인쇄 · 내보내기에 안 나옴
use super::*;
use super::words as w;
use std::cell::Cell;

/// 문서에 적히는 값이 있는 자리 (안내만 있는 자리 · 이 PC의 화면 설정에는 단추를 두지 않음)
const SECS: [&str; 6] = ["i-set", "i-rule", "i-pages", "i-person", "i-proj", "i-pal"];
const RULE: [&str; 3] = ["머리띠", "쪽번호", "없는쪽"];
const SET: [&str; 5] = ["묶음", "지운묶음", "총쪽수", "배분", "최소점수"];

thread_local! {
    /// 화면 안에서 바꿔 연 문서의 처음 (칸, 통합정보). 없으면 파일 내용(App::fresh)
    static OPENED: RefCell<Option<(St, Value)>> = const { RefCell::new(None) };
    /// 처음 모습을 보관하지 못함 (브라우저 자리가 모자람)
    static LOST: Cell<bool> = const { Cell::new(false) };
    static TOUCH: RefCell<Value> = const { RefCell::new(Value::Null) };
    static WHEN: Cell<f64> = const { Cell::new(0.0) };
    static READY: Cell<bool> = const { Cell::new(false) };
    static WAIT: Cell<i32> = const { Cell::new(0) };
    /// 지금 페이지 차례에 맞춘 처음 (차례가 바뀔 때만 새로 만듦)
    static FIT: RefCell<Option<(String, Option<Rc<St>>)>> = const { RefCell::new(None) };
}
fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
fn kv(k: &str) -> Option<String> { let k = with(|a| format!("{}:{}", a.key, k))?; ls()?.get_item(&k).ok().flatten() }
fn kv_put(k: &str, v: &str) -> bool { let Some(k) = with(|a| format!("{}:{}", a.key, k)) else { return false }; ls().map(|s| s.set_item(&k, v).is_ok()).unwrap_or(false) }
fn forget() { FIT.with(|f| *f.borrow_mut() = None); }

// ───────────────────────── 처음 모습 ─────────────────────────
/// 켜기가 끝난 뒤: 처음 모습과 연 시각을 읽음. 손본 것이 없으면 지금이 「연 때」
pub fn start() {
    if vq::print_win() { return; }
    match kv("연것").as_deref() {
        None => {}
        Some(t) => match serde_json::from_str::<Value>(t).ok().and_then(|v| Some((serde_json::from_value::<St>(v.get("칸")?.clone()).ok()?, v.get("설정")?.clone()))) {
            Some((mut s, set)) => { pool::pack_all(&mut s.dat); OPENED.with(|o| *o.borrow_mut() = Some((s, set))); }
            None => LOST.with(|l| l.set(true)),
        },
    }
    let new = kv("연때").is_none() && !keep::went_on() && OPENED.with(|o| o.borrow().is_none());
    if new { if let Some(v) = with(|a| touched(a)) { kv_put("연맞춤", &v.to_string()); } }
    TOUCH.with(|t| *t.borrow_mut() = kv("연맞춤").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null));
    if kv("연설정").is_none() && (new || !safe::set_changed()) { kv_put("연설정", &info::set_now().to_string()); }
    // 손본 것 없이 다시 켰으면 지금이 연 때
    if new || (kv("연때").is_some() && OPENED.with(|o| o.borrow().is_none()) && with(|a| changed_pages(a).is_empty()).unwrap_or(false) && !SECS.iter().any(|s| changed_sec(s))) { kv_put("연때", &now_ms().to_string()); }
    WHEN.with(|t| t.set(kv("연때").and_then(|t| t.parse().ok()).unwrap_or(0.0)));
    READY.with(|r| r.set(true));
    mark();
}
/// 여는 순간 프로그램이 저절로 바꾼 칸(색을 프리셋 번호로 등)의 꾸밈과 내용. 파일 그대로와 달라도 사람이 고친 것은 아니므로 처음 모습에 얹음
fn touched(a: &App) -> Value {
    let f = a.fresh();
    let pick = |now: Value, was: Value| Value::Object(now.as_object().into_iter().flatten().filter(|(k, v)| is_orig(k) && was.get(k.as_str()) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect());
    json!({"sty": pick(json!(a.s.sty), json!(f.sty)), "dat": pool::expand(pick(json!(a.s.dat), json!(f.dat)))})
}
/// 파일 그대로의 처음 모습 (지금 페이지 차례의 번호로)
pub fn from_file(a: &App) -> St {
    let mut s = a.fresh();
    TOUCH.with(|t| {
        let t = t.borrow();
        if t.is_null() { return; }
        let at = pgl::identity();
        for (p, r) in pgl::layout(&a.s).iter().enumerate() {
            let Some(q) = at.iter().position(|x| x.id == r.id) else { continue };
            let pre = format!("{}_", q);
            for (m, dat) in [("sty", false), ("dat", true)] {
                for (k, v) in t[m].as_object().into_iter().flatten().filter(|x| x.0.starts_with(&pre)) {
                    let (k, mut v) = (format!("{}_{}", p, &k[pre.len()..]), v.clone());
                    if dat { pool::pack(&mut v); s.dat.insert(k, v); } else { s.sty.insert(k, v); }
                }
            }
        }
    });
    s
}
/// 화면을 새로 만들지 않고 다른 문서를 불러온 바로 뒤: 지금이 그 문서의 처음
pub fn opened() {
    let set = info::set_now();
    let Some((s, full)) = with(|a| (a.s.clone(), pool::expand(serde_json::to_value(&a.s).unwrap_or_default()))) else { return };
    let kept = kv_put("연것", &json!({"칸": full, "설정": set}).to_string());
    if !kept { kv_put("연것", "못담음"); } // 새로고침한 뒤에는 처음 모습을 모름 (엉뚱한 것으로 되돌리지 않게)
    OPENED.with(|o| *o.borrow_mut() = Some((s, set)));
    LOST.with(|l| l.set(false));
    WHEN.with(|t| t.set(now_ms()));
    kv_put("연때", &now_ms().to_string());
    forget(); soon();
}
/// 처음 모습 (지금 페이지 차례의 번호로). 맞출 수 없으면 None
fn first(a: &App) -> Option<Rc<St>> {
    if LOST.with(|l| l.get()) { return None; }
    if let Some(x) = FIT.with(|f| f.borrow().as_ref().filter(|x| x.0 == a.base).map(|x| x.1.clone())) { return x; }
    let v = OPENED.with(|o| match &*o.borrow() { Some((s, _)) => pgl::rebase(s, &pgl::layout(&a.s)), None => Some(from_file(a)) }).map(Rc::new);
    FIT.with(|f| *f.borrow_mut() = Some((a.base.clone(), v.clone())));
    v
}
fn first_set() -> Value {
    if let Some(v) = OPENED.with(|o| o.borrow().as_ref().map(|x| x.1.clone())) { return v; }
    kv("연설정").and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(info::made_set)
}
/// 연 때의 페이지 차례
fn first_order() -> Vec<pgl::PageRef> { OPENED.with(|o| o.borrow().as_ref().map(|x| pgl::layout(&x.0))).unwrap_or_else(pgl::identity) }
/// 연 뒤에 새로 만들거나 복제한 페이지인가
fn is_new(p: usize) -> bool { let first = first_order(); pgl::current().get(p).map(|r| !first.iter().any(|x| x.id == r.id)).unwrap_or(true) }

// ───────────────────────── 페이지 ─────────────────────────
fn on_page(s: &St, k: &str, p: usize) -> bool { if is_orig(k) { k.split('_').next().and_then(|x| x.parse().ok()) == Some(p) } else { s.add.get(k).map(|a| a.p == p).unwrap_or(false) } }
/// 처음 모습 from의 p 페이지를 to에 (잠금 · 도장은 그대로). 다른 페이지로 옮겨 간 칸은 건드리지 않음
pub fn put_page(to: &mut St, from: &St, p: usize) {
    let add = to.add.clone();
    let mine = |k: &String| if is_orig(k) { k.split('_').next().and_then(|x| x.parse().ok()) == Some(p) } else { add.get(k).map(|a| a.p == p).unwrap_or(false) };
    let took = |k: &String| on_page(from, k, p) && (is_orig(k) || add.get(k).map(|a| a.p == p).unwrap_or(true));
    macro_rules! page { ($($m:ident)*) => { $( to.$m.retain(|k, _| !mine(k)); for (k, v) in from.$m.iter().filter(|x| took(x.0)) { to.$m.insert(k.clone(), v.clone()); } )* }; }
    page!(geo img view sty dat rt lab txt mm tag del add);
    let p = p.to_string();
    macro_rules! one { ($($m:ident)*) => { $( match from.$m.get(&p) { Some(v) => { to.$m.insert(p.clone(), v.clone()); } None => { to.$m.remove(&p); } } )* }; }
    one!(hd tpl);
}
/// 처음과 다른 페이지들
fn changed_pages(a: &App) -> HashSet<usize> {
    let Some(f) = first(a) else { return HashSet::new() };
    let mut out = HashSet::new();
    for k in super::changed_cells(&f, &a.s) {
        if same_cell(&f, &a.s, &k) { continue; }
        if is_orig(&k) { if let Some(p) = k.split('_').next().and_then(|x| x.parse().ok()) { out.insert(p); } } else { for s in [&*f, &a.s] { if let Some(x) = s.add.get(&k) { out.insert(x.p); } } }
    }
    for (x, y) in [(&f.hd, &a.s.hd)] { for k in x.keys().chain(y.keys()) { if x.get(k) != y.get(k) { if let Ok(p) = k.parse() { out.insert(p); } } } }
    for k in f.tpl.keys().chain(a.s.tpl.keys()) { if f.tpl.get(k) != a.s.tpl.get(k) { if let Ok(p) = k.parse() { out.insert(p); } } }
    out
}
/// 프로그램이 저절로 채운 것(이름표 · 도형 좌표를 칸 크기에 맞춘 것 · 빈 꾸밈)만 다르면 같은 칸
fn same_cell(p: &St, c: &St, k: &str) -> bool {
    let bare = |v: Option<&Value>| v.filter(|v| v.as_object().map(|o| !o.is_empty()).unwrap_or(true)).cloned();
    if p.geo.get(k) != c.geo.get(k) || p.img.get(k) != c.img.get(k) || p.del.get(k).copied().unwrap_or(false) != c.del.get(k).copied().unwrap_or(false) || p.mm.get(k) != c.mm.get(k) || p.txt.get(k) != c.txt.get(k) || p.lab.get(k) != c.lab.get(k) || p.rt.get(k) != c.rt.get(k) { return false; }
    if p.add.contains_key(k) != c.add.contains_key(k) || p.add.get(k).map(|x| (x.p, &x.kind, &x.label)) != c.add.get(k).map(|x| (x.p, &x.kind, &x.label)) { return false; }
    if bare(p.sty.get(k)) != bare(c.sty.get(k)) { return false; }
    let v = |s: &St| s.view.get(k).map(|v| (v.z, v.ox, v.oy, v.r));
    if v(p) != v(c) { return false; }
    if p.tag.get(k).map(|t| c.tag.get(k) != Some(t)).unwrap_or(false) { return false; }
    match (p.dat.get(k), c.dat.get(k)) {
        (Some(x), Some(y)) if x != y => x["par"] == "none" && y["par"] == "none" && with_rect(c, k).and_then(|r| pas_core::shapefit::refit(x, r[0], r[1])).map(|n| { let mut n = n; pool::pack(&mut n); n == *y }).unwrap_or(false),
        (x, y) => x.is_some() == y.is_some(),
    }
}
/// 칸의 너비 · 높이 (mm로 적힌 칸만 — 격자 칸은 처음 켤 때 이미 맞춰져 있음)
fn with_rect(s: &St, k: &str) -> Option<[f64; 2]> { s.mm.get(k).map(|m| [m[2], m[3]]) }
/// 이 페이지를 되돌릴 수 없는 까닭 (빈 글 = 됨)
fn why_page(p: usize) -> &'static str {
    if LOST.with(|l| l.get()) { return w::BK_LOST; }
    if is_new(p) { return w::BK_NEW; }
    if with(|a| a.s.lock.get(&format!("p{}", p)).map(|l| l == "잠김").unwrap_or(false)).unwrap_or(false) { return w::BK_LOCK; }
    if !with(|a| changed_pages(a).contains(&p)).unwrap_or(false) { return w::BK_SAME; }
    ""
}
pub fn ask_page(p: usize) {
    let y = why_page(p);
    if !y.is_empty() { toast(y); return; }
    let name = with(|a| sv(&a.plan["쪽"][p]["이름"])).unwrap_or_default();
    ui::confirm(w::BK_PAGE_T, &w::bk_page(p + 1, &name, &when()), w::BK_OK, false, move || do_page(p));
}
fn do_page(p: usize) {
    multi::none();
    let r = with(|a| {
        let f = first(a)?;
        // 이 페이지에서 다른 페이지로 옮겨 간 칸 (그 페이지 것이라 그대로 둠)
        let away = a.s.add.values().filter(|x| x.p != p && x.from.as_deref().map(|k| on_page(&f, k, p) && f.geo.contains_key(k) && a.s.del.get(k).copied().unwrap_or(false)).unwrap_or(false)).count();
        a.snap();
        put_page(&mut a.s, &f, p);
        a.sel = None;
        redraw(a);
        Some((away, changed_pages(a).contains(&p)))
    }).flatten();
    let Some((away, left)) = r else { toast(w::BK_LOST); return };
    log::push(json!({"명령": "처음으로", "쪽": p}));
    toast(&w::bk_done(p + 1, away, left));
    mark();
}
fn redraw(a: &mut App) { a.g = G::new(&a.pan_eff()); kan::apply_pan_dom(a); a.render_all(); a.save(); kan::draw_prop(a); kan::draw_pan(a); }

// ───────────────────────── 통합정보의 자리 ─────────────────────────
fn pick(v: &Value, ks: &[&str]) -> Value { Value::Object(ks.iter().filter(|k| !v[**k].is_null()).map(|k| (k.to_string(), v[*k].clone())).collect()) }
/// 그 자리에서 고치는 값만. 선정이유는 페이지 배분 표에서 고치므로 그쪽 것
fn part(sec: &str, set: &Value, s: &St) -> Value {
    let info = &set["프로젝트정보"];
    match sec {
        "i-set" => { let mut v = pick(set, &SET); v["이유"] = Value::Object(info.as_object().into_iter().flatten().filter(|x| !sv(&x.1["선정이유"]).is_empty()).map(|(k, x)| (k.clone(), x["선정이유"].clone())).collect()); v }
        "i-person" => pick(set, &["인적사항", "인적사항항목"]),
        "i-pal" => pick(set, &["색프리셋"]),
        "i-proj" => { let mut v = info.clone(); if let Some(o) = v.as_object_mut() { for x in o.values_mut() { if let Some(o) = x.as_object_mut() { o.retain(|k, v| k != "선정이유" && !v.is_null() && v != ""); } } o.retain(|_, x| x.as_object().map(|o| !o.is_empty()).unwrap_or(true)); } if v.is_null() { json!({}) } else { v } }
        "i-rule" => pick(&s.pan, &RULE),
        _ => Value::Null,
    }
}
fn changed_sec(sec: &str) -> bool {
    if LOST.with(|l| l.get()) { return false; }
    if sec == "i-pages" { return pgl::ready() && pgl::current() != first_order(); }
    let (now, was) = (info::set_now(), first_set());
    with(|a| first(a).map(|f| part(sec, &now, &a.s) != part(sec, &was, &f)).unwrap_or(false)).unwrap_or(false)
}
fn why_sec(sec: &str) -> &'static str { if LOST.with(|l| l.get()) { w::BK_LOST } else if !changed_sec(sec) { w::BK_SAME_I } else { "" } }
fn ask_sec(sec: String) {
    let y = why_sec(&sec);
    if !y.is_empty() { toast(y); return; }
    let Some(x) = w::BK_SECS.iter().find(|x| x.0 == sec) else { return };
    ui::confirm(&w::bk_sec_t(x.1), &w::bk_sec(x.2, &when()), w::BK_OK, false, move || do_sec(&sec));
}
fn do_sec(sec: &str) {
    let name = w::BK_SECS.iter().find(|x| x.0 == sec).map(|x| x.1).unwrap_or("");
    let was = first_set();
    match sec {
        "i-pages" => {
            let base = OPENED.with(|o| o.borrow().as_ref().map(|x| x.0.clone()));
            if let Err(e) = pgl::rewind(base) { toast(&e); return; }
        }
        "i-rule" => {
            info::snap_all();
            with(|a| {
                let Some(f) = first(a) else { return };
                if !a.s.pan.is_object() { a.s.pan = json!({}); }
                for k in RULE { match f.pan.get(k) { Some(v) => a.s.pan[k] = v.clone(), None => { a.s.pan.as_object_mut().unwrap().remove(k); } } }
                if a.s.pan.as_object().map(|o| o.is_empty()).unwrap_or(false) { a.s.pan = f.pan.clone(); }
                redraw(a);
            });
            rule::draw();
        }
        _ => {
            info::snap_all();
            if sec == "i-person" { text_back(&was); }
            info::upd_set(|s| {
                if !s.is_object() { *s = json!({}); }
                let put = |s: &mut Value, ks: &[&str]| for k in ks { match was.get(*k) { Some(v) => s[*k] = v.clone(), None => { s.as_object_mut().unwrap().remove(*k); } } };
                match sec {
                    "i-set" => { bundle::unrename(s); put(s, &SET); why_back(s, &was["프로젝트정보"], true); }
                    "i-proj" => why_back(s, &was["프로젝트정보"], false),
                    "i-person" => put(s, &["인적사항", "인적사항항목"]),
                    _ => put(s, &["색프리셋"]),
                }
            });
            info::redraw();
            with(|a| { a.render_all(); a.save(); });
        }
    }
    log::push(json!({"명령": "통합정보.처음으로", "자리": name}));
    toast(&w::bk_sec_done(name));
    mark();
}
/// 프로젝트 정보: 선정이유만(reason) 또는 선정이유만 빼고 처음 값으로
fn why_back(s: &mut Value, was: &Value, reason: bool) {
    let now = s["프로젝트정보"].as_object().cloned().unwrap_or_default();
    let old = was.as_object().cloned().unwrap_or_default();
    let mut out = if reason { now.clone() } else { old.clone() };
    let from = if reason { &old } else { &now };
    for (no, v) in out.iter_mut() { let Some(o) = v.as_object_mut() else { continue }; match from.get(no).and_then(|x| x.get("선정이유")) { Some(r) => { o.insert("선정이유".into(), r.clone()); } None => { o.remove("선정이유"); } } }
    s["프로젝트정보"] = Value::Object(out);
}
/// 인적사항이 바로 들어간 칸의 글도 처음 것으로 (값이 바뀐 항목의 칸만)
fn text_back(was: &Value) {
    let now = info::set_now();
    with(|a| {
        let Some(f) = first(a) else { return };
        for (p, pg) in a.plan["쪽"].as_array().into_iter().flatten().enumerate() { for (i, b) in pg["블록"].as_array().into_iter().flatten().enumerate() {
            let f1 = sv(&b["작가정보"]);
            if f1.is_empty() || now["인적사항"][&f1] == was["인적사항"][&f1] { continue; }
            let k = format!("{}_{}", p, i);
            match f.txt.get(&k) { Some(t) => { a.s.txt.insert(k, t.clone()); } None => { a.s.txt.remove(&k); } }
        } }
    });
}

// ───────────────────────── 단추 ─────────────────────────
fn when() -> String { let t = WHEN.with(|t| t.get()); if t > 0.0 { save::hm(t) } else { String::new() } }
pub fn button() -> String { format!(r#"<button type="button" class="bk off" data-pg="back" aria-disabled="true">{}{}</button>"#, look::svg("reset"), w::BK_BTN) }
/// 통합정보 자리의 제목 줄에 단추 (자리를 나눈 바로 뒤)
pub fn wire_info() {
    let s = create("style", ""); s.set_text_content(Some(CSS)); doc().head().unwrap().append_child(&s).ok();
    for sec in SECS {
        let Some(h) = q(&format!("#{}", sec)) else { continue };
        let b = create("button", "bk off");
        b.set_attribute("type", "button").ok(); b.set_attribute("data-ibk", sec).ok(); b.set_attribute("aria-disabled", "true").ok();
        b.set_inner_html(&format!("{}{}", look::svg("reset"), w::BK_BTN));
        h.append_child(&b).ok();
        listen::<MouseEvent>(&b, "click", None, move |_| ask_sec(sec.to_string()));
    }
}
/// 보관한 바로 뒤에 불림 — 손을 멈춘 뒤 한 번만 셈
pub fn soon() {
    if !READY.with(|r| r.get()) { return; }
    let c = Closure::once_into_js(|| { WAIT.with(|w| w.set(0)); mark(); });
    if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 350) { let old = WAIT.with(|w| w.replace(id)); if old != 0 { win().clear_timeout_with_handle(old); } }
}
fn set_btn(b: &Element, off: bool, tip: &str) {
    if has(b, "off") != off { cls(b, "off", off); }
    b.set_attribute("aria-disabled", if off { "true" } else { "false" }).ok();
    if b.get_attribute("title").as_deref() != Some(tip) { b.set_attribute("title", tip).ok(); }
}
fn mark() {
    let Some(ch) = with(|a| changed_pages(a)) else { soon(); return };
    let first = first_order();
    let new: Vec<bool> = pgl::current().iter().map(|r| !first.iter().any(|x| x.id == r.id)).collect();
    let (lost, t) = (LOST.with(|l| l.get()), when());
    for b in qa(".pgops [data-pg=\"back\"]") {
        let Some(p) = b.closest(".pwrap").ok().flatten().and_then(|w| w.query_selector(".sheet").ok().flatten()).and_then(|s| data(&s, "p").parse::<usize>().ok()) else { continue };
        let y = if lost { w::BK_LOST } else if new.get(p).copied().unwrap_or(true) { w::BK_NEW } else if !ch.contains(&p) { w::BK_SAME } else { "" };
        set_btn(&b, !y.is_empty(), &if y.is_empty() { w::bk_tip(&t) } else { y.to_string() });
    }
    for b in qa("[data-ibk]") { let y = why_sec(&data(&b, "ibk")); set_btn(&b, !y.is_empty(), &if y.is_empty() { w::bk_tip_i(&t) } else { y.to_string() }); }
}
const CSS: &str = "button.bk.off{opacity:.42;cursor:default}.pgops button.bk{gap:4px;padding:0 7px;font-size:11.5px;white-space:nowrap}\
.ipane>h2{position:relative}.ipane>h2>button.bk{float:right;display:inline-flex;align-items:center;gap:5px;font:inherit;font-size:12px;font-weight:500;line-height:1;border:1px solid var(--rule);background:var(--card,#fff);color:var(--ink2);border-radius:6px;padding:5px 10px;margin:0 0 0 12px;cursor:pointer;white-space:nowrap}\
.ipane>h2>button.bk svg{width:14px;height:14px}.ipane>h2>button.bk:not(.off):hover{border-color:var(--ink2);color:var(--ink)}";

/// 시험용: 다르다고 보는 페이지 · 자리와 그 까닭
#[wasm_bindgen]
pub fn debug_back() -> String {
    with(|a| { let f = first(a); let ks: Vec<Value> = f.as_ref().map(|f| super::changed_cells(f, &a.s).into_iter().filter(|k| !same_cell(f, &a.s, k)).map(|k| json!([k, f.dat.get(&k), a.s.dat.get(&k), f.sty.get(&k), a.s.sty.get(&k), f.geo.get(&k), a.s.geo.get(&k)])).collect()).unwrap_or_default(); let mut p: Vec<usize> = changed_pages(a).into_iter().collect(); p.sort(); json!({"페이지": p, "칸": ks}) }).map(|mut v| { v["자리"] = json!(SECS.iter().filter(|s| changed_sec(s)).collect::<Vec<_>>()); v["때"] = json!(WHEN.with(|t| t.get())); v.to_string() }).unwrap_or_default()
}
