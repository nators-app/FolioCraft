//! v2.6.14 찾아 바꾸기 (Ctrl+H) — 글 칸 · 페이지 머리 · 도형 안의 글 · 표 · 복합 칸 조각을 한 번에
//! 줄마다 어느 페이지 어느 칸인지 보이고, 누르면 그 자리로 감. 잠긴 칸은 세어 알리고 바꾸지 않음
use super::*;
use super::words as w;

const LEN: usize = 60;
fn hits(t: &[char], f: &[char]) -> Vec<usize> {
    let (mut v, mut i) = (vec![], 0);
    if f.is_empty() { return v; }
    let eq = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    while i + f.len() <= t.len() { if (0..f.len()).all(|j| eq(t[i + j], f[j])) { v.push(i); i += f.len(); } else { i += 1; } }
    v
}
fn swap(t: &str, f: &[char], to: &str) -> (String, usize) {
    let c: Vec<char> = t.chars().collect(); let at = hits(&c, f);
    if at.is_empty() { return (t.into(), 0); }
    let (mut o, mut i) = (String::new(), 0);
    while i < c.len() { if at.contains(&i) { o += to; i += f.len(); } else { o.push(c[i]); i += 1; } }
    (o, at.len())
}
/// SVG에서 꼬리표 바깥 글만
fn swap_svg(svg: &str, f: &[char], to: &str) -> (String, usize) {
    let (mut o, mut n, mut rest) = (String::new(), 0, svg);
    while let Some(i) = rest.find('<') {
        let t = rest[..i].replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        let (x, k) = swap(&t, f, to);
        o += &if k > 0 { esc(&x) } else { rest[..i].to_string() }; n += k;
        let e = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        o += &rest[i..e]; rest = &rest[e..];
    }
    (o + rest, n)
}
fn in_dat(d: &mut Value, f: &[char], to: &str) -> usize {
    let mut n = 0;
    let mut one = |v: &mut Value| if let Some(t) = v.as_str() { let (x, k) = swap(t, f, to); if k > 0 { *v = json!(x); n += k; } };
    if let Some(r) = d.get_mut("표").and_then(|t| t.as_array_mut()) { for r in r { if let Some(c) = r.as_array_mut() { for c in c { one(c); } } } }
    if let Some(p) = d.get_mut("칸").and_then(|t| t.as_array_mut()) { for p in p { for k in ["label", "text"] { if let Some(v) = p.get_mut(k) { one(v); } } } }
    if let Some(s) = d["svg"].as_str().map(|s| s.to_string()) { let (x, k) = swap_svg(&s, f, to); if k > 0 { d["svg"] = json!(x); n += k; } }
    n
}
fn head(p: usize) -> Vec<(&'static str, Element)> {
    let Some(h) = sheet_of(p).and_then(|s| s.query_selector(".hdA").ok().flatten()) else { return vec![] };
    [("글", ".ttl"), ("작은", ".hds"), ("부", ".hdl"), ("쪽", ".hdp")].iter().filter_map(|(f, s)| h.query_selector(s).ok().flatten().map(|e| (*f, e))).collect()
}
struct Hit { p: usize, k: String, n: usize, show: String, locked: bool }
/// to = None: 찾기만
fn run(a: &mut App, find: &str, to: Option<&str>, only: Option<&str>) -> Vec<Hit> {
    let f: Vec<char> = find.chars().collect();
    let mut out = vec![];
    if f.is_empty() { return out; }
    lazy::texts(a);
    let show = |t: &str| { let c: Vec<char> = t.replace('\n', " ").chars().collect(); let i = hits(&c, &f).first().copied().unwrap_or(0); let s = i.saturating_sub(18); let e = (s + LEN).min(c.len());
        let g = |x: &[char]| esc(&x.iter().collect::<String>()); let j = (i + f.len()).min(e);
        format!("{}{}<mark>{}</mark>{}{}", if s > 0 { "…" } else { "" }, g(&c[s..i]), g(&c[i..j]), g(&c[j..e]), if e < c.len() { "…" } else { "" }) };
    for p in 0..a.plan["쪽"].as_array().map(|x| x.len()).unwrap_or(0) {
        let hk = format!("h{}", p);
        for (fld, e) in head(p) {
            let t = e.text_content().unwrap_or_default();
            let (x, n) = swap(&t, &f, to.unwrap_or(""));
            if n == 0 { continue; }
            let locked = hub::lock_of(&a.s, "", p) != "자유";
            out.push(Hit { p, k: hk.clone(), n, show: show(&t), locked });
            if to.is_some() && !locked && only.map(|o| o == hk).unwrap_or(true) { let h = a.s.hd.entry(p.to_string()).or_insert(json!({})); if !h.is_object() { *h = json!({}); } h[fld] = json!(x); }
        }
        let mut ks: Vec<String> = a.page_keys(p).into_iter().filter(|k| a.live(k)).collect();
        ks.sort_by(|x, y| { let (r, q) = (v269::rect(a, x), v269::rect(a, y)); (r[1], r[0]).partial_cmp(&(q[1], q[0])).unwrap_or(std::cmp::Ordering::Equal) });
        for k in ks {
            // 칸 제목 (화면에 보이는 것만) — 제목은 「글만」 잠금에서도 바꾸지 않음
            if let Some(e) = blk(&k).and_then(|e| e.query_selector(":scope > .lab .lt").ok().flatten()) {
                let lb = v269::sty(a, &k)["lb"].as_str().map(|s| s.to_string()).unwrap_or_default();
                let t = e.text_content().unwrap_or_default();
                let (x, n) = swap(&t, &f, to.unwrap_or(""));
                if n > 0 && lb != "숨김" && lb != "자리만" {
                    let locked = hub::lock_of(&a.s, &k, p) != "자유";
                    let key = format!("lab:{}", k);
                    if to.is_some() && !locked && only.map(|o| o == key).unwrap_or(true) { a.s.lab.insert(k.clone(), x); }
                    out.push(Hit { p, k: key, n, show: show(&t), locked });
                }
            }
            let locked = !matches!(hub::lock_of(&a.s, &k, p), "자유" | "글만");
            let go = to.is_some() && !locked && only.map(|o| o == k).unwrap_or(true);
            let t = kan::text_of(a, &k);
            let n = hits(&t.chars().collect::<Vec<_>>(), &f).len();
            if n > 0 {
                out.push(Hit { p, k: k.clone(), n, show: show(&t), locked });
                if go {
                    let tx = blk(&k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten());
                    if let Some(tx) = &tx { fitx::begin_in(a, tx); }
                    rt::swap(a, &k, &t, &|c| hits(c, &f), f.len(), to.unwrap());
                    if let Some(tx) = &tx { let h = a.s.rt.get(&k).map(|r| rt::html(&rt::from_runs(r))).unwrap_or_else(|| esc(&a.s.txt[&k])); tx.set_inner_html(&h); fitx::end_in(a, &k, tx); }
                }
            }
            if let Some(d) = a.s.dat.get(&k) {
                let mut d = pool::full(d);
                let mut plain = String::new();
                if let Some(r) = d["표"].as_array() { for r in r { for c in r.as_array().into_iter().flatten() { let c = sv(c); if plain.is_empty() && !hits(&c.chars().collect::<Vec<_>>(), &f).is_empty() { plain = c; } } } }
                let n = in_dat(&mut d, &f, to.unwrap_or(""));
                if n > 0 {
                    if plain.is_empty() { plain = blk(&k).and_then(|b| qa_in(&b, "text, .ptx, .plt").into_iter().map(|t| t.text_content().unwrap_or_default()).find(|t| !hits(&t.chars().collect::<Vec<_>>(), &f).is_empty())).unwrap_or_else(|| find.into()); }
                    out.push(Hit { p, k: k.clone(), n, show: show(&plain), locked });
                    if go { pool::pack(&mut d); a.s.dat.insert(k.clone(), d); }
                }
            }
        }
    }
    out
}
fn val(id: &str) -> String { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default() }
pub fn list() {
    let f = val("#fdA");
    let hs = with(|a| { let v = run(a, &f, None, None); v.into_iter().map(|h| (sv(&a.plan["쪽"][h.p]["이름"]), h)).collect::<Vec<_>>() }).unwrap_or_default();
    let (mut h, mut last) = (String::new(), usize::MAX);
    for (nm, x) in hs.iter().take(400) {
        if last != x.p { last = x.p; h += &format!(r#"<div class="pch">{} <small>{}</small></div>"#, x.p + 1, esc(nm)); }
        h += &format!(r#"<div class="pcr" data-k="{}"><span class="pcn">{}{}</span>{}<button class="sm" data-fd="one"{}>{}</button></div>"#, esc(&x.k), x.show, if x.k.starts_with('h') { format!("<small>{}</small>", w::FD_HEAD) } else if x.k.starts_with("lab:") { "<small>칸 제목</small>".to_string() } else { String::new() }, if x.locked { format!("<em>{}</em>", w::FD_LOCK) } else { String::new() }, if x.locked { " disabled" } else { "" }, w::FD_ONE);
    }
    if let Some(l) = q("#fdDlg .pcl") { l.set_inner_html(&if f.is_empty() { String::new() } else if h.is_empty() { format!(r#"<div class="mut">{}</div>"#, w::FD_NONE) } else { h }); }
    if let Some(m) = q("#fdN") { m.set_text_content(Some(&if f.is_empty() { String::new() } else { format!("{}곳", hs.iter().map(|x| x.1.n).sum::<usize>()) })); }
}
fn apply(only: Option<String>) {
    let (f, t) = (val("#fdA"), val("#fdB"));
    if f.is_empty() { return; }
    let n = with(|a| {
        a.snap();
        let v = run(a, &f, Some(&t), only.as_deref());
        let n: usize = v.iter().filter(|h| !h.locked && only.as_ref().map(|o| *o == h.k).unwrap_or(true)).map(|h| h.n).sum();
        if n == 0 { a.undo.pop(); } else { a.render_all(); a.save(); }
        n
    }).unwrap_or(0);
    toast(&format!("{}곳을 바꿨습니다 (Ctrl+Z로 되돌리기)", n));
    list();
}
fn hide() { if let Some(d) = q("#fdDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } }
pub fn open() {
    let d = q("#fdDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("fdDlg"); doc().body().unwrap().append_child(&d).ok();
        d.set_inner_html(&format!(r#"<div class="bwin"><div class="bh"><b>{}</b><span class="mut" id="fdN"></span><span class="sp"></span><button class="bclose">×</button></div><div class="fdr"><input id="fdA" placeholder="{}"><input id="fdB" placeholder="{}"><button class="sm" id="fdGo">{}</button></div><div class="pcl"></div></div>"#, w::FD_TITLE, w::FD_A, w::FD_B, w::FD_ALL));
        listen::<web_sys::Event>(&d, "input", None, |e| if e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.id() == "fdA").unwrap_or(false) { list(); });
        listen::<KeyboardEvent>(&d, "keydown", None, |e| {
            e.stop_propagation();
            if e.key() == "Escape" { hide(); }
            // 찾을 말 칸에서 Enter = 첫 자리로 감
            if e.key() == "Enter" && !e.is_composing() && closest(&e.target(), "#fdA").is_some() { if let Some(r) = q("#fdDlg .pcr .pcn") { he(&r).click(); } }
        });
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
            if closest(&t, "#fdGo").is_some() { apply(None); return; }
            let Some(r) = closest(&t, ".pcr[data-k]") else { return };
            let k = data(&r, "k");
            if closest(&t, "[data-fd]").is_some() { apply(Some(k)); return; }
            hide();
            if let Some(p) = k.strip_prefix('h').and_then(|p| p.parse::<usize>().ok()) { if let Some(s) = sheet_of(p) { pics::go_to(&s); } } else { let k = k.strip_prefix("lab:").map(|x| x.to_string()).unwrap_or(k); if let Some(b) = blk(&k) { pics::go_to(&b); } multi::set_many(vec![k]); }
        });
        d
    });
    cls(&d, "on", true);
    if let Some(i) = q("#fdA") { let _ = he(&i).focus(); if let Ok(i) = i.dyn_into::<HtmlInputElement>() { i.select(); } }
    list();
}
pub fn wire() {
    if super::vq::print_win() { return; }
    if let Some(c) = q("#bLead") {
        let b = create("button", ""); b.set_id("bFind"); b.set_attribute("type", "button").ok(); b.set_text_content(Some(w::FD_TITLE));
        if let Some(p) = c.parent_node() { p.insert_before(&b, Some(&c)).ok(); }
        listen::<MouseEvent>(&b, "click", None, |_| open());
    }
}
