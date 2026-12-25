//! 윈도우 사용자 PATH 에 PAS 폴더 더하기 · 빼기 — reg.exe 글자를 읽지 않고 레지스트리를 직접(한글이 깨지지 않게).
//! 읽지 못하면 손대지 않고, 바꾸기 전 값을 %LOCALAPPDATA%\PAS\path.bak 에 남김.
use std::path::Path;

fn same(a: &str, b: &str) -> bool { a.trim().trim_matches('"').trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase() }

/// 새 PATH 값 (바꿀 것이 없으면 None). 우리 폴더 말고는 글자 그대로
pub fn edit(current: &str, dir: &str, add: bool) -> Option<String> {
    let has = current.split(';').any(|x| same(x, dir));
    if add == has { return None; }
    Some(if add {
        if current.is_empty() { dir.to_string() } else if current.ends_with(';') { format!("{current}{dir};") } else { format!("{current};{dir}") }
    } else {
        current.split(';').filter(|x| !same(x, dir)).collect::<Vec<_>>().join(";")
    })
}

#[cfg(windows)]
mod reg {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opt: u32, sam: u32, out: *mut isize) -> i32;
        fn RegQueryValueExW(key: isize, name: *const u16, res: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegSetValueExW(key: isize, name: *const u16, res: u32, kind: u32, data: *const u8, len: u32) -> i32;
        fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    #[link(name = "user32")]
    extern "system" { fn SendMessageTimeoutW(w: isize, msg: u32, wp: usize, lp: *const c_void, flags: u32, ms: u32, out: *mut usize) -> isize; }
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    pub const SZ: u32 = 1;
    pub const EXPAND: u32 = 2;
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    pub struct Env(isize);
    impl Drop for Env { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
    impl Env {
        pub fn open() -> Result<Env, String> {
            let mut k = 0;
            let r = unsafe { RegOpenKeyExW(HKCU, wide("Environment").as_ptr(), 0, 0x0001 | 0x0002, &mut k) };
            if r == 0 { Ok(Env(k)) } else { Err(format!("환경 값을 열지 못했습니다 ({r})")) }
        }
        /// 없으면 None. 다른 오류 · 글이 아닌 값은 Err (손대지 않기 위해)
        pub fn get(&self, name: &str) -> Result<Option<(u32, String)>, String> {
            let n = wide(name);
            let (mut kind, mut len) = (0u32, 0u32);
            let r = unsafe { RegQueryValueExW(self.0, n.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut len) };
            if r == 2 { return Ok(None); }
            if r != 0 || (kind != SZ && kind != EXPAND) { return Err(format!("{name} 값을 읽지 못했습니다 ({r})")); }
            let mut buf = vec![0u16; (len as usize + 1) / 2 + 1];
            let mut cap = (buf.len() * 2) as u32;
            let r = unsafe { RegQueryValueExW(self.0, n.as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr() as *mut u8, &mut cap) };
            if r != 0 { return Err(format!("{name} 값을 읽지 못했습니다 ({r})")); }
            let mut v = &buf[..(cap as usize / 2).min(buf.len())];
            while let [rest @ .., 0] = v { v = rest; }
            String::from_utf16(v).map(|s| Some((kind, s))).map_err(|_| format!("{name} 값의 글자를 읽지 못했습니다"))
        }
        pub fn set(&self, name: &str, kind: u32, value: &str) -> Result<(), String> {
            let v = wide(value);
            let r = unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, kind, v.as_ptr() as *const u8, (v.len() * 2) as u32) };
            if r == 0 { Ok(()) } else { Err(format!("{name} 값을 바꾸지 못했습니다 ({r})")) }
        }
        pub fn delete(&self, name: &str) { unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()); } }
    }
    /// 열려 있는 프로그램에 환경이 바뀌었다고 알림
    pub fn announce() {
        let what = wide("Environment");
        let mut out = 0;
        unsafe { SendMessageTimeoutW(0xffff, 0x001A, 0, what.as_ptr() as *const c_void, 0x0002, 3000, &mut out); }
    }
}

#[cfg(windows)]
pub fn user_path(pas_home: &Path, add: bool) -> Result<String, String> {
    let env = reg::Env::open()?;
    let dir = pas_home.to_string_lossy().to_string();
    let (kind, cur) = env.get("Path")?.unwrap_or((reg::EXPAND, String::new()));
    // v2.6.21 까지 남긴 PAS_HOME (지울 때만, 우리 값일 때만)
    if !add { if let Ok(Some((_, h))) = env.get("PAS_HOME") { if same(&h, &dir) { env.delete("PAS_HOME"); } } }
    let Some(new) = edit(&cur, &dir, add) else { return Ok(format!("PATH: 이미 {}", if add { "들어 있음" } else { "빠져 있음" })) };
    std::fs::create_dir_all(pas_home).and_then(|_| std::fs::write(pas_home.join("path.bak"), &cur)).map_err(|e| format!("바꾸기 전 PATH를 남기지 못해 그대로 둡니다 ({e})"))?;
    env.set("Path", kind, &new)?;
    reg::announce();
    Ok(format!("PATH: {dir} {}", if add { "더함" } else { "뺌" }))
}
#[cfg(not(windows))]
pub fn user_path(pas_home: &Path, _add: bool) -> Result<String, String> {
    Ok(format!("PATH: 윈도우가 아니라 건너뜀 (필요하면 {} 를 PATH에)", pas_home.display()))
}

#[cfg(test)]
mod tests {
    use super::edit;
    #[test]
    fn only_our_folder_changes() {
        let d = r"C:\Users\김 작가\AppData\Local\PAS";
        for cur in ["", r"C:\도구;%USERPROFILE%\bin", r"C:\a;;C:\b;"] {
            let a = edit(cur, d, true).unwrap();
            assert!(a.starts_with(cur) && a.contains(d), "{a}");
            assert!(edit(&a, d, true).is_none());
            assert_eq!(edit(&a, d, false).unwrap(), cur);
        }
        assert_eq!(edit(r"c:\users\김 작가\appdata\local\pas\;C:\a", d, false).unwrap(), r"C:\a");
    }
}
