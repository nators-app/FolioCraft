//! 서식 있는 글 (E4) — 글을 고치는 중 일부를 고르고 굵게 · 기울임 · 밑줄 · 글자 색 · 글꼴 · 크기를 누르면 고른 글에만
//! (고른 것이 없으면 칸 전체에 — 예전 그대로). 글머리표는 문단마다 켜고 끔.
//! 화면 글(HTML)을 그대로 저장하지 않고, 조각(run) 모델로 바꿔 편집.rt[칸] = [{t, b, i, u, c, f, pt}]에 둠 (txt에는 맨글)
use super::*;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct At { b: bool, i: bool, u: bool, c: Option<String>, f: Option<String>, pt: Option<f64>,
    /// v2.6.14 줄 간격 · 굵기 · 문단 사이 · 막대 · 번호 상자 (JSON 글)
    x: Option<String> }
impl At {
    fn weight(&self) -> f64 { self.x.as_ref().and_then(|x| serde_json::from_str::<Value>(x).ok()).and_then(|v| v["w"].as_f64()).unwrap_or(0.0) }
    fn no_weight(&mut self) { if let Some(Value::Object(mut o)) = self.x.as_ref().and_then(|x| serde_json::from_str::<Value>(x).ok()) { o.remove("w"); self.x = if o.is_empty() { None } else { Some(Value::Object(o).to_string()) }; } }
}
type Ch = (char, At);
thread_local! { static SAVED: RefCell<Option<(String, usize, usize)>> = RefCell::new(None); }

