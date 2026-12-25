//! v2.6.16 그룹 · 칸 등록 (작가 12-24: 「Ctrl+G 로 그룹 묶기(그룹묶어도 더블클릭해서 개별편집가능) Ctrl+Shift+G로 오브젝트로 묶기(칸 등록)」)
//! - 그룹 = 같은 쪽에서 꾸밈 gp(묶음 이름)가 같은 칸들. 새 문서 칸을 만들지 않고 꾸밈으로 담겨 배치표에도 그대로 굳음
//! - 하나를 누르면 그룹 전체가 골라짐 · 두 번 누르면 그룹 안으로 들어가 그 칸만 · Esc 나 그룹 밖을 누르면 나옴
//! - 칸 등록 = 「내 견본」에 담고(글도 함께, 그림 자리는 비움) 지금 칸들은 그룹으로. 그룹을 풀거나 칸을 지워도 견본은 남음
use super::*;
use super::words as w;

thread_local! {
    /// 들어가 있는 그룹 (쪽, 이름)
    static IN: RefCell<Option<(usize, String)>> = const { RefCell::new(None) };
}

pub fn name_of(a: &App, k: &str) -> Option<String> { a.s.sty.get(k).and_then(|s| s["gp"].as_str()).filter(|g| !g.is_empty()).map(|g| g.to_string()) }
/// 한 그룹인 칸들 (둘보다 적으면 그룹이 아님)
pub fn members(a: &App, k: &str) -> Vec<String> {
    let Some(g) = name_of(a, k) else { return vec![] };
    let v: Vec<String> = a.page_keys(a.page_of(k)).into_iter().filter(|x| a.live(x) && name_of(a, x).as_deref() == Some(g.as_str())).collect();
    if v.len() > 1 { v } else { vec![] }
}
fn inside(a: &App, k: &str) -> bool { IN.with(|i| i.borrow().as_ref().map(|(p, g)| *p == a.page_of(k) && name_of(a, k).as_deref() == Some(g.as_str())).unwrap_or(false)) }
/// 누르기 하나로 함께 골라질 칸들: 그룹이면 모두, 아니면 (들어간 그룹 안이면) 그 칸만
pub fn unit(a: &App, k: &str) -> Vec<String> { let m = members(a, k); if m.is_empty() || inside(a, k) { vec![k.to_string()] } else { m } }
pub fn expand(a: &App, ks: &[String]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for k in ks { for x in unit(a, k) { if !v.contains(&x) { v.push(x); } } }
    v
}
/// 칸을 눌러 고르기 — 그룹이면 그룹 전체
pub fn pick(a: &mut App, k: &str) {
    if !inside(a, k) { out(); }
    let u = unit(a, k);
    if u.len() > 1 { multi::set_in(a, u, k); } else { a.select(k); }
    multi::marks(a);
}
fn out() -> bool { IN.with(|i| i.borrow_mut().take()).is_some() }
/// 두 번 누르기: 그룹 안으로 (들어갔으면 true)
pub fn enter(a: &mut App, k: &str) -> bool {
    if inside(a, k) || members(a, k).is_empty() { return false; }
    let g = name_of(a, k).unwrap_or_default();
    IN.with(|i| *i.borrow_mut() = Some((a.page_of(k), g)));
    multi::clear(); a.select(k); multi::marks(a);
    toast(w::GP_IN);
    true
}
/// 레이어 창에서 그룹 안의 칸 하나를 고를 때: 알림 없이 그룹 안으로 (화면에서 끌어도 그 칸만 움직이게)
pub fn step_in(a: &mut App, k: &str) {
    if members(a, k).is_empty() { out(); } else if !inside(a, k) { let g = name_of(a, k).unwrap_or_default(); IN.with(|i| *i.borrow_mut() = Some((a.page_of(k), g))); }
    multi::clear(); a.select(k); multi::marks(a);
}
/// Esc: 그룹 밖으로 — 그룹 전체가 골라진 채로
pub fn leave() -> bool {
    with(|a| {
        let Some((p, g)) = IN.with(|i| i.borrow().clone()) else { return false };
        out();
        match a.page_keys(p).into_iter().find(|k| a.live(k) && name_of(a, k).as_deref() == Some(g.as_str())) { Some(k) => pick(a, &k), None => multi::marks(a) }
        true
    }).unwrap_or(false)
}
// 들어가 있는 그룹 칸 표시
thread_local! { /** 그룹 표시를 붙인 요소 */ static MARKED: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) }; }
pub fn marks(a: &App) {
    for e in MARKED.with(|x| std::mem::take(&mut *x.borrow_mut())) { cls(&e, "gin", false); cls(&e, "gpd", false); }
    let mut m: BTreeMap<(usize, String), Vec<&String>> = BTreeMap::new();
    for (k, s) in &a.s.sty { if let Some(g) = s["gp"].as_str().filter(|g| !g.is_empty() && a.live(k)) { m.entry((a.page_of(k), g.to_string())).or_default().push(k); } }
    for (key, ks) in m.iter().filter(|(_, v)| v.len() > 1) {
        let on = IN.with(|i| i.borrow().as_ref() == Some(key));
        for k in ks { if let Some(e) = blk(k) { cls(&e, if on { "gin" } else { "gpd" }, true); MARKED.with(|x| x.borrow_mut().push(e)); } }
    }
}

