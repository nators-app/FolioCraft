//! v2.6.17 명령어 창에서 md로 글 쓰기 — 고른 글 칸에 한 줄씩 붙임
//! 작가 12-24: 「칸을 클릭하고 글을 쓸때 이 작업표시줄에서 작성하면 md 문서 같은 형식이 입력되게끔 할 수 있었으면함」
//! 적은 표시(#, **, -)는 남기지 않고 서식 있는 글(편집.rt 조각)로 바꿔 넣음 — 문서 형식은 그대로
use super::*;
use super::cwords as c;

thread_local! { static TBL: RefCell<Vec<Vec<String>>> = const { RefCell::new(Vec::new()) }; }

fn run(t: &str, base: &Map<String, Value>) -> Value { let mut o = base.clone(); o.insert("t".into(), json!(t)); Value::Object(o) }
/// 한 줄 안의 **굵게** · *기울임* · __밑줄__ → 조각들
pub fn inline(s: &str, base: &Map<String, Value>) -> Vec<Value> {
    let ch: Vec<char> = s.chars().collect();
    let (mut out, mut buf, mut i) = (vec![], String::new(), 0);
    let find = |from: usize, m: &str| { let mc: Vec<char> = m.chars().collect(); (from..ch.len().saturating_sub(mc.len() - 1)).find(|&j| ch[j..j + mc.len()] == mc[..]) };
    while i < ch.len() {
        if ch[i] == '\\' && i + 1 < ch.len() && "*_\\#`".contains(ch[i + 1]) { buf.push(ch[i + 1]); i += 2; continue; }
        let hit = [("**", "b"), ("__", "u"), ("*", "i")].iter().find_map(|(m, k)| {
            let n = m.len();
            if i + n > ch.len() || ch[i..i + n].iter().collect::<String>() != **m { return None; }
            let e = find(i + n, m).filter(|e| *e > i + n && !ch[i + n].is_whitespace())?;
            Some((n, e, *k))
        });
        if let Some((n, e, k)) = hit {
            if !buf.is_empty() { out.push(run(&std::mem::take(&mut buf), base)); }
            let mut b = base.clone(); b.insert(k.into(), json!(true));
            out.extend(inline(&ch[i + n..e].iter().collect::<String>(), &b));
            i = e + n; continue;
        }
        buf.push(ch[i]); i += 1;
    }
    if !buf.is_empty() { out.push(run(&buf, base)); }
    out
}
/// 한 줄 → 조각들 (pt = 칸 글자 크기)
pub fn parse(line: &str, pt: f64) -> Vec<Value> {
    let half = |v: f64| (v * 2.0).round() / 2.0;
    let mut b = Map::new();
    let t = line.trim_end();
    for (m, f) in [("### ", 1.15), ("## ", 1.35), ("# ", 1.8)] {
        if let Some(r) = t.strip_prefix(m) { b.insert("b".into(), json!(true)); b.insert("pt".into(), json!(half(pt * f))); return inline(r.trim_start(), &b); }
    }
    if t.len() >= 3 && t.chars().all(|x| x == '-') { b.insert("c".into(), json!("#C9D0D2")); return vec![run(&"─".repeat(24), &b)]; }
    if let Some(r) = t.strip_prefix("- ").or(t.strip_prefix("* ")) { let mut v = vec![run("• ", &b)]; v.extend(inline(r, &b)); return v; }
    if let Some(r) = t.strip_prefix("> ") { b.insert("c".into(), json!("#6B777B")); return inline(r, &b); }
    inline(t, &b)
}
fn cells(line: &str) -> Vec<String> { line.trim().trim_matches('|').split('|').map(|x| x.trim().to_string()).collect() }
fn is_rule(v: &[String]) -> bool { v.iter().all(|x| !x.is_empty() && x.chars().all(|c| c == '-' || c == ':')) }

