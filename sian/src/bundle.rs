//! 묶음 — 빼기 · 되살리기 · 삭제(D3) · 끌어 놓아 순서 바꾸기(D4) · 순서대로 쪽 차례 · 쪽 번호(D5)
//!
//! 묶음 이름(명령의 「묶음」): 프로젝트 = `P01` 처럼 「P + 연번」, 그 밖 = 이름(없으면 종류: 공통 · 마무리 · 개념정리 …).
//! 통합정보.묶음[i].상태 = 쓰기 | 빼기 · 통합정보.지운묶음 = [삭제한 묶음 이름] (되돌리기로 살아남)
use super::*;

/// 화면의 쪽 묶음 하나 (P-002가 만든 둘째 탭줄의 탭 하나)
#[derive(Clone, Debug)]
pub struct PB { pub key: String, /// 만들 때의 이름 (「지운묶음」은 이 이름)
 pub raw: String, pub tab: String, pub label: String, pub pages: Vec<usize> }
thread_local! {
    static PBS: RefCell<Vec<PB>> = RefCell::new(vec![]);
    static HDR: RefCell<Vec<bool>> = RefCell::new(vec![]);
    static DRAG: RefCell<Option<Dr>> = RefCell::new(None);
    static NOCLICK: RefCell<f64> = RefCell::new(0.0);
    /// 이름을 바꾼 묶음: 만들 때 이름 → 그 뒤에 가진 이름들 (이 브라우저에 둠 · 되돌려도 짝이 맞음)
    static ALIAS: RefCell<BTreeMap<String, Vec<String>>> = RefCell::new(BTreeMap::new());
}
struct Dr { row: bool, key: String, i: String, x: f64, y: f64, moved: bool, ghost: Option<Element> }

