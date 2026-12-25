//! 문제 알리기 · 업데이트 상태 — 화면(report_page.js)이 부르는 뒤쪽 일
//! - 담는 것: 버전 · 화면 크기 · 페이지와 칸 수 · 동작 「이름」 · 오류 줄 · 작가가 적은 설명
//! - 담지 않는 것: 문서의 글 · 그림 · 파일 이름 · 폴더 자리 · 인적사항 · 열쇠. 여기 한 곳에서 가림
//! - 인터넷으로 보내지 않음. 10_배치표 내보내기\문제알림\ 에 파일로만 남김
use base64::Engine as _;
use regex::Regex;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const DIR: &str = "문제알림";

/// 이 PC에서만 아는 가릴 값들
#[derive(Default)]
pub struct Hide { pub person: Vec<(String, String)>, pub projects: Vec<String>, pub roots: Vec<(String, String)>, pub files: Vec<String> }

impl Hide {
    /// 최근 문서 · 자동 저장의 인적사항과 프로젝트 이름, 폴더 안 파일 이름
    pub fn of(root: &Path, exp: &Path) -> Hide {
        let mut h = Hide::default();
        h.roots.push((root.to_string_lossy().to_string(), "<포트폴리오>".into()));
        let mut docs: Vec<(std::time::SystemTime, PathBuf)> = vec![];
        for d in [exp.to_path_buf(), exp.join("자동저장")] {
            for e in fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if !p.is_file() { continue; }
                h.files.push(name.clone());
                for end in [".folc", ".pas.json", ".json", ".html", ".pdf", ".png", ".jpg"] { if let Some(s) = name.strip_suffix(end) { h.files.push(s.to_string()); break; } }
                if pas_core::docname::is_json(&name) { if let Ok(t) = e.metadata().and_then(|m| m.modified()) { docs.push((t, p)); } }
            }
        }
        docs.sort_by_key(|d| std::cmp::Reverse(d.0));
        for (_, p) in docs.into_iter().take(6) {
            let Some(v) = fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()) else { continue };
            h.add_doc(&v);
        }
        h
    }
    pub fn add_doc(&mut self, v: &Value) {
        let info = if v["통합정보"].is_object() { &v["통합정보"] } else { v };
        if let Some(o) = info["인적사항"].as_object() {
            for (k, x) in o { strings(x, &mut |s| if !self.person.iter().any(|p| p.1 == s) { self.person.push((k.clone(), s.to_string())) }); }
        }
        if let Some(o) = info["프로젝트정보"].as_object() {
            for p in o.values() { for k in ["이름", "짧은이름"] { if let Some(s) = p[k].as_str().map(str::trim).filter(|s| s.chars().count() >= 2) { if !self.projects.iter().any(|x| x == s) { self.projects.push(s.to_string()); } } } }
        }
    }
}
fn strings(v: &Value, f: &mut impl FnMut(&str)) {
    match v {
        Value::String(s) => for l in s.lines() { let l = l.trim(); if l.chars().count() >= 2 { f(l) } },
        Value::Array(a) => a.iter().for_each(|x| strings(x, f)),
        Value::Object(o) => o.values().for_each(|x| strings(x, f)),
        _ => {}
    }
}

