//! 기본 편의 (둘째 묶음) — 고른 표 셀의 지우기 · 복사 · 붙여넣기 · 자동 목록 · 글 넘침 / 못 읽은 그림 표시 · 내보내기 값 · 최근 색
//! 화면에서 돕는 것일 뿐, 표 값은 이미 있는 자리(자료.표)에만 씀
use super::*;
use web_sys::{ClipboardEvent, InputEvent};

const CSS: &str = "
@media screen{body:not(.prt) #board .blk[data-ovf]{outline:1.5px dashed #C23B33;outline-offset:1px}
body:not(.prt) #board .blk[data-noimg]{outline:2px solid #C23B33;background:#FBEAE8}}
body.celldrag #cellBar{visibility:hidden}
";

// ───── 고른 표 셀 ─────
/// 글을 쓰고 있지 않고, 표 셀을 골라 둔 상태면 (칸, 셀들, 개요식?)
fn picked() -> Option<(String, Vec<(usize, usize)>, bool)> {
    let act = doc().active_element();
    if let Some(x) = &act {
        if x.get_attribute("contenteditable").as_deref() == Some("true") { return None; }
        if let Some(i) = x.dyn_ref::<HtmlInputElement>() { if !(i.id() == "clIn" && i.value().is_empty()) { return None; } }
        if matches!(x.tag_name().as_str(), "TEXTAREA" | "SELECT") { return None; }
    }
    if acts::covered() || q("#mbar.keys").is_some() || menu::is_open() { return None; }
    let (k, v, sr) = cell::selection()?;
    if with(|a| a.sel.as_deref() != Some(k.as_str()) || multi::targets(a).len() > 1).unwrap_or(true) { return None; }
    Some((k, v, sr))
}
fn grid(k: &str) -> Option<Vec<Vec<String>>> { with(|a| a.s.dat.get(k).filter(|d| d["표"].is_array()).and_then(tbl::grid_of)).flatten() }
/// 셀들을 탭 · 줄바꿈으로 이은 글 (엑셀에 그대로 붙음)
fn as_text(g: &[Vec<String>], cells: &[(usize, usize)]) -> String {
    let mut out = String::new();
    let mut last = None;
    for &(r, c) in cells {
        match last { Some(l) if l == r => out.push('\t'), Some(_) => out.push('\n'), None => {} }
        last = Some(r);
        out += &g.get(r).and_then(|x| x.get(c)).map(|s| s.replace(['\t', '\n'], " ")).unwrap_or_default();
    }
    out
}
/// 셀 값 바꾸기 (있는 셀만) — 되돌리기 한 번. 바뀐 수
fn write(k: &str, put: Vec<((usize, usize), String)>) -> usize {
    let n = with(|a| {
        if hub::lock_of(&a.s, k, a.page_of(k)) != "자유" { toast("잠긴 칸이라 고칠 수 없습니다 — 고른 칸 → 잠금에서 「자유」"); return 0; }
        let Some(mut d) = a.s.dat.get(k).cloned() else { return 0 };
        let Some(mut g) = tbl::grid_of(&d) else { return 0 };
        let mut n = 0;
        for ((r, c), v) in put { if let Some(x) = g.get_mut(r).and_then(|x| x.get_mut(c)) { if *x != v { *x = v; n += 1; } } }
        if n == 0 { return 0; }
        tbl::set_grid(&mut d, g);
        if d.get("파일").is_some() { d["손봄"] = json!(true); }
        a.snap();
        a.s.dat.insert(k.to_string(), d);
        if let Some(x) = blk(k).and_then(|e| e.query_selector(":scope > .dat").ok().flatten()) { let _ = x.remove_attribute("data-sig"); }
        a.render_all(); a.save();
        n
    }).unwrap_or(0);
    cell::mark();
    n
}
fn clear_cells(k: &str, cells: &[(usize, usize)]) -> bool {
    if grid(k).is_none() { toast("이 표의 값은 오른쪽 누르기 → 「원래 표 고치기」에서 지워 주세요 (칸을 빼려면 Esc 뒤 Delete)"); return false; }
    let n = write(k, cells.iter().map(|x| (*x, String::new())).collect());
    if n > 0 { toast(&format!("셀 {}개의 글을 지웠습니다 (칸을 빼려면 Esc 뒤 Delete)", n)); }
    true
}

fn wire_cells() {
    // 셀을 끌어 고르는 동안에는 셀 도구줄이 아래 셀을 가리지 않게
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() == 0 && closest(&e.target(), ".blk.sel .dat [data-r], .blk.sel [data-sr]").is_some() { if let Some(b) = doc().body() { cls(&b, "celldrag", true); } }
    });
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, |_| {
        // 놓은 자리를 읽은 뒤에 다시 보임
        let c = Closure::once_into_js(|| { if let Some(b) = doc().body() { cls(&b, "celldrag", false); } });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    }); }
    hub::cap::<KeyboardEvent>("keydown", |e| {
        let Some((k, cells, sr)) = picked() else { return };
        let key = e.key();
        let ctrl = e.ctrl_key() || e.meta_key();
        if !ctrl && !e.alt_key() && matches!(key.as_str(), "Delete" | "Backspace") {
            e.prevent_default(); e.stop_immediate_propagation();
            clear_cells(&k, &cells);
        } else if !ctrl && !e.alt_key() && matches!(key.as_str(), "F2" | "Enter") && !sr && cells.len() == 1 && grid(&k).is_some() {
            e.prevent_default(); e.stop_immediate_propagation();
            tbl::begin(&k, cells[0].0, cells[0].1);
        } else if ctrl && matches!(e.code().as_str(), "KeyC" | "KeyX" | "KeyV") && grid(&k).is_some() {
            e.stop_immediate_propagation(); // 칸 전체 복사 대신 copy · cut · paste 가 받음
        }
    });
    for ev in ["copy", "cut"] { hub::cap::<ClipboardEvent>(ev, move |e| {
        let Some((k, cells, _)) = picked() else { return };
        let (Some(g), Some(dt)) = (grid(&k), e.clipboard_data()) else { return };
        e.prevent_default(); e.stop_immediate_propagation();
        let _ = dt.set_data("text/plain", &as_text(&g, &cells));
        if ev == "cut" { if clear_cells(&k, &cells) { toast(&format!("셀 {}개를 잘라냈습니다", cells.len())); } }
        else { toast(&format!("셀 {}개를 복사했습니다 (칸 전체 복사는 Esc 뒤 Ctrl+C)", cells.len())); }
    }); }
    // 탭이 없는 글(한 칸 · 한 열)을 고른 셀부터 아래로. 탭 · 엑셀 표는 원래 길(xlp)
    hub::cap::<ClipboardEvent>("paste", |e| {
        let Some((k, cells, _)) = picked() else { return };
        let Some(dt) = e.clipboard_data() else { return };
        let text = dt.get_data("text/plain").unwrap_or_default().replace("\r\n", "\n");
        if grid(&k).is_none() || text.is_empty() || text.contains('\t') || dt.get_data("text/html").unwrap_or_default().to_lowercase().contains("<table") { return; }
        e.prevent_default(); e.stop_immediate_propagation();
        let v: Vec<String> = text.trim_end_matches('\n').split('\n').map(|s| s.to_string()).collect();
        let put: Vec<_> = if v.len() == 1 { cells.iter().map(|x| (*x, v[0].clone())).collect() }
            else { let (r0, c0) = cells.first().copied().unwrap_or((0, 0)); v.into_iter().enumerate().map(|(i, s)| ((r0 + i, c0), s)).collect() };
        let n = write(&k, put);
        if n > 0 { toast(&format!("셀 {}개에 붙였습니다", n)); }
    });
}

