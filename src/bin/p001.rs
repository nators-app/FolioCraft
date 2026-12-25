//! P-001 자료목록화 (PAS-Project · 포트폴리오) — Rust 판
//!
//! 자료소스 폴더를 읽어서 프로젝트 · 파일 목록을 만든다. AI 없이 돌아가는 결정론 작업이다.
//!   - 프로젝트 폴더 이름 「NN-프로젝트명 (선정이유)」 → 연번 · 프로젝트명 · 선정이유
//!   - 파일 → 종류(투시도·사진 / 도면PDF / 도면DWG / 제안서PDF / 3D모델 / 감리일지 / 기타)
//!   - 감리일지 파일 이름 → 날짜 · 제목 (「NN-YYYY.MM.DD 제목.hwp」)
//! 원본은 읽기만 한다. 아무것도 옮기거나 지우거나 고치지 않는다.
//!
//! 쓰는 법:  P-001_자료목록화.exe "C:\Dev\포트폴리오\자료소스" [결과 폴더]
//!   결과 폴더를 안 주면 자료소스 옆의 「06_…」 폴더에 자료목록.json · 자료목록.csv

use chrono::{DateTime, Local};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const VERSION: &str = "P-001 v2.0 (Rust)";
const DRAWING_WORDS: [&str; 9] = ["평면도", "입면도", "단면도", "배치도", "정면도", "측면도", "배면도", "조경", "구조도면"];
const DRAWING_DIRS: [&str; 3] = ["도면 pdf", "개별도면", "도면"];
const IMAGE_EXT: [&str; 7] = [".jpg", ".jpeg", ".png", ".tif", ".tiff", ".bmp", ".webp"];

fn ext_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => name[i..].to_lowercase(),
        _ => String::new(),
    }
}
fn stem_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// 파일 하나의 종류를 정한다. 규칙 순서가 곧 우선순위다.
fn classify(folders: &[String], name: &str) -> &'static str {
    let ext = ext_of(name);
    if (ext == ".hwp" || ext == ".hwpx") && folders.iter().any(|f| f.contains("감리")) {
        return "감리일지";
    }
    if IMAGE_EXT.contains(&ext.as_str()) {
        return if name.contains("드론") || name.contains("사진") { "사진" } else { "투시도·조감도" };
    }
    match ext.as_str() {
        ".dwg" => "도면DWG",
        ".skp" => "3D모델",
        ".pdf" => {
            if folders.iter().any(|f| DRAWING_DIRS.contains(&f.as_str())) || DRAWING_WORDS.iter().any(|w| name.contains(w)) {
                "도면PDF"
            } else if name.contains("색채") {
                "색채계획PDF"
            } else {
                "제안서·설명서PDF"
            }
        }
        ".hwp" | ".hwpx" | ".doc" | ".docx" | ".xlsx" | ".xls" => "문서",
        ".ctb" => "플롯스타일",
        _ => "기타",
    }
}

fn drawing_kind(name: &str) -> Option<&'static str> {
    DRAWING_WORDS.iter().copied().find(|w| name.contains(w))
}

fn count_char(s: &str, c: char) -> usize {
    s.chars().filter(|&x| x == c).count()
}

fn parse_log(re: &Regex, name: &str) -> Option<Value> {
    let m = re.captures(stem_of(name))?;
    let no: i64 = m[1].parse().ok()?;
    let (y, mo, d) = (&m[2], m[3].parse::<u32>().ok()?, m[4].parse::<u32>().ok()?);
    let mut title = m[5].trim_matches(|c| c == ' ' || c == '-' || c == '_').to_string();
    if let Some(rest) = title.strip_prefix('(') {
        // 「(구조도면 확인)」 「(… 도면송부)_작업중」
        title = rest.to_string();
        if count_char(&title, ')') > count_char(&title, '(') {
            let i = title.find(')').unwrap();
            let tail = title[i + 1..].trim_matches(|c| c == ' ' || c == '_' || c == '-').to_string();
            title = if tail.is_empty() { title[..i].to_string() } else { format!("{} {}", &title[..i], tail) };
        }
    }
    if count_char(&title, '(') > count_char(&title, ')') {
        title.push(')'); // 「…치환검토(토목+」처럼 닫는 괄호가 빠진 이름
    }
    Some(json!({"순번": no, "날짜": format!("{}-{:02}-{:02}", y, mo, d), "제목": title.trim()}))
}

