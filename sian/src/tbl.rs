//! 표 편집 (E2 · E3 · U3) — 특수 칸(단계표 · 목차 · 도면목록)과 자료 표(면적표 · 개요 · 타임라인 · 경력 · 표 칸)를 칸마다 고치는 표로
//! - 처음 고칠 때 P-002가 그린 표를 읽어 편집.dat[칸] = {종류, 표[[..]]}로 바꿈 (모양은 CSS로 그대로)
//! - 칸 두 번 누르기 = 그 칸 고치기 · Tab/Shift+Tab = 옆 칸 · Enter = 아래 칸 · Esc = 끝
//! - 오른쪽 클릭 = 줄 · 열 넣기 / 빼기
//! - 면적표 · 개요 · 경력 · 타임라인은 계산해서 그린 표라, 두 번 누르면 「원래 표」(엑셀에서 읽은 그대로)를 펴서 고침
//! - 엑셀과 연결된 표를 고치면 「손봄」 표시 — P-002가 다시 만들 때 엑셀로 덮지 않음(「엑셀 다시 읽기」를 눌러야 덮음)
use super::*;

thread_local! {
    static RAW: RefCell<Option<String>> = RefCell::new(None);
    static PENDING: RefCell<Option<(String, usize, usize)>> = RefCell::new(None);
}
pub const FLAT: [&str; 4] = ["단계표", "목차", "도면목록", "표"];
pub const RAWK: [&str; 4] = ["면적표", "개요", "경력", "타임라인"];
pub fn is_flat(kind: &str) -> bool { FLAT.contains(&kind) }
pub fn raw_on(k: &str) -> bool { RAW.with(|r| r.borrow().as_deref() == Some(k)) }