// ───── 자동 목록: 「- 」「• 」「1. 」 줄에서 Enter ─────
/// 그 줄의 머리표 → (다음 줄에 넣을 머리표, 머리표만 있는 줄인가)
pub fn marker(line: &str) -> Option<(String, bool)> {
    let line = line.trim_end_matches(['\n', '\u{200b}']);
    let body = line.trim_start_matches([' ', '\u{a0}']);
    let indent = &line[..line.len() - body.len()];
    for m in ["-", "•", "·", "※", "▪", "○", "●"] {
        if let Some(rest) = body.strip_prefix(m).and_then(|r| r.strip_prefix([' ', '\u{a0}'])) { return Some((format!("{}{} ", indent, m), rest.trim().is_empty())); }
        if body == m { return Some((format!("{}{} ", indent, m), true)); }
    }
    let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
    // 연도(2019. 12)는 번호로 보지 않음
    if digits == 0 || digits > 2 { return None; }
    let n: u32 = body[..digits].parse().ok()?;
    let mark = body[digits..].chars().next().filter(|c| matches!(c, '.' | ')'))?;
    let rest = &body[digits + 1..];
    if !(rest.is_empty() || rest.starts_with([' ', '\u{a0}'])) { return None; }
    Some((format!("{}{}{} ", indent, n + 1, mark), rest.trim().is_empty()))
}
fn exec(cmd: &str, v: &str) { if let Ok(d) = doc().dyn_into::<web_sys::HtmlDocument>() { let _ = d.exec_command_with_show_ui_and_value(cmd, false, v); } }
fn modify(s: &web_sys::Selection, how: &str, dir: &str, unit: &str) {
    if let Some(f) = Reflect::get(s, &"modify".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.call3(s, &how.into(), &dir.into(), &unit.into()); }
}
fn auto_list() {
    hub::cap::<web_sys::Event>("input", |e| {
        if e.dyn_ref::<InputEvent>().map(|i| i.input_type()).as_deref() != Some("insertParagraph") { return; }
        if closest(&e.target(), ".blk > .tx[contenteditable=\"true\"], .ptx[contenteditable=\"true\"]").is_none() { return; }
        let Ok(Some(s)) = win().get_selection() else { return };
        let Ok(here) = s.get_range_at(0) else { return };
        let here = here.clone_range();
        modify(&s, "move", "backward", "character");
        modify(&s, "extend", "backward", "lineboundary");
        let line: String = s.to_string().into();
        let _ = s.remove_all_ranges(); let _ = s.add_range(&here);
        let Some((next, empty)) = marker(&line) else { return };
        // 입력 이벤트 안에서 다시 고치지 않게 다음 차례에
        let c = Closure::once_into_js(move || {
            if !empty { exec("insertText", &next); return; }
            // 머리표만 있는 줄에서 Enter = 목록 끝
            exec("delete", "");
            if let Ok(Some(s)) = win().get_selection() { modify(&s, "extend", "backward", "lineboundary"); }
            exec("delete", "");
        });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    });
}

