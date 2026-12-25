//! 「검사」 — 글 넘침 · 판 밖 · 겹침(같은 앞뒤끼리) · 작은 글자(5pt 아래) · 빈 칸을 찾아 목록으로
//! 결과 모양: [{"종류":"넘침|겹침|판밖|작은글자|빈칸","쪽":3,"칸":"3_2","말":"쉬운 한 줄"}] (쪽은 1부터)
//! 목록을 누르면 그 칸으로 가서 고름 · 칸 위에 작은 배지
use super::*;

pub fn name_of(a: &App, k: &str) -> String {
    let l = if let Some(l) = a.s.lab.get(k) { l.clone() } else if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() };
    if l.trim().is_empty() { format!("{} 칸", kn(&a.kind_of(k))) } else { format!("「{}」", l.trim()) }
}
fn z_of(a: &App, k: &str) -> i64 { a.s.sty.get(k).and_then(|s| s["z"].as_i64()).unwrap_or(0) }
fn item(kind: &str, p: usize, k: &str, msg: String) -> Value { json!({"종류": kind, "쪽": p + 1, "칸": k, "말": msg}) }
fn pt_of(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("pt") { return v.trim().parse().ok(); }
    if let Some(v) = s.strip_suffix("px") { return v.trim().parse::<f64>().ok().map(|x| x * 0.75); }
    None
}
/// 칸 안 글 · 표가 칸보다 넘치는지 (화면에서 잼)
pub(crate) fn overflow(el: &Element) -> bool {
    // 글 상자 자체가 넘치거나(높이 고정) · 글 상자 끝이 칸 아래로 나감(높이 자람)
    let ch = he(el).client_height();
    let over = |e: &Element| { let h = he(e); (h.scroll_height() > h.client_height() + 2 && h.client_height() > 0) || (ch > 0 && h.offset_top() + h.scroll_height() > ch + 2) };
    for sel in [":scope > .tx", ":scope > .dat"] { if let Some(e) = el.query_selector(sel).ok().flatten() { if he(&e).inner_text().trim().is_empty() || getcs_none(&e) { continue; } if over(&e) { return true; } } }
    false
}

