//! v2.6.17 그리기 · 변형 도구 — 명령어 창과 왼쪽 도구 모음이 함께 씀
//! 작가 12-24: 「명령어 목록에 인디자인이나 일러스트레이터 등에 들어가 있는 명령어 목록도 넣고 기능을 강화해서 편집도구의 영역을 확대시켰으면함」
//! - 새 문서 열쇠는 뒤집기 칸꾸밈.mir("h" · "v" · "hv") 하나뿐. 나머지는 예전 문서에 있던 꾸밈(bd · bs · rnd · cop · rot · nobg …)으로 적음
//! - 모두 되돌리기 한 번에 하나. 잠긴 칸은 건너뜀
use super::*;
use super::cwords as c;

fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
fn free(a: &App, k: &str) -> bool { hub::lock_of(&a.s, k, a.page_of(k)) == "자유" }
fn picked(a: &App) -> Vec<String> { multi::targets(a).into_iter().filter(|k| free(a, k)).collect() }
fn finish(a: &mut App) { a.commit(); kan::draw_prop(a); edit::update_ftb(a); }
fn label(a: &App, k: &str) -> String { chk::name_of(a, k) }

// ───────────────────────── 뒤집기 ─────────────────────────
pub fn mir(st: &Value) -> (bool, bool) { let m = st["mir"].as_str().unwrap_or(""); (m.contains('h'), m.contains('v')) }
pub fn mir_of(a: &App, k: &str) -> (bool, bool) { a.s.sty.get(k).map(mir).unwrap_or((false, false)) }
/// 그림: 칸 가운데를 축으로 뒤집음 (cx, cy = 칸 안 그림 가운데 mm). 도형: 그대로 제자리에서
pub fn css_mir(e: &Element, m: (bool, bool), off: (f64, f64)) {
    // SVG는 HtmlElement가 아니라 style을 이름으로 꺼냄
    let Some(st) = Reflect::get(e, &"style".into()).ok().map(|s| s.unchecked_into::<web_sys::CssStyleDeclaration>()) else { return };
    if !m.0 && !m.1 { let _ = st.remove_property("scale"); let _ = st.remove_property("translate"); return; }
    let _ = st.set_property("scale", &format!("{} {}", if m.0 { -1 } else { 1 }, if m.1 { -1 } else { 1 }));
    let _ = st.set_property("translate", &format!("{:.3}mm {:.3}mm", if m.0 { off.0 } else { 0.0 }, if m.1 { off.1 } else { 0.0 }));
}
/// 도형 칸: 그림(SVG)만 제자리에서 뒤집음
pub fn mir_dat(a: &App, k: &str, el: &Element) {
    if !a.s.dat.get(k).map(v2614::is_shape).unwrap_or(false) || a.img_of(k).is_some() { return; }
    for e in qa_in(el, ":scope > .dat > svg, :scope > .dat > .shp") { css_mir(&e, mir_of(a, k), (0.0, 0.0)); }
}
pub fn mirror(ax: &str) {
    with(|a| {
        let ks: Vec<String> = picked(a).into_iter().filter(|k| a.img_of(k).is_some() || a.s.dat.get(k).map(v2614::is_shape).unwrap_or(false)).collect();
        if ks.is_empty() { toast(c::MIR_NONE); return; }
        a.snap();
        for k in &ks {
            let (mut h, mut v) = mir_of(a, k);
            if ax == "h" { h = !h; } else { v = !v; }
            let s = format!("{}{}", if h { "h" } else { "" }, if v { "v" } else { "" });
            kan::sty_set(a, k, "mir", if s.is_empty() { Value::Null } else { json!(s) });
        }
        finish(a); toast(&c::done(cline::name_of("MIRROR"), ks.len()));
    });
}

