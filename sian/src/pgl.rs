//! 페이지 차례를 화면 안에서 바로 바꿈 (저장 · 새로고침 없음)
//! - 화면 번호(p)는 늘 「지금 문서의 페이지 차례」 = 저장해 다시 연 것과 같은 번호. 옮기기 · 새 페이지 · 복제 · 빼기 때 칸 열쇠(p_b) · 도장 · 머리를 새 번호로 옮김
//! - 차례는 편집 상태(St.pp)에 들어 있어 되돌리기 · 다시 하기 · 새로고침에 그대로 따라감. 저장 문서에는 넣지 않음(배치표가 이미 그 차례로 굳음)
//! - 화면 = 처음 배치표(plan0) + 차례(pp). 배치표 차례는 core pages::arrange (저장해 다시 열 때와 같은 함수)
use super::*;

/// 지금 차례의 한 장: id = 페이지를 알아보는 번호(옮겨도 그대로) · e = arrange 목록 한 줄 ({"쪽"|"빈": 처음 배치표 번호, "이름"?, "묶음"?})
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PageRef { pub id: u32, pub e: Value }

thread_local! {
    static PLAN0: RefCell<Value> = const { RefCell::new(Value::Null) };
    static BASE0: RefCell<String> = const { RefCell::new(String::new()) };
    /// 처음 배치표의 그림 (열쇠 「쪽_칸」 「쪽_칸#조각」)
    static IMGS0: RefCell<BTreeMap<String, Img>> = const { RefCell::new(BTreeMap::new()) };
    /// 처음 페이지 모양 (화면 틀)
    static TPL: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
    /// 페이지 번호표(id) → 화면 요소 (뺀 것도 되돌리기용으로 남김)
    static ELS: RefCell<HashMap<u32, Element>> = RefCell::new(HashMap::new());
    /// 지금 화면에 펼쳐진 차례
    static CUR: RefCell<Vec<PageRef>> = const { RefCell::new(Vec::new()) };
}

fn src_of(e: &Value) -> usize { e["쪽"].as_u64().or_else(|| e["빈"].as_u64()).unwrap_or(0) as usize }
fn blank(e: &Value) -> bool { e["빈"].is_u64() }
pub fn identity() -> Vec<PageRef> { let n = TPL.with(|t| t.borrow().len()); (0..n).map(|i| PageRef { id: i as u32, e: json!({"쪽": i}) }).collect() }
/// 편집 상태가 가리키는 차례
pub fn layout(s: &St) -> Vec<PageRef> { if s.pp.is_empty() { identity() } else { s.pp.clone() } }
pub fn current() -> Vec<PageRef> { CUR.with(|c| c.borrow().clone()) }
fn pwrap(sheet: &Element) -> Option<Element> { sheet.closest(".pwrap").ok().flatten() }

/// 켤 때 ①: 처음 배치표를 그대로 보관 (보이는 범위를 떼기 전에)
pub fn keep_plan(raw: &Value) { imgq::near(); PLAN0.with(|p| *p.borrow_mut() = raw.clone()); }
/// 켤 때 ②: 화면을 처음 그리기 전 — 그림 · 페이지 틀 보관
pub fn init(a: &App) {
    imgq::first();
    BASE0.with(|b| *b.borrow_mut() = a.base.clone());
    IMGS0.with(|m| *m.borrow_mut() = a.imgs.iter().filter(|(_, i)| !i.added).map(|(k, v)| (k.clone(), v.clone())).collect());
    let mut tpl = vec![];
    let mut els = HashMap::new();
    let n = PLAN0.with(|p| p.borrow()["쪽"].as_array().map(|x| x.len()).unwrap_or(0));
    for p in 0..n {
        let Some(w) = sheet_of(p).and_then(|s| pwrap(&s)) else { return };
        let Some(c) = w.clone_node_with_deep(true).ok().and_then(|n| n.dyn_into::<Element>().ok()) else { return };
        tpl.push(c);
        els.insert(p as u32, w);
    }
    TPL.with(|t| *t.borrow_mut() = tpl);
    ELS.with(|e| *e.borrow_mut() = els);
    CUR.with(|c| *c.borrow_mut() = identity());
}
/// 칸을 뺀 배치표 (페이지 이름 · 묶음 · 구역만) — 차례와 장수를 셀 때
pub fn thin(plan: &Value) -> Value {
    let pages: Vec<Value> = plan["쪽"].as_array().into_iter().flatten().map(|p| json!({"이름": p["이름"], "묶음": p["묶음"], "구역": p["구역"]})).collect();
    json!({"쪽": pages, "묶음": plan["묶음"]})
}
/// 되돌리기 · 다시 하기로 차례가 바뀐 것을 기록 한 줄로 (칸 번호가 밀린 것은 고친 것이 아님)
pub fn log_back(old: &St) {
    let was = layout(old);
    let list: Vec<Value> = current().iter().map(|r| match was.iter().position(|x| x.id == r.id) { Some(i) => json!({"쪽": i}), None => json!({"되살림": sv(&r.e["이름"])}) }).collect();
    log::push(json!({"명령": "쪽.차례", "목록": list, "되돌리기": true}));
}
/// 지금 화면을 쓸 수 있는가 (페이지 틀을 다 담았음)
pub fn ready() -> bool { TPL.with(|t| !t.borrow().is_empty()) }

/// 그림 열쇠 「3_0#1」 → (페이지 앞부분, 나머지 「_0#1」)
fn split(k: &str) -> Option<(&str, &str)> { k.find('_').map(|i| (&k[..i], &k[i..])) }

