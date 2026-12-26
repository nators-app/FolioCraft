//! 보이는 페이지와 앞뒤 몇 장만 그림 — 200~300장 문서도 가볍게
//! 시트와 칸의 틀(.blk)은 늘 있고, 칸의 속(그림 · 표 · 도형 · 서식 글)은 가까이 왔을 때 채움
//! 채운 시트에는 data-lz, 화면 가까이 있는 시트에는 data-io 를 붙임 (페이지 번호는 바뀔 수 있으므로 요소에 적음)
//! 인쇄 · 내보내기 · 찾기 · 검사처럼 모두 있어야 하는 일은 앞에서 all()
use super::*;
use std::cell::Cell;

thread_local! {
    /// 이번에 그릴 페이지 (None = 모두)
    static PASS: RefCell<Option<HashSet<usize>>> = const { RefCell::new(None) };
    /// 그 페이지들의 시트
    static HERE: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
    /// 모두 채워 둔 채로 (인쇄 창)
    static ALL: Cell<bool> = const { Cell::new(false) };
    /// 방금 바뀐 칸이 있는 페이지 (몇 장뿐이면 멀어도 바로 채움)
    static HOT: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
    static LATER: Cell<bool> = const { Cell::new(false) };
    /// 채우는 중 (문서 전체에 걸친 셈은 건너뜀)
    static FILL: Cell<bool> = const { Cell::new(false) };
    static OBS: RefCell<Option<web_sys::IntersectionObserver>> = const { RefCell::new(None) };
}
/// 채운 채로 두는 페이지 수 (넘으면 먼 것부터 속을 비움)
const KEEP: usize = 24;
/// 한 번에 채우는 시간 (넘으면 화면을 먼저 보이고 이어서)
const SLICE_MS: f64 = 40.0;

fn sheets() -> Vec<Element> { qa("#pages .sheet[data-p]") }
/// data-tx = 글(칸 글 · 이름 · 머리)은 지금 것과 같음 — 속을 비워도 남음
fn fresh(sh: &Element) { for t in ["data-lz", "data-tx"] { sh.set_attribute(t, "1").ok(); } }
fn stale(sh: &Element) { for t in ["data-lz", "data-tx"] { sh.remove_attribute(t).ok(); } }
/// 그리는 동안에는 화면 밖 페이지도 자리를 셈하게 (글자수 · 넘침을 재는 일이 맞게 나옴)
fn open_up(l: &[Element], on: bool) { for s in l { if on { s.set_attribute("data-fl", "1").ok(); } else { s.remove_attribute("data-fl").ok(); } } }
fn p_of(sh: &Element) -> usize { data(sh, "p").parse().unwrap_or(usize::MAX) }
pub fn keep_all() { ALL.with(|x| x.set(true)); }
pub fn is_all() -> bool { ALL.with(|x| x.get()) }
pub fn filling() -> bool { FILL.with(|f| f.get()) }
/// 이번 그리기에 드는 페이지인가
pub fn pass(p: usize) -> bool { PASS.with(|x| x.borrow().as_ref().map(|s| s.contains(&p)).unwrap_or(true)) }
pub fn pass_sheet(sh: &Element) -> bool { PASS.with(|x| x.borrow().is_none()) || pass(p_of(sh)) }
/// 인적사항 값을 넣을 곳: 가까운 페이지와 페이지 이름 줄
pub fn seen() -> Vec<Element> { qa(if ALL.with(|x| x.get()) || OBS.with(|o| o.borrow().is_none()) { "#pages .sheet[data-lz], #pages .pcap" } else { "#pages .sheet[data-io], #pages .sheet.cur, #pages .pcap" }) }
/// 이번 그리기에 드는 시트들
pub fn passed() -> Vec<Element> { if PASS.with(|x| x.borrow().is_some()) { HERE.with(|h| h.borrow().clone()) } else { qa(".sheet[data-p]") } }