/// 통합정보 묶음 한 줄의 이름
pub fn skey(b: &Value) -> String {
    let kind = sv(&b["종류"]);
    if kind == "프로젝트" { return format!("P{}", sv(&b["연번"])); }
    let n = sv(&b["이름"]);
    if n.trim().is_empty() { kind } else { n }
}
/// 처음 한 번: 쪽 → 묶음 (쪽의 구역 · 묶음 · 탭)
pub fn init(plan: &Value) { let key = alias_key(); read_pages(plan, key); }
/// 페이지 차례를 바꾼 뒤 다시 (App을 빌린 안에서 부르므로 보관 이름을 받음)
pub fn reinit(plan: &Value, app_key: &str) { read_pages(plan, format!("{}:묶음이름", app_key)); }
fn read_pages(plan: &Value, alias: String) {
    let mut v: Vec<PB> = vec![];
    for w in qa(".pwrap[data-b]") {
        let tab = data(&w, "b");
        let Some(p) = w.query_selector(".sheet[data-p]").ok().flatten().and_then(|s| data(&s, "p").parse::<usize>().ok()) else { continue };
        if let Some(b) = v.iter_mut().find(|b| b.tab == tab) { b.pages.push(p); continue; }
        let pg = &plan["쪽"][p];
        let sec = sv(&pg["구역"]);
        let mb = sv(&pg["묶음"]);
        let key = if sec.starts_with('P') { sec.clone() } else if !mb.is_empty() { mb.split(" · ").next().unwrap_or(&mb).to_string() } else if sec == "E" { "마무리".into() } else { "공통".into() };
        let label = q(&format!("#tabs .tab[data-tab=\"{}\"]", tab)).and_then(|t| t.first_child()).and_then(|n| n.text_content()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or(key.clone());
        v.push(PB { raw: key.clone(), key, tab, label, pages: vec![p] });
    }
    // 같은 이름이 둘이면 뒤엣것에 번호
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for b in v.iter_mut() { let n = seen.entry(b.key.clone()).or_default(); *n += 1; if *n > 1 { b.key = format!("{}#{}", b.key, n); b.raw = b.key.clone(); } }
    PBS.with(|x| *x.borrow_mut() = v);
    let al = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(&alias).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    ALIAS.with(|x| *x.borrow_mut() = al);
    let hdr: Vec<bool> = plan["쪽"].as_array().map(|a| a.iter().map(|pg| pg.get("헤더").and_then(|v| v.as_bool()).unwrap_or(true)).collect()).unwrap_or_default();
    HDR.with(|x| *x.borrow_mut() = hdr);
}
fn raw_all() -> Vec<PB> { PBS.with(|x| x.borrow().clone()) }
fn alias_key() -> String { with(|a| format!("{}:묶음이름", a.key)).unwrap_or_default() }
/// 화면 묶음 (이름을 바꾼 것은 지금 이름으로)
pub fn all() -> Vec<PB> {
    let mut v = raw_all();
    if ALIAS.with(|x| x.borrow().is_empty()) { return v; }
    let set = info::set_now();
    for (i, hit) in matched(&set).0.into_iter().enumerate() {
        let Some(p) = hit.and_then(|j| v.get_mut(j)) else { continue };
        let row = &set["묶음"][i];
        let k = skey(row);
        if p.raw.split('#').next() == Some(k.as_str()) { continue; }
        p.label = k.clone();
        p.key = k;
    }
    v
}
/// 통합정보 묶음 i → 화면 묶음 (이름이 같은 것 차례대로 · 지운 것은 빼고 · 그다음 바꾼 이름)
pub fn matched(set: &Value) -> (Vec<Option<usize>>, Vec<bool>) {
    let pbs = raw_all();
    let gone: Vec<String> = set["지운묶음"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
    let mut used = vec![false; pbs.len()];
    let keys: Vec<String> = set["묶음"].as_array().map(|a| a.iter().map(skey).collect()).unwrap_or_default();
    let mut m: Vec<Option<usize>> = vec![None; keys.len()];
    for (i, k) in keys.iter().enumerate() {
        let hit = pbs.iter().enumerate().position(|(j, p)| !used[j] && !gone.contains(&p.raw) && p.raw.split('#').next() == Some(k.as_str()));
        if let Some(j) = hit { used[j] = true; m[i] = hit; }
    }
    ALIAS.with(|al| {
        let al = al.borrow();
        for (i, k) in keys.iter().enumerate() {
            if m[i].is_some() { continue; }
            let hit = pbs.iter().enumerate().position(|(j, p)| !used[j] && !gone.contains(&p.raw) && al.get(&p.raw).map(|n| n.contains(k)).unwrap_or(false));
            if let Some(j) = hit { used[j] = true; m[i] = hit; }
        }
    });
    (m, used)
}
/// 통합정보 묶음 i를 고침 — 이름이 바뀌면 화면 묶음 짝(과 색 프리셋 고름)도 새 이름으로
pub fn rename_row(i: usize, f: impl FnOnce(&mut Value)) {
    let set = info::set_now();
    let old = matched(&set).0.get(i).copied().flatten().and_then(|j| all().get(j).map(|p| (p.raw.clone(), p.key.clone())));
    info::upd_set(f);
    let Some((raw, was)) = old else { return };
    let row = info::set_now()["묶음"][i].clone();
    let now = skey(&row);
    if now == was || now == was.split('#').next().unwrap_or("") || sv(&row["종류"]) == "프로젝트" || sv(&set["묶음"][i]["종류"]) == "프로젝트" { return; }
    ALIAS.with(|al| {
        let mut al = al.borrow_mut();
        let n = al.entry(raw).or_default();
        if !n.contains(&now) { n.push(now.clone()); }
        if let Ok(Some(ls)) = win().local_storage() { let _ = ls.set_item(&alias_key(), &json!(*al).to_string()); }
    });
    info::upd_set(|s| move_color(s, &was, &now));
}
fn move_color(s: &mut Value, from: &str, to: &str) {
    if let Some(m) = s.get_mut("색프리셋").and_then(|c| c.get_mut("묶음")).and_then(|m| m.as_object_mut()) { if let Some(v) = m.remove(from) { m.insert(to.into(), v); } }
}
/// 페이지 배분을 처음으로 되돌리기 앞: 바꾼 이름에 붙은 색 프리셋 고름을 처음 이름으로
pub fn unrename(set: &mut Value) {
    let pbs = raw_all();
    let names: Vec<String> = set["묶음"].as_array().map(|a| a.iter().map(skey).collect()).unwrap_or_default();
    for (i, hit) in matched(set).0.into_iter().enumerate() {
        let (Some(p), Some(now)) = (hit.and_then(|j| pbs.get(j)), names.get(i)) else { continue };
        let base = p.raw.split('#').next().unwrap_or(&p.raw);
        if base != now { move_color(set, now, base); }
    }
}
/// 상태: "쓰기" | "빼기" | "지움"
#[derive(Clone, Debug, PartialEq)]
pub enum S { On, Out, Del }
/// 화면 차례대로 (묶음, 상태) — 통합정보 묶음 차례, 거기 없는 화면 묶음은 원래 자리 순서로 끝에
pub fn order() -> Vec<(PB, S)> {
    let set = info::set_now();
    let pbs = all();
    let (m, used) = matched(&set);
    let gone: Vec<String> = set["지운묶음"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
    let mut out = vec![];
    let bs = set["묶음"].as_array().cloned().unwrap_or_default();
    for (i, hit) in m.iter().enumerate() {
        let Some(j) = hit else { continue };
        let st = if sv(&bs[i]["상태"]) == "빼기" { S::Out } else { S::On };
        out.push((pbs[*j].clone(), st));
    }
    // 표에 없는 화면 묶음은 맨 뒤로 보내지 않고 만든 차례의 앞 묶음 바로 뒤에 (프로젝트를 바꿔 고른 줄 따위)
    for (j, p) in pbs.iter().enumerate() {
        if used[j] { continue; }
        let at = pbs[..j].iter().rev().find_map(|q| out.iter().position(|(o, _): &(PB, S)| o.tab == q.tab)).map(|i| i + 1).unwrap_or(0);
        out.insert(at, (p.clone(), if gone.contains(&p.raw) { S::Del } else { S::On }));
    }
    out
}
/// 쪽 차례 (지운 묶음 빼고) · 그 쪽이 뺀 묶음인지
pub fn page_order() -> Vec<(usize, bool)> {
    order().into_iter().filter(|(_, s)| *s != S::Del).flat_map(|(b, s)| b.pages.into_iter().map(move |p| (p, s == S::Out))).collect()
}
/// 쪽 p의 묶음
pub fn of_page(p: usize) -> Option<PB> { all().into_iter().find(|b| b.pages.contains(&p)) }
/// 이름(또는 탭 · 보이는 이름)으로 화면 묶음 찾기
pub fn find(name: &str) -> Option<PB> {
    let n = name.trim();
    all().into_iter().find(|b| b.key == n || b.tab == n || b.label == n || b.raw == n || b.key.trim_start_matches('P') == n.trim_start_matches('P') && n.starts_with('P'))
}

/// 통합정보대로 화면을 맞춤: 쪽 차례 · 탭 차례 · 빼기 탭 · 흐리게 · 쪽 번호
pub fn apply() {
    let ord = order();
    let pages = q("#pages");
    if let Some(host) = &pages {
        for (b, _) in &ord { for p in &b.pages { if let Some(w) = sheet_of(*p).and_then(|s| s.closest(".pwrap").ok().flatten()) { host.append_child(&w).ok(); } } }
    }
    let tabs = q("#tabs");
    for (b, s) in &ord {
        if let Some(t) = q(&format!("#tabs .tab[data-tab=\"{}\"]", b.tab)) {
            if let Some(h) = &tabs { h.append_child(&t).ok(); }
            t.set_attribute("data-key", &b.key).ok();
            // 이름을 바꾼 묶음은 탭 글도 (되돌리면 처음 글로)
            if let Some(n) = t.first_child().filter(|n| n.node_type() == 3) { if n.text_content().unwrap_or_default().trim() != b.label { n.set_text_content(Some(&format!("{} ", b.label))); } }
            cls(&t, "bout", *s == S::Out);
            cls(&t, "bdel", *s == S::Del);
            let base = t.get_attribute("data-t0").unwrap_or_else(|| { let v = t.get_attribute("title").unwrap_or_default(); t.set_attribute("data-t0", &v).ok(); v });
            t.set_attribute("title", &match s { S::Out => format!("{} — 뺀 묶음 (전체 출력 · 페이지 번호에서 빠짐 · 끌어서 순서 바꾸기)", base), _ => format!("{} — 끌어서 순서 바꾸기", base) }).ok();
        }
        for p in &b.pages { if let Some(w) = sheet_of(*p).and_then(|s| s.closest(".pwrap").ok().flatten()) { cls(&w, "bout", *s == S::Out); cls(&w, "bdel", *s == S::Del); } }
    }
    // 빼기 탭 (맨 끝)
    let n_out = ord.iter().filter(|x| x.1 == S::Out).count();
    let ot = q("#tabs .tab[data-tab=\"out\"]").unwrap_or_else(|| {
        let t = create("button", "tab outtab");
        t.set_attribute("data-tab", "out").ok();
        t.set_attribute("title", "뺀 묶음 — 전체 출력과 페이지 번호에 넣지 않는 묶음. 여기서 복원 · 삭제").ok();
        listen::<MouseEvent>(&t, "click", None, |_| info::show_tab("out"));
        t
    });
    if let Some(h) = &tabs { h.append_child(&ot).ok(); }
    ot.set_inner_html(&format!("빼기 <small>{}</small>", n_out));
    cls(&ot, "empty", n_out == 0);
    // 「전체」 탭 쪽 수 = 뺀 · 지운 묶음 빼고
    if let Some(s) = q("#tabs .tab[data-tab=\"all\"] small") { s.set_text_content(Some(&ord.iter().filter(|x| x.1 == S::On).map(|x| x.0.pages.len()).sum::<usize>().to_string())); }
    renumber();
    draw_out_panel(&ord);
    info::refresh_tab();
}
/// 쪽 번호: 뺀 · 지운 묶음은 세지 않음. 뺀 묶음 쪽은 그 자리에 들어갔다면 받았을 번호(그 묶음만 출력할 때 씀)
pub fn renumber() {
    let hdr = HDR.with(|h| h.borrow().clone());
    let custom = rule::number_pages(&page_order(), &hdr);
    let foot = v2614::foot(&page_order());
    let mut seq = 0;
    let mut n = 0;
    let mut run = 0; // 뺀 묶음이 이어질 때 그 안에서 센 수
    for (p, out) in page_order() {
        // v2.6.14 바닥글이 있는 문서: 위 줄 번호도 종이에 찍히는 번호(첫 장부터 차례)와 같게
        if foot { if !out { seq += 1; } if let Some(b) = sheet_of(p).and_then(|s| s.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(".pcap b").ok().flatten()) { let t = format!("{:02}", seq); if !out && b.text_content().unwrap_or_default() != t { b.set_text_content(Some(&t)); } } }
        let h = hdr.get(p).copied().unwrap_or(true);
        let no = if !h { None } else if out { run += 1; Some(n + run) } else { run = 0; n += 1; Some(n) };
        if !out { run = 0; }
        let Some(no) = no else { continue };
        let Some(sh) = sheet_of(p) else { continue };
        let t = format!("{:02}", no);
        if !custom { sh.set_attribute("data-pno", &t).ok(); }
        if custom {} else if let Some(f) = sh.query_selector(".foot").ok().flatten() { if f.text_content().unwrap_or_default() != t { f.set_text_content(Some(&t)); } }
        if foot {} else if let Some(b) = sh.closest(".pwrap").ok().flatten().and_then(|w| w.query_selector(".pcap b").ok().flatten()) { if b.text_content().unwrap_or_default() != t { b.set_text_content(Some(&t)); } }
    }
}
fn draw_out_panel(ord: &[(PB, S)]) {
    let host = q("#outPanel").unwrap_or_else(|| {
        let d = create("div", "");
        d.set_id("outPanel");
        if let (Some(p), Some(pg)) = (q("#board").and_then(|x| x.parent_node()), q("#board")) { p.insert_before(&d, Some(&pg)).ok(); }
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if let Some(b) = closest(&t, "[data-bact]") { let k = data(&b, "key"); match data(&b, "bact").as_str() { "back" => set_state(&k, "쓰기"), "del" => ask_delete(&k), _ => {} } }
        });
        d
    });
    let outs: Vec<&(PB, S)> = ord.iter().filter(|x| x.1 == S::Out).collect();
    let mut h = String::from(r#"<div class="oph"><b>뺀 묶음</b> <span class="mut">전체 출력 · 페이지 번호에서 빠집니다. 그 묶음만 고른 출력(출력 ▾ → 이 묶음)에서는 나옵니다. 원래 자리 탭은 흐리게 남아 있습니다.</span></div>"#);
    if outs.is_empty() { h += r#"<div class="mut">뺀 묶음이 없습니다 — 통합정보 페이지 배분 표에서 「빼기」를 누르면 여기로 옵니다.</div>"#; }
    for (b, _) in outs {
        h += &format!(r#"<div class="opr"><b>{}</b> <span class="mut">{} · {}페이지</span><button data-bact="back" data-key="{}">묶음 복원</button><button data-bact="del" data-key="{}" class="warn">묶음 삭제</button></div>"#,
            esc(&b.label), esc(&b.key), b.pages.len(), esc(&b.key), esc(&b.key));
    }
    host.set_inner_html(&h);
}

// ───────────────────────── 명령 ─────────────────────────
/// 묶음 이름 → 통합정보 묶음 자리 (없으면 화면 묶음만 있는 것 → 새 줄을 만들어 줌)
fn set_index(set: &mut Value, key: &str) -> Option<usize> {
    if !set["묶음"].is_array() { set["묶음"] = json!([]); }
    let pb = find(key);
    let k = pb.as_ref().map(|b| b.key.split('#').next().unwrap_or(&b.key).to_string()).unwrap_or(key.to_string());
    let a = set["묶음"].as_array().unwrap();
    if let Some(i) = a.iter().position(|b| skey(b) == k) { return Some(i); }
    let pb = pb?;
    let nb = if k.starts_with('P') && k[1..].chars().all(|c| c.is_ascii_digit()) { json!({"종류": "프로젝트", "연번": &k[1..], "장수": pb.pages.len()}) } else { json!({"종류": k, "장수": pb.pages.len()}) };
    let a = set["묶음"].as_array_mut().unwrap();
    a.push(nb);
    Some(a.len() - 1)
}
/// 묶음.빼기 / 묶음.되살리기 (상태 = 빼기 | 쓰기) — 화면 단추용 (되돌리기 · 기록 포함)
pub fn set_state(key: &str, st: &str) {
    info::snap_all();
    match state_raw(key, st) {
        Ok(m) => { log::push(json!({"명령": if st == "빼기" { "묶음.빼기" } else { "묶음.되살리기" }, "묶음": key})); let t = after(); toast(&(m + &t)); }
        Err(e) => { info::drop_snap(); toast(&e); }
    }
}
pub fn state_raw(key: &str, st: &str) -> Result<String, String> {
    let label = find(key).map(|b| b.label).unwrap_or(key.to_string());
    let mut err = None;
    info::upd_set(|s| {
        // 지운 묶음을 되살리기
        if st == "쓰기" { if let Some(g) = s["지운묶음"].as_array_mut() { let k0 = find(key).map(|b| b.raw).unwrap_or(key.to_string()); g.retain(|x| sv(x) != k0 && sv(x) != key); } }
        match set_index(s, key) { Some(i) => { s["묶음"][i]["상태"] = json!(st); } None => err = Some(format!("묶음 「{}」을 찾지 못했습니다", key)) }
    });
    if let Some(e) = err { return Err(e); }
    Ok(if st == "빼기" { format!("「{}」 묶음을 뺐습니다 — 둘째 탭줄 맨 끝 「빼기」 탭에 있습니다 (되돌리기 가능)", label) } else { format!("「{}」 묶음을 되살렸습니다", label) })
}
/// 묶음.삭제 — 확인 창
pub fn ask_delete(key: &str) {
    let label = find(key).map(|b| format!("{} ({}페이지)", b.label, b.pages.len())).unwrap_or(key.to_string());
    let k = key.to_string();
    ui::confirm("묶음을 삭제할까요?", &format!("「{}」 묶음과 그 쪽들을 이 문서에서 지웁니다.\n저장 · 내보내기 · 출력에서 빠지고, 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", label), "묶음 삭제", true, move || {
        info::snap_all();
        match delete_raw(&k) { Ok(m) => { log::push(json!({"명령": "묶음.삭제", "묶음": k})); let t = after(); toast(&(m + &t)); } Err(e) => { info::drop_snap(); toast(&e); } }
    });
}
pub fn delete_raw(key: &str) -> Result<String, String> {
    let pb = find(key);
    let k0 = pb.as_ref().map(|b| b.raw.clone()).unwrap_or(key.to_string());
    let now = pb.as_ref().map(|b| b.key.clone()).unwrap_or(key.to_string());
    let mut found = pb.is_some();
    info::upd_set(|s| {
        let k = now.split('#').next().unwrap_or(&now).to_string();
        if let Some(a) = s["묶음"].as_array_mut() { if let Some(i) = a.iter().position(|b| skey(b) == k) { a.remove(i); found = true; } }
        if !s["지운묶음"].is_array() { s["지운묶음"] = json!([]); }
        if pb.is_some() { let g = s["지운묶음"].as_array_mut().unwrap(); if !g.iter().any(|x| sv(x) == k0) { g.push(json!(k0)); } }
    });
    if !found { return Err(format!("묶음 「{}」을 찾지 못했습니다", key)); }
    Ok(format!("「{}」 묶음을 삭제했습니다 (되돌리기로 다시 살림)", pb.map(|b| b.label).unwrap_or(key.to_string())))
}
// ── 설정표 줄 단추: 이름이 같은 묶음이 둘이어도 누른 줄만 ──
fn row_of(i: usize) -> Option<(String, Option<PB>)> {
    let set = info::set_now();
    let b = set["묶음"].as_array()?.get(i)?.clone();
    let pb = matched(&set).0.get(i).copied().flatten().and_then(|j| all().get(j).cloned());
    Some((pb.as_ref().map(|p| p.key.clone()).unwrap_or_else(|| skey(&b)), pb))
}
pub fn set_state_row(i: usize, st: &str) {
    let Some((k, pb)) = row_of(i) else { return };
    let label = pb.map(|p| p.label).unwrap_or_else(|| k.clone());
    info::snap_all();
    info::upd_set(|s| { s["묶음"][i]["상태"] = json!(st); });
    log::push(json!({"명령": if st == "빼기" { "묶음.빼기" } else { "묶음.되살리기" }, "묶음": k}));
    let t = after();
    toast(&(if st == "빼기" { format!("「{}」 묶음을 뺐습니다 — 둘째 탭줄 맨 끝 「빼기」 탭에 있습니다 (되돌리기 가능)", label) } else { format!("「{}」 묶음을 되살렸습니다", label) } + &t));
}
pub fn ask_delete_row(i: usize) {
    let Some((k, pb)) = row_of(i) else { return };
    let label = pb.as_ref().map(|b| format!("{} ({}페이지)", b.label, b.pages.len())).unwrap_or_else(|| k.clone());
    let what = if pb.is_some() { "묶음과 그 페이지들을" } else { "묶음 줄을 (화면에 페이지 없음)" };
    ui::confirm("묶음을 삭제할까요?", &format!("「{}」 {} 이 문서에서 지웁니다.\n저장 · 내보내기 · 출력에서 빠지고, 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", label, what), "묶음 삭제", true, move || {
        info::snap_all();
        info::upd_set(|s| {
            if let Some(a) = s["묶음"].as_array_mut() { if i < a.len() { a.remove(i); } }
            if let Some(p) = &pb {
                if !s["지운묶음"].is_array() { s["지운묶음"] = json!([]); }
                if let Some(g) = s["지운묶음"].as_array_mut() { if !g.iter().any(|x| sv(x) == p.raw) { g.push(json!(p.raw)); } }
            }
        });
        log::push(json!({"명령": "묶음.삭제", "묶음": k}));
        let t = after();
        toast(&format!("「{}」 묶음을 삭제했습니다 (되돌리기로 다시 살림){}", label, t));
    });
}
/// 설정표 줄 차례 바꿈 (perm[새 자리] = 옛 자리)
pub fn reorder_rows(perm: Vec<usize>) {
    info::snap_all();
    let mut names = vec![];
    info::upd_set(|s| {
        let Some(a) = s["묶음"].as_array_mut() else { return };
        if a.len() != perm.len() { return; }
        let next: Vec<Value> = perm.iter().filter_map(|i| a.get(*i).cloned()).collect();
        if next.len() == a.len() { *a = next; names = a.iter().map(skey).collect(); }
    });
    if names.is_empty() { info::drop_snap(); return; }
    log::push(json!({"명령": "묶음.순서", "순서": names}));
    let t = after();
    toast(&format!("묶음 순서를 바꿨습니다 — 페이지 차례도 바로 바뀜 (되돌리기 가능){}", t));
}
/// 묶음.순서 — 이름 차례대로 (목록에 없는 묶음은 제자리)
pub fn reorder_raw(names: &[String]) -> Result<String, String> {
    let mut err = None;
    info::upd_set(|s| {
        let keys: Vec<String> = names.iter().map(|n| find(n).map(|b| b.key.split('#').next().unwrap_or(&b.key).to_string()).unwrap_or(n.clone())).collect();
        for k in &keys { if set_index(s, k).is_none() { err = Some(format!("묶음 「{}」을 찾지 못했습니다", k)); return; } }
        let Some(a) = s["묶음"].as_array_mut() else { return };
        let slots: Vec<usize> = (0..a.len()).filter(|i| keys.contains(&skey(&a[*i]))).collect();
        let mut picked: Vec<Value> = keys.iter().filter_map(|k| a.iter().find(|b| &skey(b) == k).cloned()).collect();
        picked.dedup_by(|x, y| skey(x) == skey(y));
        for (slot, b) in slots.iter().zip(picked.into_iter()) { a[*slot] = b; }
    });
    match err { Some(e) => Err(e), None => Ok("묶음 순서를 바꿨습니다 — 페이지 차례도 바로 바뀜 (되돌리기 가능)".into()) }
}
pub fn reorder(names: Vec<String>) {
    info::snap_all();
    match reorder_raw(&names) { Ok(m) => { log::push(json!({"명령": "묶음.순서", "순서": names})); let t = after(); toast(&(m + &t)); } Err(e) => { info::drop_snap(); toast(&e); } }
}
/// 통합정보가 바뀐 뒤: 표 · 화면 다시
pub fn after() -> String { info::redraw(); let m = tocx::after_bundle(); if m.is_empty() { m } else { format!(" · {}", m) } }

/// 저장 문서의 페이지 차례: 저장 문서의 i번째 = 지금 화면 배치표의 몇 번째인가 (n = 지금 배치표 페이지 수)
pub fn saved_order(n: usize) -> Vec<usize> {
    let ord = page_order();
    if ord.is_empty() { return (0..n).collect(); }
    let mut v: Vec<usize> = ord.iter().map(|x| x.0).filter(|p| *p < n).collect();
    let del: Vec<usize> = order().into_iter().filter(|x| x.1 == S::Del).flat_map(|x| x.0.pages).collect();
    for i in 0..n { if !v.contains(&i) && !del.contains(&i) { v.push(i); } }
    v
}
/// 배치표 내보내기 · 저장: 쪽을 묶음 차례로, 지운 묶음은 빼고, 뺀 묶음 쪽에는 「묶음상태: 빼기」
pub fn reorder_plan(o: &mut Map<String, Value>) {
    let Some(mut pages) = o.get("쪽").and_then(|v| v.as_array()).cloned() else { return };
    let renamed = |v: &Value, to: &str| -> Value { let s = sv(v); json!(match s.split_once(" · ") { Some((_, rest)) => format!("{} · {}", to, rest), None => to.to_string() }) };
    for b in all().into_iter().filter(|b| b.raw.split('#').next() != Some(b.key.as_str()) && b.key != b.raw) {
        for p in &b.pages { if let Some(pg) = pages.get_mut(*p) { pg["묶음"] = renamed(&pg["묶음"], &b.key); } }
        let from = b.raw.split('#').next().unwrap_or(&b.raw).to_string();
        if let Some(ms) = o.get_mut("묶음").and_then(|v| v.as_array_mut()) { for m in ms { let n = sv(&m["이름"]); if n.split(" · ").next() == Some(from.as_str()) { m["이름"] = renamed(&m["이름"], &b.key); } } }
    }
    let ord = page_order();
    if ord.is_empty() { return; }
    let mut seen = vec![false; pages.len()];
    let mut out = vec![];
    for (p, ex) in &ord {
        let Some(pg) = pages.get(*p) else { continue };
        seen[*p] = true;
        let mut pg = pg.clone();
        if *ex { pg["묶음상태"] = json!("빼기"); }
        out.push(pg);
    }
    // 화면 묶음에 없는 쪽 (지운 묶음 빼고) — 원래 자리 끝에
    let del: Vec<usize> = order().into_iter().filter(|x| x.1 == S::Del).flat_map(|x| x.0.pages).collect();
    for (i, pg) in pages.into_iter().enumerate() { if !seen[i] && !del.contains(&i) { out.push(pg); } }
    o.insert("쪽".into(), Value::Array(out));
}

// ───────────────────────── 끌어 놓기 (설정표 줄 · 둘째 탭줄) ─────────────────────────
pub fn wire() {
    let d: web_sys::EventTarget = doc().into();
    listen::<PointerEvent>(&d, "pointerdown", None, |e| {
        if e.button() != 0 { return; }
        let t = e.target();
        let (row, key, i) = if let Some(g) = closest(&t, "#setEd .sGrip") {
            let r = g.closest("tr[data-key]").ok().flatten();
            (true, r.as_ref().map(|r| data(r, "key")).unwrap_or_default(), r.map(|r| data(&r, "i")).unwrap_or_default())
        } else if let Some(tb) = closest(&t, "#tabs .tab[data-key]") {
            (false, data(&tb, "key"), String::new())
        } else { return };
        if key.is_empty() { return; }
        if row { e.prevent_default(); }
        DRAG.with(|x| *x.borrow_mut() = Some(Dr { row, key, i, x: e.client_x() as f64, y: e.client_y() as f64, moved: false, ghost: None }));
    });
    listen::<PointerEvent>(&d, "pointermove", None, |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        DRAG.with(|dr| {
            let mut dr = dr.borrow_mut();
            let Some(g) = dr.as_mut() else { return };
            if !g.moved {
                if ((x - g.x).powi(2) + (y - g.y).powi(2)).sqrt() < 6.0 { return; }
                g.moved = true;
                let label = find(&g.key).map(|b| b.label).unwrap_or(g.key.clone());
                let gh = create("div", "ghost gt");
                gh.set_text_content(Some(&format!("↕ {}", label)));
                doc().body().unwrap().append_child(&gh).ok();
                g.ghost = Some(gh);
                if let Some(b) = doc().body() { cls(&b, "bdrag", true); }
            }
            if let Some(gh) = &g.ghost { css(gh, "left", &format!("{}px", x + 12.0)); css(gh, "top", &format!("{}px", y + 12.0)); }
            for el in qa(".dropB, .dropA") { cls(&el, "dropB", false); cls(&el, "dropA", false); }
            if let Some((el, before)) = target(g.row, x, y) { if data(&el, "key") != g.key || data(&el, "i") != g.i { cls(&el, if before { "dropB" } else { "dropA" }, true); } }
        });
    });
    listen::<PointerEvent>(&d, "pointerup", None, |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let Some(g) = DRAG.with(|dr| dr.borrow_mut().take()) else { return };
        for el in qa(".dropB, .dropA") { cls(&el, "dropB", false); cls(&el, "dropA", false); }
        if let Some(gh) = &g.ghost { gh.remove(); }
        if let Some(b) = doc().body() { cls(&b, "bdrag", false); }
        if !g.moved { return; }
        NOCLICK.with(|n| *n.borrow_mut() = now_ms());
        let Some((el, before)) = target(g.row, x, y) else { return };
        let to = data(&el, "key");
        if to.is_empty() || (!g.row && to == g.key) || (g.row && data(&el, "i") == g.i) { return; }
        // 지금 차례(설정표 줄 또는 탭 차례)에서 옮김 — 설정표는 줄 번호로 (이름이 같은 줄이 있어도 그 줄만)
        if g.row {
            let (Ok(from), Ok(over)) = (g.i.parse::<usize>(), data(&el, "i").parse::<usize>()) else { return };
            let mut perm: Vec<usize> = (0..qa("#setEd tr[data-key]").len()).filter(|x| *x != from).collect();
            let at = perm.iter().position(|x| *x == over).map(|x| if before { x } else { x + 1 });
            if let Some(at) = at { perm.insert(at, from); reorder_rows(perm); }
            return;
        }
        let mut keys: Vec<String> = qa("#tabs .tab[data-key]").iter().map(|t| data(t, "key")).collect();
        keys.retain(|k| *k != g.key);
        let at = keys.iter().position(|k| *k == to).map(|i| if before { i } else { i + 1 }).unwrap_or(keys.len());
        keys.insert(at, g.key.clone());
        reorder(keys);
    });
    // 끌어 놓은 뒤 따라오는 누르기는 탭 바꾸기로 치지 않음
    let c = Closure::<dyn FnMut(MouseEvent)>::new(|e: MouseEvent| {
        if now_ms() - NOCLICK.with(|n| *n.borrow()) < 300.0 && closest(&e.target(), "#tabs .tab").is_some() { e.stop_propagation(); e.prevent_default(); }
    });
    let _ = d.add_event_listener_with_callback_and_bool("click", c.as_ref().unchecked_ref(), true);
    c.forget();
}
fn target(row: bool, x: f64, y: f64) -> Option<(Element, bool)> {
    let sel = if row { "#setEd tr[data-key]" } else { "#tabs .tab[data-key]" };
    for el in qa(sel) {
        let r = el.get_bounding_client_rect();
        if row { if y >= r.top() && y < r.bottom() { return Some((el, y < r.top() + r.height() / 2.0)); } }
        else if x >= r.left() && x < r.right() && y >= r.top() - 12.0 && y < r.bottom() + 12.0 { return Some((el, x < r.left() + r.width() / 2.0)); }
    }
    None
}