/// 편집 상태의 차례가 화면과 다르면 화면을 그 차례로 (배치표 · 그림 · 처음 값 · 페이지 요소). 다시 그리기는 부른 쪽이
pub fn sync(a: &mut App) -> bool {
    if !ready() { return false; }
    let want = layout(&a.s);
    if want == current() { return false; }
    if let Err(e) = apply(a, &want) { toast(&format!("페이지 차례를 펼치지 못했습니다: {}", e)); return false; }
    true
}
fn apply(a: &mut App, new: &[PageRef]) -> Result<(), String> {
    let same0 = new == identity().as_slice();
    let mut plan = PLAN0.with(|p| p.borrow().clone());
    if !same0 { let list: Vec<Value> = new.iter().map(|r| r.e.clone()).collect(); pas_core::pages::arrange(&mut plan, &list)?; }
    picback::take(&mut plan);
    hub::init(&plan);
    v269::init(&plan);
    // 그림: 처음 그림을 새 번호로. 차례에서 빠진 페이지의 그림은 「o번호_…」로 남김(다른 칸이 쓰고 있을 수 있음)
    a.imgs.retain(|_, i| i.added);
    IMGS0.with(|m| {
        for (k, img) in m.borrow().iter() {
            let Some((p, rest)) = split(k) else { continue };
            let Ok(p) = p.parse::<usize>() else { continue };
            let mut used = false;
            for (n, r) in new.iter().enumerate() { if r.e["쪽"].as_u64() == Some(p as u64) { a.imgs.insert(format!("{}{}", n, rest), img.clone()); used = true; } }
            if !used { a.imgs.insert(format!("o{}{}", p, rest), img.clone()); }
        }
    });
    let (mut geo, mut img, mut sty, mut dat) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for (p, pg) in plan["쪽"].as_array().into_iter().flatten().enumerate() {
        for (i, b) in pg["블록"].as_array().into_iter().flatten().enumerate() {
            let k = format!("{}_{}", p, i);
            geo.insert(k.clone(), [b["c"].as_i64().unwrap_or(0), b["n"].as_i64().unwrap_or(1), b["r"].as_i64().unwrap_or(0), b["m"].as_i64().unwrap_or(1)]);
            img.insert(k.clone(), if a.imgs.contains_key(&k) { Some(k.clone()) } else { None });
            if let Some(st) = kan::sty_of_block(b) { sty.insert(k.clone(), st); }
            if let Some(d) = kan::dat_of_block(b, &k) { dat.insert(k.clone(), d); }
        }
    }
    pool::pack_all(&mut dat);
    (a.orig_geo, a.orig_img, a.orig_sty, a.orig_dat) = (geo, img, sty, dat);
    safe::find_lost(&plan, &a.imgs);
    place_dom(new, &plan);
    a.base = if same0 { BASE0.with(|b| b.borrow().clone()) } else { save::sig_later() };
    a.plan = plan;
    CUR.with(|c| *c.borrow_mut() = new.to_vec());
    info::set_plan(&a.plan);
    tab_names(&a.plan);
    bundle::reinit(&a.plan, &a.key);
    tab_counts();
    kan::apply_pan_dom(a);
    Ok(())
}