/// 그리기 앞에서: 가까운 페이지만 고르고, 먼 페이지는 「낡음」으로 (가까이 오면 다시 채움)
pub fn begin(a: &App, only: Option<&HashSet<String>>) {
    if filling() { return; }
    let touched: Option<HashSet<usize>> = only.map(|ks| ks.iter().map(|k| a.page_of(k)).collect());
    let (mut now, mut here, all) = (HashSet::new(), vec![], ALL.with(|x| x.get()));
    let sel = a.sel.as_ref().map(|k| a.page_of(k));
    for sh in sheets() {
        let p = p_of(&sh);
        let near = all || p == a.cur || sel == Some(p) || sh.has_attribute("data-io");
        match &touched {
            // 바뀐 칸만 그릴 때, 아직 채우지 않은 페이지는 그대로 둠 (채울 때 통째로 그림)
            Some(t) => if near && sh.has_attribute("data-lz") { now.insert(p); here.push(sh); } else if t.contains(&p) { stale(&sh); },
            None => if near { fresh(&sh); now.insert(p); here.push(sh); } else { stale(&sh); },
        }
    }
    HOT.with(|h| *h.borrow_mut() = touched.filter(|t| t.len() <= 3).unwrap_or_default());
    PASS.with(|x| *x.borrow_mut() = Some(now));
    open_up(&here, true);
    HERE.with(|h| *h.borrow_mut() = here);
}
/// 그리기 끝: 가까운데 비어 있는 페이지를 채움
pub fn end(a: &App) {
    handles::sync_out();
    if filling() { return; }
    PASS.with(|x| *x.borrow_mut() = None);
    open_up(&HERE.with(|h| std::mem::take(&mut *h.borrow_mut())), false);
    touch(a);
}
fn fill(a: &App, l: &[Element]) {
    if l.is_empty() { return; }
    PASS.with(|x| *x.borrow_mut() = Some(l.iter().map(p_of).collect()));
    HERE.with(|h| *h.borrow_mut() = l.to_vec());
    open_up(l, true);
    FILL.with(|f| f.set(true));
    // 바뀐 칸만 그리던 중이어도 비어 있던 페이지는 통째로 (아니면 옛 칸이 남은 채 「다 그림」이 됨)
    let only = ONLY.with(|o| o.borrow_mut().take());
    a.render_all();
    ONLY.with(|o| *o.borrow_mut() = only);
    FILL.with(|f| f.set(false));
    PASS.with(|x| *x.borrow_mut() = None);
    for sh in l { fresh(sh); }
    open_up(l, false);
    person::paint_in(l);
}
/// 비어 있는 가까운 페이지를 채움. 오래 걸리면 화면을 먼저 보이고 이어서
pub fn touch(a: &App) {
    if OBS.with(|o| o.borrow().is_none()) && !ALL.with(|x| x.get()) { return; }
    let t0 = now_ms();
    let mut l = need(a);
    // 지금 페이지부터
    l.sort_by_key(|s| p_of(s).abs_diff(a.cur));
    let n = l.len();
    for (i, sh) in l.iter().enumerate() {
        fill(a, std::slice::from_ref(sh));
        if i + 1 < n && now_ms() - t0 > SLICE_MS { later(); return; }
    }
    trim(a);
}
fn need(a: &App) -> Vec<Element> {
    let all = ALL.with(|x| x.get());
    let sel = a.sel.as_ref().map(|k| a.page_of(k));
    qa("#pages .sheet[data-p]:not([data-lz])").into_iter().filter(|s| all || s.has_attribute("data-io") || { let p = p_of(s); p == a.cur || sel == Some(p) || HOT.with(|h| h.borrow().contains(&p)) }).collect()
}
fn later() {
    if LATER.with(|l| l.replace(true)) { return; }
    let c = Closure::once_into_js(|| { LATER.with(|l| l.set(false)); with(|a| touch(a)); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
}
/// 이 페이지를 바로 채움 (칸을 고르거나 찾아가기 앞에서)
pub fn one(a: &App, p: usize) {
    if filling() || OBS.with(|o| o.borrow().is_none()) { return; }
    if let Some(s) = sheet_of(p).filter(|s| !s.has_attribute("data-lz")) { fill(a, &[s]); }
}
/// 이 시트들을 모두 채움 (내보내기)
pub fn some(l: &[Element]) { with(|a| fill(a, &l.iter().filter(|s| !s.has_attribute("data-lz")).cloned().collect::<Vec<_>>())); imgq::flush(l); }
/// 모든 페이지를 채움 (인쇄 · 검사)
pub fn all(a: &App) { if !filling() { fill(a, &qa("#pages .sheet[data-p]:not([data-lz])")); imgq::flush(&sheets()); } }

thread_local! { static WROTE: RefCell<(HashSet<String>, BTreeMap<String, Value>)> = RefCell::new((HashSet::new(), BTreeMap::new())); }
/// 먼 페이지도 고친 글 · 이름은 바로 맞춤 (그림 · 표 · 도형은 가까이 왔을 때) — 고친 칸만이라 가벼움
pub fn far_texts(a: &App) {
    if filling() || ALL.with(|x| x.get()) { return; }
    let now: HashSet<String> = a.s.txt.keys().chain(a.s.rt.keys()).chain(a.s.lab.keys()).cloned().collect();
    let was = WROTE.with(|w| std::mem::replace(&mut w.borrow_mut().0, now.clone()));
    for k in now.union(&was).filter(|k| super::want(k) && a.live(k) && !pass(a.page_of(k))) {
        let Some(el) = blk(k) else { continue };
        if let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() {
            match a.s.rt.get(k) {
                Some(v) => { let h = rt::html(&rt::from_runs(v)); if tx.inner_html() != h { tx.set_inner_html(&h); } }
                None => { let t = kan::text_of(a, k); if tx.text_content().unwrap_or_default() != t { tx.set_text_content(Some(&t)); } }
            }
        }
        let lab = a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() });
        if let Some(lt) = el.query_selector(":scope > .lab .lt").ok().flatten() { if lt.text_content().unwrap_or_default() != lab { lt.set_text_content(Some(&lab)); } }
    }
}
/// 머리를 그릴 시트: 이번에 그릴 페이지와, 멀어도 머리를 고친(또는 방금 되돌린) 페이지
pub fn heads(a: &App) -> Vec<Element> {
    let mut l = passed();
    if filling() || PASS.with(|x| x.borrow().is_none()) { return l; }
    let o = hub::orig_hd();
    let now: BTreeMap<String, Value> = a.s.hd.iter().filter(|(k, v)| o.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let was = WROTE.with(|w| std::mem::replace(&mut w.borrow_mut().1, now.clone()));
    let ks: HashSet<&String> = now.keys().chain(was.keys()).filter(|k| now.get(*k) != was.get(*k)).collect();
    l.extend(ks.into_iter().filter_map(|k| k.parse().ok()).filter(|p| !pass(*p)).filter_map(sheet_of));
    l
}

/// 모든 페이지의 글이 지금 것이게 (찾기)
pub fn texts(a: &App) { if !filling() { fill(a, &qa("#pages .sheet[data-p]:not([data-tx])")); } }

/// 멀리 있는 채운 페이지의 속을 비움 — 오래 넘겨 보아도 무거워지지 않게
fn trim(a: &App) {
    // 내보내는 동안은 재고 있는 페이지를 비우지 않음
    if ALL.with(|x| x.get()) || doc().body().map(|b| has(&b, "xp") || has(&b, "prt")).unwrap_or(true) { return; }
    let full = qa("#pages .sheet[data-lz]");
    if full.len() <= KEEP + 8 { return; }
    let act = doc().active_element();
    let sel = a.sel.as_ref().map(|k| a.page_of(k));
    let mut far: Vec<(usize, Element)> = full.iter().filter(|s| !s.has_attribute("data-io") && act.as_ref().map(|x| !s.contains(Some(x))).unwrap_or(true)).map(|s| (p_of(s), s.clone()))
        .filter(|(p, _)| *p != a.cur && sel != Some(*p)).collect();
    far.sort_by_key(|(p, _)| std::cmp::Reverse(p.abs_diff(a.cur)));
    for (_, s) in far.into_iter().take(full.len() - KEEP) {
        s.remove_attribute("data-lz").ok();
        for x in qa_in(&s, ".blk > .dat, .blk > img.fill, .gridov") { x.remove(); }
    }
}

/// 화면 가까이 온 페이지를 지켜봄 (위아래로 화면 한 장 반까지)
pub fn wire() {
    if ALL.with(|x| x.get()) { return; }
    let cb = Closure::<dyn FnMut(Array)>::new(|es: Array| {
        let mut n = 0;
        for e in es.iter().filter_map(|e| e.dyn_into::<web_sys::IntersectionObserverEntry>().ok()) {
            let t = e.target();
            if e.is_intersecting() { t.set_attribute("data-io", "1").ok(); n += 1; } else { t.remove_attribute("data-io").ok(); }
        }
        if n > 0 { with(|a| touch(a)); imgq::kick(); }
    });
    let o = web_sys::IntersectionObserverInit::new();
    o.set_root(view::board().as_ref());
    o.set_root_margin("150% 100%"); // 옆은 용지 밖으로 멀리 나간 칸 때문
    if let Ok(ob) = web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &o) {
        for s in sheets() { ob.observe(&s); }
        OBS.with(|x| *x.borrow_mut() = Some(ob));
        if let Some(b) = doc().body() { cls(&b, "lz", true); }
    } else { keep_all(); }
    cb.forget();
    // 이 창에서 바로 인쇄(Ctrl+P)해도 모든 페이지가 나오게
    let c = Closure::<dyn FnMut()>::new(|| { with(|a| all(a)); });
    let _ = win().add_event_listener_with_callback("beforeprint", c.as_ref().unchecked_ref());
    c.forget();
}
/// 새로 만든 시트도 지켜봄 (이미 보고 있으면 그대로)
pub fn watch(sh: &Element) { OBS.with(|o| if let Some(o) = o.borrow().as_ref() { o.observe(sh); }); }
/// 켤 때: 지켜보기 앞에 화면에 걸친 페이지를 표시
pub fn first() {
    let h = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0);
    let l: Vec<(Element, web_sys::DomRect)> = sheets().into_iter().map(|s| { let r = s.get_bounding_client_rect(); (s, r) }).collect();
    for (s, r) in l { if r.width() > 0.0 && r.bottom() > -h * 0.2 && r.top() < h * 1.2 { s.set_attribute("data-io", "1").ok(); } }
}
