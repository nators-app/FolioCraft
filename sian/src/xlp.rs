//! v2.6.13 엑셀에서 복사한 표를 고른 칸에 붙이기 (Ctrl+V) — 작가 승인 12-21 「A로 가자」
//! - 빈 칸 · 글 칸에 붙이면 그 칸이 표 칸이 됨 · 이미 표가 있는 칸에서 셀을 골랐으면 그 셀부터 채움
//! - 글 · 합친 칸 · 꾸밈(바탕 · 글씨 색 · 굵기 · 정렬)은 엑셀 그대로, 칸 크기에 맞춰 글자를 줄임(5pt 아래로는 안 줄이고 검사가 「글 넘침」으로 알림)
//! - 색을 묶음 색으로 맞추는 것은 AI의 「표.다듬기」(또는 표.색맞추기)
use super::*;
use pas_core::xl;

const BR: char = '\u{2028}';
/// 클립보드 HTML → 칸 목록 · <style> 글
fn parse(html: &str) -> Option<(Vec<Vec<xl::XCell>>, String)> {
    let p = web_sys::DomParser::new().ok()?;
    let dd = p.parse_from_string(html, web_sys::SupportedType::TextHtml).ok()?;
    let mut css = String::new();
    if let Ok(l) = dd.query_selector_all("style") { for i in 0..l.length() { if let Some(n) = l.get(i) { css += &n.text_content().unwrap_or_default(); css.push('\n'); } } }
    let table = dd.query_selector("table").ok().flatten()?;
    let mut rows = vec![];
    let trs = table.query_selector_all("tr").ok()?;
    for i in 0..trs.length() {
        let Some(tr) = trs.get(i).and_then(|n| n.dyn_into::<Element>().ok()) else { continue };
        if tr.closest("table").ok().flatten().map(|t| !t.is_same_node(Some(&table))).unwrap_or(true) { continue; }
        let mut row = vec![];
        let Ok(kids) = tr.query_selector_all(":scope > td, :scope > th") else { continue };
        for j in 0..kids.length() {
            let Some(td) = kids.get(j).and_then(|n| n.dyn_into::<Element>().ok()) else { continue };
            if let Ok(bl) = td.query_selector_all("br") { for b in 0..bl.length() { if let Some(b) = bl.get(b).and_then(|n| n.dyn_into::<Element>().ok()) { let _ = b.replace_with_with_str_1(&BR.to_string()); } } }
            let t = td.text_content().unwrap_or_default().replace(['\r', '\n', '\t'], " ").replace(BR, "\n");
            let num = |k: &str| td.get_attribute(k).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1).max(1);
            row.push(xl::XCell { text: t, cs: num("colspan"), rs: num("rowspan"), class: td.get_attribute("class").unwrap_or_default(), style: format!("{}{}", td.get_attribute("align").map(|a| format!("text-align:{};", a)).unwrap_or_default(), td.get_attribute("style").unwrap_or_default()) });
        }
        rows.push(row);
    }
    if rows.iter().all(|r| r.is_empty()) { return None; }
    Some((rows, css))
}