/// 페이지 요소를 새 차례 · 새 번호로
fn place_dom(new: &[PageRef], plan: &Value) {
    let Some(host) = q("#pages") else { return };
    let old = current();
    let tpl = TPL.with(|t| t.borrow().clone());
    let copy = |p: usize| tpl.get(p).and_then(|e| e.clone_node_with_deep(true).ok()).and_then(|n| n.dyn_into::<Element>().ok());
    let mut els = ELS.with(|e| e.borrow().clone());
    for r in &old { if !new.iter().any(|x| x.id == r.id) { if let Some(e) = els.get(&r.id) { e.remove(); } } }
    PLAN0.with(|p0| { let p0 = p0.borrow();
    for (n, r) in new.iter().enumerate() {
        let w = match els.get(&r.id) {
            Some(w) => w.clone(),
            None => {
                let Some(w) = copy(src_of(&r.e)) else { continue };
                // 화면에서 끼워 넣은 것(위 줄 단추 · 격자 · 쪽 누르기)은 지금 페이지에서 가져옴
                if let Some(live) = q("#pages .pwrap") {
                    if let (Some(o), Ok(Some(cap))) = (live.query_selector(".pgops").ok().flatten(), w.query_selector(".pcap")) { if w.query_selector(".pgops").ok().flatten().is_none() { if let Ok(c) = o.clone_node_with_deep(true) { cap.append_child(&c).ok(); } } }
                }
                if blank(&r.e) { for b in qa_in(&w, ".blk[data-k]") { b.remove(); } if let Ok(Some(t)) = w.query_selector(".pcap .tpl") { t.set_text_content(Some("블록 0개")); } }
                if let Ok(Some(sh)) = w.query_selector(".sheet") { watch_sheet(&sh); lazy::watch(&sh); }
                els.insert(r.id, w.clone());
                w
            }
        };
        w.set_id(&format!("pg{}", n));
        if let Ok(Some(sh)) = w.query_selector(".sheet") { sh.set_attribute("data-p", &n.to_string()).ok(); know(format!("s{}", n), &sh); }
        for b in qa_in(&w, ".blk[data-k]") {
            let k = data(&b, "k");
            if !is_orig(&k) { continue; }
            if let Some((_, rest)) = split(&k) { let nk = format!("{}{}", n, rest); if nk != k { b.set_attribute("data-k", &nk).ok(); } know(format!("b{}", nk), &b); }
        }
        label(&w, &plan["쪽"][n], &plan["프로젝트"], &p0, src_of(&r.e), &tpl);
        host.append_child(&w).ok();
    } });
    ELS.with(|e| *e.borrow_mut() = els);
    toc(plan);
}
/// 이름 · 묶음이 틀과 다른 페이지(새 페이지 · 이름 바꿈 · 묶음 옮김)의 윗줄 · 머리 · 색
fn label(w: &Element, pg: &Value, projs: &Value, p0: &Value, src: usize, tpl: &[Element]) {
    let key = |p: &Value, pj: &Value| format!("{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}", sv(&p["이름"]), sv(&p["대제목"]), sv(&p["구역"]), sv(&p["묶음"]), p["헤더"], pj[sv(&p["구역"]).as_str()]);
    let want = key(pg, projs);
    let have = w.get_attribute("data-lb").unwrap_or_else(|| key(&p0["쪽"][src], &p0["프로젝트"]));
    if have == want { return; }
    w.set_attribute("data-lb", &want).ok();
    // 같은 묶음 · 구역의 처음 페이지 모양을 본으로 (머리가 있어야 하면 머리가 있는 것)
    let Some(pages) = p0["쪽"].as_array() else { return };
    let head = pg["헤더"].as_bool().unwrap_or(true);
    let fit = |i: &usize| pages[*i]["구역"] == pg["구역"] && pages[*i]["묶음"] == pg["묶음"] && (!head || pages[*i]["헤더"].as_bool().unwrap_or(true));
    // 묶음 이름만 바뀐 페이지는 제 모양 그대로 (머리 없는 「오프닝」을 본으로 삼아 머리가 사라지던 것)
    let sect = |i: &usize| pages[*i]["구역"] == pg["구역"] && (!head || pages[*i]["헤더"].as_bool().unwrap_or(true));
    let all = || 0..pages.len();
    let like = if fit(&src) { src } else { all().find(fit).or_else(|| Some(src).filter(sect)).or_else(|| all().find(sect)).or_else(|| all().find(|i| pages[*i]["구역"] == pg["구역"])).unwrap_or(src) };
    let Some(l) = tpl.get(like) else { return };
    let one = |from: &Element, sel: &str| from.query_selector(sel).ok().flatten();
    let copy = |from: &Element, sel: &str| one(from, sel).and_then(|e| e.clone_node_with_deep(true).ok()).and_then(|n| n.dyn_into::<Element>().ok());
    let Some(sh) = one(w, ".sheet") else { return };
    w.set_attribute("data-b", &l.get_attribute("data-b").unwrap_or_default()).ok();
    // 처음 배치표에 없던 프로젝트 · 묶음: 둘째 탭줄의 탭을 만들고 머리 · 색은 그 프로젝트 값으로
    let grp = sv(&pg["묶음"]);
    let sec = sv(&pg["구역"]);
    // 처음 배치표에 있던 프로젝트면 이름을 바꿔도 그 탭 그대로
    if !grp.is_empty() && !pages.iter().any(|q| sv(&q["묶음"]) == grp || (sec.starts_with('P') && sv(&q["구역"]) == sec)) { w.set_attribute("data-b", &group_tab(&sec, &grp)).ok(); }
    // 머리 · 색을 본 페이지 것 그대로 쓸 수 없으면(다른 프로젝트 · 이름이나 색을 고침) 지금 프로젝트 값으로
    let same = pages.get(like).map(|q| sv(&q["구역"]) == sec).unwrap_or(true) && p0["프로젝트"].get(&sec) == projs.get(&sec);
    let other = if same { None } else { projs.get(&sec) };
    let pc = |e: &Element| e.get_attribute("style").unwrap_or_default().split(';').find_map(|x| x.trim().strip_prefix("--pc:").map(|v| v.trim().to_string()));
    let was = pc(&sh);
    if let (Some(a), Some(b)) = (one(&sh, ":scope").or_else(|| Some(sh.clone())), one(l, ".sheet")) {
        if let Some(v) = pc(&b) { css(&a, "--pc", &v); }
        if let Some(pj) = other { css(&a, "--pc", &pas_core::pal::css(&sv(&pj["색"]))); }
    }
    // 이 페이지 색을 따르던 칸 · 프로젝트 카드도
    if let Some(now) = pc(&sh) {
        if was.as_ref() != Some(&now) { for b in qa_in(&sh, ".blk") { if pc(&b) == was { css(&b, "--pc", &now); } } }
        if let Some(pj) = projs.get(&sec) {
            for c in qa_in(&sh, ".card") {
                if one(&c, ".no").and_then(|n| n.text_content()).map(|t| t == sv(&pj["번호"]) || t == sv(&pj["연번"])).unwrap_or(false) {
                    if let Some(n) = one(&c, ".no") { css(&n, "background", &now); }
                    if let Some(n) = one(&c, ".nm") { n.set_text_content(Some(&sv(&pj["짧은이름"]))); }
                }
            }
        }
    }
    // 윗줄: <b>번호</b> <span 색>■</span> 「 어디 / 이름」
    let name = sv(&pg["이름"]);
    if let (Some(c), Some(lc)) = (one(w, ".pcap"), one(l, ".pcap")) {
        if let (Some(s), Some(ls)) = (one(&c, ":scope > span[style]"), one(&lc, ":scope > span[style]")) {
            s.set_attribute("style", &ls.get_attribute("style").unwrap_or_default()).ok();
            if let (Some(t), Some(lt)) = (s.next_sibling(), ls.next_sibling()) {
                let lt = lt.text_content().unwrap_or_default();
                let at = match other { Some(pj) => format!(" PROJECT {}", sv(&pj["연번"])), None => lt.split(" / ").next().unwrap_or("").to_string() };
                t.set_text_content(Some(&format!("{} / {}", at, name)));
            }
            if let Some(pj) = other { css(&s, "color", &pas_core::pal::css(&sv(&pj["색"]))); }
        }
    }
    // 머리 · 쪽번호는 본의 것으로 새로, 글만 이 페이지 것
    for sel in [".hdA", ".foot", ".ttlsrc"] { for e in qa_in(&sh, &format!(":scope > {}", sel)) { e.remove(); } }
    if !head { return; }
    let Some(ls) = one(l, ".sheet") else { return };
    let first = sh.first_child();
    if let Some(h) = copy(&ls, ":scope > .hdA") {
        let _ = h.remove_attribute("data-o");
        if let Some(bc) = one(&h, ".bc") {
            let kids = bc.child_nodes();
            if let Some(t) = (0..kids.length()).filter_map(|i| kids.item(i)).filter(|n| n.node_type() == web_sys::Node::TEXT_NODE).last() {
                let old = t.text_content().unwrap_or_default();
                t.set_text_content(Some(&match old.strip_prefix(" | ") { Some(_) => format!(" | {}", name), None => name.clone() }));
            }
        }
        if let Some(t) = one(&h, ".ttl") { t.set_text_content(Some(&sv(&pg["대제목"]))); }
        if let Some(pj) = other {
            let left: Vec<String> = ["이름", "연도", "역할"].iter().map(|k| sv(&pj[*k])).filter(|x| !x.is_empty()).collect();
            if let Some(s) = one(&h, ".r1 > span:first-child") { s.set_text_content(Some(&left.join(" · "))); }
            if let Some(b) = one(&h, ".bc > b") { b.set_text_content(Some(&format!("PROJECT {}", sv(&pj["연번"])))); css(&b, "color", &pas_core::pal::css(&sv(&pj["색"]))); }
        }
        sh.insert_before(&h, first.as_ref()).ok();
    }
    if let Some(f) = copy(&ls, ":scope > .foot") { sh.insert_before(&f, first.as_ref()).ok(); }
}
/// 탭 글 · 설명을 그 탭 첫 페이지의 묶음 이름으로 (프로젝트 이름을 고치거나 되돌린 뒤)
fn tab_names(plan: &Value) {
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    for (p, w) in qa("#pages .pwrap[data-b]").into_iter().enumerate() { first.entry(data(&w, "b")).or_insert_with(|| sv(&plan["쪽"][p]["묶음"])); }
    for t in qa("#tabs .tab[data-tab]") {
        let Some(name) = first.get(&data(&t, "tab")).filter(|n| !n.is_empty()) else { continue };
        if t.get_attribute("data-t0").or_else(|| t.get_attribute("title")).as_deref() == Some(name.as_str()) { continue; }
        t.set_attribute("title", name).ok();
        if t.has_attribute("data-t0") { t.set_attribute("data-t0", name).ok(); }
        if let Some(n) = t.first_child().filter(|n| n.node_type() == web_sys::Node::TEXT_NODE) { n.set_text_content(Some(&format!("{} ", name.split(" · ").next().unwrap_or(name)))); }
    }
}
/// 처음 배치표에 없는 프로젝트의 탭 — 없으면 프로젝트 탭을 본떠 만듦 (다시 열면 본체가 페이지의 「묶음」으로 만드는 것과 같음)
fn group_tab(sec: &str, name: &str) -> String {
    let tabs: Vec<Element> = qa("#tabs .tab[data-tab]").into_iter().filter(|t| data(t, "tab").starts_with('b')).collect();
    if let Some(t) = tabs.iter().find(|t| data(t, "sec") == sec) { return data(t, "tab"); }
    let n = tabs.iter().filter_map(|t| data(t, "tab")[1..].parse::<usize>().ok()).max().map(|x| x + 1).unwrap_or(0);
    let id = format!("b{}", n);
    let like = tabs.iter().filter(|t| t.get_attribute("data-t0").or_else(|| t.get_attribute("title")).map(|s| s.starts_with("프로젝트")).unwrap_or(false)).last().or(tabs.last());
    let Some(like) = like else { return id };
    let Some(t) = like.clone_node().ok().and_then(|x| x.dyn_into::<Element>().ok()) else { return id };
    t.set_class_name("tab");
    let _ = t.remove_attribute("data-key");
    let _ = t.remove_attribute("style");
    let _ = t.remove_attribute("data-t0");
    t.set_attribute("data-tab", &id).ok();
    t.set_attribute("data-sec", sec).ok();
    t.set_attribute("title", name).ok();
    t.set_inner_html(&format!("{} <small>1</small>", esc(name.split(" · ").next().unwrap_or(name))));
    if let Some(p) = like.parent_node() { p.insert_before(&t, like.next_sibling().as_ref()).ok(); }
    let to = id.clone();
    listen::<MouseEvent>(&t, "click", None, move |_| info::show_tab(&to));
    id
}
/// 목차 칸의 페이지 번호 (본체 toc_html과 같은 셈)
fn toc(plan: &Value) {
    let lists = qa("#pages .blk > .toc");
    if lists.is_empty() { return; }
    let (mut n, mut cur, mut at) = (0, String::new(), BTreeMap::new());
    for pg in plan["쪽"].as_array().into_iter().flatten() {
        if pg["헤더"].as_bool().unwrap_or(true) { n += 1; }
        let sec = sv(&pg["구역"]);
        if sec.starts_with('P') && sec != cur { at.entry(sv(&plan["프로젝트"][&sec]["연번"])).or_insert(n); }
        cur = sec;
    }
    for l in lists {
        // 새 프로젝트는 목차에도 한 줄
        for (no, _) in &at {
            let lis = qa_in(&l, "li");
            if lis.iter().any(|li| li.query_selector(".dot").ok().flatten().map(|d| d.text_content().unwrap_or_default().trim() == no).unwrap_or(false)) { continue; }
            let pj = &plan["프로젝트"][&format!("P{}", no)];
            let Some(li) = lis.last().and_then(|x| x.clone_node_with_deep(true).ok()).and_then(|x| x.dyn_into::<Element>().ok()) else { continue };
            if let Ok(Some(d)) = li.query_selector(".dot") { d.set_text_content(Some(no)); css(&d, "background", &pas_core::pal::css(&sv(&pj["색"]))); }
            if let Ok(Some(d)) = li.query_selector(".dot") { if let Some(t) = d.next_sibling() { t.set_text_content(Some(&sv(&pj["짧은이름"]))); } }
            l.append_child(&li).ok();
        }
        for li in qa_in(&l, "li") {
            let (Ok(Some(dot)), Ok(Some(em))) = (li.query_selector(".dot"), li.query_selector("em")) else { continue };
            let pj = &plan["프로젝트"][&format!("P{}", dot.text_content().unwrap_or_default().trim())];
            if pj.is_object() {
                css(&dot, "background", &pas_core::pal::css(&sv(&pj["색"])));
                if let Some(t) = dot.next_sibling().filter(|n| n.node_type() == web_sys::Node::TEXT_NODE) { let v = sv(&pj["짧은이름"]); if t.text_content().unwrap_or_default() != v { t.set_text_content(Some(&v)); } }
            }
            if let Some(v) = at.get(dot.text_content().unwrap_or_default().trim()) { em.set_text_content(Some(&format!("{:02}", v))); }
        }
    }
}
/// 묶음 탭의 페이지 수 · 페이지가 없어진 묶음 탭은 숨김
fn tab_counts() {
    let mut n: HashMap<String, usize> = HashMap::new();
    for w in qa("#pages .pwrap[data-b]") { *n.entry(data(&w, "b")).or_default() += 1; }
    for t in qa("#tabs .tab[data-tab]") {
        let b = data(&t, "tab");
        if !b.starts_with('b') { continue; }
        let c = n.get(&b).copied().unwrap_or(0);
        if let Ok(Some(s)) = t.query_selector("small") { s.set_text_content(Some(&c.to_string())); }
        css(&t, "display", if c == 0 { "none" } else { "" });
    }
}
/// 페이지 위에 마우스가 오면 「지금 페이지」
pub fn watch_sheet(sh: &Element) {
    let me = sh.clone();
    listen::<MouseEvent>(sh, "pointerenter", None, move |_| { if let Ok(p) = data(&me, "p").parse::<usize>() { with(|a| a.set_cur(p)); } });
}

