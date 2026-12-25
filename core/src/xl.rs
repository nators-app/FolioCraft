//! v2.6.13 엑셀에서 복사한 표 → 편집 도구의 표 (작가 결정 12-21 「A로 가자」 · 승인 m261221-657c)
//! - 글 · 합친 칸은 늘 넣고, 꾸밈(칸 바탕 · 글씨 색 · 굵기 · 정렬)은 엑셀 값(#hex) 그대로
//! - AI가 「표.다듬기」 · 「표.색맞추기」 하면 그 묶음 색 프리셋 가까운 번호로 (pal::snap_rule)
//! - 화면은 클립보드의 HTML 표를 읽어 칸(XCell) 목록과 <style> 글을 넘기고, 여기서는 그 둘로만 계산 (WASM · 바탕 프로그램 공용)
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default)]
pub struct XCell { pub text: String, pub cs: usize, pub rs: usize, pub class: String, pub style: String }

#[derive(Clone, Debug, Default)]
pub struct Built { pub grid: Vec<Vec<String>>, pub merges: Vec<[usize; 4]>, pub looks: Map<String, Value> }

/// `a:b; c:d` → [(a, b)] (소문자 이름)
pub fn decls(s: &str) -> Vec<(String, String)> {
    s.split(';').filter_map(|d| { let (k, v) = d.split_once(':')?; let k = k.trim().to_lowercase(); let v = v.trim().trim_end_matches("!important").trim().to_string(); if k.is_empty() || v.is_empty() { None } else { Some((k, v)) } }).collect()
}
/// <style> 글 → 반 이름(.xl65) → 선언 글
pub fn class_map(css: &str) -> Vec<(String, String)> {
    let css = strip_comments(css);
    let mut out = vec![];
    let mut rest = css.as_str();
    while let Some(o) = rest.find('{') {
        let sel = rest[..o].trim().to_string();
        let Some(cl) = rest[o..].find('}') else { break };
        let body = rest[o + 1..o + cl].to_string();
        rest = &rest[o + cl + 1..];
        for s in sel.split(',') {
            let s = s.trim();
            // .xl65 · td.xl65 (엑셀) — 반 이름 하나짜리 고르기만
            if let Some(i) = s.find('.') { let name = &s[i + 1..]; if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') { out.push((name.to_string(), body.clone())); } }
        }
    }
    out
}
fn strip_comments(s: &str) -> String {
    let s = s.replace("<!--", "").replace("-->", "");
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(i) = rest.find("/*") { out += &rest[..i]; match rest[i..].find("*/") { Some(j) => rest = &rest[i + j + 2..], None => { rest = ""; } } }
    out + rest
}
const NAMED: [(&str, &str); 18] = [("white", "#FFFFFF"), ("black", "#000000"), ("red", "#FF0000"), ("yellow", "#FFFF00"), ("blue", "#0000FF"), ("green", "#008000"), ("gray", "#808080"), ("grey", "#808080"), ("silver", "#C0C0C0"), ("navy", "#000080"), ("maroon", "#800000"), ("purple", "#800080"), ("teal", "#008080"), ("olive", "#808000"), ("lime", "#00FF00"), ("aqua", "#00FFFF"), ("fuchsia", "#FF00FF"), ("orange", "#FFA500")];
/// 색 글 → #RRGGBB (windowtext · auto · none · transparent 는 없음)
pub fn color_of(v: &str) -> Option<String> {
    let v = v.trim().to_lowercase();
    let first = v.split_whitespace().next().unwrap_or("");
    if let Some(h) = first.strip_prefix('#') {
        let h: String = h.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        return match h.len() { 6 => Some(format!("#{}", h.to_uppercase())), 3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_uppercase())), _ => None };
    }
    if v.starts_with("rgb") {
        let i = v.find('(')?; let j = v.find(')')?;
        let n: Vec<f64> = v[i + 1..j].split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
        if n.len() >= 4 && n[3] == 0.0 { return None; }
        if n.len() >= 3 { return Some(format!("#{:02X}{:02X}{:02X}", n[0].clamp(0.0, 255.0) as u8, n[1].clamp(0.0, 255.0) as u8, n[2].clamp(0.0, 255.0) as u8)); }
        return None;
    }
    NAMED.iter().find(|(n, _)| *n == first).map(|(_, h)| h.to_string())
}
/// 한 칸의 꾸밈: 반 선언 → 그 위에 칸 안 style
fn look_of(cell: &XCell, classes: &[(String, String)]) -> Map<String, Value> {
    let mut ds = vec![];
    for c in cell.class.split_whitespace() { for (n, body) in classes { if n == c { ds.extend(decls(body)); } } }
    ds.extend(decls(&cell.style));
    let mut m = Map::new();
    for (k, v) in ds {
        match k.as_str() {
            "background" | "background-color" => { match color_of(&v) { Some(c) if c != "#FFFFFF" => { m.insert("bg".into(), json!(c)); } _ => { m.remove("bg"); } } }
            "color" => { match color_of(&v) { Some(c) if c != "#000000" => { m.insert("fg".into(), json!(c)); } _ => { m.remove("fg"); } } }
            "font-weight" => { let b = v == "bold" || v == "bolder" || v.parse::<u32>().map(|n| n >= 600).unwrap_or(false); if b { m.insert("b".into(), json!(true)); } else { m.remove("b"); } }
            "text-align" => { match v.as_str() { "center" | "centeracrossselection" => { m.insert("al".into(), json!("가운데")); } "right" => { m.insert("al".into(), json!("오른쪽")); } "left" => { m.insert("al".into(), json!("왼쪽")); } _ => {} } }
            _ => {}
        }
    }
    m
}
/// 줄마다의 칸(합친 칸 포함) → 네모 표 · 합침 · 꾸밈
pub fn build(rows: &[Vec<XCell>], style_text: &str) -> Built {
    let classes = class_map(style_text);
    let mut grid: Vec<Vec<Option<String>>> = vec![];
    let mut merges = vec![];
    let mut looks = Map::new();
    for (r, row) in rows.iter().enumerate() {
        while grid.len() <= r { grid.push(vec![]); }
        let mut c = 0;
        for cell in row {
            while grid[r].get(c).map(|x| x.is_some()).unwrap_or(false) { c += 1; }
            let (cs, rs) = (cell.cs.clamp(1, 200), cell.rs.clamp(1, 500));
            for dr in 0..rs {
                let rr = r + dr;
                while grid.len() <= rr { grid.push(vec![]); }
                for dc in 0..cs {
                    let cc = c + dc;
                    while grid[rr].len() <= cc { grid[rr].push(None); }
                    grid[rr][cc] = Some(if dr == 0 && dc == 0 { clean(&cell.text) } else { String::new() });
                }
            }
            if cs > 1 || rs > 1 { merges.push([r, c, rs, cs]); }
            let lk = look_of(cell, &classes);
            if !lk.is_empty() { looks.insert(crate::pal::cell_key(r, c), Value::Object(lk)); }
            c += cs;
        }
    }
    let w = grid.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut g: Vec<Vec<String>> = grid.into_iter().map(|r| { let mut v: Vec<String> = r.into_iter().map(|x| x.unwrap_or_default()).collect(); v.resize(w, String::new()); v }).collect();
    // 끝의 빈 줄은 뺌
    while g.last().map(|r| r.iter().all(|c| c.is_empty())).unwrap_or(false) && g.len() > 1 { g.pop(); }
    Built { grid: g, merges, looks }
}
fn clean(s: &str) -> String {
    let s = s.replace('\u{a0}', " ").replace("\r\n", "\n").replace('\r', "\n");
    s.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n").trim().to_string()
}
/// 자료에 넣기 — fresh: 새 표 칸 · 아니면 at(줄, 열)부터 덮어 채움(표가 모자라면 늘림)
pub fn put(d: &mut Value, b: &Built, at: (usize, usize), fresh: bool) {
    if fresh || !d.is_object() || !d["표"].is_array() {
        let old = d.get("표꼴").cloned().unwrap_or(Value::Null); // v2.6.20 (03-01) 정해 둔 너비 · 높이는 남김
        *d = json!({"종류": "표", "표": b.grid, "머리줄": false, "원래": "엑셀 붙여넣기"});
        crate::pal::keep_shape(d, old, b.grid.len(), b.grid.first().map(|r| r.len()).unwrap_or(0));
        if !b.merges.is_empty() { d["합침"] = json!(b.merges); }
        if !b.looks.is_empty() { d["셀꾸밈"] = Value::Object(b.looks.clone()); }
        return;
    }
    let mut g: Vec<Vec<String>> = d["표"].as_array().map(|rs| rs.iter().map(|r| r.as_array().map(|c| c.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()).collect()).unwrap_or_default();
    let h = b.grid.len(); let w = b.grid.first().map(|r| r.len()).unwrap_or(0);
    let need_w = (at.1 + w).max(g.iter().map(|r| r.len()).max().unwrap_or(0));
    while g.len() < at.0 + h { g.push(vec![]); }
    for r in g.iter_mut() { r.resize(need_w, String::new()); }
    for (r, row) in b.grid.iter().enumerate() { for (c, v) in row.iter().enumerate() { g[at.0 + r][at.1 + c] = v.clone(); } }
    crate::pal::grow_shape(d, g.len(), need_w);
    d["표"] = json!(g);
    // 덮은 자리의 옛 합침 · 꾸밈은 치우고 새 것을 옮겨 넣음
    let inside = |r: usize, c: usize| r >= at.0 && r < at.0 + h && c >= at.1 && c < at.1 + w;
    let mut ms: Vec<[usize; 4]> = merges_of(d).into_iter().filter(|m| { let (r1, c1) = (m[0] + m[2] - 1, m[1] + m[3] - 1); r1 < at.0 || m[0] >= at.0 + h || c1 < at.1 || m[1] >= at.1 + w }).collect();
    ms.extend(b.merges.iter().map(|m| [m[0] + at.0, m[1] + at.1, m[2], m[3]]));
    if ms.is_empty() { d.as_object_mut().map(|o| o.shift_remove("합침")); } else { d["합침"] = json!(ms); }
    let mut lk: Map<String, Value> = d["셀꾸밈"].as_object().cloned().unwrap_or_default();
    lk.retain(|k, _| { let p: Vec<usize> = k.split(',').filter_map(|x| x.trim().parse().ok()).collect(); p.len() != 2 || !inside(p[0], p[1]) });
    for (k, v) in &b.looks { let p: Vec<usize> = k.split(',').filter_map(|x| x.trim().parse().ok()).collect(); if p.len() == 2 { lk.insert(crate::pal::cell_key(p[0] + at.0, p[1] + at.1), v.clone()); } }
    if lk.is_empty() { d.as_object_mut().map(|o| o.shift_remove("셀꾸밈")); } else { d["셀꾸밈"] = Value::Object(lk); }
}
/// 자료의 합침 목록 [[줄, 열, 줄 수, 열 수]]
pub fn merges_of(d: &Value) -> Vec<[usize; 4]> {
    d["합침"].as_array().map(|a| a.iter().filter_map(|m| { let v: Vec<usize> = m.as_array()?.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect(); if v.len() == 4 && v[2] >= 1 && v[3] >= 1 { Some([v[0], v[1], v[2], v[3]]) } else { None } }).collect()).unwrap_or_default()
}
/// 줄 · 열을 넣거나 뺄 때 합침도 함께 (pal::shift_cells 가 부름)
pub fn shift_merges(d: &mut Value, row: bool, at: usize, delta: i32) {
    let ms = merges_of(d);
    if ms.is_empty() { return; }
    let (pi, si) = if row { (0, 2) } else { (1, 3) };
    let out: Vec<[usize; 4]> = ms.into_iter().filter_map(|mut m| {
        let (p, s) = (m[pi], m[si]);
        if delta > 0 { if at <= p { m[pi] = p + 1; } else if at < p + s { m[si] = s + 1; } }
        else if at < p { m[pi] = p - 1; } else if at < p + s { if s <= 1 { return None; } m[si] = s - 1; }
        if m[2] == 1 && m[3] == 1 { None } else { Some(m) }
    }).collect();
    if out.is_empty() { d.as_object_mut().map(|o| o.shift_remove("합침")); } else { d["합침"] = json!(out); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn xc(t: &str, cs: usize, rs: usize, class: &str, style: &str) -> XCell { XCell { text: t.into(), cs, rs, class: class.into(), style: style.into() } }
    #[test]
    fn excel_table() {
        let css = "<!--table\n.xl65\n\t{mso-style-parent:style0;\n\tcolor:white;\n\tfont-weight:700;\n\ttext-align:center;\n\tbackground:#C00000;\n\tmso-pattern:black none;}\n.xl66 {background:yellow}\ntd {color:windowtext}\n-->";
        let rows = vec![
            vec![xc("구분", 1, 2, "xl65", ""), xc("면적", 2, 1, "xl65", "")],
            vec![xc("지상", 1, 1, "", ""), xc("지하", 1, 1, "xl66", "font-weight:700")],
            vec![xc("계", 1, 1, "", "background:#F2F2F2;text-align:right"), xc("1,234", 1, 1, "", ""), xc("56", 1, 1, "", "")],
            vec![xc("", 1, 1, "", "")],
        ];
        let b = build(&rows, css);
        assert_eq!(b.grid, vec![vec!["구분", "면적", ""], vec!["", "지상", "지하"], vec!["계", "1,234", "56"]]);
        assert_eq!(b.merges, vec![[0, 0, 2, 1], [0, 1, 1, 2]]);
        assert_eq!(b.looks["0,0"], json!({"fg": "#FFFFFF", "b": true, "al": "가운데", "bg": "#C00000"}));
        assert_eq!(b.looks["1,2"], json!({"bg": "#FFFF00", "b": true}));
        assert_eq!(b.looks["2,0"], json!({"bg": "#F2F2F2", "al": "오른쪽"}));
        assert!(b.looks.get("1,1").is_none());
        let mut d = Value::Null;
        put(&mut d, &b, (0, 0), true);
        assert_eq!(d["종류"], json!("표")); assert_eq!(d["머리줄"], json!(false));
        // 있는 표의 (1,1)부터 덮기
        let mut d2 = json!({"종류": "표", "표": [["a", "b"], ["c", "d"]], "셀꾸밈": {"1,1": {"bg": "#000000"}, "0,0": {"b": true}}, "합침": [[0, 0, 1, 2]]});
        put(&mut d2, &b, (1, 1), false);
        assert_eq!(d2["표"].as_array().unwrap().len(), 4);
        assert_eq!(d2["표"][1][1], json!("구분"));
        assert_eq!(d2["셀꾸밈"]["0,0"], json!({"b": true}));
        assert_eq!(d2["셀꾸밈"]["1,1"]["bg"], json!("#C00000"));
        assert_eq!(merges_of(&d2), vec![[0, 0, 1, 2], [1, 1, 2, 1], [1, 2, 1, 2]]);
        shift_merges(&mut d2, true, 2, 1);
        assert_eq!(merges_of(&d2), vec![[0, 0, 1, 2], [1, 1, 3, 1], [1, 2, 1, 2]]);
        shift_merges(&mut d2, false, 0, -1);
        assert_eq!(merges_of(&d2), vec![[1, 0, 3, 1], [1, 1, 1, 2]]);
    }
    #[test]
    fn colors() {
        assert_eq!(color_of("#fc0"), Some("#FFCC00".into()));
        assert_eq!(color_of("rgb(255, 192, 0)"), Some("#FFC000".into()));
        assert_eq!(color_of("windowtext"), None);
        assert_eq!(color_of("#00B050 none"), Some("#00B050".into()));
    }
}
