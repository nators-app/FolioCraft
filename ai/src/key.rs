//! 열쇠. 화면 · 문서 · 기록에는 「들어 있음 / 없음」만 나감.
use std::collections::HashMap;
use std::sync::Mutex;

/// 찍어 볼 수 없는 글 (Debug 는 늘 ***). 놓을 때 지움
pub struct Secret(Vec<u8>);
impl Secret {
    /// 붙여 넣을 때 딸려 온 빈칸 · 줄바꿈을 떼고, 머리말에 못 넣는 글자가 있으면 받지 않음
    pub fn new(s: &str) -> Result<Secret, String> {
        let s = s.trim();
        if s.len() < 8 || s.len() > 2000 || !s.bytes().all(|b| (0x21..0x7f).contains(&b)) { return Err("키 모양이 아닙니다. 제공자 홈페이지에서 복사한 키를 그대로 붙여 넣어 주세요.".into()); }
        Ok(Secret(s.as_bytes().to_vec()))
    }
    pub fn get(&self) -> &str { std::str::from_utf8(&self.0).unwrap_or("") }
    /// 글에 열쇠가 섞였으면 지움 (오류 글 · 기록 · 대화 저장은 모두 이걸 거침)
    pub fn scrub(&self, t: &str) -> String { if self.0.is_empty() { t.into() } else { t.replace(self.get(), "[키]") } }
}
impl std::fmt::Debug for Secret { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("***") } }
impl Drop for Secret { fn drop(&mut self) { for b in self.0.iter_mut() { unsafe { std::ptr::write_volatile(b, 0) } } } }

pub trait Keys: Send + Sync {
    fn put(&self, prov: &str, s: &Secret) -> Result<(), String>;
    fn get(&self, prov: &str) -> Option<Secret>;
    fn del(&self, prov: &str) -> Result<(), String>;
    fn has(&self, prov: &str) -> bool { self.get(prov).is_some() }
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
/// 시험용 (켜 있는 동안만)
#[derive(Default)]
pub struct Mem(Mutex<HashMap<String, String>>);
impl Keys for Mem {
    fn put(&self, p: &str, s: &Secret) -> Result<(), String> { lock(&self.0).insert(p.into(), s.get().into()); Ok(()) }
    fn get(&self, p: &str) -> Option<Secret> { lock(&self.0).get(p).and_then(|s| Secret::new(s).ok()) }
    fn del(&self, p: &str) -> Result<(), String> { lock(&self.0).remove(p); Ok(()) }
}

/// 윈도우 자격 증명 관리자 (제어판 → 자격 증명 관리자 → 일반 자격 증명에 「PAS/claude」로 보임)
#[cfg(windows)]
pub mod win {
    use super::*;
    use std::ffi::c_void;
    #[repr(C)]
    struct Cred { flags: u32, kind: u32, target: *mut u16, comment: *mut u16, time: [u32; 2], blob_len: u32, blob: *mut u8, persist: u32, attr_n: u32, attr: *mut c_void, alias: *mut u16, user: *mut u16 }
    #[link(name = "advapi32")]
    extern "system" {
        fn CredWriteW(c: *const Cred, flags: u32) -> i32;
        fn CredReadW(t: *const u16, kind: u32, flags: u32, out: *mut *mut Cred) -> i32;
        fn CredDeleteW(t: *const u16, kind: u32, flags: u32) -> i32;
        fn CredFree(p: *mut c_void);
    }
    #[link(name = "kernel32")]
    extern "system" { fn GetLastError() -> u32; }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn name(p: &str) -> Vec<u16> { w(&format!("PAS/{}", p)) }
    pub struct WinCred;
    impl Keys for WinCred {
        fn put(&self, p: &str, s: &Secret) -> Result<(), String> {
            let (mut t, mut u, mut b) = (name(p), w("PAS"), s.0.clone());
            // 1 = 일반 자격 증명 · 2 = 이 PC에만 (다른 PC로 따라가지 않음)
            let c = Cred { flags: 0, kind: 1, target: t.as_mut_ptr(), comment: std::ptr::null_mut(), time: [0; 2], blob_len: b.len() as u32, blob: b.as_mut_ptr(), persist: 2, attr_n: 0, attr: std::ptr::null_mut(), alias: std::ptr::null_mut(), user: u.as_mut_ptr() };
            let ok = unsafe { CredWriteW(&c, 0) } != 0;
            let e = if ok { 0 } else { unsafe { GetLastError() } };
            drop(Secret(b));
            if ok { Ok(()) } else { Err(format!("윈도우에 키를 넣지 못했습니다 ({})", e)) }
        }
        fn get(&self, p: &str) -> Option<Secret> {
            unsafe {
                let mut o: *mut Cred = std::ptr::null_mut();
                if CredReadW(name(p).as_ptr(), 1, 0, &mut o) == 0 || o.is_null() { return None; }
                let b = if (*o).blob.is_null() { vec![] } else { let s = std::slice::from_raw_parts_mut((*o).blob, (*o).blob_len as usize); let v = s.to_vec(); for x in s.iter_mut() { std::ptr::write_volatile(x, 0); } v };
                CredFree(o as *mut c_void);
                Some(Secret(b)).filter(|s| !s.get().is_empty())
            }
        }
        fn del(&self, p: &str) -> Result<(), String> { let ok = unsafe { CredDeleteW(name(p).as_ptr(), 1, 0) != 0 || GetLastError() == 1168 }; if ok { Ok(()) } else { Err("키를 지우지 못했습니다".into()) } }
    }
}