/// 편집 상태의 페이지 번호를 옮김. to[옛 번호] = 새 번호(없으면 뺀 것), copy = (새 번호, 옛 번호) 복제, src[옛 번호] = 처음 배치표 번호
struct Map1 { to: Vec<Option<usize>>, src: Vec<usize>, new: Vec<PageRef> }
impl Map1 {
    /// 처음 배치표 p0 쪽이 새 차례의 어디에 있나
    fn at(&self, p0: usize) -> Option<usize> { self.new.iter().position(|r| r.e["쪽"].as_u64() == Some(p0 as u64)) }
    /// 칸 열쇠 「쪽_칸」 (새 칸 열쇠는 그대로)
    fn key(&self, k: &str) -> Option<String> {
        if !is_orig(k) { return Some(k.to_string()); }
        let (p, rest) = split(k)?;
        let n = (*self.to.get(p.parse::<usize>().ok()?)?)?;
        Some(format!("{}{}", n, rest))
    }
    /// 배치표 그림 번호. 서랍에 넣은 그림은 그대로
    fn img(&self, id: &str) -> String {
        let Some((p, rest)) = split(id) else { return id.to_string() };
        let rest_ok = rest[1..].chars().all(|c| c.is_ascii_digit() || c == '#');
        if !rest_ok { return id.to_string(); }
        if let Some(p0) = p.strip_prefix('o').and_then(|x| x.parse::<usize>().ok()) { return self.at(p0).map(|n| format!("{}{}", n, rest)).unwrap_or(id.to_string()); }
        let Ok(p) = p.parse::<usize>() else { return id.to_string() };
        if let Some(Some(n)) = self.to.get(p) { return format!("{}{}", n, rest); }
        let Some(p0) = self.src.get(p).copied() else { return id.to_string() };
        self.at(p0).map(|n| format!("{}{}", n, rest)).unwrap_or_else(|| format!("o{}{}", p0, rest))
    }
    /// 「이 칸을 어디서 옮겨 왔나」. 원래 페이지가 차례에서 아주 없어지면 None
    fn from(&self, f: &str) -> Option<String> {
        if !is_orig(f) { return Some(f.to_string()); }
        if let Some(k) = self.key(f) { return Some(k); }
        let (p, rest) = split(f)?;
        let p0 = self.src.get(p.parse::<usize>().ok()?).copied()?;
        self.at(p0).map(|n| format!("{}{}", n, rest))
    }
}
fn remap_src(v: &mut Value, m: &Map1) {
    match v {
        Value::Object(o) => { for (k, x) in o.iter_mut() { if k == "src" { if let Some(s) = x.as_str() { let n = m.img(s); *x = json!(n); continue; } } remap_src(x, m); } }
        Value::Array(a) => for x in a.iter_mut() { remap_src(x, m); },
        _ => {}
    }
}
fn move_keys<T: Clone>(src: &BTreeMap<String, T>, m: &Map1, f: impl Fn(&mut T)) -> BTreeMap<String, T> {
    src.iter().filter_map(|(k, v)| { let k = m.key(k)?; let mut v = v.clone(); f(&mut v); Some((k, v)) }).collect()
}
fn page_num_key(k: &str, m: &Map1) -> Option<String> { Some((*m.to.get(k.parse::<usize>().ok()?)?)?.to_string()) }
/// 새 번호의 편집 상태. Err = 화면에서 바로 할 수 없음(뺄 페이지의 칸을 다른 페이지가 이어받아 씀)
fn moved(s: &St, m: &Map1, copies: &[(usize, usize)]) -> Result<St, ()> {
    let gone: HashSet<&String> = s.add.iter().filter(|(_, a)| !matches!(m.to.get(a.p), Some(Some(_)))).map(|(k, _)| k).collect();
    let mut t = s.clone();
    t.geo = move_keys(&s.geo, m, |_| {});
    t.img = move_keys(&s.img, m, |v| if let Some(x) = v { *x = m.img(x); });
    t.view = move_keys(&s.view, m, |v| v.src = m.img(&v.src));
    t.sty = move_keys(&s.sty, m, |_| {});
    t.dat = move_keys(&s.dat, m, |v| remap_src(v, m));
    t.rt = move_keys(&s.rt, m, |_| {});
    t.lab = move_keys(&s.lab, m, |_| {});
    t.txt = move_keys(&s.txt, m, |_| {});
    t.mm = move_keys(&s.mm, m, |_| {});
    t.tag = move_keys(&s.tag, m, |_| {});
    t.del = move_keys(&s.del, m, |_| {});
    for k in &gone { t.geo.remove(*k); t.img.remove(*k); t.view.remove(*k); t.sty.remove(*k); t.dat.remove(*k); t.rt.remove(*k); t.lab.remove(*k); t.txt.remove(*k); t.mm.remove(*k); t.tag.remove(*k); }
    t.add = BTreeMap::new();
    for (k, a) in &s.add {
        if gone.contains(k) { continue; }
        let mut a = a.clone();
        let Some(Some(n)) = m.to.get(a.p) else { continue };
        a.p = *n;
        if let Some(f) = a.from.take() { a.from = Some(m.from(&f).ok_or(())?); }
        t.add.insert(k.clone(), a);
    }
    t.tpl = s.tpl.iter().filter_map(|(k, v)| Some((page_num_key(k, m)?, v.clone()))).collect();
    t.hd = s.hd.iter().filter_map(|(k, v)| Some((page_num_key(k, m)?, v.clone()))).collect();
    t.lock = s.lock.iter().filter_map(|(k, v)| {
        let k = match k.strip_prefix('p').filter(|x| x.parse::<usize>().is_ok()) { Some(p) => format!("p{}", page_num_key(p, m)?), None => if gone.contains(k) { return None } else { m.key(k)? } };
        Some((k, v.clone()))
    }).collect();
    t.stamp = s.stamp.iter().filter_map(|d| {
        let mut d = d.clone();
        let k = sv(&d["칸"]);
        let p = if let Some(a) = s.add.get(&k) { a.p } else if is_orig(&k) { split(&k)?.0.parse().ok()? } else { d["쪽"].as_u64()? as usize };
        let n = (*m.to.get(p)?)?;
        d["쪽"] = json!(n);
        if is_orig(&k) { d["칸"] = json!(m.key(&k)?); }
        Some(d)
    }).collect();
    // 복제: 지금 그 페이지의 모양 · 글 · 그림을 새 페이지에
    for (c, &(n, o)) in copies.iter().enumerate() {
        let mut own: Vec<(String, String)> = s.geo.keys().chain(s.del.keys()).filter(|k| is_orig(k) && split(k).map(|x| x.0 == o.to_string()).unwrap_or(false))
            .filter_map(|k| Some((k.clone(), format!("{}{}", n, split(k)?.1)))).collect();
        own.sort(); own.dedup();
        for (i, (k, a)) in s.add.iter().filter(|(_, a)| a.p == o).enumerate() {
            let nk = format!("n{}{}{}{}", (now_ms() as u64) % 1_000_000_000, c, i, rand36());
            let from = match &a.from { Some(f) => Some(match split(f) { Some((p, rest)) if is_orig(f) && p == o.to_string() => format!("{}{}", n, rest), _ => m.from(f).ok_or(())? }), None => None };
            t.add.insert(nk.clone(), Add { p: n, kind: a.kind.clone(), label: a.label.clone(), from });
            own.push((k.clone(), nk));
        }
        let img = |x: &str| match split(x) { Some((p, rest)) if p == o.to_string() => format!("{}{}", n, rest), _ => m.img(x) };
        for (k, nk) in &own {
            if let Some(v) = s.geo.get(k) { t.geo.insert(nk.clone(), *v); }
            if let Some(v) = s.img.get(k) { t.img.insert(nk.clone(), v.as_ref().map(|x| img(x))); }
            if let Some(v) = s.view.get(k) { let mut v = v.clone(); v.src = img(&v.src); t.view.insert(nk.clone(), v); }
            if let Some(v) = s.sty.get(k) { t.sty.insert(nk.clone(), v.clone()); }
            if let Some(v) = s.dat.get(k) {
                let mut v = v.clone();
                if let Some(ps) = v["칸"].as_array_mut() { for p in ps { if let Some(x) = p["src"].as_str().map(|x| img(x)) { p["src"] = json!(x); } } }
                t.dat.insert(nk.clone(), v);
            }
            if let Some(v) = s.rt.get(k) { t.rt.insert(nk.clone(), v.clone()); }
            if let Some(v) = s.lab.get(k) { t.lab.insert(nk.clone(), v.clone()); }
            if let Some(v) = s.txt.get(k) { t.txt.insert(nk.clone(), v.clone()); }
            if let Some(v) = s.mm.get(k) { t.mm.insert(nk.clone(), *v); }
            if let Some(v) = s.del.get(k) { t.del.insert(nk.clone(), *v); }
            if let Some(v) = s.lock.get(k) { t.lock.insert(nk.clone(), v.clone()); }
        }
        let (o, n) = (o.to_string(), n.to_string());
        if let Some(v) = s.tpl.get(&o) { t.tpl.insert(n.clone(), v.clone()); }
        if let Some(v) = s.hd.get(&o) { t.hd.insert(n.clone(), v.clone()); }
        if let Some(v) = s.lock.get(&format!("p{}", o)) { t.lock.insert(format!("p{}", n), v.clone()); }
    }
    Ok(t)
}

