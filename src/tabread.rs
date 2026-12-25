//! 표 읽기 — 엑셀(.xlsx · .xls · .ods) · CSV · 붙여 넣은 표(탭 구분) → 자료 칸(면적표 · 건축개요 · 타임라인 · 경력)
//! 시안 화면(WASM)과 P-002(다시 만들 때 연결 파일 다시 읽기)가 같은 코드를 씀.
use calamine::{Data, Reader};
use serde_json::{json, Value};
fn sv(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() } }
pub fn find_col(head: &[String], words: &[&str]) -> Option<usize> {
    head.iter().position(|h| { let h = h.replace(' ', "").to_lowercase(); words.iter().any(|w| h.contains(w)) })
}
pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
    let tab = text.contains('\t');
    let mut rows: Vec<Vec<String>> = text.lines().map(|l| {
        let l = l.trim_end_matches('\r');
        if tab { l.split('\t').map(|c| c.trim().to_string()).collect() } else { csv_line(l) }
    }).collect();
    while rows.last().map(|r| r.iter().all(|c| c.is_empty())).unwrap_or(false) { rows.pop(); }
    rows
}
pub fn csv_line(l: &str) -> Vec<String> {
    let mut out = vec![]; let mut cur = String::new(); let mut q = false; let mut it = l.chars().peekable();
    while let Some(c) = it.next() {
        match c { '"' if q && it.peek() == Some(&'"') => { cur.push('"'); it.next(); } '"' => q = !q, ',' if !q => { out.push(cur.trim().to_string()); cur.clear(); } _ => cur.push(c) }
    }
    out.push(cur.trim().to_string()); out
}

pub fn xlsx_sheets(bytes: Vec<u8>) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for name in wb.sheet_names().to_owned() {
        let Ok(r) = wb.worksheet_range(&name) else { continue };
        let rows: Vec<Vec<String>> = r.rows().map(|row| row.iter().map(|c| match c {
            Data::Empty => String::new(),
            Data::Float(f) => if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", *f as i64) } else { format!("{}", f) },
            Data::Int(i) => i.to_string(),
            Data::DateTime(dt) => format!("{}", dt.as_f64()),
            other => other.to_string(),
        }).collect()).filter(|r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty())).collect();
        out.push((name, rows));
    }
    Ok(out)
}

/// 표(행 목록) → 자료 칸 내용
pub fn rows_into(d: &mut Value, rows: Vec<Vec<String>>) {
    if sv(&d["종류"]) == "타임라인" {
        let head = rows.first().cloned().unwrap_or_default();
        let has_head = head.iter().any(|c| norm_date(c).is_none() && !c.is_empty()) && head.iter().all(|c| norm_date(c).is_none());
        let (di, ti, ki) = if has_head { (find_col(&head, &["날짜", "일자", "date", "일시"]).unwrap_or(0), find_col(&head, &["제목", "내용", "title", "일정"]).unwrap_or(1), find_col(&head, &["중요", "분기", "★", "key"])) } else { (0, 1, if head.len() > 2 { Some(2) } else { None }) };
        let mut items: Vec<Value> = rows.iter().skip(if has_head { 1 } else { 0 }).filter_map(|r| {
            let ds = norm_date(r.get(di)?)?;
            let k = ki.and_then(|i| r.get(i)).map(|c| { let c = c.trim().to_uppercase(); !c.is_empty() && !matches!(c.as_str(), "X" | "N" | "0" | "아니오" | "FALSE") }).unwrap_or(false);
            Some(json!({"날짜": ds, "제목": r.get(ti).cloned().unwrap_or_default(), "중요": k}))
        }).collect();
        items.sort_by(|a, b| sv(&a["날짜"]).cmp(&sv(&b["날짜"])));
        if ki.is_none() { auto_key(&mut items); }
        d["항목"] = Value::Array(items);
    } else {
        d["표"] = json!(rows);
    }
}

pub fn new_dat(kind: &str) -> Value {
    match kind {
        "면적표" => json!({"종류": "면적표", "표": [], "옵션": {"소계": true, "비율": true, "합계": true}}),
        "개요" => json!({"종류": "개요", "표": [], "옵션": {"자동계산": true}}),
        "타임라인" => json!({"종류": "타임라인", "항목": [], "옵션": {"목록": "모두", "열": 2, "작은점": true}}),
        "경력" => json!({"종류": "경력", "표": [], "옵션": {"수록강조": true, "수록만": false, "용도": true, "담당업무": false, "비고": true, "기간짧게": true, "단": 0}}),
        "복합" => json!({"종류": "복합", "간격": 1.5, "칸": [
            {"k": "img", "x": 0.0, "y": 0.0, "w": 0.6, "h": 1.0, "label": "그림", "text": ""},
            {"k": "txt", "x": 0.6, "y": 0.0, "w": 0.4, "h": 0.5, "label": "글", "text": ""},
            {"k": "tbl", "x": 0.6, "y": 0.5, "w": 0.4, "h": 0.5, "label": "표", "text": ""}]}),
        _ => Value::Null,
    }
}


// 날짜: 2025-05-09 · 2025.5.9 · 25.05.09 · 2025/05/09 · 엑셀 날짜 숫자(45786)
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 { let y = if m <= 2 { y - 1 } else { y }; let era = y.div_euclid(400); let yoe = y - era * 400; let mp = (m + 9) % 12; let doy = (153 * mp + 2) / 5 + d - 1; let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; era * 146097 + doe - 719468 }
pub fn civil_from_days(z: i64) -> (i64, i64, i64) { let z = z + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 }; (if m <= 2 { y + 1 } else { y }, m, d) }
pub fn norm_date(s: &str) -> Option<String> {
    let s = s.trim();
    if let Ok(n) = s.parse::<f64>() { if (20000.0..80000.0).contains(&n) { let (y, m, d) = civil_from_days(days_from_civil(1899, 12, 30) + n.floor() as i64); return Some(format!("{:04}-{:02}-{:02}", y, m, d)); } }
    let parts: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    if parts.len() < 3 { return None; }
    let y = if parts[0] < 100 { 2000 + parts[0] } else { parts[0] };
    if !(1..=12).contains(&parts[1]) || !(1..=31).contains(&parts[2]) { return None; }
    Some(format!("{:04}-{:02}-{:02}", y, parts[1], parts[2]))
}
pub fn dnum(s: &str) -> Option<i64> { let p: Vec<i64> = s.split('-').filter_map(|x| x.parse().ok()).collect(); if p.len() == 3 { Some(days_from_civil(p[0], p[1], p[2])) } else { None } }
/// 중요 일정 자동 고르기(규칙): 처음 · 끝 · 착공/준공/타설/결정/변경/승인/심의/당선/입찰/계약/완료 들어간 것
pub fn auto_key(items: &mut [Value]) {
    let words = ["착공", "준공", "타설", "결정", "변경", "승인", "심의", "당선", "입찰", "계약", "완료", "사용승인", "허가"];
    let n = items.len();
    for (i, it) in items.iter_mut().enumerate() {
        let t = sv(&it["제목"]);
        it["중요"] = json!(i == 0 || i + 1 == n || words.iter().any(|w| t.contains(w)));
    }
}