// ───────────────────────── 옮기고 늘리기 ─────────────────────────
pub fn move_by(dx: f64, dy: f64) {
    with(|a| {
        let ks = picked(a); if ks.is_empty() { toast(c::LOCKED); return; }
        a.snap();
        for k in &ks { let m = v269::seen(a, k); multi::put_mm(a, k, [r3(m[0] + dx), r3(m[1] + dy), m[2], m[3]]); }
        finish(a); toast(&c::done(cline::name_of("MOVE"), ks.len()));
    });
}
/// ks를 d들만큼 떨어진 자리에 하나씩 더 놓음 → 새 칸들. 그룹은 새 그룹으로
fn clone_to(a: &mut App, ks: &[String], ds: &[(f64, f64)]) -> Vec<String> {
    let p = a.page_of(&ks[0]);
    let st = a.stack(p);
    let mut ks: Vec<String> = ks.iter().filter(|k| a.page_of(k) == p).cloned().collect();
    ks.sort_by_key(|k| st.iter().position(|x| x == k).unwrap_or(usize::MAX));
    let mut out = vec![];
    for (dx, dy) in ds {
        let mut gs: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for k in &ks {
            let (clip, m, g) = (a.clip_of(k), v269::seen(a, k), a.s.geo[k]);
            let gp = grp::name_of(a, k);
            let nk = a.place_clip(&clip, p, g[0], g[2]);
            multi::put_mm(a, &nk, [r3(m[0] + dx), r3(m[1] + dy), m[2], m[3]]);
            // 꺾쇠가 가리키는 곳도 함께
            if let Some(d) = a.s.dat.get_mut(&nk).filter(|d| note::is_lead(d)) { if let Some(e) = d["끝"].as_array_mut() { for t in e { *t = json!([r3(fv(&t[0]) + dx), r3(fv(&t[1]) + dy)]); } } }
            if let Some(g) = gp { gs.entry(g).or_default().push(nk.clone()); }
            out.push(nk);
        }
        for v in gs.into_values().filter(|v| v.len() > 1) { let g = grp::fresh_name(a); for k in &v { grp::set_name(a, k, Some(&g)); } }
    }
    out
}
fn select_new(a: &mut App, ks: Vec<String>) { if ks.len() > 1 { let l = ks[ks.len() - 1].clone(); multi::set_in(a, ks, &l); } else if let Some(k) = ks.first().cloned() { a.select(&k); } }
/// keep = 처음 고른 칸을 그대로 골라 둠 (같은 것을 이어서 여러 번 놓을 때)
pub fn copy_by(dx: f64, dy: f64, keep: bool) {
    with(|a| {
        let ks = multi::targets(a); if ks.is_empty() { return; }
        a.snap();
        let n = clone_to(a, &ks, &[(dx, dy)]);
        finish(a); if !keep { select_new(a, n); }
        toast(&c::done(cline::name_of("COPY"), ks.len()));
    });
}
pub fn array(cols: usize, rows: usize, gx: f64, gy: f64) {
    with(|a| {
        let ks = multi::targets(a); if ks.is_empty() { return; }
        let b = bounds(a, &ks);
        let ds: Vec<(f64, f64)> = (0..rows).flat_map(|r| (0..cols).map(move |cc| (cc, r))).filter(|x| *x != (0, 0)).map(|(x, y)| (x as f64 * (b[2] + gx), y as f64 * (b[3] + gy))).collect();
        if ds.is_empty() { return; }
        a.snap();
        let n = clone_to(a, &ks, &ds);
        finish(a);
        toast(&c::done(cline::name_of("ARRAY"), n.len()));
        let mut all = ks; all.extend(n); select_new(a, all);
    });
}
/// 담아 둔 칸을 지금 페이지 같은 자리에
pub fn paste_in_place() {
    with(|a| {
        let Some(clip) = a.clip.clone() else { toast(c::NO_CLIP); return };
        a.cur_visible(); let p = a.cur;
        a.snap();
        let (g, r) = (clip["g0"].as_array().map(|v| (v[0].as_i64().unwrap_or(0), v[1].as_i64().unwrap_or(0))).unwrap_or((0, 0)), 0);
        let _ = r;
        let n = a.place_any(&clip, p, g.0, g.1);
        finish(a); toast(&c::done(cline::name_of("PASTEINPLACE"), n.len())); select_new(a, n);
    });
}
/// 묶어 싸는 네모 [x, y, 너비, 높이]
pub fn bounds(a: &App, ks: &[String]) -> [f64; 4] {
    let rs: Vec<[f64; 4]> = ks.iter().map(|k| handles::vis(a, k)).collect(); // 돌린 칸은 보이는 네모로
    let f = |i: usize| rs.iter().map(|r| r[i]).fold(f64::INFINITY, f64::min);
    let e = |i: usize| rs.iter().map(|r| r[i] + r[i + 2]).fold(f64::NEG_INFINITY, f64::max);
    [f(0), f(1), e(0) - f(0), e(1) - f(1)]
}
pub fn size(w: f64, h: f64) {
    with(|a| {
        let ks = picked(a); if ks.is_empty() { toast(c::LOCKED); return; }
        a.snap();
        let was = inner::hold(a, &ks);
        for k in &ks { let m = v269::seen(a, k); multi::put_mm(a, k, [m[0], m[1], w.max(0.2), h.max(0.2)]); }
        inner::all(a, &was);
        finish(a); toast(&c::done(cline::name_of("SIZE"), ks.len())); inner::tell(a, &was);
    });
}
/// 고른 것 전체의 가운데를 두고 비율로 — 여러 칸이면 사이도 함께. 안의 표 · 글은 칸 설정의 「안의 내용」대로 (inner.rs)
pub fn scale(f: f64) {
    with(|a| {
        let ks = picked(a); if ks.is_empty() { toast(c::LOCKED); return; }
        let b = bounds(a, &ks);
        let (cx, cy) = (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
        a.snap();
        let was = inner::hold(a, &ks);
        for k in &ks { let m = v269::seen(a, k); multi::put_mm(a, k, [r3(cx + (m[0] - cx) * f), r3(cy + (m[1] - cy) * f), r3((m[2] * f).max(0.2)), r3((m[3] * f).max(0.2))]); }
        inner::all(a, &was);
        finish(a); toast(&c::done(cline::name_of("SCALE"), ks.len())); inner::tell(a, &was);
    });
}
/// 그림만 골랐고 90도 단위면 칸 안에서 돌림, 아니면 칸째 돌림
pub fn rotate(deg: f64) {
    let pics = with(|a| { let ks = multi::targets(a); !ks.is_empty() && ks.iter().all(|k| a.img_of(k).is_some() || a.s.dat.get(k).map(|d| d["종류"] == "복합").unwrap_or(false)) }).unwrap_or(false);
    if pics && (deg / 90.0).fract().abs() < 1e-9 { turn::turn((deg / 90.0) as i64); return; }
    with(|a| {
        let ks = picked(a); if ks.is_empty() { toast(c::LOCKED); return; }
        a.snap();
        for k in &ks {
            let d = (a.s.sty.get(k).and_then(|s| s["rot"].as_f64()).unwrap_or(0.0) + deg).rem_euclid(360.0);
            kan::sty_set(a, k, "rot", if d.abs() < 0.001 { Value::Null } else { json!(r3(if d > 180.0 { d - 360.0 } else { d })) });
        }
        finish(a); toast(&c::done(cline::name_of("ROTATE"), ks.len()));
    });
}
pub fn fit_page(how: &str) {
    with(|a| {
        let ks = picked(a); if ks.is_empty() { toast(c::LOCKED); return; }
        let ph = fv(&a.pan_eff()["h"]);
        let m = if how == "p" { [0.0, 0.0, a.g.w, ph] } else {
            let g = snapto::grid(a, a.page_of(&ks[0]));
            let (x, y) = (g[0].first().copied().unwrap_or(0.0), g[2].first().copied().unwrap_or(0.0));
            [x, y, g[1].last().copied().unwrap_or(a.g.w) - x, g[3].last().copied().unwrap_or(ph) - y]
        };
        a.snap(); for k in &ks { multi::put_mm(a, k, m.map(r3)); }
        finish(a); toast(&c::done(cline::name_of("FITPAGE"), ks.len()));
    });
}
/// 한 칸이면 페이지에, 여러 칸이면 서로 맞춤
pub fn align(op: &str) {
    with(|a| {
        let ks = multi::targets(a);
        if ks.len() > 1 { multi::arrange(a, op); return; }
        let Some(k) = ks.first().cloned() else { return };
        if !free(a, &k) { toast(c::LOCKED); return; }
        let (r, b, ph) = (v269::seen(a, &k), handles::vis(a, &k), fv(&a.pan_eff()["h"]));
        let mut m = b;
        match op { "l" => m[0] = 0.0, "c" => m[0] = (a.g.w - m[2]) / 2.0, "r" => m[0] = a.g.w - m[2], "t" => m[1] = 0.0, "m" => m[1] = (ph - m[3]) / 2.0, _ => m[1] = ph - m[3] }
        let m = [r[0] + m[0] - b[0], r[1] + m[1] - b[1], r[2], r[3]]; // 돌린 칸은 보이는 끝이 맞게
        a.snap(); multi::put_mm(a, &k, m.map(r3)); finish(a); toast(&c::done(cline::name_of("ALIGN"), 1));
    });
}
pub fn gap(dir: &str, g: f64) {
    with(|a| {
        let ks = picked(a); if ks.len() < 2 { toast(c::PICK2); return; }
        let (p, s) = if dir == "gx" { (0, 2) } else { (1, 3) };
        let mut rs: Vec<(String, [f64; 4])> = ks.iter().map(|k| (k.clone(), handles::vis(a, k))).collect();
        rs.sort_by(|x, y| x.1[p].total_cmp(&y.1[p]));
        a.snap();
        let mut at = rs[0].1[p];
        for (k, b) in rs { let mut m = v269::seen(a, &k); m[p] = r3(m[p] + at - b[p]); at += b[s] + g; multi::put_mm(a, &k, m); }
        finish(a); toast(&c::done(cline::name_of("GAP"), ks.len()));
    });
}
pub fn fit_text() {
    with(|a| {
        let ks = picked(a);
        let mut to = vec![];
        for k in &ks {
            let (Some(el), Some(sh)) = (blk(k), sheet_of(a.page_of(k))) else { continue };
            let Some(tx) = el.query_selector(":scope > .tx").ok().flatten().filter(|t| !t.text_content().unwrap_or_default().trim().is_empty()) else { continue };
            let Ok(rg) = doc().create_range() else { continue };
            if rg.select_node_contents(&tx).is_err() { continue; }
            let (r, e, s) = (rg.get_bounding_client_rect(), el.get_bounding_client_rect(), a.mm_per_px(&sh));
            if r.height() < 1.0 { continue; }
            // 위쪽 여백과 같은 만큼 아래에도 (0.4mm보다는 넓게)
            let top = ((r.top() - e.top()) * s).max(0.0);
            to.push((k.clone(), top + r.height() * s + top.clamp(0.4, 2.0)));
        }
        if to.is_empty() { toast(c::NO_TEXT); return; }
        a.snap();
        for (k, h) in &to { let m = v269::seen(a, k); multi::put_mm(a, k, [m[0], m[1], m[2], r3(*h)]); }
        finish(a); toast(&c::done(cline::name_of("FITFRAME"), to.len()));
    });
}

// ───────────────────────── 고르기 ─────────────────────────
pub fn select_like(how: &str) {
    with(|a| {
        if a.mode != Mode::Blk { a.set_mode(Mode::Blk); }
        let cur = multi::targets(a);
        let p = match cur.first() { Some(k) => a.page_of(k), None => { a.cur_visible(); a.cur } };
        let all: Vec<String> = a.page_keys(p).into_iter().filter(|k| !lyr::hidden(a, k)).collect(); // 숨긴 칸은 빼고
        let kind = |a: &App, k: &str| if a.img_of(k).is_some() { "그림".to_string() } else { a.s.dat.get(k).filter(|d| !note::is_lead(d)).map(|d| sv(&d["종류"])).filter(|s| !s.is_empty()).unwrap_or_else(|| if kan::text_of(a, k).trim().is_empty() { "빈".into() } else { "글".into() }) };
        let sig = |a: &App, k: &str| match how {
            "SAMEKIND" => kind(a, k),
            "SAMEFILL" => { let s = style::effective(a, k); if s["nobg"] == true { "없음".into() } else { sv(&s["bg"]) } }
            _ => { let s = style::effective(a, k); format!("{}|{}|{}", kind(a, k) == "글", s["fs"], s["fg"]) }
        };
        let ks: Vec<String> = match how {
            "SELECTALL" => all,
            "INVERT" => all.into_iter().filter(|k| !cur.contains(k)).collect(),
            _ => { let w: HashSet<String> = cur.iter().map(|k| sig(a, k)).collect(); all.into_iter().filter(|k| w.contains(&sig(a, k))).collect() }
        };
        if ks.is_empty() { toast(c::NO_SAME); return; }
        toast(&c::selected(ks.len()));
        select_new(a, ks);
    });
}

// ───────────────────────── 색과 모양 ─────────────────────────
/// 색 글 → 저장할 값 (없음 = Some("")). $3 = 색 프리셋 3번
pub fn color(s: &str) -> Option<String> {
    let t = s.trim();
    if let Some(o) = c::O_COL.iter().find(|o| o.1 == t || o.0.eq_ignore_ascii_case(t)) { return Some(o.2.to_string()); }
    if t.starts_with('$') && pas_core::pal::ok(t) { return Some(t.to_string()); }
    let h = t.trim_start_matches('#');
    if h.chars().all(|x| x.is_ascii_hexdigit()) { if h.len() == 6 { return Some(format!("#{}", h.to_uppercase())); } if h.len() == 3 { return Some(format!("#{}", h.chars().flat_map(|x| [x, x]).collect::<String>().to_uppercase())); } }
    None
}
/// 원 · 선처럼 선 하나로 된 도형은 바탕 · 테두리 색이 도형에 들어감
fn one_leaf(a: &App, k: &str) -> bool { a.s.dat.get(k).filter(|d| v2614::is_shape(d)).map(|d| pool::svg(d).matches('<').count() == 1).unwrap_or(false) }
fn leaf_attr(a: &mut App, k: &str, set: &[(&str, String)]) {
    shp::mutate(a, k, |_, r| { let Some(e) = r.first_element_child() else { return false }; for (p, v) in set { e.set_attribute(p, v).ok(); } true });
}
pub fn fill(col: &str) {
    let col = col.to_string();
    with(|a| {
        kan::prop_change(a, |a, k| {
            if one_leaf(a, k) { let v = if col.is_empty() { "none".to_string() } else { pal::hex_now(&col) }; leaf_attr(a, k, &[("fill", v)]); return; }
            set_fill(a, k, &col);
        });
        kan::draw_prop(a); edit::update_ftb(a);
    });
}
/// 바탕을 비워 둔 칸(낱개 문서의 칸 대부분)에 색을 주면 비움 표시를 떼야 보임
pub fn set_fill(a: &mut App, k: &str, col: &str) {
    if col.is_empty() { if a.s.sty.get(k).map(|s| s["ov"] == true).unwrap_or(false) { kan::sty_set(a, k, "nobg", json!(true)); } kan::sty_set(a, k, "bg", Value::Null); }
    else { kan::sty_set(a, k, "nobg", Value::Null); kan::sty_set(a, k, "bg", json!(col)); }
}
pub fn stroke(w: Option<f64>, col: Option<&str>) {
    let col = col.map(|x| x.to_string());
    with(|a| {
        kan::prop_change(a, |a, k| {
            if one_leaf(a, k) {
                let mut s = vec![];
                if let Some(w) = w { s.push(("stroke-width", format!("{}", w))); }
                if let Some(x) = &col { s.push(("stroke", if x.is_empty() { "none".into() } else { pal::hex_now(x) })); }
                leaf_attr(a, k, &s); return;
            }
            let st = style::effective(a, k);
            let old = st["bs"].as_object().and_then(|b| ["t", "l", "b", "r"].iter().find_map(|s| b.get(*s).and_then(|v| v.as_str()).map(|v| v.to_string())));
            let mut it = old.as_deref().unwrap_or("").split_whitespace();
            let w0 = it.next().and_then(|x| x.parse::<f64>().ok()).or(match st["bd"].as_str() { Some("얇게") => Some(0.25), Some("보통" | "진하게") => Some(0.5), Some("굵게") => Some(1.0), _ => None });
            let c0 = it.next().map(|x| x.to_string()).or(st["bc"].as_str().map(|x| x.to_string())).unwrap_or("#1B272B".into());
            let (w, x) = (w.or(w0).unwrap_or(0.25), col.clone().unwrap_or(c0));
            if w <= 0.0 || x.is_empty() { kan::sty_set(a, k, "bs", Value::Null); kan::sty_set(a, k, "bd", json!("없음")); return; }
            // 한쪽에만 선이 있던 칸(가로선 · 세로선)은 그 쪽만 바꿈
            let line = format!("{} {}", w, x);
            let b: Map<String, Value> = ["t", "r", "b", "l"].iter().map(|s| (s.to_string(), if st["bs"].is_object() && st["bs"][*s].is_null() { Value::Null } else { json!(line) })).collect();
            kan::sty_set(a, k, "bs", Value::Object(b));
        });
        kan::draw_prop(a);
    });
}
pub fn num_style(key: &str, v: Option<f64>) {
    let key = key.to_string();
    with(|a| { kan::prop_change(a, |a, k| {
        // 그림 칸의 둥글기 · 진하기는 그림에 (rad · op)
        let pic = a.img_of(k).is_some();
        let kk = match key.as_str() { "rnd" if pic => "rad", "cop" if pic => "op", x => x };
        kan::sty_set(a, k, kk, v.map(|v| json!(v)).unwrap_or(Value::Null));
    }); kan::draw_prop(a); });
}

// ───────────────────────── 글 (칸 전체) ─────────────────────────
/// 글자마다 정해 둔 값이 있는 칸(HTML에서 온 글)도 함께 바뀌게, 조각에 적힌 값도 고침
fn runs(a: &mut App, k: &str, f: impl Fn(&mut Map<String, Value>)) {
    if let Some(rs) = a.s.rt.get_mut(k).and_then(|r| r.as_array_mut()) { for r in rs { if let Some(o) = r.as_object_mut() { f(o); } } }
}
fn base_pt(a: &App, k: &str) -> f64 {
    style::effective(a, k)["fs"].as_f64().or_else(|| blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).and_then(|t| data(&t, "fs0").trim_end_matches("pt").parse().ok())).unwrap_or(7.5)
}
pub fn font_size(v: f64) {
    with(|a| { kan::prop_change(a, |a, k| {
        let r = v / base_pt(a, k);
        runs(a, k, |o| if let Some(p) = o.get("pt").and_then(|p| p.as_f64()) { o.insert("pt".into(), json!((p * r * 10.0).round() / 10.0)); });
        kan::sty_set(a, k, "fs", json!(v));
    }); kan::draw_prop(a); });
}
pub fn text_color(col: &str) {
    let col = col.to_string();
    with(|a| { kan::prop_change(a, |a, k| { runs(a, k, |o| { o.shift_remove("c"); }); kan::sty_set(a, k, "fg", if col.is_empty() { Value::Null } else { json!(col) }); }); kan::draw_prop(a); });
}
/// 굵게 · 기울임 · 밑줄 켜고 끔 (하나라도 꺼져 있으면 모두 켬)
pub fn flip(id: &str) {
    let (key, run) = match id { "BOLD" => ("fw", "b"), "ITALIC" => ("fi", "i"), _ => ("fu", "u") };
    with(|a| {
        let is = |a: &App, k: &str| { let s = &style::effective(a, k)[key]; let on = *s == json!(true) || s.as_f64().map(|w| w >= 600.0).unwrap_or(false);
            match a.s.rt.get(k).and_then(|r| r.as_array()) { Some(rs) if !rs.is_empty() => rs.iter().filter(|r| !sv(&r["t"]).trim().is_empty()).all(|r| r[run] == true || (run == "b" && r["w"].as_f64().map(|w| w >= 600.0).unwrap_or(false)) || (on && r["w"].is_null())), _ => on } };
        let on = !multi::targets(a).iter().all(|k| is(a, k));
        kan::prop_change(a, |a, k| {
            runs(a, k, |o| { if run == "b" { o.shift_remove("w"); } if on { o.insert(run.into(), json!(true)); } else { o.shift_remove(run); } });
            kan::sty_set(a, k, key, if on { json!(true) } else { Value::Null });
        });
        kan::draw_prop(a);
    });
}
/// 자간 ls · 줄 간격 lh · 정렬 ta · 세로 va · 안쪽 여백 pd
pub fn para(key: &str, v: Value) {
    with(|a| { kan::prop_change(a, |a, k| {
        if key == "ls" || key == "lh" { runs(a, k, |o| { o.shift_remove(key); }); }
        if key == "pd" { kan::sty_set(a, k, "pdl", Value::Null); }
        kan::sty_set(a, k, key, v.clone());
    }); kan::draw_prop(a); });
}

