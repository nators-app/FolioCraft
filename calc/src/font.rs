//! 글 폭 재기 — 프로그램에 든 Pretendard(가변 굵기)와 이 PC의 글꼴. 화면(브라우저)과 같은 글자 잇기 규칙(HarfBuzz)을 씀.
use crate::*;
use harfrust::{Buffer, Font, ShapeOptions, ShaperFont};
use resvg::usvg::{self, fontdb};
use std::sync::{Arc, OnceLock};

/// 압축된 Pretendard (PAS 화면에 넣는 것과 같은 파일)를 한 번만 풀어 둠
static WOFF: OnceLock<&'static [u8]> = OnceLock::new();
pub fn set_pretendard(woff2: &'static [u8]) { let _ = WOFF.set(woff2); }
fn pretendard() -> Option<Arc<Vec<u8>>> {
    static T: OnceLock<Option<Arc<Vec<u8>>>> = OnceLock::new();
    T.get_or_init(|| WOFF.get().and_then(|w| wuff::decompress_woff2(w).ok()).map(|v| Arc::new(v.to_vec()))).clone()
}
/// 글꼴 창고: Pretendard 먼저, 이 PC 글꼴 다음 (처음 쓸 때 한 번 읽음)
pub fn db() -> Arc<fontdb::Database> {
    static D: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    D.get_or_init(|| {
        let mut d = fontdb::Database::new();
        if let Some(p) = pretendard() { d.load_font_source(fontdb::Source::Binary(p)); }
        d.load_system_fonts();
        let f = d.faces().next().map(|f| f.families[0].0.clone()).unwrap_or_else(|| "Pretendard".into());
        d.set_sans_serif_family(&f); d.set_serif_family(&f); d.set_monospace_family(&f);
        Arc::new(d)
    }).clone()
}
/// 글꼴 이름 목록("Pretendard, sans-serif") → 글꼴. 두 번째 값 = 말한 글꼴이 이 PC에 있는가
fn pick(names: &str, weight: u16) -> R<(Font, bool, String)> {
    let d = db();
    let want: Vec<String> = names.split(',').map(|x| x.trim().trim_matches(['"', '\'']).to_string()).filter(|x| !x.is_empty()).collect();
    let q = |n: &str| d.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], weight: fontdb::Weight(weight), ..Default::default() });
    let hit = want.iter().find_map(|n| q(n).or_else(|| if n == "Pretendard" { q("Pretendard Variable") } else { None }).map(|id| (id, n.clone())));
    let (id, name, ok) = match hit { Some((id, n)) => (id, n, true), None => (d.faces().next().ok_or("쓸 글꼴이 없습니다")?.id, "Pretendard".into(), false) };
    let f = d.with_face_data(id, |b, i| Font::new(b.to_vec(), i)).flatten().ok_or("글꼴을 읽지 못했습니다")?;
    let f = f.instance_builder().variations([("wght", weight as f32)]).build();
    Ok((f, ok, name))
}
/// 글자(묶음)마다의 폭 — em 단위 [(글 안 자리, 폭)] 과 글꼴에 없는 글자
fn advances(f: &Font, t: &str) -> (Vec<(usize, f64)>, Vec<char>) {
    let sh = ShaperFont::new(f);
    let mut b = Buffer::new();
    b.push_str(t); b.guess_segment_properties();
    if harfrust::shape(&sh, &mut b, ShapeOptions::new()).is_err() { return (vec![], vec![]); }
    let em = f.units_per_em() as f64;
    let mut v: Vec<(usize, f64)> = vec![]; let mut miss = vec![];
    for (g, p) in b.glyph_infos().iter().zip(b.glyph_positions()) {
        let at = g.cluster as usize;
        if g.glyph_id == 0 { if let Some(c) = t[at..].chars().next() { if !miss.contains(&c) { miss.push(c); } } }
        match v.last_mut() { Some(l) if l.0 == at => l.1 += p.x_advance as f64 / em, _ => v.push((at, p.x_advance as f64 / em)) }
    }
    v.sort_by_key(|x| x.0);
    (v, miss)
}
fn hang(c: char) -> bool { matches!(c, '.' | ',' | '!' | '?' | ':' | ';' | ')' | ']' | '}' | '%' | '」' | '』' | '〉' | '》' | '】' | '”' | '’' | '。' | '、' | '·' | '~') }
fn open(c: char) -> bool { matches!(c, '(' | '[' | '{' | '「' | '『' | '〈' | '《' | '【' | '“' | '‘') }
fn cjk(c: char) -> bool { let u = c as u32; (0x1100..0x1200).contains(&u) || (0x2E80..0xA000).contains(&u) || (0xAC00..0xD7B0).contains(&u) || (0xF900..0xFB00).contains(&u) || (0xFF00..0xFFF0).contains(&u) }
/// 한 문단을 너비(em)에 맞춰 줄로. word = 낱말 단위(keep-all), 아니면 한글 글자 사이도 끊음
fn wrap(t: &str, adv: &[(usize, f64)], w: f64, word: bool) -> Vec<(String, f64)> {
    let ch: Vec<char> = adv.iter().map(|(i, _)| t[*i..].chars().next().unwrap_or(' ')).collect();
    let end = |i: usize| adv.get(i).map(|x| x.0).unwrap_or(t.len());
    let sum = |a: usize, b: usize| adv[a..b].iter().map(|x| x.1).sum::<f64>();
    // i 앞에서 끊어도 되는가
    let brk = |i: usize| -> bool {
        let (p, c) = (ch[i - 1], ch[i]);
        if p == ' ' { return c != ' '; }
        if hang(c) || open(p) || c == ' ' { return false; }
        if p == '-' && c.is_alphabetic() { return true; }
        !word && (cjk(p) || cjk(c))
    };
    let (mut out, mut a, n) = (vec![], 0, adv.len());
    while a < n {
        let (mut last, mut acc, mut i) = (None, 0.0, a);
        while i < n {
            if i > a && brk(i) { last = Some(i); }
            // 줄 끝 빈칸은 폭에 넣지 않음
            if ch[i] != ' ' && acc + adv[i].1 > w + 1e-6 { break; }
            acc += adv[i].1; i += 1;
        }
        let mut b = if i >= n { n } else { last.unwrap_or(i.max(a + 1)) }; // 끊을 곳이 없으면 글자에서 (overflow-wrap:anywhere)
        if b <= a { b = a + 1; }
        let mut e = b; while e > a + 1 && ch[e - 1] == ' ' { e -= 1; }
        out.push((t[adv[a].0..end(e)].to_string(), sum(a, e)));
        a = b;
    }
    if out.is_empty() { out.push((String::new(), 0.0)); }
    out
}
pub fn measure(a: &Value) -> R<Value> {
    let l = a["글들"].as_array().ok_or("「글들」 목록이 필요합니다")?;
    if l.len() > 500 { return Err("한 번에 500개까지".into()); }
    let mut fonts: Vec<((String, u16), (Font, bool, String))> = vec![];
    let mut out = vec![];
    for x in l {
        let t = text(x, "글")?;
        if t.len() > 100_000 { return Err("글이 너무 깁니다".into()); }
        let size = x["mm"].as_f64().or(x["pt"].as_f64().map(|p| p * PT)).unwrap_or(9.0 * PT);
        if !(size > 0.0 && size < 10_000.0) { return Err("글자 크기가 이상합니다".into()); }
        let wt = x["굵기"].as_f64().unwrap_or(400.0).clamp(1.0, 1000.0) as u16;
        let key = (x["글꼴"].as_str().unwrap_or("Pretendard").to_string(), wt);
        if !fonts.iter().any(|f| f.0 == key) { fonts.push((key.clone(), pick(&key.0, wt)?)); }
        let (f, known, used) = &fonts.iter().find(|f| f.0 == key).unwrap().1;
        let ls = x["자간"].as_f64().unwrap_or(0.0) / 100.0;
        let lh = x["줄간격"].as_f64().unwrap_or(138.0) / 100.0;
        let (mut lines, mut miss) = (vec![], vec![]);
        for para in t.split('\n') {
            let (mut adv, m) = advances(f, para);
            for c in m { if !miss.contains(&c) { miss.push(c); } }
            for p in adv.iter_mut() { p.1 += ls; }
            match x["너비"].as_f64() {
                Some(w) if x["맞춤"].as_bool() != Some(true) => { if w <= 0.0 { return Err("「너비」는 0보다 커야 합니다".into()); } lines.extend(wrap(para, &adv, w / size, x["줄바꿈"].as_str() != Some("글자"))) }
                _ => lines.push((para.to_string(), adv.iter().map(|p| p.1).sum())),
            }
        }
        let w = lines.iter().map(|l| l.1).fold(0.0, f64::max) * size;
        let m = f.metrics().hhea_line.clone();
        let em = f.units_per_em() as f64;
        let mut o = json!({"너비": r3(w), "높이": r3(lines.len() as f64 * size * lh), "줄수": lines.len(), "pt": r3(size / PT), "mm": r3(size),
            "위로": r3(m.as_ref().map(|m| m.ascender.to_f64()).unwrap_or(0.0) / em * size), "아래로": r3(-m.as_ref().map(|m| m.descender.to_f64()).unwrap_or(0.0) / em * size)});
        if lines.len() > 1 || x["너비"].is_number() { o["줄"] = lines.iter().map(|(t, w)| json!({"글": t, "너비": r3(w * size)})).collect(); }
        if let (Some(tw), Some(true)) = (x["너비"].as_f64(), x["맞춤"].as_bool()) { if w > 0.0 { o["맞춤pt"] = json!((size * tw / w / PT * 100.0).floor() / 100.0); } }
        if !known { o["알림"] = json!(format!("글꼴 「{}」이(가) 이 PC에 없어 {}로 쟀습니다", key.0, used)); }
        if !miss.is_empty() { o["없는글자"] = json!(miss.iter().collect::<String>()); }
        out.push(o);
    }
    Ok(json!({"글들": out}))
}
/// SVG 그리기용 (usvg) — 같은 창고
pub fn resolver() -> &'static usvg::FontdbResolver {
    static R: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    R.get_or_init(|| usvg::FontdbResolver::new(db))
}
