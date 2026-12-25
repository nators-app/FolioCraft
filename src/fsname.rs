//! 파일 이름 · 길 다루기 — 탐색기와 같은 이름 차례, 겹치지 않는 새 이름, 윈도우에서 못 쓰는 이름, 파일 오류를 쉬운 말로
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// 탐색기처럼: 숫자는 크기로(2 < 10), 큰 글자 작은 글자는 같게
pub fn natural(a: &str, b: &str) -> Ordering {
    let (x, y): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let (mut i, mut j) = (0, 0);
    while let (Some(&c), Some(&d)) = (x.get(i), y.get(j)) {
        if c.is_ascii_digit() && d.is_ascii_digit() {
            let run = |v: &[char], s: usize| v.iter().skip(s).take_while(|c| c.is_ascii_digit()).count();
            let (n, m) = (run(&x, i), run(&y, j));
            let cut = |v: &[char], s: usize, n: usize| v.iter().skip(s).take(n).collect::<String>().trim_start_matches('0').to_string();
            let (p, q) = (cut(&x, i, n), cut(&y, j, m));
            let o = p.len().cmp(&q.len()).then_with(|| p.cmp(&q));
            if o != Ordering::Equal { return o; }
            i += n; j += m;
        } else {
            if c != d { return c.cmp(&d); }
            i += 1; j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| a.cmp(b))
}

const DEVICE: [&str; 24] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "conin$", "conout$"];
/// 윈도우에서 쓸 수 있는 이름으로 (금지 글자 → _, 끝의 점 · 빈칸 떼기, CON 같은 예약 이름 앞에 _, 너무 긴 이름 자르기)
pub fn clean(n: &str, empty: &str) -> String {
    let s: String = n.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).take(120).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() { return empty.into(); }
    let head = s.split('.').next().unwrap_or("").trim_end().to_lowercase();
    if DEVICE.contains(&head.as_str()) { format!("_{}", s) } else { s }
}
/// 문서 이름의 줄기 (겹확장자 .pas.json 도)
pub fn stem(p: &Path) -> String {
    let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let lo = n.to_lowercase();
    for e in [".pas.json"] { if lo.ends_with(e) && lo.len() > e.len() && lo.len() == n.len() { return n[..n.len() - e.len()].to_string(); } }
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(n)
}
pub fn has_ext(p: &Path, l: &[&str]) -> bool { let n = p.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default(); l.iter().any(|e| n.ends_with(e)) }

/// 새 파일로만 씀: 있으면 「이름 (2).pdf」 … 다른 일이 같은 때 만들어도 덮지 않음
pub fn write_new(dir: &Path, stem: &str, ext: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    for i in 1..10_000 {
        let p = dir.join(if i == 1 { format!("{}.{}", stem, ext) } else { format!("{} ({}).{}", stem, i, ext) });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                let r = f.write_all(data).and_then(|_| f.sync_all());
                drop(f);
                return match r { Ok(()) => Ok(p), Err(e) => { let _ = std::fs::remove_file(&p); Err(e) } };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            // 윈도우는 같은 이름의 폴더가 있으면 「거부됨」으로 답함
            Err(_) if p.exists() => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "이름이 너무 많이 겹칩니다"))
}

/// 파일 오류를 쉬운 말로
pub fn why(e: &std::io::Error, p: &Path) -> String {
    let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string());
    say(e.raw_os_error().filter(|_| cfg!(windows)), e.kind(), &n)
}
/// code = 윈도우 오류 번호
pub fn say(code: Option<i32>, kind: std::io::ErrorKind, n: &str) -> String {
    use std::io::ErrorKind as K;
    match (code, kind) {
        (Some(32 | 33), _) => format!("「{}」을 다른 프로그램이 쓰고 있습니다. 그 프로그램에서 닫은 뒤 다시 해 주세요.", n),
        (Some(19), _) | (_, K::ReadOnlyFilesystem) => format!("「{}」이 있는 자리는 읽기 전용이라 쓸 수 없습니다. 파일을 내 컴퓨터의 다른 폴더로 옮긴 뒤 다시 해 주세요.", n),
        (Some(112 | 39), _) | (_, K::StorageFull) => "디스크에 빈 자리가 없습니다. 자리를 비운 뒤 다시 해 주세요.".into(),
        (Some(53 | 64 | 67 | 59 | 51), _) => format!("「{}」이 있는 네트워크 드라이브와 이어지지 않습니다. 연결을 확인한 뒤 다시 해 주세요.", n),
        (Some(206 | 111), _) | (_, K::InvalidFilename) => format!("「{}」의 이름이나 폴더 길이 너무 깁니다. 짧은 폴더로 옮긴 뒤 다시 해 주세요.", n),
        (Some(362 | 380 | 389 | 404), _) => format!("「{}」은 클라우드에만 있어 읽지 못했습니다. 내려받은 뒤 다시 해 주세요.", n),
        (_, K::NotFound) => format!("「{}」을 찾지 못했습니다. 옮겼거나 지웠는지 확인해 주세요.", n),
        (_, K::PermissionDenied) => format!("「{}」을 읽거나 쓸 권한이 없습니다. 읽기 전용인지, 다른 프로그램에서 열려 있는지 확인해 주세요.", n),
        _ => format!("「{}」을 읽거나 쓰지 못했습니다 (오류 {}).", n, code.map(|c| c.to_string()).unwrap_or_else(|| kind.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explorer_order() {
        let mut v = vec!["10장.html", "2장.html", "1장.html", "a2b10", "A2b9", "02장.html", "가10", "가9"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["1장.html", "02장.html", "2장.html", "10장.html", "A2b9", "a2b10", "가9", "가10"]);
        assert_eq!(natural("99999999999999999999999", "100000000000000000000000"), Ordering::Less);
    }
    #[test]
    fn windows_names() {
        assert_eq!(clean("a/b:c?", "x"), "a_b_c_"); assert_eq!(clean("CON", "x"), "_CON"); assert_eq!(clean("com1.보고서", "x"), "_com1.보고서");
        assert_eq!(clean("이름. . ", "x"), "이름"); assert_eq!(clean(" .. ", "포트폴리오"), "포트폴리오"); assert_eq!(clean("console", "x"), "console");
        assert_eq!(stem(Path::new("/가/내 문서.PAS.json")), "내 문서"); assert_eq!(stem(Path::new("a.b.html")), "a.b");
    }
    #[test]
    fn never_overwrites() {
        let d = std::env::temp_dir().join(format!("pas_fsname_{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let n = |p: PathBuf| p.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(n(write_new(&d, "결과", "pdf", b"1").unwrap()), "결과.pdf"); assert_eq!(n(write_new(&d, "결과", "pdf", b"2").unwrap()), "결과 (2).pdf");
        std::fs::create_dir(d.join("결과 (3).pdf")).unwrap(); assert_eq!(n(write_new(&d, "결과", "pdf", b"3").unwrap()), "결과 (4).pdf");
        assert_eq!(std::fs::read(d.join("결과.pdf")).unwrap(), b"1");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn easy_words() {
        use std::io::ErrorKind as K;
        assert!(say(Some(32), K::Other, "a.pdf").contains("다른 프로그램이 쓰고")); assert!(say(Some(53), K::Other, "a").contains("네트워크")); assert!(say(None, K::PermissionDenied, "a").contains("권한"));
    }
}
