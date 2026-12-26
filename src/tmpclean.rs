//! 우리가 임시 폴더에 두고 간 것 치우기 — 켤 때 한 번, 하루 넘은 것만, 조용히
//! 내보내기의 그림 · 페이지 임시 파일은 이름에 만든 프로그램의 번호가 있음: 그 프로그램이 이미 없으면 하루를 기다리지 않고 바로
//! 이름이 우리 꼴(머리말 + 숫자)인 보통 파일 · 폴더만. 링크는 보지도 따라가지도 않음. 지우지 못하면 그대로 둠 (다른 PAS가 쓰는 중)
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 3600);
/// (머리말, 꼬리, 폴더인가). 머리말과 꼬리 사이는 숫자 · _ · - 뿐이어야 함
const OURS: [(&str, &str, bool); 11] = [("pas_그림_", ".tmp", false), ("pas_link_", ".html", false), ("pas_cdp_", "", true), ("pas_browser_", "", true), ("pas_out_", "", true), ("pas_제안_", "", true), ("pas_do_", "", true), ("pas_pdf_", ".html", false), ("pas_쪽_", ".pdf", false), ("pas_mcp_미리보기_", ".png", false), ("pas_mcp_도장_", ".png", false)];
/// 이름 첫 숫자가 만든 프로그램의 번호인 것
const BY_PID: [(&str, &str); 2] = [("pas_그림_", ".tmp"), ("pas_link_", ".html")];
/// AI 도구가 시안을 모아 두는 한 폴더: 폴더는 두고 안의 것만 하나씩 봄
const SHARED: &str = "pas_mcp_시안";

