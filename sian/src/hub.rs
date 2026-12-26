//! v2.6.3 (B) 화면 편집 묶음 — 새 기능들을 lib.rs에 한두 줄로만 이어 붙이는 곳
//! - 배치표에서 읽은 처음 값(서식 있는 글 · 머리 칸 · 잠금)
//! - 그린 뒤 한 번에: 머리 칸 · 서식 있는 글 · 잠금 표시 · 여러 칸 표시
//! - 잠금(자유 · 글만 · 잠김) 표시와 고른 칸 패널의 잠금 줄
use super::*;

type Orig = (BTreeMap<String, Value>, BTreeMap<String, Value>, BTreeMap<String, String>);
thread_local! { static ORIG: RefCell<Orig> = RefCell::new(Default::default()); }

pub const LOCKS: [&str; 4] = ["자유", "꾸밈만", "글만", "잠김"];

/// 창에 「먼저 듣기」(capture) — 기존 문서 듣기보다 먼저 받아 막을 수 있음
pub fn cap<E: JsCast + wasm_bindgen::convert::FromWasmAbi + 'static>(ev: &str, f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    let o = web_sys::AddEventListenerOptions::new();
    o.set_capture(true);
    if ev == "wheel" { o.set_passive(false); } // v2.6.16 창의 휠은 그냥 두면 막을 수 없어 화면이 함께 굴러감
    let _ = win().add_event_listener_with_callback_and_add_event_listener_options(ev, c.as_ref().unchecked_ref(), &o);
    c.forget();
}

/// 배치표(P-002가 다시 만든 것)에 남은 서식 있는 글 · 머리 칸 · 잠금 → 처음 값
pub fn init(plan: &Value) {
    let (mut rt, mut hd, mut lock) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for (pi, pg) in plan["쪽"].as_array().into_iter().flatten().enumerate() {
        if pg["머리"].is_object() { hd.insert(pi.to_string(), pg["머리"].clone()); }
        if let Some(l) = pg["잠금"].as_str().filter(|l| LOCKS[1..].contains(l)) { lock.insert(format!("p{}", pi), l.to_string()); }
        for (bi, b) in pg["블록"].as_array().into_iter().flatten().enumerate() {
            let k = format!("{}_{}", pi, bi);
            if b["서식글"].is_array() { rt.insert(k.clone(), b["서식글"].clone()); }
            if let Some(l) = b["잠금"].as_str().filter(|l| LOCKS[1..].contains(l)) { lock.insert(k, l.to_string()); }
        }
    }
    ORIG.with(|o| *o.borrow_mut() = (rt, hd, lock));
    style::init(plan);
}
pub fn orig_hd() -> BTreeMap<String, Value> { ORIG.with(|o| o.borrow().1.clone()) }
pub fn orig() -> Orig { ORIG.with(|o| o.borrow().clone()) }
/// 서식 있는 글 · 잠금이 처음과 다르면 손본 칸
pub fn edited(a: &App, k: &str) -> bool {
    ORIG.with(|o| { let o = o.borrow(); a.s.rt.get(k) != o.0.get(k) || a.s.lock.get(k) != o.2.get(k) })
}
pub fn on_select(k: &str) { hd::unselect_quiet(); multi::on_select(k); }