// ───────────────────────── 새로 그리기 ─────────────────────────
fn add(a: &mut App, p: usize, kind: &str, name: &str, m: [f64; 4], st: Value) -> String {
    let m = m.map(r3);
    let g = v269::snap(a, m);
    let k = a.new_block(p, kind, name, g);
    a.s.mm.insert(k.clone(), m);
    let mut st = st; st["z"] = json!(a.top_z(p, &k) + 1);
    a.s.sty.insert(k.clone(), st);
    k
}
fn plain() -> Value { json!({"lb": "숨김", "bd": "없음", "nobg": true, "ov": true, "wb": true}) }
fn norm(p: [f64; 2], q: [f64; 2]) -> [f64; 4] { [p[0].min(q[0]), p[1].min(q[1]), (p[0] - q[0]).abs(), (p[1] - q[1]).abs()] }
/// id = TEXT · RECTANGLE · ELLIPSE · LINE · IMAGE · TABLE → 새 칸
pub fn make(id: &str, p: usize, u: [f64; 2], v: [f64; 2], rc: (usize, usize)) -> Option<String> {
    let k = with(|a| {
        if a.mode != Mode::Blk { a.set_mode(Mode::Blk); }
        let mut m = norm(u, v);
        a.snap();
        let k = match id {
            "LINE" => {
                // v2.6.27 가로선 · 세로선도 비스듬한 선처럼 도형(선 하나) — 선 끝 · 점선 · 굵기를 같은 곳에서 바꿈. 칸 두께 1mm, 선은 가운데
                let (flat, thin) = (m[3] < 0.3, m[2] < 0.3);
                if flat { m[1] = (u[1] - 0.5).max(0.0); m[3] = 1.0; } else if thin { m[0] = (u[0] - 0.5).max(0.0); m[2] = 1.0; }
                let up = (v[0] - u[0]) * (v[1] - u[1]) < 0.0;
                let k = add(a, p, "txt", c::LINE_NAME, m, plain());
                let (w, h) = (r3(m[2]), r3(m[3]));
                let (x1, y1, x2, y2) = if flat { (0.0, r3(h / 2.0), w, r3(h / 2.0)) } else if thin { (r3(w / 2.0), 0.0, r3(w / 2.0), h) } else { (0.0, if up { h } else { 0.0 }, w, if up { 0.0 } else { h }) };
                a.s.dat.insert(k.clone(), json!({"종류": "도형", "vb": [0, 0, w, h], "par": "none", "svg": format!(r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="#1B272B" stroke-width="0.25" fill="none"/>"##, x1, y1, x2, y2)}));
                k
            }
            "ELLIPSE" => {
                m[2] = m[2].max(1.0); m[3] = m[3].max(1.0);
                let k = add(a, p, "txt", c::SHAPE_NAME, m, plain());
                let (w, h) = (r3(m[2]), r3(m[3]));
                a.s.dat.insert(k.clone(), json!({"종류": "도형", "vb": [0, 0, w, h], "par": "none", "svg": format!(r##"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" stroke="#1B272B" stroke-width="0.25" fill="none"/>"##, r3(w / 2.0), r3(h / 2.0), r3(w / 2.0 - 0.13), r3(h / 2.0 - 0.13))}));
                k
            }
            "RECTANGLE" => { let mut st = plain(); st["bd"] = json!("얇게"); st["bc"] = json!("#1B272B"); m[2] = m[2].max(1.0); m[3] = m[3].max(1.0); add(a, p, "txt", c::RECT_NAME, m, st) }
            "IMAGE" => { m[2] = m[2].max(5.0); m[3] = m[3].max(5.0); add(a, p, "img", c::IMG_NAME, m, json!({"lb": "숨김", "bd": "없음"})) }
            "TABLE" => {
                m[2] = m[2].max(20.0); m[3] = m[3].max(rc.0 as f64 * 4.0);
                let k = add(a, p, "txt", c::TBL_NAME, m, { let mut st = json!({"lb": "숨김", "bd": "없음", "fs": 8.0}); setfont::start(&mut st); st });
                a.s.dat.insert(k.clone(), json!({"종류": "표", "표": vec![vec![""; rc.1]; rc.0]}));
                k
            }
            _ => { m[2] = m[2].max(8.0); m[3] = m[3].max(5.0); let mut st = plain(); st["fs"] = json!(9.0); st["fg"] = json!("#1B272B"); setfont::start(&mut st); add(a, p, "txt", c::TEXT_NAME, m, st) }
        };
        finish(a); a.select(&k);
        k
    })?;
    match id { "TEXT" => note::edit_text(&k), "IMAGE" => pics::pick(vec![k.clone()]), "TABLE" => tbl::start_edit(&k), _ => {} }
    toast(&c::done(cline::name_of(id), with(|a| label(a, &k).len().min(1)).unwrap_or(1).max(1)));
    Some(k)
}

// ───────────────────────── 끄는 동안 보이는 그림 ─────────────────────────
pub fn ghost_clear() { for g in qa(".drawghost") { g.remove(); } snapto::clear(); }
/// kind: rect · ellipse · line · move(고른 칸들의 네모가 따라옴)
pub fn ghost(p: usize, kind: &str, u: [f64; 2], v: [f64; 2], boxes: &[[f64; 4]]) {
    let Some(sh) = sheet_of(p) else { return };
    let g = q(".drawghost").unwrap_or_else(|| create("div", "drawghost"));
    if g.parent_element().map(|x| !x.is_same_node(Some(&sh))).unwrap_or(true) { sh.append_child(&g).ok(); }
    let (w, h) = with(|a| (a.g.w, fv(&a.pan_eff()["h"]))).unwrap_or((420.0, 297.0));
    let m = norm(u, v);
    let at = r##"fill="rgba(47,111,222,.08)" stroke="#2F6FDE" stroke-width=".3""##;
    let body = match kind {
        "ellipse" => format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {}/>"#, m[0] + m[2] / 2.0, m[1] + m[3] / 2.0, m[2] / 2.0, m[3] / 2.0, at),
        "line" => format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}" {}/>"#, u[0], u[1], v[0], v[1], at),
        "move" => { let (dx, dy) = (v[0] - u[0], v[1] - u[1]); boxes.iter().map(|b| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" {}/>"#, b[0] + dx, b[1] + dy, b[2], b[3], at)).collect::<String>() + &format!(r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="#2F6FDE" stroke-width=".2" stroke-dasharray="1.2 .8"/>"##, u[0], u[1], v[0], v[1]) }
        "dot" => String::new(),
        _ => format!(r#"<rect x="{}" y="{}" width="{}" height="{}" {}/>"#, m[0], m[1], m[2], m[3], at),
    };
    let tip = match kind { "line" | "move" => format!("{:.1}, {:.1}mm", v[0] - u[0], v[1] - u[1]), "dot" => format!("{:.1}, {:.1}", v[0], v[1]), _ => format!("{:.1} × {:.1}mm", m[2], m[3]) };
    g.set_inner_html(&format!(r##"<svg viewBox="0 0 {} {}">{}<circle cx="{}" cy="{}" r=".8" fill="#2F6FDE"/></svg><b style="left:{}mm;top:{}mm">{}</b>"##, w, h, body, v[0], v[1], v[0] + 2.0, v[1] + 2.0, tip));
}