// ───── 글 넘침 · 못 읽은 그림을 화면에 (보이는 칸만, 가끔) ─────
fn mark_blk(b: &Element) {
    let ovf = chk::overflow(b);
    if ovf != b.has_attribute("data-ovf") {
        if ovf { b.set_attribute("data-ovf", "1").ok(); b.set_attribute("data-tip", "글이 칸보다 길어 잘립니다 — 칸을 키우거나 글을 줄여 주세요").ok(); }
        else { b.remove_attribute("data-ovf").ok(); b.remove_attribute("data-tip").ok(); }
    }
    let bad = qa_in(b, "img").iter().any(|i| i.dyn_ref::<HtmlImageElement>().map(|i| i.complete() && i.natural_width() == 0 && i.get_attribute("src").map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false));
    if bad != b.has_attribute("data-noimg") {
        if bad { b.set_attribute("data-noimg", "1").ok(); b.set_attribute("data-tip", "그림 파일을 읽지 못했습니다 — 두 번 눌러 다시 골라 주세요").ok(); }
        else { b.remove_attribute("data-noimg").ok(); b.remove_attribute("data-tip").ok(); }
    }
}
fn scan() {
    if with(|a| a.drag.is_some()).unwrap_or(true) { return; }
    let h = view::size().1;
    // 가까운 페이지의 칸만 (200~300장의 칸을 모두 재면 쉴 때마다 화면이 멈춤)
    let near = doc().body().map(|b| has(&b, "lz")).unwrap_or(false);
    for b in qa(if near { "#board .sheet[data-io] .blk[data-k]" } else { "#board .blk[data-k]" }) {
        let r = b.get_bounding_client_rect();
        if r.width() > 0.0 && r.bottom() > 0.0 && r.top() < h { mark_blk(&b); }
    }
}