fn ours(name: &str, dir: bool) -> bool {
    OURS.iter().any(|(a, z, d)| *d == dir && name.strip_prefix(a).and_then(|x| x.strip_suffix(z)).map(|x| x.starts_with(|c: char| c.is_ascii_digit()) && x.chars().all(|c| c.is_ascii_digit() || c == '_' || c == '-')).unwrap_or(false))
}
/// 만든 프로그램이 확실히 없나. 번호를 다른 프로그램이 쓰고 있거나 알 수 없으면 아님(하루 뒤에 지움)
fn orphan(name: &str) -> bool { BY_PID.iter().find_map(|(a, z)| name.strip_prefix(a)?.strip_suffix(z)?.split_once('_')?.0.parse::<u32>().ok()).map(|n| n > 0 && dead(n)).unwrap_or(false) }
#[cfg(windows)]
fn dead(pid: u32) -> bool {
    use std::ffi::c_void;
    extern "system" { fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void; fn CloseHandle(h: *mut c_void) -> i32; }
    // 0x1000 = 이름만 묻는 권한. 87 = 그런 번호가 없음. 권한이 없다는 답이면 살아 있는 것
    unsafe { let h = OpenProcess(0x1000, 0, pid); if h.is_null() { return std::io::Error::last_os_error().raw_os_error() == Some(87); } CloseHandle(h); }
    false
}
#[cfg(target_os = "linux")]
fn dead(pid: u32) -> bool { Path::new("/proc/self").exists() && !Path::new(&format!("/proc/{}", pid)).exists() }
#[cfg(not(any(windows, target_os = "linux")))]
fn dead(_: u32) -> bool { false }
/// 하루 동안 아무도 쓰지 않았나. 폴더는 바로 안의 것까지 가장 새 때로 봄 (때를 알 수 없으면 지우지 않음)
fn old(p: &Path, m: &fs::Metadata, now: SystemTime) -> bool {
    let aged = |m: &fs::Metadata| m.modified().ok().and_then(|t| now.duration_since(t).ok()).map(|d| d > DAY).unwrap_or(false);
    if !aged(m) { return false; }
    if !m.is_dir() { return true; }
    let Ok(l) = fs::read_dir(p) else { return false };
    l.flatten().all(|e| fs::symlink_metadata(e.path()).map(|m| aged(&m)).unwrap_or(false))
}
fn sweep(dir: &Path, now: SystemTime, mine: &dyn Fn(&str, bool) -> bool) -> usize {
    let Ok(l) = fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for e in l.flatten() {
        let (p, name) = (e.path(), e.file_name());
        let Some(name) = name.to_str() else { continue };
        let Ok(m) = fs::symlink_metadata(&p) else { continue };
        if m.file_type().is_symlink() || !(m.is_dir() || m.is_file()) || !mine(name, m.is_dir()) || !(m.is_file() && orphan(name) || old(&p, &m, now)) { continue; }
        if (if m.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) }).is_ok() { n += 1; }
    }
    n
}
fn clean(tmp: &Path, now: SystemTime) -> usize {
    let d = tmp.join(SHARED);
    let own = fs::symlink_metadata(&d).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false);
    sweep(tmp, now, &ours) + if own { sweep(&d, now, &|_, _| true) } else { 0 }
}
/// 저장하다 컴퓨터가 꺼져 남은 반쪽: 「.이름.숫자-숫자.쓰는중」 (inst::write_atomic 이 쓰는 이름)
fn half(name: &str, dir: bool) -> bool {
    !dir && name.strip_prefix('.').and_then(|n| n.strip_suffix(".쓰는중")).and_then(|n| n.rsplit_once('.')).and_then(|(a, b)| b.split_once('-').map(|(x, y)| !a.is_empty() && [x, y].iter().all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())))).unwrap_or(false)
}
/// 내보내기 폴더와 우리가 쓰는 바로 아래 폴더에서 하루 넘은 반쪽 파일만
pub fn halves(exp: &Path, now: SystemTime) -> usize { ["", "자동저장", "그림", "추가그림", "제안"].iter().map(|s| sweep(&if s.is_empty() { exp.to_path_buf() } else { exp.join(s) }, now, &half)).sum() }
/// 켤 때 부름 (뒤에서 돌아 켜지는 것을 늦추지 않음)
pub fn start(exp: Option<std::path::PathBuf>) { let _ = std::thread::Builder::new().name("tmpclean".into()).spawn(move || { let now = SystemTime::now(); clean(&std::env::temp_dir(), now); if let Some(e) = exp { halves(&e, now); } }); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_our_old_things() {
        let d = std::env::temp_dir().join(format!("pas_tmpclean_{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap();
        let file = |n: &str| { let p = d.join(n); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, "x").unwrap(); };
        let gone = ["pas_cdp_12_34/a", "pas_browser_1_2/a", "pas_out_1_2/a", "pas_제안_20261224-101010/a", "pas_do_1_2/a", "pas_pdf_1_20261224-101010.html", "pas_쪽_1_2_3.pdf", "pas_mcp_미리보기_20261224-101010_1.png", "pas_mcp_도장_20261224-101010_1.png", "pas_mcp_시안/a.html"];
        let stay = ["pas_cdp_내것/a", "pas_cdp_", "pas_do_t_1/a", "pas_pdf_1.html.txt", "pas_pdf_내 문서.html", "pas_out_1", "내것_pas_cdp_1_2/a", "pas_uiset_1/a", "밖/중요.txt"];
        for n in gone.iter().chain(&stay) { file(n); }
        #[cfg(unix)]
        { use std::os::unix::fs::symlink; symlink(d.join("밖"), d.join("pas_cdp_9_9")).unwrap(); symlink(d.join("밖"), d.join("pas_mcp_시안/링크")).unwrap(); symlink(d.join("밖"), d.join("pas_out_1_2/링크")).unwrap(); }
        let there = |n: &str| d.join(n).exists();
        let now = SystemTime::now();
        assert_eq!(clean(&d, now), 0, "방금 만든 것은 그대로");
        assert!(gone.iter().all(|n| there(n)));
        assert_eq!(clean(&d, now + DAY + Duration::from_secs(60)), gone.len());
        for n in gone { assert!(!there(n), "{}", n); }
        for n in stay { assert!(there(n), "{}", n); }
        #[cfg(unix)]
        assert!(there("pas_cdp_9_9/중요.txt") && there("pas_mcp_시안/링크"), "링크는 그대로, 가리킨 곳도 그대로");
        // 만든 프로그램이 없으면 바로, 살아 있으면 하루 뒤 · 번호를 모르는 꼴과 저장하다 만 반쪽은 해당 없음
        let me = std::process::id();
        let (no, live) = ([format!("pas_그림_{}_0.tmp", u32::MAX), format!("pas_link_{}_20261224-101010.html", u32::MAX)], [format!("pas_그림_{}_0.tmp", me), format!("pas_link_{}_20261224-101010.html", me), format!("pas_pdf_{}_1.html", u32::MAX), "pas_그림_12.tmp".into(), format!(".가.json.{}-1.쓰는중", u32::MAX)]);
        for n in no.iter().chain(&live) { file(n); }
        assert_eq!(clean(&d, now), no.len()); assert!(no.iter().all(|n| !there(n)) && live.iter().all(|n| there(n)));
        assert_eq!(halves(&d, now), 0); fs::remove_file(d.join(&live[4])).unwrap();
        assert_eq!(clean(&d, now + DAY + Duration::from_secs(60)), 4);
        for n in [".가.pas.json.12-3.쓰는중", "자동저장/.자동저장_1.json.9-0.쓰는중", ".가.쓰는중", "가.12-3.쓰는중", ".가.json.12-x.쓰는중"] { file(n); }
        assert_eq!((halves(&d, now), halves(&d, now + DAY + Duration::from_secs(60))), (0, 2));
        assert!(there(".가.쓰는중") && there("가.12-3.쓰는중") && there(".가.json.12-x.쓰는중"));
        let _ = fs::remove_dir_all(d);
    }
}