fn sub(s: String, pat: &str, to: &str) -> String {
    match Regex::new(pat) { Ok(r) => r.replace_all(&s, to).into_owned(), Err(_) => String::new() } // 무늬가 틀리면 새 나가지 않게 모두 비움
}
/// 글자 그대로 찾아 바꿈 (대소문자 무시)
fn lit(s: String, find: &str, to: &str) -> String {
    match Regex::new(&format!("(?i){}", regex::escape(find))) { Ok(r) => r.replace_all(&s, regex::NoExpand(to)).into_owned(), Err(_) => String::new() }
}
/// 가리기: 열쇠 → 폴더 자리 → 인적사항 · 프로젝트 → 메일 · 전화 · 번호 → 파일 이름
pub fn mask(text: &str, h: &Hide) -> String {
    let mut s = text.to_string();
    s = sub(s, r"sk-ant-[\w-]{8,}|sk-[\w-]{16,}|AIza[\w-]{30,}|gh[pousr]_\w{20,}|github_pat_\w{20,}", "<키>");
    s = sub(s, r"(?i)(authorization\s*:\s*(?:bearer\s+)?|bearer\s+)[\w.\-+/=]{8,}", "${1}<키>");
    s = sub(s, r#"(?i)(x-api-key|x-pas-token|__pastoken|api[_-]?key|token|secret|password|비밀번호|열쇠)(["']?\s*[:=]\s*["']?)[^\s"'&,;<]{6,}"#, "${1}${2}<키>");
    for (r, label) in &h.roots {
        if r.chars().count() < 3 { continue; }
        for v in [r.clone(), r.replace('\\', "/"), r.replace('\\', "\\\\")] { s = lit(s, &v, label); }
    }
    s = sub(s, r#"(?i)([A-Z]:(?:\\\\|\\|/)Users(?:\\\\|\\|/))[^\\/\r\n"<>|:*?]+"#, "${1}<사용자>");
    s = sub(s, r#"(/(?:home|Users)/)[^/\s"<>]+"#, "${1}<사용자>");
    s = sub(s, r"(^|[^:\\])\\\\[\w.\-]+\\", r"${1}\\<서버>\");
    let mut vals: Vec<(String, &str)> = h.person.iter().map(|(k, v)| (format!("{{{}}}", k), v.trim())).chain(h.projects.iter().enumerate().map(|(i, v)| (format!("<프로젝트{}>", i + 1), v.trim()))).collect();
    vals.sort_by_key(|v| std::cmp::Reverse(v.1.chars().count())); // 긴 값부터
    for (label, v) in vals {
        if v.chars().count() < 2 { continue; }
        let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
        // 전화번호처럼 숫자뿐인 값은 사이 기호가 달라도
        if digits.len() >= 8 && v.chars().all(|c| c.is_ascii_digit() || " -+().".contains(c)) {
            let pat = digits.chars().map(String::from).collect::<Vec<_>>().join(r"[\s\-.]?");
            s = match Regex::new(&pat) { Ok(r) => r.replace_all(&s, regex::NoExpand(&label)).into_owned(), Err(_) => String::new() };
        }
        // 「50」 같은 짧은 숫자는 버전 · 크기까지 지우므로 그대로
        if v.chars().all(|c| c.is_ascii_digit()) && v.len() < 6 { continue; }
        s = lit(s, v, &label);
    }
    s = sub(s, r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "<메일>");
    s = sub(s, r"(^|\D)(?:\+82[\s\-]?1[016789]|01[016789])[\s\-.]?\d{3,4}[\s\-.]?\d{4}\b", "${1}<전화>");
    s = sub(s, r"(^|\D)\d{6}-[1-4]\d{6}\b", "${1}<주민번호>");
    let mut files: Vec<&String> = h.files.iter().filter(|f| f.chars().count() >= 4).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.chars().count()));
    for f in files { s = lit(s, f, "<파일>"); }
    sub(s, r#"(?i)[^\\/\s"'<>|:*?「」()]+(\.pas\.json|\.html|\.json|\.jpe?g|\.png|\.pdf|\.xlsx|\.psd|\.hwpx?)\b"#, "<파일>${1}")
}
/// 저절로 모은 오류 줄: 따옴표 속(문서 글이 들 수 있음)과 영문이 아닌 글자를 버린 뒤 가림
pub fn scrub(line: &str, h: &Hide) -> String {
    let mut s: String = line.chars().take(2000).map(|c| if c.is_control() { ' ' } else { c }).collect();
    for pat in [r"`[^`]*(?:`|$)", r#""(?:\\.|[^"\\])*(?:"|$)"#, r"(^|[^A-Za-z])'[^']*(?:'|$)", r"「[^」]*(?:」|$)"] { s = sub(s, pat, if pat.starts_with("(^") { "${1}…" } else { "…" }); }
    s = mask(&s, h);
    s = sub(s, r"<(키|사용자|서버|포트폴리오|파일|메일|전화)>", "<hidden>");
    s = sub(s, r"[^\x00-\x7f…]+", "…");
    s.chars().take(300).collect()
}

fn short(v: &Value) -> String {
    match v { Value::Number(n) => n.to_string(), Value::String(s) if s.len() <= 60 && s.bytes().all(|c| c.is_ascii_alphanumeric() || b" .x_%-".contains(&c)) => s.clone(), _ => "모름".into() }
}
fn action(s: &str) -> bool {
    let p: Vec<&str> = s.split(' ').collect();
    p.len() == 3 && p[0].len() == 8 && p[0].bytes().all(|c| c.is_ascii_digit() || c == b':') && ["누름", "동작", "글쇠"].contains(&p[1])
        && !p[2].is_empty() && p[2].len() <= 40 && p[2].bytes().all(|c| c.is_ascii_alphanumeric() || b"_.:+-#[]".contains(&c))
}
/// 「v2.6.20」
fn ver() -> &'static str { pas_core::CORE_VERSION.trim_start_matches("pas_core ") }
/// 담길 글. `q` = 화면이 보낸 것
pub fn text(q: &Value, ver: &str, when: &str, h: &Hide) -> String {
    let i = &q["info"];
    let mut s = format!("# PAS 문제 알림\n\n- 버전: {}\n- 만든 때: {}\n- 운영체제: {}\n- 창 크기: {} (화면 배율 {})\n- 브라우저: {}\n- 보는 크기: {}\n- 문서: {}페이지, 칸 {}개\n", ver, when, std::env::consts::OS, short(&i["win"]), short(&i["ratio"]), short(&i["browser"]), short(&i["zoom"]), short(&i["pages"]), short(&i["blocks"]));
    let note = q["note"].as_str().unwrap_or("").trim();
    s += "\n## 무슨 일이 있었나요\n\n";
    s += &if note.is_empty() { "(적지 않음)".to_string() } else { mask(&note.chars().take(4000).collect::<String>(), h) };
    let list = |k: &str| q[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>()).unwrap_or_default();
    let acts: Vec<&str> = list("actions").into_iter().filter(|a| action(a)).collect();
    s += "\n\n## 최근에 한 동작 (이름만)\n\n";
    if acts.is_empty() { s += "(없음)\n"; }
    for a in acts.iter().skip(acts.len().saturating_sub(100)) { s += &format!("- {}\n", a); }
    let errs = list("errors");
    s += "\n## 오류 줄\n\n";
    if errs.is_empty() { s += "(없음)\n"; }
    for e in errs.iter().skip(errs.len().saturating_sub(50)) { s += &format!("- {}\n", scrub(e, h)); }
    s
}
/// 폴더에 저장 → 만든 폴더 이름 (10 폴더 기준)
pub fn save(exp: &Path, body: &str, png: Option<&[u8]>, stamp: &str) -> Result<String, String> {
    if let Some(p) = png { if !p.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("화면 그림을 읽을 수 없습니다".into()); } }
    let base = exp.join(DIR);
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let mut name = format!("문제_{}", stamp);
    let mut n = 2;
    while let Err(e) = fs::create_dir(base.join(&name)) {
        if e.kind() != std::io::ErrorKind::AlreadyExists || n > 50 { return Err(e.to_string()); }
        name = format!("문제_{}_{}", stamp, n); n += 1;
    }
    let d = base.join(&name);
    fs::write(d.join("알림.md"), format!("\u{feff}{}", body)).map_err(|e| e.to_string())?;
    if let Some(p) = png { fs::write(d.join("화면.png"), p).map_err(|e| e.to_string())?; }
    Ok(format!("{}/{}", DIR, name))
}
/// /api/report/… (화면 표가 있는 요청만 여기 옴)
pub fn api(path: &str, body: &[u8], root: &Path, exp: &Path) -> Result<Value, (u16, String)> {
    if body.len() > 24 * 1024 * 1024 { return Err((400, "담을 것이 너무 큽니다".into())); }
    let q: Value = serde_json::from_slice(body).map_err(|_| (400, "읽을 수 없습니다".to_string()))?;
    let mut h = Hide::of(root, exp);
    h.add_doc(&q["doc"]); // 아직 저장하지 않은 인적사항
    let now = chrono::Local::now();
    match path {
        "/api/report/preview" => Ok(json!({"text": text(&q, ver(), &now.format("%Y-%m-%d %H:%M").to_string(), &h)})),
        "/api/report/save" => {
            let t = q["text"].as_str().filter(|t| !t.trim().is_empty()).ok_or((400, "담길 내용이 비었습니다".to_string()))?;
            let png = match q["png"].as_str() { Some(s) => Some(base64::engine::general_purpose::STANDARD.decode(s).map_err(|_| (400, "화면 그림을 읽을 수 없습니다".to_string()))?), None => None };
            let dir = save(exp, &mask(t, &h), png.as_deref(), &now.format("%Y%m%d-%H%M%S").to_string()).map_err(|e| (500, e))?;
            Ok(json!({"dir": dir}))
        }
        "/api/report/open" => {
            let d = q["dir"].as_str().and_then(|d| d.strip_prefix(DIR)?.strip_prefix('/')).filter(|n| n.starts_with("문제_") && !n.contains(['/', '\\', '.'])).ok_or((400, "길".to_string()))?;
            let p = exp.join(DIR).join(d).join("알림.md");
            if !p.is_file() { return Err((404, "그 폴더가 없습니다".into())); }
            crate::pdfjob::open(&p, true).map_err(|e| (500, e.to_string()))?;
            Ok(json!({"ok": true}))
        }
        _ => Err((405, "모르는 일".into())),
    }
}
/// 업데이트 화면에 보일 것: 지금 버전 · 새로 찾은 것 · _Old 에 모아 둔 옛 버전 (새 것부터)
pub fn versions(root: &Path, found: Option<&str>) -> Value {
    let mut old: Vec<(std::time::SystemTime, String)> = fs::read_dir(crate::upd::old(root)).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        if !n.to_lowercase().ends_with(".exe") || n.contains("안켜진것") { return None; }
        Some((e.metadata().ok()?.modified().ok()?, n))
    }).collect();
    old.sort_by_key(|o| std::cmp::Reverse(o.0));
    json!({"ver": ver(), "found": found, "old": old.into_iter().take(10).map(|o| o.1).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn h() -> Hide {
        let mut h = Hide::default();
        h.roots.push((r"C:\Dev\포트폴리오".into(), "<포트폴리오>".into()));
        h.add_doc(&json!({"통합정보": {"인적사항": {"이름": "홍길동", "영문": "Gildong Hong", "연락처": "010-1234-5678", "나이": "33"}, "프로젝트정보": {"01": {"이름": "푸른숲 도서관", "짧은이름": "푸른숲"}}}}));
        h.files = vec!["홍길동_이력_1221.pas.json".into(), "홍길동_이력_1221".into()];
        h
    }
    #[test]
    fn hides_keys_paths_people() {
        let h = h();
        let cases = [
            "key=sk-ant-api03-AbCdEf123456789", "Authorization: Bearer eyJhbGciOiJ.abc.def", "window.__pasToken=\"abcdefghijk2345\"", "비밀번호: hunter2222",
            r"C:\Users\홍 길동\AppData\x.log", r#"{"길":"C:\\Users\\gildong\\a"}"#, "/home/gildong/x", r"\\nas-01\share\a",
            r"C:\Dev\포트폴리오\10_배치표 내보내기\홍길동_이력_1221.pas.json 쓰기 실패", "연락 01012345678 / 010 1234 5678", "HONG: gildong hong, a.b@c.co.kr", "900101-1234567", "푸른숲 도서관 3페이지에서 이력서.pdf",
        ];
        for c in cases {
            let m = mask(c, &h);
            for bad in ["AbCdEf", "eyJh", "abcdefghijk", "hunter", "gildong", "길동", "nas-01", "1234", "a.b@c", "900101", "푸른숲", "이력서", "Dev"] { assert!(!m.to_lowercase().contains(&bad.to_lowercase()), "{} → {}", c, m); }
            assert_eq!(mask(&m, &h), m, "두 번 가려도 같음: {}", c);
        }
        // 버전 · 주소 · 칸 번호는 남음
        let keep = "127.0.0.1:47611 v2.6.20 33페이지 칸 3_2 자리 [0,6,0,8]";
        assert_eq!(mask(keep, &h), keep);
        assert_eq!(mask(r"C:\Dev\포트폴리오\x", &h), r"<포트폴리오>\x");
    }
    #[test]
    fn error_lines_drop_document_text() {
        let h = h();
        let e = "panicked at sian/src/rt.rs:10:5:\nbyte index 5 is not a char boundary; it is inside '강' of `비밀 글 secret plan`";
        let s = scrub(e, &h);
        assert!(s.contains("sian/src/rt.rs:10:5") && !s.contains('강') && !s.contains("secret") && !s.contains("비밀"), "{}", s);
        let j = scrub(r#"Unexpected token 'x', "My private text..." is not valid JSON 홍길동"#, &h);
        assert!(!j.contains("private") && !j.contains("홍길동"), "{}", j);
    }
    #[test]
    fn report_takes_names_only() {
        let q = json!({"info": {"win": "1600x900", "browser": "홍길동의 PC"}, "note": "홍길동입니다. 저장이 안 돼요", "actions": ["10:00:00 동작 file.save", "10:00:01 누름 표지 홍길동", "내가 쓴 글"], "errors": ["x \"본문\""]});
        let t = text(&q, "v0", "지금", &h());
        assert!(t.contains("file.save") && t.contains("저장이 안 돼요") && t.contains("{이름}"));
        for bad in ["홍길동", "내가 쓴 글", "본문"] { assert!(!t.contains(bad), "{}", t); }
        let d = std::env::temp_dir().join(format!("pas_report_{}", std::process::id()));
        let a = save(&d, "글", None, "1").unwrap(); let b = save(&d, "글", Some(b"\x89PNG\r\n\x1a\n.."), "1").unwrap();
        assert_ne!(a, b); assert!(d.join(&b).join("화면.png").is_file());
        assert!(save(&d, "글", Some(b"<html>"), "2").is_err());
        let _ = fs::remove_dir_all(d);
    }
}