// ───── 그림을 넣은 뒤 해상도가 낮으면 알림 ─────
pub fn low_res(k: &str) {
    let k = k.to_string();
    let c = Closure::once_into_js(move || {
        let d = with(|a| pics::list(a).into_iter().find(|s| s.k == k).map(|s| s.dpi)).flatten().unwrap_or(0.0);
        if d > 0.0 && d < 150.0 { toast(&format!("그림을 넣었습니다 — 해상도가 낮아({:.0}dpi) 인쇄하면 흐릴 수 있습니다", d)); }
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 300);
}

// ───── 내보내기 값 · 최근 색 ─────
const KEPT: &str = "#oScope, #oFmt, #oUse, #oDpi, #oQ, #oUp, #oMargin, #oMark, #oBleed"; // 용지 · 방향 · 크기 맞춤은 기억하지 않음 (언제나 문서를 따름)
pub(crate) fn restore_out() {
    for id in KEPT.split(", ") {
        let v = view::get(&format!("pas-out-{}", &id[1..]), "");
        let Some(el) = q(id) else { continue };
        if v.is_empty() || v == "직접" { continue; }
        if let Ok(s) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
            let old = s.value(); s.set_value(&v); if s.value() != v { s.set_value(&old); continue; }
        } else if let Ok(i) = el.clone().dyn_into::<HtmlInputElement>() { i.set_value(&v); }
        if let Ok(ev) = web_sys::Event::new("change") { let _ = el.dispatch_event(&ev); }
    }
}
fn value_of(t: &Element) -> Option<String> {
    t.clone().dyn_into::<web_sys::HtmlSelectElement>().map(|s| s.value()).ok().or_else(|| t.dyn_ref::<HtmlInputElement>().map(|i| i.value()))
}
fn colors() -> Vec<String> { view::get("pas-colors", "").split(',').filter(|s| s.len() == 7 && s.starts_with('#')).map(|s| s.to_string()).collect() }
fn wire_values() {
    hub::cap::<web_sys::Event>("change", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.matches(KEPT).unwrap_or(false) { if let Some(v) = value_of(&t) { view::put(&format!("pas-out-{}", t.id()), &v); } }
        if t.matches("input[type=\"color\"]").unwrap_or(false) {
            let Some(v) = value_of(&t).map(|v| v.to_lowercase()) else { return };
            let mut l = colors(); l.retain(|x| *x != v); l.insert(0, v); l.truncate(12);
            view::put("pas-colors", &l.join(","));
        }
    });
    // 색 칸을 누를 때: 최근 색을 견본으로 (브라우저 색 창의 「더 보기」에서 스포이트 · 직접 고르기)
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let Some(t) = closest(&e.target(), "input[type=\"color\"]") else { return };
        let l = colors();
        if l.len() < 2 { t.remove_attribute("list").ok(); return; }
        let d = q("#pasRecent").unwrap_or_else(|| { let d = create("datalist", ""); d.set_id("pasRecent"); doc().body().unwrap().append_child(&d).ok(); d });
        d.set_inner_html(&l.iter().map(|c| format!(r#"<option value="{}"></option>"#, c)).collect::<String>());
        t.set_attribute("list", "pasRecent").ok();
    });
    let c = Closure::once_into_js(restore_out);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 900);
}

pub fn wire() {
    let s = create("style", ""); s.set_text_content(Some(CSS));
    if let Some(h) = doc().head() { h.append_child(&s).ok(); }
    wire_cells(); auto_list(); wire_values();
    let c = Closure::<dyn FnMut()>::new(scan);
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 1200);
    c.forget();
}

#[cfg(test)]
mod t {
    use super::marker;
    #[test] fn marks() {
        assert_eq!(marker("- a"), Some(("- ".into(), false)));
        assert_eq!(marker("  • 둘"), Some(("  • ".into(), false)));
        assert_eq!(marker("1. 첫"), Some(("2. ".into(), false)));
        assert_eq!(marker("9) "), Some(("10) ".into(), true)));
        assert_eq!(marker("- "), Some(("- ".into(), true)));
        assert_eq!(marker("2019. 12"), None);
        assert_eq!(marker("1.5m"), None);
        assert_eq!(marker("-5도"), None);
    }
}