pub fn fresh_name(a: &App) -> String {
    let used: HashSet<String> = a.s.sty.values().filter_map(|s| s["gp"].as_str().map(|x| x.to_string())).collect();
    (1..).map(|i| format!("{} {}", w::GP_NAME, i)).find(|n| !used.contains(n)).unwrap()
}
pub fn set_name(a: &mut App, k: &str, g: Option<&str>) {
    let mut st = a.s.sty.get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
    match g { Some(g) => { st["gp"] = json!(g); } None => { if let Some(o) = st.as_object_mut() { o.remove("gp"); } } }
    if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(k); } else { a.s.sty.insert(k.into(), st); }
}
/// 묶을 수 있는 칸들인지 살핌 — 안 되면 까닭
fn ready(a: &App) -> Result<Vec<String>, &'static str> {
    let ks = multi::targets(a);
    if ks.is_empty() { return Err(w::PICK_FIRST); }
    let p = a.page_of(&ks[0]);
    if ks.iter().any(|k| a.page_of(k) != p) { return Err(w::GP_ONE_PAGE); }
    Ok(ks)
}
fn locked(a: &App, ks: &[String]) -> Option<&'static str> { ks.iter().map(|k| hub::lock_of(&a.s, k, a.page_of(k))).find(|l| *l != "자유") }

/// Ctrl+G
pub fn group() {
    with(|a| {
        let ks = match ready(a) { Ok(k) => k, Err(e) => { toast(e); return; } };
        if ks.len() < 2 { toast(w::GP_NEED2); return; }
        if let Some(l) = locked(a, &ks) { toast(w::lock_move_toast(l)); return; }
        a.snap();
        let g = fresh_name(a);
        for k in &ks { set_name(a, k, Some(&g)); }
        out();
        a.commit(); pick(a, &ks[ks.len() - 1]);
        toast(&w::gp_done(ks.len()));
    });
}
/// 그룹 풀기 (등록해 넣은 칸도 같음 — 견본은 남음)
pub fn ungroup() {
    with(|a| {
        let ks = multi::targets(a);
        let mut all: Vec<String> = vec![];
        for k in &ks { for m in members(a, k) { if !all.contains(&m) { all.push(m); } } }
        if all.is_empty() { toast(w::GP_NONE); return; }
        if let Some(l) = locked(a, &all) { toast(w::lock_move_toast(l)); return; }
        a.snap();
        for k in &all { set_name(a, k, None); }
        out();
        let last = a.sel.clone().unwrap_or_else(|| all[0].clone());
        a.commit(); multi::set_in(a, all.clone(), &last);
        toast(&w::gp_off(all.len()));
    });
}

// ───────────────────────── 칸 등록 (Ctrl+Shift+G) ─────────────────────────
pub fn register() {
    let r = with(|a| ready(a).map(|ks| {
        let k = &ks[0];
        let lab = a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() });
        (ks.len(), lab)
    }));
    let (n, lab) = match r { Some(Ok(x)) => x, Some(Err(e)) => { toast(e); return; } None => return };
    let d = q("#gdlg").unwrap_or_else(|| {
        let d = create("div", ""); d.set_id("gdlg");
        doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| { let t = e.target(); if closest(&t, "#gdOk").is_some() { save(); } else if closest(&t, "#gdNo").is_some() { close(); } });
        listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.is_composing() { return; } match e.key().as_str() { "Enter" => { e.prevent_default(); e.stop_propagation(); save(); } "Escape" => { e.prevent_default(); e.stop_propagation(); close(); } _ => {} } });
        d
    });
    d.set_inner_html(&format!(r#"<div class="dh">{} <small>{}</small></div><label class="gdl">{}<input id="gdNm" value="{}" maxlength="40"></label><label class="gdc"><input type="checkbox" id="gdTx" checked> {}</label><div class="gdn">{}</div><div class="db"><button id="gdNo">{}</button><button id="gdOk" class="pri">{}</button></div>"#,
        w::REG_TITLE, w::reg_count(n), w::REG_NAME, esc(lab.trim()), w::REG_WITH_TEXT, w::REG_NOTE, w::CANCEL, w::REG_OK));
    cls(&d, "on", true);
    if let Some(i) = q("#gdNm").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { let _ = i.focus(); i.select(); }
}
fn close() { if let Some(d) = q("#gdlg") { cls(&d, "on", false); } }
fn save() {
    let name = q("#gdNm").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_string()).unwrap_or_default();
    let with_text = q("#gdTx").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(true);
    if name.is_empty() { toast(w::REG_NEED_NAME); return; }
    close();
    with(|a| {
        let ks = match ready(a) { Ok(k) => k, Err(e) => { toast(e); return; } };
        let again = kan::register(a, &name, &ks, with_text);
        // 지금 칸들도 한 덩어리로 (잠긴 칸이 섞였으면 견본만)
        if ks.len() > 1 && locked(a, &ks).is_none() {
            a.snap();
            let g = fresh_name(a);
            for k in &ks { set_name(a, k, Some(&g)); }
            out();
            a.commit(); pick(a, &ks[ks.len() - 1]);
        }
        kan::show_mine(a);
        toast(&w::reg_done(&name, again));
    });
}

pub fn wire() {
    // 들어간 그룹 밖을 누르면 나옴
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if IN.with(|i| i.borrow().is_none()) { return; }
        let t = e.target();
        if closest(&t, "#board, .pages").is_none() { return; }
        let k = closest(&t, ".blk[data-k]").map(|b| data(&b, "k"));
        with(|a| { if !k.as_ref().map(|k| inside(a, k)).unwrap_or(false) { out(); multi::marks(a); } });
    });
}