/// 자료 → 표 (줄 × 열 글)
pub fn grid_of(d: &Value) -> Option<Vec<Vec<String>>> {
    let kind = sv(&d["종류"]);
    if kind == "타임라인" {
        let mut rows = vec![vec!["날짜".to_string(), "제목".into(), "중요".into(), "숨김".into()]];
        for it in d["항목"].as_array().cloned().unwrap_or_default() {
            rows.push(vec![sv(&it["날짜"]), sv(&it["제목"]), if it["중요"].as_bool().unwrap_or(false) { "O".into() } else { String::new() }, if it["숨김"].as_bool().unwrap_or(false) { "O".into() } else { String::new() }]);
        }
        return Some(rows);
    }
    if is_flat(&kind) || RAWK.contains(&kind.as_str()) {
        return Some(d["표"].as_array().map(|rs| rs.iter().map(|r| r.as_array().map(|c| c.iter().map(sv).collect()).unwrap_or_default()).collect()).unwrap_or_default());
    }
    None
}
fn yes(s: &str) -> bool { let c = s.trim().to_uppercase(); !c.is_empty() && !matches!(c.as_str(), "X" | "N" | "0" | "아니오" | "FALSE" | "-") }
/// 표 → 자료
pub fn set_grid(d: &mut Value, rows: Vec<Vec<String>>) {
    if sv(&d["종류"]) == "타임라인" {
        let body = if rows.first().map(|r| r.first().map(|c| c.trim() == "날짜").unwrap_or(false)).unwrap_or(false) { &rows[1..] } else { &rows[..] };
        let old: Vec<Value> = d["항목"].as_array().cloned().unwrap_or_default();
        let items: Vec<Value> = body.iter().enumerate().map(|(i, r)| {
            let ds = r.first().cloned().unwrap_or_default();
            let mut it = old.get(i).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
            it["날짜"] = json!(kan::norm_date(&ds).unwrap_or(ds));
            it["제목"] = json!(r.get(1).cloned().unwrap_or_default());
            it["중요"] = json!(r.get(2).map(|c| yes(c)).unwrap_or(false));
            if r.get(3).map(|c| yes(c)).unwrap_or(false) { it["숨김"] = json!(true); } else if let Some(o) = it.as_object_mut() { o.remove("숨김"); }
            it
        }).collect();
        d["항목"] = Value::Array(items);
    } else {
        d["표"] = json!(rows);
    }
}
fn pad(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    if rows.is_empty() { rows.push(vec![String::new()]); }
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    for r in rows.iter_mut() { while r.len() < n { r.push(String::new()); } }
    rows
}
fn cell(r: usize, c: usize, tag: &str, cls_: &str, inner: &str, style: &str) -> String {
    format!(r#"<{tag} data-r="{r}" data-c="{c}"{}{}>{inner}</{tag}>"#, if cls_.is_empty() { String::new() } else { format!(r#" class="{}""#, cls_) }, if style.is_empty() { String::new() } else { format!(r#" style="{}""#, style) })
}
/// v2.6.13 셀 꾸밈을 얹은 칸
fn cellx(d: &Value, r: usize, c: usize, tag: &str, cls_: &str, inner: &str, style: &str) -> String {
    let x = pas_core::pal::cell_css(d, r, c);
    if x.is_empty() { cell(r, c, tag, cls_, inner, style) } else { cell(r, c, tag, cls_, inner, &format!("{}{}{}", style, if style.is_empty() { "" } else { ";" }, x)) }
}
/// v2.6.14 셀 안 서식 글: 셀꾸밈.rt 조각을 이은 글이 지금 글과 같을 때만 (글을 고치면 맨글로)
fn rich_cell(d: &Value, r: usize, c: usize, v: &str) -> String {
    let rt = &d["셀꾸밈"][format!("{},{}", r, c)]["rt"];
    if rt.is_array() { let ch = rt::from_runs(rt); if rt::plain(&ch) == v { return rt::html(&ch).replace('\n', "<br>"); } }
    esc(v).replace('\n', "<br>")
}
/// 그대로 그리는 표 (단계표 · 목차 · 도면목록 · 표) — P-002가 그리던 모양을 CSS로 이어감
pub fn html(d: &Value, pc: &str) -> String {
    let kind = sv(&d["종류"]);
    let rows = pad(grid_of(d).unwrap_or_default());
    let colors: Vec<String> = d["줄색"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
    let col = |i: usize| colors.get(i).filter(|c| !c.is_empty()).map(|c| pal::css(c)).unwrap_or(pc.to_string());
    let mut h = String::new();
    match kind.as_str() {
        "단계표" => {
            h += r#"<table class="mx etbl e-mx">"#;
            for (r, row) in rows.iter().enumerate() {
                h += "<tr>";
                for (c, v) in row.iter().enumerate() {
                    if r == 0 { h += &cellx(d, r, c, "th", "", &esc(v), ""); continue; }
                    let cc = col(r);
                    let (cl, inner, st) = match c {
                        0 => ("", format!(r#"<span class="dot" style="background:{}">{}</span>"#, esc(&cc), esc(v)), String::new()),
                        1 => ("nm", esc(v), String::new()),
                        2 => ("rs", esc(v), String::new()),
                        _ => ("m", if v.trim() == "◐" { r#"<span style="opacity:.35">●</span>"#.to_string() } else { esc(v) }, format!("color:{}", esc(&cc))),
                    };
                    h += &cellx(d, r, c, "td", cl, &inner, &st);
                }
                h += "</tr>";
            }
            h += "</table>";
        }
        "목차" => {
            h += r#"<table class="etbl e-toc">"#;
            for (r, row) in rows.iter().enumerate() {
                h += "<tr>";
                for (c, v) in row.iter().enumerate() {
                    let last = c + 1 == row.len() && row.len() > 1;
                    let inner = if c == 0 && row.len() > 2 { format!(r#"<span class="dot" style="background:{}">{}</span>"#, esc(&col(r)), esc(v)) } else { esc(v) };
                    h += &cellx(d, r, c, "td", if last { "pg" } else if c == 0 && row.len() > 2 { "d" } else { "" }, &inner, "");
                }
                h += "</tr>";
            }
            h += "</table>";
        }
        "도면목록" => {
            h += r#"<table class="etbl e-dl">"#;
            for (r, row) in rows.iter().enumerate() {
                h += &format!(r#"<tr><td class="no">{}.</td>"#, r + 1);
                for (c, v) in row.iter().enumerate() { h += &cellx(d, r, c, "td", "", &esc(v), ""); }
                h += "</tr>";
            }
            h += "</table>";
        }
        _ => {
            let head = d["머리줄"].as_bool().unwrap_or(true) && rows.len() > 1;
            let fm = &d["표꼴"]; // v2.6.14 {열:[mm…], 줄:[mm…]} — 너비 · 높이 · 선을 직접 정한 표
            let mmv = |k: &str| -> Vec<f64> { fm[k].as_array().map(|a| a.iter().map(fv).collect()).unwrap_or_default() };
            let (cws, rhs) = (mmv("열"), mmv("줄"));
            h += if fm.is_object() { r#"<table class="etbl e-mm">"# } else if sv(&d["원래"]) == "엑셀 붙여넣기" { r#"<table class="etbl e-tbl e-xl">"# } else { r#"<table class="etbl e-tbl">"# };
            // v2.6.13 합친 칸 (엑셀 붙여넣기): 첫 칸에 colspan · rowspan, 덮인 칸은 건너뜀
            let ms = pas_core::xl::merges_of(d);
            let span = |r: usize, c: usize| ms.iter().find(|m| m[0] == r && m[1] == c).copied();
            let covered = |r: usize, c: usize| ms.iter().any(|m| r >= m[0] && r < m[0] + m[2] && c >= m[1] && c < m[1] + m[3] && !(r == m[0] && c == m[1]));
            if !cws.is_empty() { h += "<colgroup>"; for w in &cws { h += &format!(r#"<col style="width:{:.3}mm">"#, w); } h += "</colgroup>"; }
            for (r, row) in rows.iter().enumerate() {
                match rhs.get(r).filter(|x| **x > 0.0) { Some(x) => h += &format!(r#"<tr style="height:{:.3}mm">"#, x), None => h += "<tr>" }
                for (c, v) in row.iter().enumerate() {
                    if covered(r, c) { continue; }
                    let mut x = cellx(d, r, c, if head && r == 0 { "th" } else { "td" }, "", &rich_cell(d, r, c, v), "");
                    if let Some(m) = span(r, c) {
                        let at = x.find(' ').unwrap_or(3);
                        let rs = m[2].min(rows.len() - r); let cs = m[3].min(row.len() - c);
                        x.insert_str(at, &format!("{}{}", if rs > 1 { format!(r#" rowspan="{}""#, rs) } else { String::new() }, if cs > 1 { format!(r#" colspan="{}""#, cs) } else { String::new() }));
                    }
                    h += &x;
                }
                h += "</tr>";
            }
            h += "</table>";
        }
    }
    if let Some(n) = d["주"].as_str().filter(|s| !s.is_empty()) { h += &format!(r#"<div class="mxk">{}</div>"#, esc(n)); }
    h
}
/// 계산해서 그리는 표의 「원래 표」 고치기 화면
pub fn raw_html(d: &Value) -> String {
    let rows = pad(grid_of(d).unwrap_or_default());
    let mut h = String::from(r#"<div class="rawh">원래 표 고치기 — 두 번 눌러 칸 고침 · Tab · Enter로 옮김 · 오른쪽 클릭 = 줄 · 열 · Esc = 끝</div><table class="etbl rawtbl">"#);
    for (r, row) in rows.iter().enumerate() {
        h += "<tr>";
        for (c, v) in row.iter().enumerate() { h += &cell(r, c, "td", if r == 0 { "h" } else { "" }, &esc(v), ""); }
        h += "</tr>";
    }
    h + "</table>"
}

// ───────────────────────── P-002가 그린 표 → 자료 ─────────────────────────
fn txt(e: &Element) -> String { he(e).inner_text().trim().to_string() }
fn bg_of(e: &Element) -> String { he(e).style().get_property_value("background").ok().filter(|s| !s.is_empty()).or_else(|| he(e).style().get_property_value("background-color").ok()).unwrap_or_default() }
pub fn conv_baked(el: &Element) -> Option<Value> {
    if let Some(mx) = el.query_selector(":scope > .mx").ok().flatten() {
        let (mut rows, mut colors) = (vec![], vec![]);
        for tr in qa_in(&mx, "tr") {
            let mut row = vec![];
            for c in qa_in(&tr, "th, td") {
                let faded = c.query_selector("span[style*=\"opacity\"]").ok().flatten().is_some();
                row.push(if faded { "◐".to_string() } else { txt(&c) });
            }
            colors.push(tr.query_selector(".dot").ok().flatten().map(|d| rgb_hex(&bg_of(&d))).unwrap_or_default());
            rows.push(row);
        }
        let note = el.query_selector(":scope > .mxk").ok().flatten().map(|n| txt(&n)).unwrap_or_default();
        return Some(json!({"종류": "단계표", "표": rows, "줄색": colors, "주": note, "원래": "단계표"}));
    }
    if let Some(toc) = el.query_selector(":scope > .toc").ok().flatten() {
        let (mut rows, mut colors) = (vec![], vec![]);
        for li in qa_in(&toc, "li") {
            let dot = li.query_selector(".dot").ok().flatten();
            let em = li.query_selector("em").ok().flatten();
            let all = li.text_content().unwrap_or_default();
            let (dt, et) = (dot.as_ref().and_then(|d| d.text_content()).unwrap_or_default(), em.as_ref().and_then(|d| d.text_content()).unwrap_or_default());
            let name = all.replacen(&dt, "", 1);
            let name = match name.rfind(&et) { Some(i) if !et.is_empty() => name[..i].to_string(), _ => name };
            rows.push(vec![dt, name.trim().to_string(), et]);
            colors.push(dot.map(|d| rgb_hex(&bg_of(&d))).unwrap_or_default());
        }
        return Some(json!({"종류": "목차", "표": rows, "줄색": colors, "원래": "목차"}));
    }
    if let Some(dl) = el.query_selector(":scope > .dl").ok().flatten() {
        let rows: Vec<Vec<String>> = qa_in(&dl, "li").iter().map(|li| vec![txt(li)]).collect();
        let note = el.query_selector(":scope > .tlk").ok().flatten().map(|n| txt(&n)).unwrap_or_default();
        return Some(json!({"종류": "도면목록", "표": rows, "주": note, "원래": "도면목록"}));
    }
    None
}
/// 「표」 칸의 글(줄마다, 칸은 탭 또는 「 | 」로 나눔) → 표
pub fn text_rows(t: &str) -> Vec<Vec<String>> {
    t.lines().filter(|l| !l.trim().is_empty()).map(|l| {
        if l.contains('\t') { l.split('\t').map(|c| c.trim().to_string()).collect() }
        else if l.contains(" | ") { l.split(" | ").map(|c| c.trim().to_string()).collect() }
        else { vec![l.trim().to_string()] }
    }).collect()
}
pub fn rgb_hex(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('#') { return s.to_string(); }
    let Some(i) = s.find('(') else { return s.to_string() };
    let n: Vec<u8> = s[i + 1..].trim_end_matches(')').split(',').filter_map(|x| x.trim().parse::<f64>().ok()).map(|x| x.clamp(0.0, 255.0) as u8).collect();
    if n.len() >= 3 { format!("#{:02X}{:02X}{:02X}", n[0], n[1], n[2]) } else { s.to_string() }
}

// ───────────────────────── 칸 고치기 ─────────────────────────
fn td_at(k: &str, r: usize, c: usize) -> Option<Element> { blk(k)?.query_selector(&format!(".dat [data-r=\"{}\"][data-c=\"{}\"]", r, c)).ok().flatten() }
pub fn begin(k: &str, r: usize, c: usize) {
    let Some(td) = td_at(k, r, c).or_else(|| td_at(k, 0, 0)) else { return };
    // 단계표의 동그라미 · 흐린 점은 글자만 고침
    let raw = with(|a| a.s.dat.get(k).and_then(grid_of).and_then(|g| g.get(r).and_then(|x| x.get(c)).cloned())).flatten().unwrap_or_default();
    td.set_text_content(Some(&raw));
    td.set_attribute("contenteditable", "true").ok();
    let _ = he(&td).focus();
    if let Ok(Some(s)) = win().get_selection() { let _ = s.select_all_children(&td); }
}
fn first_cell_matching(g: &[Vec<String>], s: &str) -> (usize, usize) {
    let s = s.trim();
    if !s.is_empty() { for (r, row) in g.iter().enumerate() { for (c, v) in row.iter().enumerate() { if v.trim() == s { return (r, c); } } } }
    (if g.len() > 1 { 1 } else { 0 }, 0)
}
/// 칸 하나 고침 → 편집.dat (같으면 그대로)
fn commit(a: &mut App, k: &str, r: usize, c: usize, v: &str) -> bool {
    let Some(d) = a.s.dat.get(k).cloned() else { return false };
    let mut g = pad(grid_of(&d).unwrap_or_default());
    while g.len() <= r { let n = g[0].len(); g.push(vec![String::new(); n]); }
    while g[r].len() <= c { for row in g.iter_mut() { row.push(String::new()); } }
    if g[r][c] == v { return false; }
    g[r][c] = v.to_string();
    let mut d2 = d.clone();
    set_grid(&mut d2, g);
    if d2.get("파일").is_some() { d2["손봄"] = json!(true); }
    a.snap();
    a.s.dat.insert(k.to_string(), d2);
    true
}
fn redraw(a: &mut App, k: &str) {
    if let Some(el) = blk(k) { if let Some(x) = el.query_selector(":scope > .dat").ok().flatten() { x.remove_attribute("data-sig").ok(); } }
    a.render_all();
    if a.sel.as_deref() == Some(k) { kan::draw_prop(a); } // 「손봄」 안내가 패널에 바로 보이게
}
/// 줄 · 열 넣기 / 빼기
fn rowcol(a: &mut App, k: &str, op: &str, r: usize, c: usize) {
    let Some(d) = a.s.dat.get(k).cloned() else { return };
    let mut g = pad(grid_of(&d).unwrap_or_default());
    let n = g[0].len();
    let mut d2 = d.clone();
    let mut colors: Vec<Value> = d["줄색"].as_array().cloned().unwrap_or_default();
    match op {
        "r-" => { if r < g.len() { g.remove(r); if r < colors.len() { colors.remove(r); } pas_core::pal::shift_cells(&mut d2, true, r, -1); } }
        "r^" | "rv" => { let at = if op == "r^" { r } else { r + 1 }.min(g.len()); g.insert(at, vec![String::new(); n]); if !colors.is_empty() { colors.insert(at.min(colors.len()), json!("")); } pas_core::pal::shift_cells(&mut d2, true, at, 1); }
        "c-" => { if n > 1 { for row in g.iter_mut() { if c < row.len() { row.remove(c); } } pas_core::pal::shift_cells(&mut d2, false, c, -1); } }
        "c<" | "c>" => { let at = if op == "c<" { c } else { c + 1 }.min(n); for row in g.iter_mut() { row.insert(at, String::new()); } pas_core::pal::shift_cells(&mut d2, false, at, 1); }
        _ => return,
    }
    set_grid(&mut d2, g);
    if !colors.is_empty() { d2["줄색"] = Value::Array(colors); }
    if d2.get("파일").is_some() { d2["손봄"] = json!(true); }
    a.snap();
    a.s.dat.insert(k.to_string(), d2);
    redraw(a, k);
    a.save();
    toast(match op { "r-" => "줄을 뺐습니다", "c-" => "열을 뺐습니다", "r^" | "rv" => "줄을 넣었습니다", _ => "열을 넣었습니다" });
}
/// 고치기 시작 — 아직 자료가 아닌 칸은 자료로 바꿈. 고칠 칸 (줄, 열)
fn ensure_dat(a: &mut App, k: &str, el: &Element, hit_text: &str) -> Option<(usize, usize)> {
    if let Some(d) = a.s.dat.get(k).cloned() {
        let kind = sv(&d["종류"]);
        if RAWK.contains(&kind.as_str()) && !raw_on(k) { RAW.with(|r| *r.borrow_mut() = Some(k.to_string())); redraw(a, k); }
        return grid_of(&d).map(|g| first_cell_matching(&g, hit_text));
    }
    let d = conv_baked(el).or_else(|| {
        if a.kind_of(k) != "tbl" { return None; }
        let rows = text_rows(&kan::text_of(a, k));
        if rows.is_empty() { return None; }
        Some(json!({"종류": "표", "표": rows, "원래": "표 칸 글"}))
    })?;
    a.snap();
    if sv(&d["원래"]) == "표 칸 글" { a.s.txt.insert(k.to_string(), String::new()); a.s.rt.remove(k); }
    let g = grid_of(&d).unwrap_or_default();
    a.s.dat.insert(k.to_string(), d);
    redraw(a, k); a.save();
    toast("표를 칸마다 고칠 수 있게 바꿨습니다 — 두 번 눌러 고치고, 오른쪽 클릭으로 줄 · 열");
    Some(first_cell_matching(&g, hit_text))
}
/// 표로 바꿔 고치기 시작 (패널 단추 · 메뉴)
pub fn start_edit(k: &str) {
    let Some(el) = blk(k) else { return };
    let rc = with(|a| ensure_dat(a, k, &el, "")).flatten();
    match rc { Some((r, c)) => begin(k, r, c), None => toast("이 칸에는 고칠 표가 없습니다 — 「자료 칸」에서 종류를 고르세요") }
}
pub fn leave_raw() {
    let Some(k) = RAW.with(|r| r.borrow_mut().take()) else { return };
    with(|a| redraw(a, &k));
}

fn close_menu() { if let Some(m) = q("#tctx") { cls(&m, "on", false); } }
pub fn open_menu(x: f64, y: f64, items: &[(&str, &str)], k: &str, r: usize, c: usize) {
    let m = q("#tctx").unwrap_or_else(|| { let e = create("div", ""); e.set_id("tctx"); doc().body().unwrap().append_child(&e).ok(); e });
    let mut h = String::from(r#"<div class="ch">표</div>"#);
    for (op, lab) in items { if op.is_empty() { h += r#"<div class="cs"></div>"#; } else { h += &format!(r#"<div class="ci" data-top="{}"><span>{}</span></div>"#, op, lab); } }
    m.set_inner_html(&h);
    for (a, v) in [("k", k.to_string()), ("r", r.to_string()), ("c", c.to_string())] { m.set_attribute(&format!("data-{}", a), &v).ok(); }
    cls(&m, "on", true);
    let (w, hh) = (win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0), win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0));
    let rc = m.get_bounding_client_rect();
    css(&m, "left", &format!("{}px", x.min(w - rc.width() - 6.0).max(4.0)));
    css(&m, "top", &format!("{}px", y.min(hh - rc.height() - 6.0).max(4.0)));
}
fn begin_new_row(k: &str, r: usize) {
    with(|a| { if let Some(d) = a.s.dat.get(k).cloned() { if RAWK.contains(&sv(&d["종류"]).as_str()) && !raw_on(k) { RAW.with(|x| *x.borrow_mut() = Some(k.to_string())); redraw(a, k); } } });
    begin(k, r, 0);
}
fn is_locked(k: &str) -> bool { with(|a| hub::lock_of(&a.s, k, a.page_of(k)) == "잠김").unwrap_or(false) }

pub fn wire() {
    // 두 번 누르기 (먼저 받음: 표 칸이면 글 상자 고치기로 넘어가지 않게)
    hub::cap::<MouseEvent>("dblclick", |e| {
        let t = e.target();
        let Some(el) = closest(&t, ".blk[data-k]") else { return };
        // 칸을 끌던 손잡이(pointer capture) 때문에 대상이 칸 자체로 오면, 누른 자리의 실제 요소로
        let t: Option<web_sys::EventTarget> = doc().element_from_point(e.client_x() as f32, e.client_y() as f32).filter(|x| el.contains(Some(x))).map(|x| x.into()).or(t);
        if closest(&t, "[contenteditable=\"true\"]").is_some() { return; }
        let k = data(&el, "k");
        if with(|a| a.mode == Mode::Img).unwrap_or(false) { return; }
        if is_locked(&k) { e.stop_propagation(); e.prevent_default(); toast("잠긴 칸이라 고칠 수 없습니다 — 고른 칸 → 잠금에서 「자유」"); return; }
        let hit = closest(&t, "td, th, li").map(|x| txt(&x)).unwrap_or_default();
        let in_dat = closest(&t, ".dat").is_some();
        let baked = closest(&t, ".mx, .mxk, .toc, .dl, .tlk").is_some() && !has(&el, "hasdat");
        let tab_txt = !has(&el, "hasdat") && with(|a| a.kind_of(&k) == "tbl" && kan::text_of(a, &k).contains('\t')).unwrap_or(false);
        if !(in_dat || baked || tab_txt) { return; }
        let gridish = with(|a| a.s.dat.get(&k).and_then(grid_of).is_some()).unwrap_or(false);
        if in_dat && !gridish { return; } // 복합 칸 등은 원래대로
        e.stop_propagation(); e.prevent_default();
        // 그대로 그린 표의 칸을 눌렀으면 그 칸
        if let Some(td) = closest(&t, "[data-r][data-c]") {
            let (r, c) = (data(&td, "r").parse().unwrap_or(0), data(&td, "c").parse().unwrap_or(0));
            begin(&k, r, c); return;
        }
        let rc = with(|a| ensure_dat(a, &k, &el, &hit)).flatten();
        if let Some((r, c)) = rc { begin(&k, r, c); }
    });
    // 칸 고치는 중 키
    hub::cap::<KeyboardEvent>("keydown", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let editing = t.get_attribute("contenteditable").as_deref() == Some("true") && t.get_attribute("data-r").is_some() && t.closest(".blk .dat").ok().flatten().is_some();
        if !editing {
            if e.key() == "Escape" && RAW.with(|r| r.borrow().is_some()) && q("[contenteditable=\"true\"]").is_none() { leave_raw(); }
            return;
        }
        if super::edfix::ime_wait(&e, &t) { return; } // 03-13
        let key = e.key();
        if !(key == "Tab" || key == "Enter" || key == "Escape") || (key == "Enter" && e.shift_key()) { return; }
        e.prevent_default(); e.stop_propagation();
        let Some(el) = t.closest(".blk[data-k]").ok().flatten() else { return };
        let k = data(&el, "k");
        let (r, c): (usize, usize) = (data(&t, "r").parse().unwrap_or(0), data(&t, "c").parse().unwrap_or(0));
        let (nr, nc) = with(|a| a.s.dat.get(&k).and_then(grid_of).map(|g| { let g = pad(g); (g.len(), g[0].len()) })).flatten().unwrap_or((1, 1));
        let next = match key.as_str() {
            "Tab" if e.shift_key() => if c > 0 { Some((r, c - 1)) } else if r > 0 { Some((r - 1, nc - 1)) } else { None },
            "Tab" => if c + 1 < nc { Some((r, c + 1)) } else if r + 1 < nr { Some((r + 1, 0)) } else { None },
            "Enter" => if r + 1 < nr { Some((r + 1, c)) } else { None },
            _ => None,
        };
        PENDING.with(|p| *p.borrow_mut() = next.map(|(a, b)| (k.clone(), a, b)));
        let _ = he(&t).blur();
    });
    // 칸 고치기 끝 (먼저 받음: 칸 글 상자로 저장되지 않게)
    hub::cap::<web_sys::FocusEvent>("focusout", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("data-r").is_none() || t.closest(".blk .dat").ok().flatten().is_none() { return; }
        if t.get_attribute("contenteditable").as_deref() != Some("true") { return; }
        e.stop_propagation();
        t.set_attribute("contenteditable", "false").ok();
        let v = he(&t).inner_text().trim_end_matches('\n').trim().to_string();
        let Some(el) = t.closest(".blk[data-k]").ok().flatten() else { return };
        let k = data(&el, "k");
        let (r, c): (usize, usize) = (data(&t, "r").parse().unwrap_or(0), data(&t, "c").parse().unwrap_or(0));
        spawn_local(async move {
            // 다른 칸을 바로 두 번 눌러 이미 고치는 중이면 그 칸을 이어서
            let other = q(".blk .dat [contenteditable=\"true\"][data-r]").and_then(|x| { let b = x.closest(".blk[data-k]").ok().flatten()?; Some((data(&b, "k"), data(&x, "r").parse::<usize>().unwrap_or(0), data(&x, "c").parse::<usize>().unwrap_or(0))) });
            let redrawn = with(|a| {
                let ch = commit(a, &k, r, c, &v);
                let rd = ch || other.is_none();
                if rd { redraw(a, &k); }
                if ch { a.save(); }
                rd
            }).unwrap_or(false);
            if let Some((k2, r2, c2)) = PENDING.with(|p| p.borrow_mut().take()) { begin(&k2, r2, c2); }
            else if let (true, Some((k2, r2, c2))) = (redrawn, other) { begin(&k2, r2, c2); }
        });
    });
    // 원래 표 고치기 중 바깥을 누르면 끝
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if closest(&e.target(), "#tctx").is_none() { close_menu(); }
        let Some(k) = RAW.with(|r| r.borrow().clone()) else { return };
        let inside = blk(&k).map(|b| closest(&e.target(), ".blk[data-k]").map(|x| x.is_same_node(Some(&b))).unwrap_or(false)).unwrap_or(false);
        if !inside && closest(&e.target(), "#side, #tctx, header.top").is_none() { leave_raw(); }
    });
    // 오른쪽 클릭 = 줄 · 열
    hub::cap::<MouseEvent>("contextmenu", |e| {
        let t = e.target();
        let Some(el) = closest(&t, ".blk[data-k]") else { return };
        let k = data(&el, "k");
        let inside_tbl = closest(&t, ".dat td, .dat th, .mx, .toc, .dl").is_some();
        if !inside_tbl || closest(&t, "[contenteditable=\"true\"]").is_some() { return; }
        let gridish = with(|a| a.s.dat.get(&k).map(|d| { let kd = sv(&d["종류"]); if is_flat(&kd) || raw_on(&k) { 2 } else if RAWK.contains(&kd.as_str()) { 1 } else { 0 } }).unwrap_or(if has(&el, "hasdat") { 0 } else { 3 })).unwrap_or(0);
        if gridish == 0 { return; }
        e.prevent_default(); e.stop_propagation();
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        with(|a| { if a.sel.as_deref() != Some(k.as_str()) { if a.mode == Mode::View { a.set_mode(Mode::Blk); } a.select(&k); } });
        match gridish {
            2 => {
                let td = closest(&t, "[data-r][data-c]");
                let (r, c) = td.map(|d| (data(&d, "r").parse().unwrap_or(0), data(&d, "c").parse().unwrap_or(0))).unwrap_or((0, 0));
                open_menu(x, y, &[("edit", "이 칸 고치기"), ("paint", "이 셀 색 칠하기 (Shift+누르기 · 끌기로 여러 셀)"), ("", ""), ("r^", "위에 줄 넣기"), ("rv", "아래에 줄 넣기"), ("r-", "이 줄 빼기"), ("", ""), ("c<", "왼쪽에 열 넣기"), ("c>", "오른쪽에 열 넣기"), ("c-", "이 열 빼기")], &k, r, c);
            }
            1 => {
                // 개요 표(항목 · 내용)는 머리 줄을 그리지 않으므로 그린 줄 번호 + 1 = 표의 줄
                let ovw = with(|a| a.s.dat.get(&k).map(|d| sv(&d["종류"]) == "개요").unwrap_or(false)).unwrap_or(false);
                let tr = closest(&t, "tr");
                // v2.6.13: 칸에 원래 표 줄 번호(data-sr)가 있으면 그것 — 빈 줄이 있어도 맞음
                let sr = closest(&t, "[data-sr]").and_then(|x| data(&x, "sr").parse::<usize>().ok());
                let r = sr.or_else(|| tr.map(|tr| { let mut i = 1usize; let mut p = tr.previous_element_sibling(); while let Some(x) = p { i += 1; p = x.previous_element_sibling(); } i }));
                match (ovw, r) {
                    (true, Some(r)) => { let c = closest(&t, "[data-sc]").and_then(|x| data(&x, "sc").parse::<usize>().ok()).unwrap_or(1); open_menu(x, y, &[("r^", "위에 줄 넣기"), ("rv", "아래에 줄 넣기"), ("r-", "이 줄 빼기"), ("", ""), ("paint", "이 셀 색 칠하기 (Shift+누르기 · 끌기로 여러 셀)"), ("raw", "원래 표 고치기 (줄 · 열 · 칸)")], &k, r, c) }
                    _ => open_menu(x, y, &[("raw", "원래 표 고치기 (줄 · 열 · 칸)")], &k, 0, 0),
                }
            }
            _ => open_menu(x, y, &[("conv", "표로 바꿔 칸마다 고치기")], &k, 0, 0),
        }
    });
    let body = doc().body().unwrap();
    let m = create("div", ""); m.set_id("tctx"); body.append_child(&m).ok();
    listen::<MouseEvent>(&m, "click", None, |e| {
        let Some(it) = closest(&e.target(), "[data-top]") else { return };
        let op = data(&it, "top");
        let Some(m) = q("#tctx") else { return };
        let (k, r, c) = (data(&m, "k"), data(&m, "r").parse::<usize>().unwrap_or(0), data(&m, "c").parse::<usize>().unwrap_or(0));
        close_menu();
        if is_locked(&k) { toast("잠긴 칸이라 고칠 수 없습니다"); return; }
        match op.as_str() {
            "edit" => begin(&k, r, c),
            "raw" | "conv" => start_edit(&k),
            "paint" => { let ovw = with(|a| a.s.dat.get(&k).map(|d| sv(&d["종류"]) == "개요").unwrap_or(false)).unwrap_or(false); super::cell::pick(&k, ovw, r, c); }
            _ => {
                with(|a| rowcol(a, &k, &op, r, c));
                // 새 줄은 비어 있어 안 보일 수 있으니 바로 그 줄 「항목」 칸을 고치게
                if op == "r^" || op == "rv" { let at = if op == "r^" { r } else { r + 1 }; let k2 = k.clone(); spawn_local(async move { begin_new_row(&k2, at); }); }
            }
        }
    });
}