struct Ctx {
    re_log: Regex,
}

fn file_row(ctx: &Ctx, root: &Path, rel: &[String]) -> Value {
    let full = rel.iter().fold(root.to_path_buf(), |p, s| p.join(s));
    let meta = fs::metadata(&full).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime: String = meta
        .and_then(|m| m.modified().ok())
        .map(|t| DateTime::<Local>::from(t).format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let name = rel.last().unwrap().clone();
    let kind = classify(&rel[..rel.len() - 1], &name);
    let mut row = Map::new();
    row.insert("경로".into(), json!(rel.join("/")));
    row.insert("이름".into(), json!(name));
    row.insert("확장자".into(), json!(ext_of(&name)));
    row.insert("종류".into(), json!(kind));
    row.insert("크기MB".into(), json!(((size as f64) / 1048576.0 * 100.0).round() / 100.0));
    row.insert("수정일".into(), json!(mtime));
    if let Some(dk) = drawing_kind(&name) {
        if kind == "도면PDF" || kind == "도면DWG" {
            row.insert("도면".into(), json!(dk));
        }
    }
    if kind == "감리일지" {
        if let Some(lg) = parse_log(&ctx.re_log, &name) {
            row.insert("감리일지".into(), lg);
        }
    }
    Value::Object(row)
}

fn sorted_entries(dir: &Path) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn walk(ctx: &Ctx, root: &Path, dir: &Path, rel: &mut Vec<String>, out: &mut Vec<Value>) {
    let ents = sorted_entries(dir);
    for (n, is_dir) in ents.iter() {
        if !is_dir {
            rel.push(n.clone());
            out.push(file_row(ctx, root, rel));
            rel.pop();
        }
    }
    for (n, is_dir) in ents.iter() {
        if *is_dir {
            rel.push(n.clone());
            walk(ctx, root, &dir.join(n), rel, out);
            rel.pop();
        }
    }
}

fn scan(root: &Path) -> Value {
    let ctx = Ctx { re_log: Regex::new(r"^(\d{1,3})\s*-\s*(\d{4})\.(\d{1,2})\.(\d{1,2})(.*)$").unwrap() };
    // 마지막 괄호 묶음이 선정이유, 그 앞이 프로젝트명. 이름 안의 괄호 (GLF)는 이름에 남는다.
    let re_p = Regex::new(r"^(\d{1,3})\s*-\s*(.+?)\s*\(([^()]*)\)\s*$").unwrap();
    let re_n = Regex::new(r"^(\d{1,3})\s*-\s*(.+?)\s*$").unwrap();
    let mut projects = vec![];
    let mut common = vec![];
    for (entry, is_dir) in sorted_entries(root) {
        if !is_dir {
            common.push(file_row(&ctx, root, &[entry]));
            continue;
        }
        let (no, name, reason) = if let Some(m) = re_p.captures(&entry) {
            (m[1].to_string(), m[2].trim().to_string(), m[3].trim().to_string())
        } else if let Some(m) = re_n.captures(&entry) {
            (m[1].to_string(), m[2].trim().to_string(), String::new())
        } else {
            continue;
        };
        let mut files = vec![];
        let mut rel = vec![entry.clone()];
        walk(&ctx, root, &root.join(&entry), &mut rel, &mut files);
        let mut kinds: Map<String, Value> = Map::new();
        for f in &files {
            let k = f["종류"].as_str().unwrap().to_string();
            let c = kinds.get(&k).and_then(|v| v.as_i64()).unwrap_or(0);
            kinds.insert(k, json!(c + 1));
        }
        let mut proj = Map::new();
        proj.insert("연번".into(), json!(format!("{:0>2}", no)));
        proj.insert("폴더".into(), json!(entry));
        proj.insert("프로젝트명".into(), json!(name));
        proj.insert("선정이유".into(), json!(reason));
        let mut logs: Vec<Value> = files.iter().filter_map(|f| f.get("감리일지").cloned()).collect();
        proj.insert("파일".into(), Value::Array(files));
        proj.insert("종류별개수".into(), Value::Object(kinds));
        if !logs.is_empty() {
            logs.sort_by(|a, b| {
                (a["날짜"].as_str(), a["순번"].as_i64()).cmp(&(b["날짜"].as_str(), b["순번"].as_i64()))
            });
            proj.insert(
                "감리일지".into(),
                json!({"건수": logs.len(), "처음": logs[0]["날짜"], "끝": logs[logs.len()-1]["날짜"], "목록": logs}),
            );
        }
        projects.push(Value::Object(proj));
    }
    json!({"프로그램": VERSION, "만든때": Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
           "자료소스": root.to_string_lossy(), "공통파일": common, "프로젝트": projects})
}

fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_outputs(data: &Value, out: &Path) -> std::io::Result<(PathBuf, PathBuf)> {
    fs::create_dir_all(out)?;
    let jp = out.join("자료목록.json");
    fs::write(&jp, serde_json::to_string_pretty(data).unwrap())?;
    let cp = out.join("자료목록.csv");
    let mut f = fs::File::create(&cp)?;
    f.write_all(b"\xEF\xBB\xBF")?; // utf-8 BOM: 엑셀에서 한글이 안 깨짐
    writeln!(f, "연번,프로젝트명,선정이유,종류,도면,이름,크기MB,수정일,경로")?;
    for p in data["프로젝트"].as_array().unwrap() {
        for r in p["파일"].as_array().unwrap() {
            let s = |v: &Value| match v {
                Value::String(x) => x.clone(),
                Value::Null => String::new(),
                o => o.to_string(),
            };
            let cells = [
                s(&p["연번"]), s(&p["프로젝트명"]), s(&p["선정이유"]), s(&r["종류"]), s(&r["도면"]),
                s(&r["이름"]), s(&r["크기MB"]), s(&r["수정일"]), s(&r["경로"]),
            ];
            writeln!(f, "{}", cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","))?;
        }
    }
    Ok((jp, cp))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("{}\n쓰는 법: P-001_자료목록화.exe \"C:\\Dev\\포트폴리오\\자료소스\" [결과 폴더]", VERSION);
        std::process::exit(1);
    }
    let src = PathBuf::from(&args[1]);
    let src = fs::canonicalize(&src).map(|p| {
        // 윈도우의 \\?\ 머리 떼기
        let s = p.to_string_lossy().to_string();
        PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
    }).unwrap_or(src);
    let out = if args.len() > 2 {
        PathBuf::from(&args[2])
    } else {
        let parent = src.parent().unwrap_or(Path::new(".")).to_path_buf();
        let six = sorted_entries(&parent).into_iter().find(|(n, d)| *d && n.starts_with("06_"));
        parent.join(six.map(|x| x.0).unwrap_or("06_단계별_작업소스(jpg_psd_png_etc)".into()))
    };
    let data = scan(&src);
    let (jp, cp) = write_outputs(&data, &out).expect("결과를 쓰지 못했습니다");
    let ps = data["프로젝트"].as_array().unwrap();
    println!("[{}] 프로젝트 {}개", VERSION, ps.len());
    for p in ps {
        let mut ks: Vec<(String, i64)> = p["종류별개수"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_i64().unwrap())).collect();
        ks.sort();
        let kinds = ks.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(", ");
        println!("  {} {}  ({})  — {}", p["연번"].as_str().unwrap(), p["프로젝트명"].as_str().unwrap(), p["선정이유"].as_str().unwrap(), kinds);
    }
    println!("저장: {}", jp.display());
    println!("저장: {}", cp.display());
}
