//! 켜진 PAS 하나를 알아보고 지키는 일 (v2.6.20)
//! - 폴더 지문: 같은 버전이라도 다른 포트폴리오 폴더의 화면에는 붙지 않음
//! - 폴더마다 하나만: 빨리 두 번 켜도 본체가 둘 뜨지 않음 (잠금 파일)
//! - 화면 자리(포트)를 폴더마다 기억: 브라우저 보관은 자리마다 따로라, 자리가 바뀌면 설정 · 자동 저장이 사라진 것처럼 보임
//! - 파일은 지우고 바꾸지 않고 「임시에 다 쓰고 → 이름 바꾸기」로
use serde_json::{json, Value};
use std::fs::{self, File};
#[cfg(not(windows))]
use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn fnv(b: &[u8]) -> u64 { let mut h: u64 = 0xcbf29ce484222325; for x in b { h ^= *x as u64; h = h.wrapping_mul(0x100000001b3); } h }

/// 폴더 지문 (같은 폴더를 다르게 적어도 같게)
pub fn fingerprint(root: &Path) -> String {
    let p = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut s = p.to_string_lossy().to_string();
    if cfg!(windows) { s = s.to_lowercase(); }
    format!("{:016x}", fnv(s.as_bytes()))
}

/// 이 폴더의 잠금. Some = 내가 이 폴더의 본체(파일을 쥐고 있는 동안), None = 다른 본체가 쥐고 있음
pub fn acquire(home: &Path, fp: &str) -> Option<Option<File>> {
    let _ = fs::create_dir_all(home);
    let Ok(f) = fs::OpenOptions::new().create(true).truncate(false).write(true).open(home.join(format!("켜짐_{}.lock", fp))) else { return Some(None) };
    match f.try_lock() {
        Ok(()) => Some(Some(f)),
        Err(fs::TryLockError::WouldBlock) => None,
        Err(_) => Some(None), // 잠금을 못 하는 저장 장치면 그냥 켬
    }
}
/// 업데이트로 이어받을 때: 옛 본체가 꺼지면 잠금을 넘겨받아 프로그램이 끝날 때까지 쥠
pub fn acquire_later(home: PathBuf, fp: String) {
    std::thread::spawn(move || {
        for _ in 0..1200 {
            if let Some(f) = acquire(&home, &fp) { let _keep = f; loop { std::thread::park(); } }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

fn ports(home: &Path) -> serde_json::Map<String, Value> {
    fs::read_to_string(home.join("자리.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
/// 폴더 이름을 바꾸거나 옮긴 뒤 처음 켤 때: 예전 폴더가 쓰던 화면 자리를 물려받음 (자리가 바뀌면 브라우저에 보관한 작업 · 설정이 안 보임)
/// 예전 폴더가 아직 있거나(복사한 것) 이름도 자리도 다르면(다른 폴더) 물려받지 않음
pub fn moved(home: &Path, fp: &str, root: &Path, was: Option<PathBuf>) {
    let Some(was) = was.filter(|w| !w.exists() && (w.file_name() == root.file_name() || w.parent() == root.parent())) else { return };
    let mut m = ports(home);
    if m.contains_key(fp) { return; }
    // 있던 때의 지문은 윈도우에서 \\?\ 가 붙은 길로 셈함
    let Some(p) = [was.clone(), PathBuf::from(format!(r"\\?\{}", was.display()))].iter().find_map(|w| m.shift_remove(&fingerprint(w))) else { return };
    m.insert(fp.to_string(), p);
    let _ = write_atomic(&home.join("자리.json"), Value::Object(m).to_string().as_bytes());
}
/// 지난번 자리 → 비어 있으면 다른 폴더가 쓰지 않는 자리 → 아무 빈 자리
pub fn bind(home: &Path, fp: &str, first: u16) -> Option<(TcpListener, u16)> {
    let m = ports(home);
    let port_of = |v: &Value| v.as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
    let mine = m.get(fp).and_then(port_of);
    let taken: Vec<u16> = m.iter().filter(|(k, _)| *k != fp).filter_map(|(_, v)| port_of(v)).collect();
    let range = first..first.saturating_add(40);
    let order = mine.into_iter().chain(range.clone().filter(|p| !taken.contains(p))).chain(range);
    for p in order {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) { return Some((l, p)); }
    }
    None
}
pub fn remember(home: &Path, fp: &str, port: u16) {
    let mut m = ports(home);
    if m.get(fp).and_then(|v| v.as_u64()) == Some(port as u64) { return; }
    m.insert(fp.to_string(), json!(port));
    let _ = write_atomic(&home.join("자리.json"), Value::Object(m).to_string().as_bytes());
}

/// 임시 파일에 끝까지 쓰고(디스크까지) 이름을 바꿈. 어디서 멈춰도 옛 파일이나 새 파일 하나는 온전히 남음
pub fn write_atomic(p: &Path, data: &[u8]) -> std::io::Result<()> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{}.{}-{}.쓰는중", name, std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let r = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        // 윈도우도 있는 파일 위로 이름 바꾸기가 됨. 백신 등이 잠깐 쥐고 있으면 다시
        let mut last = Ok(());
        for i in 0..5 {
            last = fs::rename(&tmp, p);
            if last.is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(100 << i));
        }
        last
    })();
    if r.is_err() { let _ = fs::remove_file(&tmp); }
    r
}

/// 운영체제 난수
pub fn random(buf: &mut [u8]) {
    if !os_random(buf) {
        // 마지막 수단: 표준 라이브러리가 운영체제에서 받은 씨앗
        use std::hash::{BuildHasher, Hasher};
        for (i, c) in buf.chunks_mut(8).enumerate() {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_usize(i);
            let v = h.finish().to_le_bytes();
            c.copy_from_slice(&v[..c.len()]);
        }
    }
}
#[cfg(windows)]
fn os_random(buf: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    extern "system" { #[link_name = "SystemFunction036"] fn rtl_gen_random(p: *mut u8, n: u32) -> u8; }
    // SAFETY: buf 는 n 바이트 쓸 수 있는 자리
    unsafe { rtl_gen_random(buf.as_mut_ptr(), buf.len() as u32) != 0 }
}
#[cfg(not(windows))]
fn os_random(buf: &mut [u8]) -> bool { File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)).is_ok() }

/// 길이가 같으면 끝까지 견줌 (앞에서 틀렸다고 먼저 끝내지 않음)
pub fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0 }

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_inst_{}_{}", n, std::process::id())); let _ = fs::create_dir_all(&d); d }
    #[test]
    fn renamed_folder_keeps_its_port() {
        let d = tmp("옮김"); let (a, b, c) = (d.join("가"), d.join("나"), d.join("다"));
        fs::create_dir_all(&a).unwrap(); let old = fingerprint(&a); remember(&d, &old, 47999);
        fs::create_dir_all(&c).unwrap(); moved(&d, &fingerprint(&c), &c, Some(a.clone())); assert!(ports(&d).contains_key(&old), "예전 폴더가 있으면 그대로");
        // 윈도우에서는 지문이 \\?\\ 길로 셈해지므로, 없어진 뒤의 지문과 같은 경우만 봄
        if fingerprint(&a) == format!("{:016x}", fnv(a.to_string_lossy().as_bytes())) {
            fs::rename(&a, &b).unwrap(); let new = fingerprint(&b); moved(&d, &new, &b, Some(a)); assert_eq!(ports(&d).get(&new), Some(&json!(47999))); assert!(!ports(&d).contains_key(&old));
        }
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn one_holder_per_folder() {
        let d = tmp("lock");
        let a = acquire(&d, "x");
        assert!(a.is_some());
        assert!(acquire(&d, "x").is_none(), "같은 폴더의 두 번째는 못 잡음");
        assert!(acquire(&d, "y").is_some(), "다른 폴더는 따로");
        drop(a);
        // 함께 도는 다른 시험이 마침 자식 프로그램을 띄우는 순간이면 잠금이 잠깐 더 남음 (리눅스 fork)
        assert!((0..50).any(|_| acquire(&d, "x").is_some() || { std::thread::sleep(std::time::Duration::from_millis(20)); false }));
    }
    #[test]
    fn keeps_port_per_folder() {
        let d = tmp("port");
        let (l1, p1) = bind(&d, "a", 39110).unwrap();
        remember(&d, "a", p1);
        drop(l1);
        let (_l2, p2) = bind(&d, "b", 39110).unwrap();
        assert_ne!(p1, p2, "다른 폴더의 자리는 비어 있어도 쓰지 않음");
        // 함께 도는 다른 시험이 자식 프로그램을 띄우거나 다른 프로그램이 그 번호를 잠깐 쥐면 닫은 자리가 바로 안 비어 있음 → 잠시 기다려 다시
        assert!((0..100).any(|_| bind(&d, "a", 39110).unwrap().1 == p1 || { std::thread::sleep(std::time::Duration::from_millis(20)); false }), "그 폴더는 지난번 자리를 다시 씀");
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn atomic_write_replaces() {
        let d = tmp("write");
        let p = d.join("설정.json");
        write_atomic(&p, b"1").unwrap();
        write_atomic(&p, b"22").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"22");
        assert!(fs::read_dir(&d).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with("쓰는중")));
    }
    #[test]
    fn random_differs() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        random(&mut a); random(&mut b);
        assert_ne!(a, b);
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("ab", "abc"));
    }
}
