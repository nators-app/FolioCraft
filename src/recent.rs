//! 시작 화면의 최근 문서: 저장 폴더의 문서를 이름마다 하나씩(가장 새 저장본), 용지 크기 · 페이지 수 · 첫 페이지의 칸 자리와 함께.
//! 읽기만 함. 큰 파일은 이름과 시각만
use pas_core::util::{fv, Grid};
use serde_json::{json, Value};
use std::{fs, path::Path, time::UNIX_EPOCH};

const MOST: usize = 12;
const BIG: u64 = 48 << 20;

/// 저장할 때 붙는 시각을 뗀 이름 (「가_20261226-0512」 → 「가」)
fn base(stem: &str) -> &str {
    let mut s = stem;
    while let Some((a, b)) = s.rsplit_once('_') {
        let d = b.as_bytes();
        let time = d.len() >= 13 && d.len() <= 15 && d[8] == b'-' && d.iter().enumerate().all(|(i, c)| i == 8 || c.is_ascii_digit());
        if a.is_empty() || !time { break; }
        s = a;
    }
    s
}
/// 첫 페이지의 칸 자리 [왼, 위, 너비, 높이] (mm)
fn boxes(plan: &Value) -> Vec<[f64; 4]> {
    let g = Grid::new(&plan["판"]);
    plan["쪽"][0]["블록"].as_array().into_iter().flatten().take(60).map(|b| match b["mm"].as_array().filter(|m| m.len() == 4) {
        Some(m) => [fv(&m[0]), fv(&m[1]), fv(&m[2]), fv(&m[3])],
        None => { let i = |k: &str| fv(&b[k]) as i64; [g.x(i("c")), g.y(i("r")), g.ww(i("n").max(1)), g.hh(i("m").max(1))] }
    }).map(|m| m.map(|x| (x * 10.0).round() / 10.0)).collect()
}
/// 파일 앞머리만 읽어: (새로 만든 문서인가, 어느 문서에서 저장했나). 200MB 문서도 앞 4KB만
fn head(p: &Path) -> (bool, String) {
    use std::io::Read;
    let mut b = vec![];
    if fs::File::open(p).and_then(|f| f.take(4096).read_to_end(&mut b)).is_err() { return (false, String::new()); }
    let t = String::from_utf8_lossy(&b);
    // 배치표보다 앞에 적힌 것만 (화면과 빈 문서가 적는 차례)
    let t = &t[..["\"배치표\"", "\"통합정보\""].iter().filter_map(|k| t.find(k)).min().unwrap_or(t.len())];
    let after = |k: &str| t.find(k).map(|i| t[i + k.len()..].trim_start_matches([':', ' ', '\r', '\n']));
    let base = after("\"바탕\"");
    let of = base.and_then(|s| s.find("\"이름\"").map(|i| s[i + "\"이름\"".len()..].trim_start_matches([':', ' ']))).and_then(|s| serde_json::Deserializer::from_str(s).into_iter::<String>().next()?.ok()).unwrap_or_default();
    let first = after("\"판번호\"").map(|s| s.starts_with('1') && !s[1..].starts_with(|c: char| c.is_ascii_digit())).unwrap_or(false);
    (first && base.is_none(), of)
}
/// 이름이 같아도 따로 만든 문서면 가름. l = 이름이 같은 파일들(새것부터) → 파일마다 무리 번호
/// 저장본은 「바탕」에 적힌 문서의 무리로, 새로 만든 문서는 새 무리로, 알 수 없으면 바로 앞의 것과 같은 무리로
fn kin(l: &[(String, bool, String)]) -> Vec<usize> {
    let mut g = vec![0; l.len()];
    let mut n = 0;
    for i in (0..l.len()).rev() {
        g[i] = match l[i + 1..].iter().position(|x| x.0 == l[i].2) { Some(k) => g[i + 1 + k], None if i + 1 == l.len() => 0, None if l[i].1 => { n += 1; n } None => g[i + 1] };
    }
    g
}
pub fn list(exp: &Path) -> Value {
    let mut out: Vec<Value> = vec![];
    let mut at: std::collections::HashMap<(String, usize), usize> = Default::default();
    let all: Vec<_> = crate::sian_build::plans(exp, Path::new("")).into_iter().map(|p| { let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); let title = base(pas_core::docname::stem(&name)).to_string(); (p, name, title) }).collect();
    let mut same: std::collections::HashMap<&str, Vec<usize>> = Default::default();
    for (i, x) in all.iter().enumerate() { same.entry(&x.2).or_default().push(i); }
    let mut group = vec![0; all.len()];
    for l in same.values().filter(|l| l.len() > 1) {
        let heads: Vec<_> = l.iter().map(|i| { let (new, of) = head(&all[*i].0); (all[*i].1.clone(), new, of) }).collect();
        for (i, g) in l.iter().zip(kin(&heads)) { group[*i] = g; }
    }
    for (i, (p, name, title)) in all.iter().cloned().enumerate() {
        let key = (title.clone(), group[i]);
        if let Some(i) = at.get(&key) { out[*i]["n"] = json!(out[*i]["n"].as_u64().unwrap_or(1) + 1); continue; }
        if out.len() >= MOST { continue; }
        let m = p.metadata().ok();
        let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        let mut o = json!({"name": name, "title": title, "t": t, "n": 1});
        if m.map(|m| m.len() < BIG).unwrap_or(false) {
            let Some(v) = fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b)).ok()) else { continue };
            let plan = if v["배치표"].is_object() { &v["배치표"] } else { &v };
            let Some(pages) = plan["쪽"].as_array() else { continue };
            // 화면에서 바꾼 용지는 「편집」에 있음
            let size = |k: &str| v["편집"]["pan"][k].as_f64().unwrap_or(fv(&plan["판"][k]));
            o["w"] = json!(size("w")); o["h"] = json!(size("h")); o["pages"] = json!(pages.len()); o["box"] = json!(boxes(plan));
        }
        at.insert(key, out.len());
        out.push(o);
    }
    Value::Array(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_row_per_document() {
        assert_eq!((base("가_20261226-0512"), base("가_나_20261226-051233"), base("가_20261226"), base("_20261226-0512")), ("가", "가_나", "가_20261226", "_20261226-0512"));
        let d = std::env::temp_dir().join(format!("pas_recent_{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap();
        let doc = |n: usize| pas_core::doc::blank_with("t", &json!({"쪽수": n, "w": 210, "h": 297})).unwrap().to_string();
        let saved = |of: &str, n: usize| { let mut v: Value = serde_json::from_str(&doc(n)).unwrap(); let m = v["배치표"].take(); let mut o = json!({"PAS문서": 1, "판번호": 1, "만든때": "x", "고친때": "y", "바탕": {"지문": "0", "이름": of}}); o["배치표"] = m; o.to_string() };
        fs::write(d.join("가_20261224-101010.folc"), doc(1)).unwrap(); std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(d.join("가_20261225-101010.folc"), saved("가_20261224-101010.folc", 3)).unwrap(); fs::write(d.join("깨짐.folc"), "{").unwrap(); fs::write(d.join("다른것.json"), "{}").unwrap();
        let l = list(&d);
        assert_eq!(l.as_array().unwrap().len(), 1, "{}", l);
        assert_eq!((l[0]["name"].as_str(), l[0]["n"].as_u64(), l[0]["pages"].as_u64(), l[0]["w"].as_f64()), (Some("가_20261225-101010.folc"), Some(2), Some(3), Some(210.0)));
        // 같은 이름으로 새로 만든 문서는 따로 보이고, 앞 문서가 가려지지 않음
        std::thread::sleep(std::time::Duration::from_millis(20)); fs::write(d.join("가_20261225-111111.folc"), doc(5)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20)); fs::write(d.join("가_20261225-121212.folc"), saved("가_20261225-101010.folc", 4)).unwrap();
        let l: Vec<_> = list(&d).as_array().unwrap().iter().map(|x| (x["name"].as_str().unwrap().to_string(), x["n"].as_u64().unwrap())).collect();
        assert_eq!(l, [("가_20261225-121212.folc".to_string(), 3), ("가_20261225-111111.folc".to_string(), 1)]);
        // 바탕을 알 수 없는 것(지운 문서에서 저장 · 옛 파일)은 바로 앞의 것과 한 줄로
        let f = |n: &str, new: bool, of: &str| (n.to_string(), new, of.to_string());
        assert_eq!(kin(&[f("다", false, "없음"), f("나", true, ""), f("가", true, "")]), [1, 1, 0]);
        let _ = fs::remove_dir_all(&d);
    }
}