/// 칸 · 쪽 잠금 단계 (칸과 쪽 중 센 쪽)
pub fn lock_of(s: &St, k: &str, page: usize) -> &'static str {
    let g = |x: Option<&String>| x.map(|s| s.as_str()).unwrap_or("자유").to_string();
    pas_core::doc::lock_join(&g(s.lock.get(k)), &g(s.lock.get(&format!("p{}", page))))
}
/// 잠금이 막는 일이면 까닭을 알리고 true — 움직임을 시작하기 전에 봄 (작가 12-26: 「아예 동작권한을 잠궈버리는쪽으로」)
/// look = 꾸밈으로 치는 일(맞춤 · 조각 설정)이라 「꾸밈만」에서도 됨
pub fn barred(a: &App, k: &str, look: bool) -> bool {
    let l = lock_of(&a.s, k, a.page_of(k));
    if l == "자유" || (look && l == "꾸밈만") { return false; }
    toast(super::words::lock_move_toast(l)); true
}
/// 고른 칸이 모두 막혔으면 알리고 true
pub fn all_barred(a: &App, look: bool) -> bool {
    let ks = super::multi::targets(a);
    let ok = |k: &String| { let l = lock_of(&a.s, k, a.page_of(k)); l == "자유" || (look && l == "꾸밈만") };
    !ks.is_empty() && !ks.iter().any(ok) && barred(a, &ks[ks.len() - 1], look)
}
/// 고른 칸들의 그림 맞춤. 꾸밈만 고칠 수 있는 칸은 보던 자리를 그대로 둠
pub fn fit_to(a: &mut App, v: Value) {
    if all_barred(a, true) { return; }
    kan::prop_change(a, |a, k| {
        let l = lock_of(&a.s, k, a.page_of(k));
        if l != "자유" && l != "꾸밈만" { return; }
        kan::sty_set(a, k, "fit", v.clone());
        if l == "자유" { let r = a.img_of(k).map(|s| turn::of(a, k, &s)).unwrap_or(0); turn::fresh(a, k, r); }
    });
    kan::draw_prop(a);
}
pub fn lock_html(s: &St, target: &str, title: &str) -> String {
    let cur = s.lock.get(target).map(|x| x.as_str()).unwrap_or("자유");
    let mut h = format!(r#"<div class="pg2 seg3 lkrow"><span class="sl">{}</span>"#, title);
    for (l, btn, tip, _, _, _) in super::words::LOCKS { h += &format!(r#"<button class="sdbtn{}" data-lk="{}|{}" title="{}">{}</button>"#, if l == cur { " on" } else { "" }, esc(target), l, tip, btn); }
    h + "</div>"
}
pub fn set_lock(a: &mut App, target: &str, lv: &str) {
    a.snap();
    if lv == "자유" { a.s.lock.remove(target); } else { a.s.lock.insert(target.into(), lv.into()); }
    a.render_all(); a.save();
    if hd::selected().is_some() { kan::draw_prop(a); } else { kan::draw_prop(a); }
    toast(super::words::lock_row(lv).3);
}

/// 다 그린 뒤 한 번에 (render_all 끝)
pub fn after_render(a: &App) {
    rule::remember(a); let doc_wide = !lazy::filling() && !super::only_some(); // 칸만 바뀌었으면 번호 · 규칙 · 색은 그대로
    if doc_wide { bundle::renumber(); } // v2.6.4 쪽번호 (머리 틀의 번호 칸이 씀)
    if doc_wide && doc().active_element().map(|e| e.closest("#ruleEd").ok().flatten().is_none()).unwrap_or(true) { rule::draw_with(a); }
    hd::apply(a);
    if doc_wide || !lazy::filling() && pal::moved(a.cur) { pal::apply_at(a.cur); } // v2.6.13 색 프리셋
    rt::apply(a);
    for el in lazy::passed().iter().flat_map(|s| qa_in(s, ".blk[data-k]")) {
        let k = data(&el, "k");
        let lv = lock_of(&a.s, &k, a.page_of(&k));
        let ic = el.query_selector(":scope > .lkic").ok().flatten();
        cls(&el, "lk1", lv == "글만"); cls(&el, "lk2", lv == "잠김"); cls(&el, "lk3", lv == "꾸밈만");
        match (lv, ic) {
            ("자유", Some(i)) => i.remove(),
            ("자유", None) => {}
            (l, i) => {
                let i = i.unwrap_or_else(|| { let e = create("div", "lkic"); el.append_child(&e).ok(); e });
                let w = super::words::lock_row(l);
                i.set_text_content(Some(w.4));
                i.set_attribute("title", w.5).ok();
            }
        }
    }
    multi::marks(a);
}

/// 배치표로 내보낼 때: 쪽 머리 · 쪽 잠금
pub fn put_plan(a: &App, out: &mut Value) {
    let Some(pages) = out["쪽"].as_array_mut() else { return };
    for (pi, pg) in pages.iter_mut().enumerate() {
        let Some(o) = pg.as_object_mut() else { continue };
        o.remove("머리"); o.remove("잠금");
        if let Some(h) = a.s.hd.get(&pi.to_string()).filter(|h| h.as_object().map(|x| !x.is_empty()).unwrap_or(false)) { o.insert("머리".into(), h.clone()); }
        if let Some(l) = a.s.lock.get(&format!("p{}", pi)) { o.insert("잠금".into(), json!(l)); }
    }
}

/// 위 줄 단추 (다시 하기 · 검사) — 시안틀은 그대로 두고 화면이 끼워 넣음
fn add_buttons() {
    if let Some(u) = q("#bUndo") {
        if q("#bRedo").is_none() {
            let b = create("button", ""); b.set_id("bRedo"); b.set_text_content(Some("다시 하기")); b.set_attribute("title", "되돌린 것을 다시 (Ctrl+Y · Ctrl+Shift+Z)").ok();
            if let Some(p) = u.parent_node() { p.insert_before(&b, u.next_sibling().as_ref()).ok(); }
            listen::<MouseEvent>(&b, "click", None, |_| rec::redo());
        }
    }
    if let Some(o) = q("#bOut") {
        if q("#bChk").is_none() {
            let b = create("button", ""); b.set_id("bChk"); b.set_text_content(Some("검사")); b.set_attribute("title", "글 넘침 · 페이지 밖 · 겹침 · 작은 글자 · 빈 칸을 찾아 목록으로").ok();
            if let Some(p) = o.parent_node() { p.insert_before(&b, Some(&o)).ok(); }
            listen::<MouseEvent>(&b, "click", None, |_| chk::toggle());
        }
    }
}

pub fn wire() {
    add_buttons();
    with(|a| rec::init(a));
    hd::wire();
    tbl::wire();
    rt::wire();
    style::wire();
    multi::wire();
    inner::wire();
    chk::wire();
    wire_panel();
    wire_card();
    if let Some(side) = q("#side") {
        listen::<MouseEvent>(&side, "click", None, |e| {
            let Some(b) = closest(&e.target(), "[data-lk]") else { return };
            let v = data(&b, "lk");
            let Some((t, l)) = v.rsplit_once('|') else { return };
            let (t, l) = (t.to_string(), l.to_string());
            with(|a| {
                // 여러 칸을 골랐으면 모두에
                let ts: Vec<String> = if t.starts_with('p') { vec![t.clone()] } else { multi::targets(a) };
                if ts.len() <= 1 { set_lock(a, &t, &l); return; }
                a.snap();
                for x in &ts { if l == "자유" { a.s.lock.remove(x); } else { a.s.lock.insert(x.clone(), l.clone()); } }
                a.render_all(); a.save(); kan::draw_prop(a);
                toast(&format!("고른 칸 {}개 잠금: {}", ts.len(), l));
            });
        });
    }
}

// ───────────────────────── 시험용 ─────────────────────────
#[wasm_bindgen]
pub fn debug_records() -> String { rec::records().to_string() }
#[wasm_bindgen]
pub fn debug_check() -> String { chk::run_list().to_string() }
#[wasm_bindgen]
pub fn debug_multi(ks: String) { multi::set_many(ks.split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()); }
#[wasm_bindgen]
pub fn debug_header(p: usize) { hd::select(p); }

// ───────────────────────── 고른 칸 패널 조각 (그림 · 표 · 잠금) ─────────────────────────
/// 그림 칸: 맞춤 · 둥글기 · 진하기 (E10)
pub fn img_html(a: &App, k: &str) -> String {
    let st = super::v269::sty_opt(a, k).unwrap_or(Value::Null);
    let fit = st["fit"].as_str().unwrap_or("");
    let on = |c: bool| if c { " on" } else { "" };
    format!(r#"<div class="kp-sec">그림 <small>출력에도 그대로</small></div>
<div class="pg2 seg3"><span class="sl">맞춤</span><button class="sdbtn{}" data-im="fit|" title="배치표대로">기본</button><button class="sdbtn{}" data-im="fit|채우기" title="칸을 꽉 채움 (넘치는 곳은 잘림)">채우기</button><button class="sdbtn{}" data-im="fit|다 보이기" title="그림 전체가 보이게 (빈 곳이 남을 수 있음)">다 보이기</button></div>
<div class="pg2"><label class="pf2" title="칸 모서리를 둥글게 (0 = 각진 모서리)">둥글기<input type="number" min="0" max="30" step="0.5" data-ik="rad" value="{}" placeholder="0"><i>mm</i></label><label class="pf2" title="100 = 그대로 · 낮을수록 흐리게">진하기<input type="number" min="0" max="100" step="5" data-ik="op" value="{}" placeholder="100"><i>%</i></label></div>"#,
        on(fit.is_empty()), on(fit == "채우기"), on(fit == "다 보이기"),
        st["rad"].as_f64().map(|v| v.to_string()).unwrap_or_default(), st["op"].as_f64().map(|v| v.to_string()).unwrap_or_default())
}
/// 표로 고칠 수 있는 칸이면 「표」 부분
pub fn tbl_html(a: &App, k: &str) -> String {
    let d = a.s.dat.get(k).cloned().unwrap_or(Value::Null);
    let dk = sv(&d["종류"]);
    let baked = blk(k).map(|el| el.query_selector(":scope > .mx, :scope > .toc, :scope > .dl").ok().flatten().is_some()).unwrap_or(false) && dk.is_empty();
    let flat = tbl::is_flat(&dk);
    let rawk = tbl::RAWK.contains(&dk.as_str());
    let tblk = a.kind_of(k) == "tbl" && dk.is_empty();
    if !(baked || flat || rawk || tblk) { return String::new(); }
    let mut h = String::from(r#"<div class="kp-sec">표 <small>두 번 눌러 칸 고치기 · Tab · Enter로 옮김 · 오른쪽 클릭 = 줄 · 열</small></div><div class="pg2">"#);
    h += &format!(r#"<button class="sdbtn pri" data-tb="edit" title="{}">{}</button>"#,
        if rawk { "엑셀에서 읽은 원래 표를 펴서 칸마다 고칩니다 (그림은 고친 값으로 다시 계산)" } else { "표의 칸을 하나씩 고칩니다 (모양은 그대로)" },
        if rawk { "원래 표 고치기" } else if baked || tblk { "표로 바꿔 칸마다 고치기" } else { "표 고치기" });
    if d["파일"].is_string() { h += r#"<button class="sdbtn" data-tb="reread" title="엑셀 파일을 다시 골라 표를 덮어씁니다 (시안을 다시 만들 때도 엑셀에서 다시 읽음)">엑셀 다시 읽기</button>"#; }
    h += "</div>";
    h += &inner::tbl_html(&d);
    if d["손봄"].as_bool() == Some(true) { h += r#"<div class="tsov">엑셀과 이어진 표를 화면에서 고쳤습니다 — 다시 만들어도 엑셀로 덮지 않습니다 (「엑셀 다시 읽기」를 누르면 덮음)</div>"#; }
    h
}
/// 잠금 줄 (칸 · 이 쪽)
pub fn lock_rows(a: &App, k: &str) -> String {
    let p = a.page_of(k);
    let mut h = String::from(r#"<div class="kp-sec">잠금 <small>잠김 = 못 고침 · 글만 = 글만 고침</small></div>"#);
    h += &lock_html(&a.s, k, "이 칸");
    if p != usize::MAX { h += &lock_html(&a.s, &format!("p{}", p), &format!("{}페이지 전체", p + 1)); }
    h
}
fn wire_panel() {
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-im]") {
            let v = data(&b, "im");
            let Some((key, val)) = v.split_once('|') else { return };
            let (key, val) = (key.to_string(), val.to_string());
            if key == "fit" { with(|a| fit_to(a, if val.is_empty() { Value::Null } else { json!(val) })); }
            return;
        }
        if let Some(b) = closest(&t, "[data-tb]") {
            let op = data(&b, "tb");
            let Some(k) = with(|a| a.sel.clone()).flatten() else { return };
            match op.as_str() {
                "edit" => tbl::start_edit(&k),
                _ => {
                    with(|a| { kan::prop_change(a, |a, k| { if let Some(o) = a.s.dat.get_mut(k).and_then(|d| d.as_object_mut()) { o.remove("손봄"); } }); kan::draw_prop(a); });
                    toast("시안을 다시 만들 때 엑셀에서 다시 읽습니다 — 지금 바로 바꾸려면 파일을 고르세요");
                    spawn_local(async { if let Some(f) = q("#kpFile") { let _ = he(&f).click(); } }); // 듣는 중에 바로 누르면 같은 듣기가 다시 불림
                }
            }
        }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(key) = t.get_attribute("data-ik") else { return };
        let v = t.value().trim().parse::<f64>().ok();
        let v = match (key.as_str(), v) { ("op", Some(x)) if x >= 100.0 => None, ("rad", Some(x)) if x <= 0.0 => None, (_, x) => x.map(|x| x.clamp(0.0, 100.0)) };
        with(|a| { kan::prop_change(a, |a, k| kan::sty_set(a, k, &key, v.map(|x| json!(x)).unwrap_or(Value::Null))); kan::draw_prop(a); });
    });
}

// ───────────────────────── 그림 칸 위 글 (프로젝트 카드 · 그림 설명) 두 번 눌러 고치기 (U3) ─────────────────────────
const CARD_F: [(&str, &str, usize); 4] = [("no", "ctno", 0), ("nm", "ctnm", 1), ("rs", "ctrs", 2), ("rz", "ctrz", 3)];
fn card_field(e: &Element) -> Option<(&'static str, usize)> { CARD_F.iter().find(|(c, _, _)| has(e, c)).map(|(_, k, i)| (*k, *i)) }
pub fn wire_card() {
    cap::<MouseEvent>("dblclick", |e| {
        let t = e.target();
        let Some(el) = closest(&t, ".blk[data-k]") else { return };
        // 칸을 끌던 손잡이 때문에 대상이 칸 자체로 오면 누른 자리의 요소로
        let hit = doc().element_from_point(e.client_x() as f32, e.client_y() as f32).filter(|x| el.contains(Some(x)));
        let Some(f) = hit.and_then(|h| h.closest(".card > div").ok().flatten()) else { return };
        if card_field(&f).is_none() { return; }
        let k = data(&el, "k");
        e.stop_propagation(); e.prevent_default();
        if with(|a| lock_of(&a.s, &k, a.page_of(&k)) != "자유").unwrap_or(false) { toast("잠긴 칸이라 고칠 수 없습니다 — 고른 칸 → 잠금에서 「자유」"); return; }
        f.set_attribute("contenteditable", "true").ok();
        let _ = he(&f).focus();
        if let Ok(Some(s)) = win().get_selection() { let _ = s.select_all_children(&f); }
    });
    cap::<KeyboardEvent>("keydown", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("contenteditable").as_deref() != Some("true") || t.closest(".blk > .card").ok().flatten().is_none() { return; }
        if (e.key() == "Enter" && !e.shift_key()) || e.key() == "Escape" { e.prevent_default(); e.stop_propagation(); let _ = he(&t).blur(); }
    });
    cap::<web_sys::FocusEvent>("focusout", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("contenteditable").as_deref() != Some("true") || t.closest(".blk > .card").ok().flatten().is_none() { return; }
        let Some((key, i)) = card_field(&t) else { return };
        e.stop_propagation();
        t.set_attribute("contenteditable", "false").ok();
        let v = he(&t).inner_text().replace('\n', " ").trim().to_string();
        let Some(el) = t.closest(".blk[data-k]").ok().flatten() else { return };
        let k = data(&el, "k");
        spawn_local(async move {
            with(|a| {
                let (cur, inh, _) = kan::cap_vals(a, &k);
                if cur[i] == v { a.render_all(); return; }
                a.snap();
                kan::sty_set(a, &k, key, if v == inh[i] { Value::Null } else { json!(v) });
                if let Some(c) = blk(&k).and_then(|b| b.query_selector(":scope > .card").ok().flatten()) { c.remove_attribute("data-sig").ok(); }
                a.render_all(); a.save(); kan::draw_prop(a);
            });
        });
    });
}