pub fn run_list() -> Value {
    let Some(v) = with(|a| run(a)) else { return json!([]) };
    v
}
fn run(a: &App) -> Value {
    lazy::all(a);
    let body = doc().body().unwrap();
    // 숨은 탭의 쪽도 재려고 잠깐 모두 펼침
    let was_xp = has(&body, "xp");
    if !was_xp { cls(&body, "xp", true); }
    let mut out = Vec::new();
    let mut keys: Vec<String> = a.s.geo.keys().filter(|k| a.live(k)).cloned().collect();
    keys.sort_by_key(|k| (a.page_of(k), k.split('_').nth(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(9999), k.clone()));
    let (cols, rows) = (a.g.cols, a.g.rows);
    for k in &keys {
        let p = a.page_of(k);
        if p == usize::MAX { continue; }
        let g = a.s.geo[k];
        let nm = name_of(a, k);
        let Some(el) = blk(k) else { continue };
        // 판 밖
        let mut outside = g[0] < 0 || g[2] < 0 || g[0] + g[1] > cols || g[2] + g[3] > rows;
        if let Some(sh) = sheet_of(p) {
            let (r, s) = (el.get_bounding_client_rect(), sh.get_bounding_client_rect());
            if s.width() > 0.0 && (r.left() < s.left() - 1.0 || r.top() < s.top() - 1.0 || r.right() > s.right() + 1.0 || r.bottom() > s.bottom() + 1.0) { outside = true; }
        }
        if outside { out.push(item("판밖", p, k, format!("{}이(가) 페이지 밖으로 나갔습니다", nm))); }
        // 넘침
        if !a.s.dat.get(k).map(note::is_lead).unwrap_or(false) && overflow(&el) { out.push(item("넘침", p, k, format!("{}의 글 · 표가 칸보다 길어 잘립니다", nm))); }
        // 작은 글자
        let eff = style::effective(a, k);
        let mut fs = eff["fs"].as_f64();
        if fs.is_none() { fs = el.query_selector(":scope > .tx").ok().flatten().and_then(|t| { let s = he(&t).style().get_property_value("font-size").unwrap_or_default(); pt_of(&s) }); }
        let mut small = fs.filter(|f| *f < 5.0);
        if let Some(rs) = a.s.rt.get(k).and_then(|v| v.as_array()) { for r in rs { if let Some(x) = r["pt"].as_f64() { if x < 5.0 { small = Some(small.map(|s: f64| s.min(x)).unwrap_or(x)); } } } }
        if let Some(f) = small { if !text_empty(a, k, &el) { out.push(item("작은글자", p, k, format!("{}의 글자가 {}pt로 너무 작습니다 (5pt 아래)", nm, f))); } }
        // 빈 칸
        let kind = a.kind_of(k);
        let empty = if is_pick(&kind) { a.img_of(k).is_none() && !has(&el, "hasdat") } else { text_empty(a, k, &el) && !has(&el, "hasdat") && !has_other(&el) };
        if empty { out.push(item("빈칸", p, k, format!("{}이(가) 비어 있습니다 ({})", nm, if is_pick(&kind) { "그림 없음" } else { "글 없음" }))); }
        // v2.6.7: 복합 칸 안 그림 · 도면 조각이 비었는지 (숨긴 조각은 빼고)
        if has(&el, "hasdat") {
            let n = qa_in(&el, ".part.pk-img:not(.poff), .part.pk-dwg:not(.poff)").iter().filter(|q| q.query_selector("img").ok().flatten().is_none()).count();
            if n > 0 { out.push(item("빈칸", p, k, format!("{} 안 그림 조각 {}곳이 비어 있습니다 (그림을 조각 위에 끌어 놓으세요)", nm, n))); }
        }
    }
    // 겹침 (같은 쪽 · 같은 앞뒤끼리)
    for i in 0..keys.len() { for j in i + 1..keys.len() {
        let (x, y) = (&keys[i], &keys[j]);
        if a.page_of(x) != a.page_of(y) || z_of(a, x) != z_of(a, y) { continue; }
        // 밀리미터 자리로 견줌 (격자에서 뺀 칸은 옛 격자 값이 남아 있어 거짓 겹침이 났음) · 0.3mm 넘게 · 같은 그룹은 빼고
        let (p, q2) = (super::v269::seen(a, x), super::v269::seen(a, y));
        let (w, h) = ((p[0] + p[2]).min(q2[0] + q2[2]) - p[0].max(q2[0]), (p[1] + p[3]).min(q2[1] + q2[3]) - p[1].max(q2[1]));
        let same_group = super::grp::name_of(a, x).map(|g| super::grp::name_of(a, y).as_deref() == Some(g.as_str())).unwrap_or(false);
        if w > 0.3 && h > 0.3 && !same_group {
            out.push(item("겹침", a.page_of(y), y, format!("{}와(과) {}이(가) 겹칩니다 — 앞뒤를 정하거나 옮기세요", name_of(a, x), name_of(a, y))));
        }
    } }
    super::chk2::more(a, &keys, &mut out); // v2.6.27
    if !was_xp { cls(&body, "xp", false); }
    Value::Array(out)
}
fn text_empty(a: &App, k: &str, el: &Element) -> bool {
    let t = kan::text_of(a, k);
    if !t.trim().is_empty() { return false; }
    el.query_selector(":scope > .tx").ok().flatten().map(|t| he(&t).inner_text().trim().is_empty()).unwrap_or(true)
}
/// 배치표가 그려 둔 특수 칸 내용(단계표 · 목차 · 카드 …)이 있으면 비지 않음
fn has_other(el: &Element) -> bool {
    const UI: [&str; 13] = ["lab", "tx", "swap", "rzh", "kill", "src", "cc", "lkic", "fill", "chkb", "state", "slot-tag", "dat"];
    qa_in(el, ":scope > *").iter().any(|c| !UI.iter().any(|u| has(c, u)) && !he(c).inner_text().trim().is_empty() || c.tag_name() == "IMG")
}

pub fn kname(k: &str) -> &'static str { if let Some(n) = super::chk2::kname(k) { return n; } match k { "넘침" => "글 넘침", "판밖" => "페이지 밖", "겹침" => "겹침", "작은글자" => "작은 글자", "빈칸" => "빈 칸", _ => "기타" } }

pub fn open() {
    let list = run_list();
    let items = list.as_array().cloned().unwrap_or_default();
    for b in qa(".chkb") { b.remove(); }
    let pop = q("#chkPop").unwrap_or_else(|| { let p = create("div", "pop"); p.set_id("chkPop"); doc().body().unwrap().append_child(&p).ok(); p });
    let mut h = format!(r#"<div class="chkH"><b>검사 결과</b> <span>{}</span>{}<button class="sdbtn" data-chk="re">다시 검사</button><button class="sdbtn" data-chk="x" title="닫기">닫기</button></div>"#,
        if items.is_empty() { "고칠 곳이 없습니다".to_string() } else { format!("{}곳", items.len()) },
        if items.iter().any(|x| x["종류"] == "목차") { r#"<button class="sdbtn" data-chk="toc" title="목차에 적힌 번호를 실제 페이지 번호로 고쳐 적음 (되돌리기 가능)">목차 번호 맞추기</button>"# } else { "" });
    if !items.is_empty() {
        let mut cnt: Vec<(String, usize)> = Vec::new();
        for it in &items { let kk = sv(&it["종류"]); if let Some(c) = cnt.iter_mut().find(|c| c.0 == kk) { c.1 += 1; } else { cnt.push((kk, 1)); } }
        h += &format!(r#"<div class="chkS">{}</div><ol class="chkL">"#, cnt.iter().map(|(k, n)| format!("<i class=\"ck-{}\" data-chkf=\"{}\" title=\"누르면 이것만\" style=\"cursor:pointer\">{} {}</i>", k, k, kname(k), n)).collect::<Vec<_>>().join(" "));
        for it in &items {
            let (kk, k) = (sv(&it["종류"]), sv(&it["칸"]));
            h += &format!(r#"<li data-chkk="{}" class="ck-{}"><b>{}페이지</b> <em>{}</em> {}</li>"#, esc(&k), esc(&kk), it["쪽"], kname(&kk), esc(&sv(&it["말"])));
        }
        h += "</ol>";
    }
    pop.set_inner_html(&h);
    cls(&pop, "on", true);
    // 칸 위 배지
    let mut seen: Vec<String> = Vec::new();
    for it in &items {
        let k = sv(&it["칸"]);
        let Some(el) = blk(&k) else { continue };
        let kk = sv(&it["종류"]);
        let b = if seen.contains(&k) { el.query_selector(":scope > .chkb").ok().flatten() } else { None };
        let b = b.unwrap_or_else(|| { let b = create("div", "chkb"); el.append_child(&b).ok(); seen.push(k.clone()); b });
        let t = b.text_content().unwrap_or_default();
        b.set_text_content(Some(&if t.is_empty() { kname(&kk).to_string() } else { format!("{} · {}", t, kname(&kk)) }));
        b.set_attribute("title", &sv(&it["말"])).ok();
    }
}
fn close() { if let Some(p) = q("#chkPop") { cls(&p, "on", false); } for b in qa(".chkb") { b.remove(); } mark(false); }
fn mark(on: bool) { if let Some(b) = q("#bChk") { cls(&b, "on", on); b.set_attribute("aria-pressed", if on { "true" } else { "false" }).ok(); } }
/// 검사 단추: 누르면 켜고, 켜져 있으면 끔
pub fn toggle() { if q("#chkPop.on").is_some() { close() } else { open(); mark(true); } }
/// 목록에서 누른 칸으로 가기 (숨은 탭이면 그 탭을 열고 고름)
pub(crate) fn go(k: &str) {
    let Some(el) = blk(k) else { return };
    if let Some(w) = el.closest(".pwrap").ok().flatten() {
        if has(&w, "tabhide") || doc().body().unwrap().get_attribute("data-tab").as_deref() == Some("info") {
            let b = data(&w, "b");
            if let Some(t) = qa("#tabs .tab").into_iter().find(|t| data(t, "tab") == b) { let _ = he(&t).click(); }
        }
    }
    with(|a| { if a.mode == Mode::View { a.set_mode(Mode::Blk); } multi::clear(); a.select(k); });
    let o = web_sys::ScrollIntoViewOptions::new();
    o.set_block(web_sys::ScrollLogicalPosition::Center);
    el.scroll_into_view_with_scroll_into_view_options(&o);
}
pub fn wire() {
    listen::<MouseEvent>(&doc().into(), "click", None, |e| {
        let t = e.target();
        if closest(&t, "#chkPop").is_none() { return; }
        if let Some(b) = closest(&t, "[data-chk]") { match data(&b, "chk").as_str() { "re" => open(), "toc" => { super::tocx::now(); open(); } _ => close() } return; }
        if let Some(b) = closest(&t, "[data-chkf]") {
            let (f, on) = (data(&b, "chkf"), !has(&b, "on"));
            for x in qa("#chkPop [data-chkf]") { let me = on && data(&x, "chkf") == f; cls(&x, "on", me); css(&x, "opacity", if on && !me { ".45" } else { "" }); }
            for l in qa("#chkPop li") { css(&l, "display", if on && !has(&l, &format!("ck-{}", f)) { "none" } else { "" }); }
            return;
        }
        if let Some(li) = closest(&t, "[data-chkk]") { let k = data(&li, "chkk"); spawn_local(async move { go(&k) }); } // 탭 누르기가 이 듣기를 다시 부르지 않게 나중에
    });
}
fn getcs_none(e: &Element) -> bool { win().get_computed_style(e).ok().flatten().and_then(|s| s.get_property_value("display").ok()).map(|d| d == "none").unwrap_or(false) }