/// md로 쓸 칸: 고른 글 칸 하나
pub fn target(a: &App) -> Option<String> {
    let t = multi::targets(a);
    if t.len() != 1 { return None; }
    let k = t[0].clone();
    if a.img_of(&k).is_some() || a.s.dat.get(&k).map(|d| !note::is_lead(d)).unwrap_or(false) { return None; }
    Some(k)
}
/// 이 줄은 명령이 아니라 md로 쓴 글인가
pub fn looks(line: &str) -> bool { let t = line.trim_start(); ["# ", "## ", "### ", "- ", "* ", "> ", "|", "**", "!["].iter().any(|p| t.starts_with(p)) || t.split_once(". ").map(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).unwrap_or(false) }
pub fn line(t: &str) {
    if t.trim_start().starts_with('|') { let v = cells(t); if !is_rule(&v) { TBL.with(|x| x.borrow_mut().push(v)); } return; }
    end();
    with(|a| {
        let Some(k) = target(a) else { toast(c::NO_TEXT); return };
        let lv = hub::lock_of(&a.s, &k, a.page_of(&k));
        if lv != "자유" && lv != "글만" { toast(c::LOCKED); return; }
        if let Some(n) = t.trim().strip_prefix("![").map(|r| r.split(']').next().unwrap_or("").trim().to_string()) { picture(a, &k, &n); return; }
        let now = kan::text_of(a, &k);
        let mut rs: Vec<Value> = a.s.rt.get(&k).filter(|r| rt::plain(&rt::from_runs(r)) == now.trim_end_matches('\n')).and_then(|r| r.as_array().cloned()).unwrap_or_else(|| if now.is_empty() { vec![] } else { vec![json!({"t": now})] });
        a.snap();
        if !rs.is_empty() { rs.push(json!({"t": "\n"})); }
        let pt = style::effective(a, &k)["fs"].as_f64().or_else(|| blk(&k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).and_then(|t| data(&t, "fs0").trim_end_matches("pt").parse().ok())).unwrap_or(7.5);
        rs.extend(parse(t, pt));
        let v = Value::Array(rs);
        let s = rt::plain(&rt::from_runs(&v));
        a.s.txt.insert(k.clone(), s); a.s.rt.insert(k.clone(), v);
        if let Some(e) = blk(&k) { cls(&e, "edited", true); }
        a.render_all(); a.save(); kan::draw_prop(a);
    });
}
/// 모아 둔 표 줄이 있으면 글 칸 바로 아래에 표 칸으로
pub fn end() {
    let rows = TBL.with(|x| std::mem::take(&mut *x.borrow_mut()));
    if rows.is_empty() { return; }
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let rows: Vec<Vec<String>> = rows.into_iter().map(|mut r| { r.resize(n, String::new()); r }).collect();
    with(|a| {
        let Some(k) = target(a) else { return };
        let m = v269::seen(a, &k);
        a.snap();
        let h = rows.len() as f64 * 5.0;
        below(a, &k, [m[0], m[1] + m[3] + 1.0, m[2], h], "txt", c::TBL_NAME, Some(json!({"종류": "표", "표": rows})), None);
        toast(c::MD_TABLE);
    });
}
fn below(a: &mut App, k: &str, m: [f64; 4], kind: &str, name: &str, dat: Option<Value>, img: Option<String>) {
    let p = a.page_of(k);
    let g = v269::snap(a, m);
    let nk = a.new_block(p, kind, name, g);
    a.s.mm.insert(nk.clone(), m.map(|v| (v * 100.0).round() / 100.0));
    let z = a.top_z(p, &nk) + 1;
    let mut st = json!({"lb": "숨김", "bd": "없음", "z": z});
    if kind != "img" { setfont::start(&mut st); }
    a.s.sty.insert(nk.clone(), st);
    if let Some(d) = dat { a.s.dat.insert(nk.clone(), d); }
    if let Some(i) = img { a.s.img.insert(nk.clone(), Some(i)); }
    a.render_all(); a.save();
}
fn picture(a: &mut App, k: &str, name: &str) {
    let hit = a.imgs.iter().find(|(_, i)| !name.is_empty() && (i.label.contains(name) || i.name.contains(name) || i.file.contains(name))).map(|(id, i)| (id.clone(), i.h / i.w));
    let Some((id, r)) = hit else { toast(c::MD_NOPIC); return };
    let m = v269::seen(a, k);
    a.snap();
    below(a, k, [m[0], m[1] + m[3] + 1.0, m[2], (m[2] * r).max(5.0)], "img", c::IMG_NAME, None, Some(id));
}

#[cfg(test)]
mod t { use super::*;
    fn s(v: &[Value]) -> String { v.iter().map(|r| format!("{}{}{}{}[{}]", if r["b"] == true { "b" } else { "" }, if r["i"] == true { "i" } else { "" }, if r["u"] == true { "u" } else { "" }, r["pt"].as_f64().map(|p| p.to_string()).unwrap_or_default(), sv(&r["t"]))).collect() }
    #[test] fn marks() {
        assert_eq!(s(&parse("# 큰 **제목**", 10.0)), "b18[큰 ]b18[제목]");
        assert_eq!(s(&parse("- 가 *나* __다__", 9.0)), "[• ][가 ]i[나][ ]u[다]");
        assert_eq!(s(&parse("2 * 3 * 4", 9.0)), "[2 * 3 * 4]");
        assert_eq!(s(&parse("**안 닫힘", 9.0)), "[**안 닫힘]");
        assert_eq!(s(&parse("**가*나*다**", 9.0)), "b[가]bi[나]b[다]");
    }
    #[test] fn tables() { assert_eq!(cells("| a | b |"), ["a", "b"]); assert!(is_rule(&cells("|---|:-:|"))); assert!(!is_rule(&cells("|a|-|"))); }
    #[test] fn md_or_cmd() { assert!(looks("# 제목") && looks("1. 가") && looks("|a|b|")); assert!(!looks("CO") && !looks("-") && !looks("20,0") && !looks("#FF0000")); }
}