/// arrange 목록(저장 문서 번호)대로 화면을 바로 바꿈. go = 끝난 뒤 보여 줄 자리. 되돌리기 한 번
/// Err("다시 열기") = 화면에서 바로 할 수 없어 저장 · 다시 열기로 해야 함
pub fn arrange(list: &[Value], go: usize) -> Result<String, String> {
    if !ready() { return Err(REOPEN.into()); }
    if list.is_empty() { return Err(words::PG_ONE.into()); }
    if let Some(e) = doc().active_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) { let _ = e.blur(); }
    let before_set = info::set_now();
    let had: HashSet<u32> = current().iter().map(|r| r.id).collect();
    let out = with(|a| {
        sync(a);
        let old = current();
        let n = old.len();
        let order = bundle::saved_order(n); // 저장 문서의 i번째 = 화면의 order[i]
        let mut next = old.iter().map(|r| r.id).max().unwrap_or(0).max(ELS.with(|e| e.borrow().keys().copied().max().unwrap_or(0))) + 1;
        let mut used = vec![false; n];
        let (mut new, mut copies) = (vec![], vec![]);
        for it in list {
            let (i, fresh) = match (it["쪽"].as_u64(), it["빈"].as_u64()) { (Some(i), _) => (i as usize, false), (_, Some(i)) => (i as usize, true), _ => return Err("「쪽」이나 「빈」이 필요합니다".to_string()) };
            let at = *order.get(i).ok_or(format!("{}번째 페이지가 없습니다", i + 1))?;
            let was = old.get(at).ok_or(format!("{}번째 페이지가 없습니다", i + 1))?;
            let keep = !fresh && !used[at];
            let mut e = if fresh { json!({"빈": src_of(&was.e)}) } else { was.e.clone() };
            // 새 페이지도 앞 페이지의 묶음 · 프로젝트를 이어받음
            if fresh { for k in ["묶음", "구역", "프로젝트"] { if let Some(v) = was.e.get(k) { e[k] = v.clone(); } } }
            if let Some(t) = it["이름"].as_str().filter(|t| !t.trim().is_empty()) { e["이름"] = json!(t); }
            if let Some(g) = it["묶음"].as_str().filter(|t| !t.trim().is_empty()) {
                e["묶음"] = json!(g);
                if let Some(o) = e.as_object_mut() { o.remove("구역"); o.remove("프로젝트"); }
                // 옮겨 갈 묶음의 구역(프로젝트)을 지금 화면에서 — 그 묶음이 새 프로젝트면 처음 배치표에는 없음
                if let Some(q) = a.plan["쪽"].as_array().and_then(|p| p.iter().position(|q| sv(&q["묶음"]) == g)) {
                    e["구역"] = a.plan["쪽"][q]["구역"].clone();
                    if let Some(v) = old.get(q).and_then(|r| r.e.get("프로젝트")) { e["프로젝트"] = v.clone(); }
                }
            }
            for k in ["구역", "프로젝트"] { if let Some(v) = it.get(k) { e[k] = v.clone(); } }
            let id = if keep { used[at] = true; was.id } else { next += 1; if !fresh { copies.push((new.len(), at)); } next - 1 };
            new.push(PageRef { id, e });
        }
        // 지운 묶음의 페이지는 저장 문서에 없지만 화면에는 남겨 둠 (묶음 지우기 되돌리기)
        for at in 0..n { if !order.contains(&at) { used[at] = true; new.push(old[at].clone()); } }
        if new == old { return Ok((None, Value::Null, Value::Null)); }
        let mut to = vec![None; n];
        for (i, r) in old.iter().enumerate() { to[i] = new.iter().position(|x| x.id == r.id); }
        let m = Map1 { to, src: old.iter().map(|r| src_of(&r.e)).collect(), new: new.clone() };
        let mut t = moved(&a.s, &m, &copies).map_err(|_| REOPEN.to_string())?;
        t.pp = if new == identity() { vec![] } else { new.clone() };
        let fresh: Vec<usize> = new.iter().enumerate().filter(|(p, r)| blank(&r.e) && !old.iter().any(|x| x.id == r.id) && !copies.iter().any(|c| c.0 == *p)).map(|x| x.0).collect();
        let from = if fresh.is_empty() { Value::Null } else { a.build_plan().0 }; // 고친 것까지 굳힌 배치표 (공통 머리말 선을 여기서 읽음)
        let before = thin(&a.plan);
        let cur = m.to.get(a.cur).copied().flatten().unwrap_or(0);
        info::rec_snap(a);
        if let Err(e) = apply(a, &new) { info::drop_snap_in(a); return Err(e); }
        a.s = t;
        // 새 빈 페이지의 머리 설정은 틀에서
        let hd0 = hub::orig().1;
        for (p, r) in new.iter().enumerate() { if blank(&r.e) && !old.iter().any(|x| x.id == r.id) && !copies.iter().any(|c| c.0 == p) { if let Some(v) = hd0.get(&p.to_string()) { a.s.hd.insert(p.to_string(), v.clone()); } } }
        if !fresh.is_empty() { super::hed::give_lines(a, &from, &fresh); }
        a.sel = None;
        a.cur = if go < new.len() { go } else { cur };
        Ok((Some(a.cur), before, thin(&a.plan)))
    }).unwrap_or_else(|| Err("화면이 바쁩니다 — 잠시 뒤 다시 해 주세요".into()))?;
    let (Some(go), before, after) = out else { return Ok("바뀐 것이 없습니다".into()) };
    let toc = finish(before_set, &before, &after, &had, go);
    log::push(json!({"명령": "쪽.차례", "목록": list}));
    Ok(if toc.is_empty() { format!("페이지 {}장", list.len()) } else { format!("페이지 {}장 · {}", list.len(), toc) })
}
/// 차례를 바꾼 뒤: 묶음 장수 · 다시 그리기 · 목차 · 보여 줄 페이지. 목차를 고쳤으면 그 말
fn finish(before_set: Value, before: &Value, after: &Value, had: &HashSet<u32>, go: usize) -> String {
    multi::clear();
    hd::unselect_quiet();
    let set0 = before_set.clone();
    let mut set = before_set;
    pas_core::pages::recount(&mut set, before, after);
    if set != info::set_now() { info::upd_set(|s| *s = set); }
    with(|a| {
        let fresh: HashSet<usize> = current().iter().enumerate().filter(|(_, r)| !had.contains(&r.id)).map(|(n, _)| n).collect();
        redraw_all(a, &fresh);
    });
    let toc = tocx::after_bundle(); // 목차 번호도 바뀐 차례로 (되돌리기 한 번에 함께)
    // 통합정보 값(묶음 장수)이 바뀐 때만, 페이지가 먼저 보인 뒤에 다시 그림
    if info::set_now() != set0 {
        let c = Closure::once_into_js(info::redraw);
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    }
    // 탭 누르기는 지금 누르기가 끝난 뒤에 (누르기 안에서 또 누르면 오류)
    let c = Closure::once_into_js(move || show(go));
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    toc
}
/// 편집 상태를 차례 new의 번호로 (new에 없는 페이지는 빠짐). 맞출 수 없으면 None
pub fn rebase(s: &St, new: &[PageRef]) -> Option<St> {
    let old = layout(s);
    if old == new { return Some(s.clone()); }
    let m = Map1 { to: old.iter().map(|r| new.iter().position(|x| x.id == r.id)).collect(), src: old.iter().map(|r| src_of(&r.e)).collect(), new: new.to_vec() };
    let mut t = moved(s, &m, &[]).ok()?;
    t.pp = if new == identity().as_slice() { vec![] } else { new.to_vec() };
    Some(t)
}
/// 문서를 연 때의 차례 · 이름 · 묶음으로 (base = 화면 안에서 바꿔 연 문서의 처음, 없으면 파일 그대로). 뺀 페이지는 처음 모습으로 살리고 새 페이지는 뺌. 되돌리기 한 번
pub fn rewind(base: Option<St>) -> Result<(), String> {
    if !ready() { return Err(words::BK_LOST.into()); }
    let before_set = info::set_now();
    let had: HashSet<u32> = current().iter().map(|r| r.id).collect();
    let (before, after, go) = with(|a| {
        sync(a);
        let old = current();
        let want = base.as_ref().map(layout).unwrap_or_else(identity);
        let mut t = rebase(&a.s, &want).ok_or(words::BK_TIED)?;
        let before = thin(&a.plan);
        let go = old.get(a.cur).and_then(|r| want.iter().position(|x| x.id == r.id)).unwrap_or(0);
        info::rec_snap(a);
        if let Err(e) = apply(a, &want) { info::drop_snap_in(a); return Err(e); }
        let first = base.unwrap_or_else(|| pgback::from_file(a));
        for (p, r) in want.iter().enumerate() { if !had.contains(&r.id) { pgback::put_page(&mut t, &first, p); } }
        a.s = t;
        a.sel = None;
        a.cur = go;
        Ok((before, thin(&a.plan), go))
    }).unwrap_or_else(|| Err("화면이 바쁩니다 — 잠시 뒤 다시 해 주세요".into()))?;
    finish(before_set, &before, &after, &had, go);
    Ok(())
}
/// 본체 없이 연 화면에서 다른 차례의 문서를 열 때: 문서의 페이지마다 처음 배치표의 어느 페이지에서 왔는지 찾아 화면을 그 차례로 펼침.
/// 문서에는 차례가 없으므로(배치표가 이미 그 차례) 칸 종류 · 이름 · 자리와 페이지 이름으로 견줌. 온 곳을 못 찾으면 새 빈 페이지. 맞았는지는 부른 쪽이 지문으로 확인
pub fn follow(a: &mut App, doc: &Value) {
    if !ready() { return; }
    let new = PLAN0.with(|p0| {
        let p0 = p0.borrow();
        let (Some(olds), Some(pages)) = (p0["쪽"].as_array(), doc["쪽"].as_array()) else { return vec![] };
        let kind = |b: &Value| (sv(&b["k"]), sv(&b["label"]), sv(&b["특수"]));
        let spot = |b: &Value| [b["c"].as_i64(), b["n"].as_i64(), b["r"].as_i64(), b["m"].as_i64()];
        let near = |q: &Value, p: &Value| ["이름", "묶음", "구역", "대제목", "틀", "헤더"].iter().filter(|k| q[**k] == p[**k]).count();
        let mut next = ELS.with(|e| e.borrow().keys().copied().max().unwrap_or(0)).max(olds.len() as u32) + 1;
        let mut used = vec![false; olds.len()];
        pages.iter().map(|p| {
            let empty = vec![];
            let line = |b: &&Value| sv(&b["label"]) != pas_core::pages::HEAD_LINE; // 머리말 선은 새 빈 페이지에도 들어가므로 세지 않음
            let bs: Vec<&Value> = p["블록"].as_array().unwrap_or(&empty).iter().filter(line).collect();
            // (같은 칸 수, 자리까지 같은 칸 수, 페이지 값이 같은 수, 아직 안 쓴 페이지)
            let score = |i: usize| {
                let mut left = bs.clone();
                let (mut n, mut at) = (0usize, 0usize);
                for b in olds[i]["블록"].as_array().into_iter().flatten().filter(line) {
                    let hit = left.iter().position(|x| kind(x) == kind(b) && spot(x) == spot(b)).map(|j| (j, 1)).or_else(|| left.iter().position(|x| kind(x) == kind(b)).map(|j| (j, 0)));
                    if let Some((j, s)) = hit { left.remove(j); n += 1; at += s; }
                }
                (n, at, near(&olds[i], p), !used[i])
            };
            let best = (0..olds.len()).map(|i| (score(i), i)).max_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1)));
            // 칸이 절반 넘게 남았거나 제자리에 그대로 있는 칸이 있거나, 칸이 없던 페이지가 이름까지 같으면 그 페이지
            let from = best.filter(|(s, i)| { let n = olds[*i]["블록"].as_array().map(|b| b.iter().filter(line).count()).unwrap_or(0); if n == 0 { bs.is_empty() && olds[*i]["이름"] == p["이름"] } else { s.0 * 2 >= n || s.1 > 0 } }).map(|x| x.1);
            let sec = sv(&p["구역"]);
            let (mut e, id) = match from {
                Some(i) => { let id = if used[i] { next += 1; next - 1 } else { i as u32 }; used[i] = true; (json!({"쪽": i}), id) }
                None => {
                    let like = (0..olds.len()).max_by_key(|&i| (near(&olds[i], p), std::cmp::Reverse(i))).unwrap_or(0);
                    next += 1;
                    (json!({"빈": like}), next - 1)
                }
            };
            let o = &olds[src_of(&e)];
            if blank(&e) || o["이름"] != p["이름"] { e["이름"] = p["이름"].clone(); }
            if o["묶음"] != p["묶음"] || o["구역"] != p["구역"] { e["묶음"] = p["묶음"].clone(); e["구역"] = json!(sec); }
            let pj = &doc["프로젝트"][&sec];
            if pj.is_object() && *pj != p0["프로젝트"][&sec] { e["묶음"] = p["묶음"].clone(); e["구역"] = json!(sec); e["프로젝트"] = pj.clone(); }
            PageRef { id, e }
        }).collect::<Vec<_>>()
    });
    if new.is_empty() || new == current() { return; }
    let was = std::mem::take(&mut a.s);
    if let Err(e) = apply(a, &new) { a.s = was; toast(&format!("페이지 차례를 펼치지 못했습니다: {}", e)); return; }
    a.s.pp = if new == identity() { vec![] } else { new };
    a.s = a.fresh();
}
pub const REOPEN: &str = "다시 열기";
/// 차례가 바뀐 뒤 다시 그림 (기록 비교는 새 번호를 바탕으로). 옮긴 페이지의 글 칸은 화면 요소가 그대로 따라오므로
/// 새로 생긴 페이지(fresh)의 칸과 그림 · 자료 칸만 다시 그림 — 페이지가 많아도 빠르게
fn redraw_all(a: &mut App, fresh: &HashSet<usize>) {
    rec::quiet(true);
    let new_page = |k: &str| match a.s.add.get(k) { Some(x) => fresh.contains(&x.p), None => split(k).and_then(|x| x.0.parse::<usize>().ok()).map(|p| fresh.contains(&p)).unwrap_or(false) };
    let ks: HashSet<String> = a.s.geo.keys().filter(|k| new_page(k) || a.s.dat.contains_key(*k) || matches!(a.s.img.get(*k), Some(Some(_)))).cloned().collect();
    a.render_some(ks);
    rec::init(a);
    a.save();
    a.set_cur(a.cur);
    kan::draw_prop(a);
    rec::quiet(false);
}
/// 옮긴 페이지가 든 묶음 탭을 열고 그 페이지로 (「전체」를 보고 있었으면 그대로)
fn show(p: usize) {
    let Some(sh) = sheet_of(p) else { return };
    let tab = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    if tab != "all" && tab != "info" { if let Some(t) = pwrap(&sh).and_then(|w| q(&format!("#tabs .tab[data-tab=\"{}\"]", data(&w, "b")))) { he(&t).click(); } }
    if sh.get_bounding_client_rect().height() > 0.0 { let r = sh.get_bounding_client_rect(); let vh = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0); if r.top() > vh - 120.0 || r.bottom() < 120.0 { sh.scroll_into_view(); } }
    with(|a| a.set_cur(p));
}