fn first_family(s: &str) -> Option<String> {
    let f = s.split(',').next()?.trim().trim_matches(|c| c == '\'' || c == '"').trim().to_string();
    if f.is_empty() || f == "inherit" || f == "sans-serif" { None } else { Some(f) }
}
fn own(el: &Element, base: &At) -> At {
    let mut a = base.clone();
    match el.tag_name().to_uppercase().as_str() { "B" | "STRONG" => a.b = true, "I" | "EM" => a.i = true, "U" => a.u = true, "FONT" => {
        if let Some(c) = el.get_attribute("color") { a.c = Some(tbl::rgb_hex(&c)); }
        if let Some(f) = el.get_attribute("face") { a.f = first_family(&f); }
    } _ => {} }
    let Ok(h) = el.clone().dyn_into::<HtmlElement>() else { return a };
    let st = h.style();
    let g = |p: &str| st.get_property_value(p).unwrap_or_default();
    match g("font-weight").as_str() { "bold" | "bolder" | "600" | "700" | "800" | "900" => a.b = true, "normal" | "400" | "300" => a.b = false, _ => {} }
    match g("font-style").as_str() { "italic" | "oblique" => a.i = true, "normal" => a.i = false, _ => {} }
    let td = format!("{} {}", g("text-decoration"), g("text-decoration-line"));
    if td.contains("underline") { a.u = true; } else if td.contains("none") { a.u = false; }
    let c = g("color"); if !c.is_empty() { a.c = Some(tbl::rgb_hex(&c)); }
    let f = g("font-family"); if !f.is_empty() { a.f = first_family(&f); }
    let fs = g("font-size");
    if let Some(v) = fs.strip_suffix("pt").and_then(|x| x.parse::<f64>().ok()) { a.pt = Some(v); }
    else if let Some(v) = fs.strip_suffix("px").and_then(|x| x.parse::<f64>().ok()) { a.pt = Some((v * 0.75 * 100.0).round() / 100.0); }
    if let Some(x) = el.get_attribute("data-x").filter(|x| !x.is_empty()) { if serde_json::from_str::<Value>(&x).map(|v| v["w"].is_number()).unwrap_or(false) { a.b = has(el, "rb"); } a.x = Some(x); }
    a
}
struct Sel { n: [Option<web_sys::Node>; 2], o: [u32; 2], pos: [Option<usize>; 2] }
fn u16_to_chars(s: &str, off: u32) -> usize { let mut u = 0u32; for (i, ch) in s.chars().enumerate() { if u >= off { return i; } u += ch.len_utf16() as u32; } s.chars().count() }
fn walk(n: &web_sys::Node, at: &At, out: &mut Vec<Ch>, sel: &mut Sel, root: bool) {
    if n.node_type() == web_sys::Node::TEXT_NODE {
        let t = n.text_content().unwrap_or_default();
        for i in 0..2 { if sel.n[i].as_ref().map(|x| x.is_same_node(Some(n))).unwrap_or(false) { sel.pos[i] = Some(out.len() + u16_to_chars(&t, sel.o[i])); } }
        for ch in t.chars() { if ch != '\r' { out.push((if ch == '\u{a0}' { ' ' } else { ch }, at.clone())); } }
        return;
    }
    let Ok(el) = n.clone().dyn_into::<Element>() else { return };
    let tag = el.tag_name().to_uppercase();
    if has(&el, "rg") { let a = own(&el, at); out.push(('\n', a)); return; } // v2.6.14 문단 사이
    if tag == "BR" { out.push(('\n', at.clone())); return; }
    if matches!(tag.as_str(), "STYLE" | "SCRIPT") { return; }
    let block = !root && matches!(tag.as_str(), "DIV" | "P" | "LI" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "TR" | "UL" | "OL");
    if block && out.last().map(|c| c.0 != '\n').unwrap_or(false) { out.push(('\n', at.clone())); }
    let a = if root { At::default() } else { own(&el, at) };
    let kids = n.child_nodes();
    let cnt = kids.length();
    for j in 0..cnt {
        for i in 0..2 { if sel.pos[i].is_none() && sel.n[i].as_ref().map(|x| x.is_same_node(Some(n))).unwrap_or(false) && sel.o[i] == j { sel.pos[i] = Some(out.len()); } }
        if let Some(c) = kids.item(j) { walk(&c, &a, out, sel, false); }
    }
    for i in 0..2 { if sel.pos[i].is_none() && sel.n[i].as_ref().map(|x| x.is_same_node(Some(n))).unwrap_or(false) && sel.o[i] >= cnt { sel.pos[i] = Some(out.len()); } }
    // 블록 끝 줄바꿈 (Chrome이 Enter로 만든 <div><br></div> 같은 것) — 마지막 <br>이 이미 줄을 끝냈으면 더하지 않음
}
/// 글 상자 → 글자마다 모양 + 고른 범위(글자 자리)
fn read(tx: &Element, with_sel: bool) -> (Vec<Ch>, Option<(usize, usize)>) {
    let mut sel = Sel { n: [None, None], o: [0, 0], pos: [None, None] };
    if with_sel { if let Ok(Some(s)) = win().get_selection() {
        sel.n = [s.anchor_node(), s.focus_node()]; sel.o = [s.anchor_offset(), s.focus_offset()];
    } }
    let mut out = vec![];
    walk(tx.as_ref(), &At::default(), &mut out, &mut sel, true);
    let r = match sel.pos { [Some(a), Some(b)] => Some((a.min(b).min(out.len()), a.max(b).min(out.len()))), _ => None };
    (out, r)
}
/// 글 상자의 맨글 (inner_text와 달리 빈 줄을 늘리지 않음)
pub(crate) fn text_of(tx: &Element) -> String { plain(&read(tx, false).0) }
pub fn plain(ch: &[Ch]) -> String { ch.iter().map(|c| c.0).collect::<String>().trim_end_matches('\n').to_string() }
fn to_runs(ch: &[Ch]) -> Vec<Value> {
    let mut v: Vec<Value> = vec![];
    let mut cur: Option<(String, At)> = None;
    let flush = |cur: &mut Option<(String, At)>, v: &mut Vec<Value>| { if let Some((t, a)) = cur.take() {
        let mut o = Map::new();
        o.insert("t".into(), json!(t));
        if a.b { o.insert("b".into(), json!(true)); } if a.i { o.insert("i".into(), json!(true)); } if a.u { o.insert("u".into(), json!(true)); }
        if let Some(c) = a.c { o.insert("c".into(), json!(c)); } if let Some(f) = a.f { o.insert("f".into(), json!(f)); } if let Some(p) = a.pt { o.insert("pt".into(), json!(p)); }
        if let Some(Value::Object(x)) = a.x.and_then(|x| serde_json::from_str::<Value>(&x).ok()) { for (k, val) in x { o.insert(k, val); } }
        v.push(Value::Object(o));
    } };
    for (c, a) in ch { match &mut cur { Some((t, ca)) if ca == a => t.push(*c), _ => { flush(&mut cur, &mut v); cur = Some((c.to_string(), a.clone())); } } }
    flush(&mut cur, &mut v);
    v
}
pub fn from_runs(v: &Value) -> Vec<Ch> {
    let mut out = vec![];
    for r in v.as_array().cloned().unwrap_or_default() {
        let a = At { b: r["b"].as_bool().unwrap_or(false), i: r["i"].as_bool().unwrap_or(false), u: r["u"].as_bool().unwrap_or(false),
            c: r["c"].as_str().map(|s| s.to_string()), f: r["f"].as_str().map(|s| s.to_string()), pt: r["pt"].as_f64(),
            x: { let m: Map<String, Value> = v2614::RUN_X.iter().filter_map(|k| r.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect(); if m.is_empty() { None } else { Some(Value::Object(m).to_string()) } } };
        for ch in sv(&r["t"]).chars() { out.push((ch, a.clone())); }
    }
    out
}
fn style_of(a: &At) -> String {
    let mut s = String::new();
    if a.b { s += "font-weight:700;"; } if a.i { s += "font-style:italic;"; } if a.u { s += "text-decoration:underline;"; }
    if let Some(c) = &a.c { s += &format!("color:{};", esc(c)); }
    if let Some(f) = &a.f { s += &format!("font-family:'{}',sans-serif;", esc(f).replace('\'', "")); }
    if let Some(p) = a.pt { s += &format!("font-size:{}pt;", p); }
    s
}
pub fn html(ch: &[Ch]) -> String {
    let mut h = String::new();
    let mut i = 0;
    while i < ch.len() {
        let a = &ch[i].1;
        let mut t = String::new();
        while i < ch.len() && &ch[i].1 == a { t.push(ch[i].0); i += 1; }
        let mut s = style_of(a);
        if let Some(x) = &a.x {
            let v = serde_json::from_str::<Value>(x).unwrap_or(Value::Null);
            let (c, xs) = v2614::run_css(&v);
            s = if a.b { format!("{}{}", xs, s) } else { format!("{}{}", s, xs) };
            if c == "rg" { for _ in t.chars() { h += &format!(r#"<span class="rg" data-x="{}" style="{}"></span>"#, esc(x), xs); } continue; }
            h += &format!(r#"<span class="{}{}" data-x="{}" style="{}">{}</span>"#, c, if a.b { " rb" } else { "" }, esc(x), s, esc(&t));
            continue;
        }
        if s.is_empty() { h += &esc(&t); } else { h += &format!(r#"<span style="{}">{}</span>"#, s, esc(&t)); }
    }
    h
}
/// 찾아 바꾸기 (find.rs): 바뀐 글자는 찾은 글 첫 글자의 모양을 이어받음 → 바꾼 수
pub fn swap(a: &mut App, k: &str, base: &str, hit: &dyn Fn(&[char]) -> Vec<usize>, len: usize, to: &str) -> usize {
    let ch = match a.s.rt.get(k) { Some(r) => from_runs(r), None => base.chars().map(|c| (c, At::default())).collect() };
    let at = hit(&ch.iter().map(|c| c.0).collect::<Vec<_>>());
    if at.is_empty() { return 0; }
    let mut out: Vec<Ch> = vec![]; let mut i = 0;
    while i < ch.len() { if at.contains(&i) { let m = ch[i].1.clone(); out.extend(to.chars().map(|c| (c, m.clone()))); i += len; } else { out.push(ch[i].clone()); i += 1; } }
    a.s.txt.insert(k.to_string(), plain(&out));
    if fancy(&out) { a.s.rt.insert(k.to_string(), Value::Array(to_runs(&out))); } else { a.s.rt.remove(k); }
    at.len()
}
fn fancy(ch: &[Ch]) -> bool { ch.iter().any(|c| c.1 != At::default()) }

/// 글 고치기 끝 (lib의 focusout에서) — 모양이 있으면 조각으로, 없으면 맨글만
pub fn store(a: &mut App, k: &str, tx: &Element) {
    let (ch, _) = read(tx, false);
    let p = plain(&ch);
    a.s.txt.insert(k.to_string(), p);
    let n = ch.iter().map(|c| c.0).collect::<String>().trim_end_matches('\n').chars().count();
    let ch = &ch[..n.min(ch.len())];
    if fancy(ch) { a.s.rt.insert(k.to_string(), Value::Array(to_runs(ch))); } else { a.s.rt.remove(k); }
}
/// 그리기 (render_all 끝) — 조각이 있는 칸은 그 모양으로
pub fn apply(a: &App) {
    let active = doc().active_element();
    for (k, v) in &a.s.rt {
        if !a.wanted(k) { continue; }
        let Some(tx) = blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()) else { continue };
        if active.as_ref() == Some(&tx) { continue; }
        let h = html(&from_runs(v));
        if tx.inner_html() != h { tx.set_inner_html(&h); }
    }
}

// ───────────────────────── 고치는 중 도구줄 ─────────────────────────
fn editing_tx() -> Option<Element> {
    let t = doc().active_element()?;
    if has(&t, "tx") && t.get_attribute("contenteditable").as_deref() == Some("true") && t.closest(".blk[data-k]").ok().flatten().is_some() { Some(t) } else { None }
}
fn set_sel(tx: &Element, s: usize, e: usize) {
    // 글자 자리 → (글 마디, 자리)
    fn find(n: &web_sys::Node, want: usize, seen: &mut usize) -> Option<(web_sys::Node, u32)> {
        if n.node_type() == web_sys::Node::TEXT_NODE {
            let t = n.text_content().unwrap_or_default();
            let len = t.chars().count();
            if want <= *seen + len { let u: u32 = t.chars().take(want - *seen).map(|c| c.len_utf16() as u32).sum(); return Some((n.clone(), u)); }
            *seen += len; return None;
        }
        if n.dyn_ref::<Element>().map(|e| has(e, "rg")).unwrap_or(false) { *seen += 1; return None; }
        let kids = n.child_nodes();
        for j in 0..kids.length() { if let Some(c) = kids.item(j) { if let Some(r) = find(&c, want, seen) { return Some(r); } } }
        None
    }
    let root: web_sys::Node = tx.clone().into();
    let a = find(&root, s, &mut 0).unwrap_or((root.clone(), 0));
    let b = find(&root, e, &mut 0).unwrap_or((root.clone(), root.child_nodes().length()));
    if let Ok(Some(sel)) = win().get_selection() { let _ = sel.set_base_and_extent(&a.0, a.1, &b.0, b.1); }
}
fn block_fs(a: &App, k: &str) -> f64 {
    style::effective(a, k)["fs"].as_f64().or_else(|| blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).map(|t| data(&t, "fs0")).and_then(|s| s.trim_end_matches("pt").parse().ok())).unwrap_or(7.5)
}
/// 모양 바꾸기 — op: b · i · u · li · c:#색 · f:글꼴 · pt+ · pt-
fn change(ch: &mut Vec<Ch>, s: usize, e: usize, op: &str, base_pt: f64) {
    let r = s.min(ch.len())..e.min(ch.len());
    match op {
        "b" => { let all = ch[r.clone()].iter().all(|c| c.1.b || c.1.weight() >= 600.0); for c in &mut ch[r] { c.1.no_weight(); c.1.b = !all; } }
        "i" => { let all = ch[r.clone()].iter().all(|c| c.1.i); for c in &mut ch[r] { c.1.i = !all; } }
        "u" => { let all = ch[r.clone()].iter().all(|c| c.1.u); for c in &mut ch[r] { c.1.u = !all; } }
        "pt+" | "pt-" => { for c in &mut ch[r] { let p = c.1.pt.unwrap_or(base_pt); c.1.pt = Some(((p + if op == "pt+" { 0.5 } else { -0.5 }).clamp(4.0, 40.0) * 10.0).round() / 10.0); } }
        x if x.starts_with("c:") => { let v = x[2..].to_string(); for c in &mut ch[r] { c.1.c = if v.is_empty() { None } else { Some(v.clone()) }; } }
        x if x.starts_with("f:") => { let v = x[2..].to_string(); for c in &mut ch[r] { c.1.f = if v.is_empty() { None } else { Some(v.clone()) }; } }
        _ => {}
    }
}
/// 글머리표: 범위가 걸친 문단마다 「• 」를 켜고 끔 → 새 범위
fn bullets(ch: &mut Vec<Ch>, s: usize, e: usize) -> (usize, usize) {
    let mut starts = vec![0usize];
    for (i, c) in ch.iter().enumerate() { if c.0 == '\n' { starts.push(i + 1); } }
    let para_end = |st: usize, ch: &Vec<Ch>| ch[st..].iter().position(|c| c.0 == '\n').map(|p| st + p).unwrap_or(ch.len());
    let hit: Vec<usize> = starts.iter().copied().filter(|&st| { let en = para_end(st, ch); st <= e.max(s) && en >= s }).collect();
    let has_b = |st: usize, ch: &Vec<Ch>| ch.len() >= st + 2 && ch[st].0 == '•' && ch[st + 1].0 == ' ';
    let all = !hit.is_empty() && hit.iter().all(|&st| has_b(st, ch));
    for &st in hit.iter().rev() {
        if all { ch.drain(st..st + 2); }
        else if !has_b(st, ch) { let a = ch.get(st).map(|c| c.1.clone()).unwrap_or_default(); ch.insert(st, (' ', a.clone())); ch.insert(st, ('•', a)); }
    }
    let first = *hit.first().unwrap_or(&0);
    let last = hit.last().map(|&st| para_end(st.min(ch.len()), ch)).unwrap_or(ch.len());
    (first.min(ch.len()), last.min(ch.len()))
}
/// 도구줄 단추
pub fn act(op: &str) {
    let Some(tx) = editing_tx() else { return };
    let Some(el) = tx.closest(".blk[data-k]").ok().flatten() else { return };
    let k = data(&el, "k");
    if op == "more" {
        let (_, r) = read(&tx, true);
        let (s, e) = r.unwrap_or((0, 0));
        SAVED.with(|x| *x.borrow_mut() = Some((k.clone(), s, e)));
        style::font_browser("rt");
        return;
    }
    if op == "font" { if let Some(f) = q("#rtb .rtfont") { let on = !has(&f, "on"); cls(&f, "on", on); } return; }
    if let Some(f) = q("#rtb .rtfont") { cls(&f, "on", false); }
    let (mut ch, r) = read(&tx, true);
    let (s, e) = r.unwrap_or((ch.len(), ch.len()));
    if op == "li" {
        let (s2, e2) = bullets(&mut ch, s, e);
        tx.set_inner_html(&html(&ch)); set_sel(&tx, s2, e2); return;
    }
    if s == e {
        // 고른 글이 없으면 칸 전체 (예전과 같음)
        with(|a| {
            let st = style::effective(a, &k);
            let (key, v) = match op {
                "b" => ("fw", json!(!st["fw"].as_bool().unwrap_or(false))),
                "i" => ("fi", if st["fi"].as_bool().unwrap_or(false) { Value::Null } else { json!(true) }),
                "u" => ("fu", if st["fu"].as_bool().unwrap_or(false) { Value::Null } else { json!(true) }),
                "pt+" | "pt-" => ("fs", json!(((block_fs(a, &k) + if op == "pt+" { 0.5 } else { -0.5 }).clamp(4.0, 40.0) * 10.0).round() / 10.0)),
                x if x.starts_with("c:") => ("fg", if x.len() > 2 { json!(&x[2..]) } else { Value::Null }),
                x if x.starts_with("f:") => ("ff", if x.len() > 2 { json!(&x[2..]) } else { Value::Null }),
                _ => return,
            };
            a.snap(); edfix::set_look(a, &k, key, v); a.render_all(); a.save();
        });
        toast("고른 글이 없어 칸 전체에 바꿨습니다");
        return;
    }
    let bpt = with(|a| block_fs(a, &k)).unwrap_or(7.5);
    change(&mut ch, s, e, op, bpt);
    tx.set_inner_html(&html(&ch));
    set_sel(&tx, s, e);
}
/// 「글꼴 더 보기」에서 고른 글꼴을 고르던 글에
pub fn font_picked(name: &str) {
    let Some((k, s, e)) = SAVED.with(|x| x.borrow_mut().take()) else { return };
    with(|a| {
        a.snap();
        if s == e { edfix::set_look(a, &k, "ff", json!(name)); }
        else {
            let mut ch = match a.s.rt.get(&k) { Some(v) => from_runs(v), None => kan::text_of(a, &k).chars().map(|c| (c, At::default())).collect() };
            change(&mut ch, s, e, &format!("f:{}", name), 7.5);
            a.s.txt.insert(k.clone(), plain(&ch));
            if fancy(&ch) { a.s.rt.insert(k.clone(), Value::Array(to_runs(&ch))); }
        }
        a.render_all(); a.save();
    });
    toast(&format!("글꼴 「{}」을 넣었습니다", name));
}

fn tb_html() -> String {
    let fav = style::fav();
    let mut fonts = String::from(r#"<button data-rt="f:" title="칸 글꼴대로">기본 글꼴</button>"#);
    for f in &fav { fonts += &format!(r#"<button data-rt="f:{}" style="font-family:'{}'">{}</button>"#, esc(f), esc(f), esc(f)); }
    fonts += r#"<button data-rt="more" class="more">글꼴 더 보기…</button>"#;
    let sw: String = ["#1B272B", "#C23B33", "#2E6E79", "#C98A12", "#7C8B8F", "#FFFFFF"].iter().map(|c| format!(r#"<b class="sw" data-rt="c:{}" style="background:{}" title="글자 색"></b>"#, c, c)).collect();
    format!(r#"<button data-rt="b" title="굵게 (Ctrl+B)"><b>굵게</b></button><button data-rt="i" title="기울임 (Ctrl+I)"><i>기울임</i></button><button data-rt="u" title="밑줄 (Ctrl+U)"><u>밑줄</u></button><i class="fs"></i>{}<b class="sw none" data-rt="c:" title="글자 색 기본">↺</b><i class="fs"></i><button data-rt="pt-" title="글자 작게">A−</button><button data-rt="pt+" title="글자 크게">A+</button><button data-rt="font" title="글꼴">글꼴 ▾</button><button data-rt="li" title="문단마다 글머리표 켜고 끄기">• 글머리표</button><div class="rtfont">{}</div><span class="rth">글을 고르면 고른 글에만 · 안 고르면 칸 전체</span>"#, sw, fonts)
}
fn show_tb(tx: &Element) {
    let Some(b) = q("#rtb") else { return };
    b.set_inner_html(&tb_html());
    cls(&b, "on", true);
    if let Some(f) = q("#ftb") { cls(&f, "on", false); }
    let r = tx.get_bounding_client_rect();
    let br = b.get_bounding_client_rect();
    let hh = q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0);
    let mut top = r.top() - br.height() - 8.0;
    if top < hh + 4.0 { top = r.bottom() + 8.0; }
    let vw = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0);
    css(&b, "left", &format!("{}px", r.left().min(vw - br.width() - 290.0).max(4.0)));
    css(&b, "top", &format!("{}px", top));
    person::reflow();
}
pub fn wire() {
    let b = create("div", ""); b.set_id("rtb"); doc().body().unwrap().append_child(&b).ok();
    listen::<PointerEvent>(&b, "pointerdown", None, |e| {
        e.prevent_default();
        if let Some(x) = closest(&e.target(), "[data-rt]") { act(&data(&x, "rt")); }
    });
    listen::<MouseEvent>(&b, "mousedown", None, |e| e.prevent_default());
    hub::cap::<web_sys::FocusEvent>("focusin", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if has(&t, "tx") && t.get_attribute("contenteditable").as_deref() == Some("true") && t.closest(".blk[data-k]").ok().flatten().is_some() {
            let t2 = t.clone();
            let c = Closure::once_into_js(move || show_tb(&t2));
            let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
        }
    });
    hub::cap::<web_sys::FocusEvent>("focusout", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if has(&t, "tx") { if let Some(b) = q("#rtb") { cls(&b, "on", false); } }
    });
    // 글 고치는 중 붙여넣기는 글자만 (v2.6.6) — 다른 곳(채팅 · 웹 · 한글)의 글꼴 · 색 · 크기가 따라 들어와
    // 조각 모양으로 굳는 것을 막음. 줄바꿈은 그대로. 그림 붙여넣기는 원래대로.
    hub::cap::<web_sys::ClipboardEvent>("paste", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else { return };
        let el = if t.node_type() == web_sys::Node::ELEMENT_NODE { t.dyn_into::<Element>().ok() } else { t.parent_element() };
        let Some(el) = el else { return };
        let Some(ed) = el.closest("[contenteditable=\"true\"]").ok().flatten() else { return };
        let Some(dt) = e.clipboard_data() else { return };
        let text = dt.get_data("text/plain").unwrap_or_default();
        // 03-10: 표 셀에 여러 셀 붙여넣기 (stop — 아래 문서 붙여넣기가 한 번 더 받지 않게)
        if super::edfix::paste_cells(&ed, &dt.get_data("text/html").unwrap_or_default(), &text) { e.prevent_default(); e.stop_propagation(); return; }
        if text.is_empty() { return; }
        e.prevent_default();
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        // 한 줄짜리(머리 칸 · 카드 제목)는 줄바꿈을 띄어쓰기로
        let one = ed.closest(".hdA, .card").ok().flatten().is_some();
        let text = if one { text.replace('\n', " ") } else { text };
        if let Ok(hd) = doc().dyn_into::<web_sys::HtmlDocument>() {
            let _ = hd.exec_command_with_show_ui_and_value("insertText", false, &text);
        }
    });
    // Ctrl+B · I · U 도 우리 모델로
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !(e.ctrl_key() || e.meta_key()) || editing_tx().is_none() { return; }
        let op = match e.code().as_str() { "KeyB" => "b", "KeyI" => "i", "KeyU" => "u", _ => return };
        e.prevent_default(); e.stop_propagation();
        act(op);
    });
}
#[wasm_bindgen]
pub fn debug_rt(op: String) { act(&op); }