/// 붙여넣기 처리 — 다룬 것이면 true (표가 아니거나 고른 칸이 없으면 false → 원래 붙여넣기)
pub fn try_paste(html: &str) -> bool {
    if !html.to_lowercase().contains("<table") { return false; }
    put_rows(false, || parse(html))
}
/// 모든 줄에 탭이 있는 글 → 칸 목록
fn tsv(text: &str) -> Option<(Vec<Vec<xl::XCell>>, String)> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() || !lines.iter().all(|l| l.contains('\t')) { return None; }
    Some((lines.iter().map(|l| l.split('\t').map(|c| xl::XCell { text: c.to_string(), cs: 1, rs: 1, ..Default::default() }).collect()).collect(), String::new()))
}
/// v2.6.20 탭으로 나뉜 글(메모장 등)을 고른 칸에 표로
/// 글이 든 칸을 덮지 않도록 표 칸이나 빈 칸에만
pub fn try_paste_text(text: &str) -> bool {
    let ok = with(|a| a.sel.clone()).flatten().map(|k| {
        let kind = with(|a| a.s.dat.get(&k).map(|d| sv(&d["종류"]))).flatten().unwrap_or_default();
        kind == "표" || tbl::is_flat(&kind) || (kind.is_empty() && blk(&k).map(|e| !has(&e, "hasimg") && e.query_selector(":scope > .tx").ok().flatten().and_then(|t| t.text_content()).unwrap_or_default().trim().is_empty()).unwrap_or(false))
    }).unwrap_or(false);
    ok && put_rows(true, || tsv(text))
}
/// 클립보드의 HTML 표(없으면 탭 글) → 표
pub(crate) fn built(html: &str, text: &str) -> Option<xl::Built> {
    let p = if html.to_lowercase().contains("<table") { parse(html) } else { None };
    p.or_else(|| tsv(text)).map(|(rows, css)| xl::build(&rows, &css))
}
fn put_rows(plain: bool, read: impl FnOnce() -> Option<(Vec<Vec<xl::XCell>>, String)>) -> bool {
    let Some(k) = with(|a| if a.mode != Mode::View { a.sel.clone().filter(|k| a.live(k)) } else { None }).flatten() else { return false };
    let Some((rows, css)) = read() else { return false };
    let b = xl::build(&rows, &css);
    if b.grid.is_empty() || b.grid[0].is_empty() { return false; }
    let anchor = cell::anchor().filter(|(kk, _, _)| *kk == k).map(|(_, r, c)| (r, c));
    let done = with(|a| {
        if hub::lock_of(&a.s, &k, a.page_of(&k)) != "자유" { toast("잠긴 칸이라 표를 붙일 수 없습니다 — 고른 칸 → 잠금에서 「자유」로"); return None; }
        let cur = a.s.dat.get(&k).cloned();
        let kind = cur.as_ref().map(|d| sv(&d["종류"])).unwrap_or_default();
        if kind == "복합" { toast("칸 안을 나눈 칸에는 표를 바로 붙일 수 없습니다 — 빈 칸을 골라 붙여 주세요"); return None; }
        if tbl::RAWK.contains(&kind.as_str()) || (!kind.is_empty() && kind != "표" && !tbl::is_flat(&kind)) { toast("계산해서 그리는 표 칸입니다 — 고른 칸 도구의 「엑셀에서 복사해 붙여 넣기」를 써 주세요"); return None; }
        if blk(&k).map(|e| has(&e, "hasimg")).unwrap_or(false) { toast("그림이 든 칸에는 표를 붙이지 않습니다 — 빈 칸이나 글 칸을 골라 주세요"); return None; }
        let fresh = kind != "표" || (anchor.is_none() && !plain); // 맨글은 있던 표의 꾸밈을 남기고 첫 셀부터
        a.snap();
        let mut d = cur.unwrap_or(Value::Null);
        if fresh { a.s.txt.insert(k.clone(), String::new()); a.s.rt.remove(&k); }
        xl::put(&mut d, &b, anchor.unwrap_or((0, 0)), fresh);
        if let Some(o) = d.as_object_mut() { o.shift_remove("글크기"); }
        a.s.dat.insert(k.clone(), d);
        a.render_all(); a.save();
        log::push(json!({"명령": "표.붙여넣기", "칸": k, "표": b.grid, "합침": b.merges, "셀꾸밈": b.looks, "자리": anchor.map(|(r, c)| json!([r, c]))}));
        Some(fresh)
    }).flatten();
    let Some(fresh) = done else { return true };
    let fs = fit(&k);
    let (h, w) = (b.grid.len(), b.grid[0].len());
    toast(&format!("엑셀 표 {}줄 × {}열을 {}{}", h, w, if fresh { "이 칸에 표로 넣었습니다" } else if anchor.is_some() { "고른 셀부터 채웠습니다" } else { "첫 셀부터 채웠습니다" }, match fs { Some(f) if f <= 5.0 => " — 가장 작은 글자에서도 넘쳐 검사가 알립니다".to_string(), Some(f) => format!(" · 칸에 맞춰 글자 {}pt", f), None => String::new() }));
    true
}

/// 칸 크기에 맞춰 표 글자 줄이기 (6.5pt → 5pt, 0.25씩) — 줄였으면 그 크기를 자료에 남김
pub fn fit(k: &str) -> Option<f64> {
    if with(|a| super::v269::sty_opt(a, k).as_ref().and_then(|s| s["fs"].as_f64()).is_some()).unwrap_or(true) { return None; }
    let x = blk(k)?.query_selector(":scope > .dat").ok().flatten()?;
    let t = x.query_selector("table").ok().flatten()?;
    let over = |x: &Element, t: &Element| he(t).offset_height() as f64 > x.client_height() as f64 + 0.5 || he(t).scroll_width() > x.client_width() + 1;
    if !over(&x, &t) { return None; }
    let mut f = 6.5;
    while f > 5.0 {
        f -= 0.25;
        css(&x, "--tfs", &format!("{}pt", f));
        if !over(&x, &t) { break; }
    }
    with(|a| { if let Some(d) = a.s.dat.get_mut(k) { d["글크기"] = json!(f); } if let Some(x) = blk(k).and_then(|e| e.query_selector(":scope > .dat").ok().flatten()) { x.remove_attribute("data-sig").ok(); } a.render_all(); a.save(); });
    Some(f)
}
