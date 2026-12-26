//! 윈도우와 닿는 작은 일들: 검은 창 떼기 · 알림 창 · 작업 표시줄 알림 · 탐색기에서 골라 보이기 · 켜진 창 앞으로 · 바로가기
//! 윈도우가 아니면 아무것도 하지 않거나(시험) 비슷한 일을 함
use std::path::{Path, PathBuf};

pub const LINK: &str = "PAS 포트폴리오.lnk";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Desktop, Start }

#[cfg(windows)]
mod win {
    use super::Spot;
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    type P = *mut c_void;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct Nid { size: u32, hwnd: P, id: u32, flags: u32, msg: u32, icon: P, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], ver: u32, title: [u16; 64], info_flags: u32, guid: Guid, balloon: P }
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(std::mem::size_of::<Nid>() == 976);
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
        fn GetConsoleWindow() -> P;
        fn SetStdHandle(which: u32, h: P) -> i32;
        fn GetModuleHandleW(n: *const u16) -> P;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(w: P, text: *const u16, title: *const u16, kind: u32) -> i32;
        fn SetProcessDPIAware() -> i32;
        fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: P, menu: P, inst: P, param: P) -> P;
        fn DestroyWindow(w: P) -> i32;
        fn LoadIconW(i: P, n: *const u16) -> P;
        fn EnumWindows(f: unsafe extern "system" fn(P, isize) -> i32, l: isize) -> i32;
        fn GetWindowTextW(w: P, b: *mut u16, n: i32) -> i32;
        fn IsWindowVisible(w: P) -> i32;
        fn IsIconic(w: P) -> i32;
        fn ShowWindow(w: P, n: i32) -> i32;
        fn SetForegroundWindow(w: P) -> i32;
        fn GetForegroundWindow() -> P;
        fn GetWindowRect(w: P, r: *mut [i32; 4]) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(m: u32, d: *mut Nid) -> i32;
        fn ExtractIconW(i: P, exe: *const u16, n: u32) -> P;
        fn SHCreateItemFromParsingName(p: *const u16, ctx: P, iid: *const Guid, out: *mut P) -> i32;
        fn SHGetPathFromIDListW(id: P, out: *mut u16) -> i32;
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: P, out: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(r: P, how: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(c: *const Guid, outer: P, ctx: u32, iid: *const Guid, out: *mut P) -> i32;
        fn CoTaskMemFree(p: P);
    }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn wp(p: &Path) -> Vec<u16> { use std::os::windows::ffi::OsStrExt; p.as_os_str().encode_wide().chain([0]).collect() }
    fn from_w(p: *const u16) -> PathBuf {
        use std::os::windows::ffi::OsStringExt;
        if p.is_null() { return PathBuf::new(); }
        // SAFETY: 윈도우가 0으로 끝나는 글을 줌
        unsafe { let mut n = 0; while *p.add(n) != 0 { n += 1; } std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)).into() }
    }
    fn put(to: &mut [u16], s: &str) { let n = to.len().saturating_sub(1); for (a, b) in to.iter_mut().zip(s.encode_utf16().take(n)) { *a = b; } }

    /// 검은 창에서 떨어짐 (이 프로그램만 쓰던 창이면 닫힘). 뒤에 적는 글은 기록 파일로
    pub fn drop_console(log: Option<&Path>) {
        use std::os::windows::io::IntoRawHandle;
        unsafe {
            if GetConsoleWindow().is_null() { return; }
            for which in [-11i32 as u32, -12i32 as u32] {
                let h = log.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(|f| f.into_raw_handle() as P).unwrap_or(std::ptr::null_mut());
                SetStdHandle(which, h);
            }
            SetStdHandle(-10i32 as u32, std::ptr::null_mut());
            FreeConsole();
        }
    }
    pub fn say(title: &str, text: &str, bad: bool) { unsafe { SetProcessDPIAware(); MessageBoxW(std::ptr::null_mut(), w(text).as_ptr(), w(title).as_ptr(), if bad { 0x30 } else { 0x40 } | 0x0001_0000); } }

    pub struct Tray { d: Box<Nid> }
    impl Tray {
        pub fn new(tip: &str) -> Option<Tray> {
            unsafe {
                // 알림을 달아 둘, 보이지 않는 창 (HWND_MESSAGE)
                let h = CreateWindowExW(0, w("STATIC").as_ptr(), w("PAS").as_ptr(), 0, 0, 0, 0, 0, -3isize as P, std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null_mut());
                if h.is_null() { return None; }
                let exe = std::env::current_exe().ok().map(|e| wp(&e)).unwrap_or_default();
                let mut icon = if exe.is_empty() { std::ptr::null_mut() } else { ExtractIconW(std::ptr::null_mut(), exe.as_ptr(), 0) };
                if icon as usize <= 1 { icon = LoadIconW(std::ptr::null_mut(), 32512usize as *const u16); }
                let mut d = Box::new(std::mem::zeroed::<Nid>());
                d.size = std::mem::size_of::<Nid>() as u32; d.hwnd = h; d.id = 1; d.flags = 0x2 | 0x4; d.icon = icon;
                put(&mut d.tip, tip);
                if Shell_NotifyIconW(0, &mut *d) == 0 { DestroyWindow(h); return None; }
                Some(Tray { d })
            }
        }
        pub fn show(&mut self, title: &str, text: &str) {
            self.d.title = [0; 64]; self.d.info = [0; 256];
            put(&mut self.d.title, title); put(&mut self.d.info, text);
            self.d.flags = 0x2 | 0x4 | 0x10; self.d.info_flags = 1;
            unsafe { Shell_NotifyIconW(1, &mut *self.d); }
        }
    }
    impl Drop for Tray { fn drop(&mut self) { unsafe { Shell_NotifyIconW(2, &mut *self.d); DestroyWindow(self.d.hwnd); } } }

    pub fn reveal(p: &Path) -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        let s = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        // 탐색기는 /select,"길" 꼴만 바르게 읽음 (전체를 따옴표로 묶으면 빈칸 · 쉼표가 든 길에서 어긋남)
        std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", s)).spawn().map(|_| ())
    }
    pub fn open_dir(d: &Path) -> std::io::Result<()> { std::process::Command::new("explorer.exe").arg(d.to_string_lossy().trim_start_matches(r"\\?\")).spawn().map(|_| ()) }
    /// 검은 창을 보이지 않게 (떼지는 않음 — 뒤에 부르는 명령줄 프로그램이 새 검은 창을 띄우지 않게). 윈도우 터미널은 아래로 내려감
    pub fn hide_console() { unsafe { let h = GetConsoleWindow(); if !h.is_null() { ShowWindow(h, 0); } } }
    /// 제목이 title로 시작하는 창을 앞으로. 돌려줌 = 그런 창이 있었는가
    pub fn bring_front(title: &str) -> bool {
        struct Find { want: String, hit: P }
        unsafe extern "system" fn each(h: P, l: isize) -> i32 {
            let f = &mut *(l as *mut Find);
            let mut b = [0u16; 512];
            let n = GetWindowTextW(h, b.as_mut_ptr(), 512).max(0) as usize;
            if IsWindowVisible(h) != 0 && String::from_utf16_lossy(b.get(..n).unwrap_or(&[])).starts_with(&f.want) { f.hit = h; return 0; }
            1
        }
        let mut f = Find { want: title.into(), hit: std::ptr::null_mut() };
        unsafe {
            EnumWindows(each, &mut f as *mut Find as isize);
            if f.hit.is_null() { return false; }
            if IsIconic(f.hit) != 0 { ShowWindow(f.hit, 9); }
            SetForegroundWindow(f.hit); // 윈도우가 막으면 작업 표시줄에서 깜박임
            true
        }
    }

    const DESKTOP: Guid = Guid(0xB4BFCC3A, 0xDB2C, 0x424C, [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41]);
    const PROGRAMS: Guid = Guid(0xA77F5D77, 0x2E2B, 0x44C3, [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51]);
    const SHELL_LINK: Guid = Guid(0x0002_1401, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const I_LINK: Guid = Guid(0x0002_14F9, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const I_FILE: Guid = Guid(0x0000_010B, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const DOCUMENTS: Guid = Guid(0xFDD39AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]);
    /// 바탕화면 · 시작 메뉴의 진짜 자리 (OneDrive로 옮겨져 있어도)
    pub fn folder(s: Spot) -> Option<PathBuf> { known(if s == Spot::Desktop { DESKTOP } else { PROGRAMS }) }
    /// 「문서」 폴더의 진짜 자리
    pub fn documents() -> Option<PathBuf> { known(DOCUMENTS) }
    fn known(id: Guid) -> Option<PathBuf> {
        unsafe {
            let mut p = std::ptr::null_mut();
            let r = SHGetKnownFolderPath(&id, 0, std::ptr::null_mut(), &mut p);
            let o = if r == 0 { Some(from_w(p)) } else { None };
            CoTaskMemFree(p as P);
            o.filter(|p| !p.as_os_str().is_empty())
        }
    }
    /// COM 물건 하나: 쓰고 나면 놓음
    struct Com(P);
    impl Drop for Com { fn drop(&mut self) { unsafe { let f: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(self.at(2)); f(self.0); } } }
    impl Com {
        /// 함수표의 n번째
        unsafe fn at(&self, n: usize) -> P { *(*(self.0 as *const *const P)).add(n) }
        unsafe fn text(&self, n: usize, v: &[u16]) -> i32 { let f: unsafe extern "system" fn(P, *const u16) -> i32 = std::mem::transmute(self.at(n)); f(self.0, v.as_ptr()) }
        unsafe fn query(&self, iid: &Guid) -> Option<Com> { let f: unsafe extern "system" fn(P, *const Guid, *mut P) -> i32 = std::mem::transmute(self.at(0)); let mut o = std::ptr::null_mut(); if f(self.0, iid, &mut o) >= 0 && !o.is_null() { Some(Com(o)) } else { None } }
    }
    const FILE_OPEN: Guid = Guid(0xDC1C5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
    const I_FILE_OPEN: Guid = Guid(0xD57C7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
    const I_ITEM: Guid = Guid(0x43826D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);
    /// 윈도우 폴더 고르기 창. None = 취소
    pub fn pick_dir(title: &str, at: &Path) -> Result<Option<PathBuf>, String> {
        unsafe {
            SetProcessDPIAware();
            let init = CoInitializeEx(std::ptr::null_mut(), 2);
            // 브라우저 창 뒤에 숨지 않게: 보이지 않는 「늘 위」 창을 주인으로 (브라우저 창을 주인으로 삼으면 창이 떠 있는 동안 브라우저가 굳음)
            let mut r = [0i32; 4]; GetWindowRect(GetForegroundWindow(), &mut r);
            let own = CreateWindowExW(0x8 | 0x80, w("STATIC").as_ptr(), w("PAS").as_ptr(), 0x8000_0000, (r[0] + r[2]) / 2, (r[1] + r[3]) / 2, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null_mut());
            if !own.is_null() { ShowWindow(own, 5); SetForegroundWindow(own); }
            let out = (|| {
                let fail = |n: i32| format!("윈도우 폴더 창을 띄우지 못했습니다 ({:08X})", n);
                let mut o = std::ptr::null_mut();
                let c = CoCreateInstance(&FILE_OPEN, std::ptr::null_mut(), 1, &I_FILE_OPEN, &mut o);
                if c < 0 || o.is_null() { return Err(fail(c)); }
                let d = Com(o);
                // IFileDialog: 3 Show · 9 SetOptions · 10 GetOptions · 12 SetFolder · 17 SetTitle · 18 SetOkButtonLabel · 20 GetResult
                let get: unsafe extern "system" fn(P, *mut u32) -> i32 = std::mem::transmute(d.at(10));
                let set: unsafe extern "system" fn(P, u32) -> i32 = std::mem::transmute(d.at(9));
                let mut f = 0; get(d.0, &mut f);
                let c = set(d.0, f | 0x20 | 0x40 | 0x800 | 0x8); // 폴더만 · 진짜 파일 자리만 · 있는 것만
                if c < 0 { return Err(fail(c)); }
                d.text(17, &w(title)); d.text(18, &w("이 폴더로"));
                let mut it = std::ptr::null_mut();
                if SHCreateItemFromParsingName(w(at.to_string_lossy().trim_start_matches(r"\\?\")).as_ptr(), std::ptr::null_mut(), &I_ITEM, &mut it) >= 0 && !it.is_null() { let it = Com(it); let sf: unsafe extern "system" fn(P, P) -> i32 = std::mem::transmute(d.at(12)); sf(d.0, it.0); }
                let show: unsafe extern "system" fn(P, P) -> i32 = std::mem::transmute(d.at(3));
                let c = show(d.0, own);
                if c as u32 == 0x8007_04C7 { return Ok(None); }
                if c < 0 { return Err(fail(c)); }
                let res: unsafe extern "system" fn(P, *mut P) -> i32 = std::mem::transmute(d.at(20));
                let mut it = std::ptr::null_mut(); let c = res(d.0, &mut it);
                if c < 0 || it.is_null() { return Err(fail(c)); }
                let it = Com(it);
                let name: unsafe extern "system" fn(P, u32, *mut *mut u16) -> i32 = std::mem::transmute(it.at(5));
                let mut s = std::ptr::null_mut(); let c = name(it.0, 0x8005_8000, &mut s);
                if c < 0 || s.is_null() { return Err("이 자리는 폴더 길이 없어 쓸 수 없습니다. 내 컴퓨터의 폴더를 골라 주세요".into()); }
                let p = from_w(s); CoTaskMemFree(s as P);
                Ok(Some(p))
            })();
            if !own.is_null() { DestroyWindow(own); }
            if init >= 0 { CoUninitialize(); }
            out
        }
    }
    fn with_link<R>(f: impl FnOnce(&Com, &Com) -> Option<R>) -> Option<R> {
        unsafe {
            let init = CoInitializeEx(std::ptr::null_mut(), 2);
            let r = (|| {
                let mut o = std::ptr::null_mut();
                if CoCreateInstance(&SHELL_LINK, std::ptr::null_mut(), 1, &I_LINK, &mut o) < 0 || o.is_null() { return None; }
                let link = Com(o);
                let file = link.query(&I_FILE)?;
                f(&link, &file)
            })();
            if init >= 0 { CoUninitialize(); }
            r
        }
    }
    // IShellLinkW: 3 GetPath · 7 SetDescription · 9 SetWorkingDirectory · 17 SetIconLocation · 20 SetPath / IPersistFile: 5 Load · 6 Save
    pub fn write_link(at: &Path, exe: &Path) -> bool {
        with_link(|l, f| unsafe {
            let e = wp(exe);
            if l.text(20, &e) < 0 { return None; }
            l.text(7, &w("PAS 포트폴리오 편집"));
            if let Some(d) = exe.parent() { l.text(9, &wp(d)); }
            let icon: unsafe extern "system" fn(P, *const u16, i32) -> i32 = std::mem::transmute(l.at(17)); icon(l.0, e.as_ptr(), 0);
            let save: unsafe extern "system" fn(P, *const u16, i32) -> i32 = std::mem::transmute(f.at(6));
            if save(f.0, wp(at).as_ptr(), 1) >= 0 { Some(()) } else { None }
        }).is_some()
    }
    pub fn read_link(at: &Path) -> Option<PathBuf> {
        with_link(|l, f| unsafe {
            let load: unsafe extern "system" fn(P, *const u16, u32) -> i32 = std::mem::transmute(f.at(5));
            if load(f.0, wp(at).as_ptr(), 0) < 0 { return None; }
            let mut b = [0u16; 1024];
            let get: unsafe extern "system" fn(P, *mut u16, i32, P, u32) -> i32 = std::mem::transmute(l.at(3));
            // 4 = SLGP_RAWPATH
            if get(l.0, b.as_mut_ptr(), 1023, std::ptr::null_mut(), 4) < 0 { return None; }
            let p = from_w(b.as_ptr());
            // 이 PC의 글자표에 없는 글자는 ? 로 옴 (길에는 ? 가 있을 수 없음) → 탐색기의 자리 표에서 다시 읽음
            if !p.as_os_str().is_empty() && !p.to_string_lossy().trim_start_matches(r"\\?\").contains('?') { return Some(p); }
            let ids: unsafe extern "system" fn(P, *mut P) -> i32 = std::mem::transmute(l.at(4));
            let mut id = std::ptr::null_mut();
            if ids(l.0, &mut id) < 0 || id.is_null() { return Some(p).filter(|p| !p.as_os_str().is_empty()); }
            let mut q = [0u16; 1024];
            let ok = SHGetPathFromIDListW(id, q.as_mut_ptr()) != 0;
            CoTaskMemFree(id);
            Some(if ok { from_w(q.as_ptr()) } else { p }).filter(|p| !p.as_os_str().is_empty())
        })
    }
}
#[cfg(not(windows))]
mod win {
    use super::Spot;
    use std::path::{Path, PathBuf};
    pub fn drop_console(_: Option<&Path>) {}
    pub fn say(title: &str, text: &str, _: bool) { super::note(&format!("[알림] {}: {}", title, text)); }
    pub struct Tray;
    impl Tray { pub fn new(_: &str) -> Option<Tray> { Some(Tray) } pub fn show(&mut self, title: &str, text: &str) { super::note(&format!("[표시줄] {}: {}", title, text)); } }
    pub fn reveal(p: &Path) -> std::io::Result<()> { super::note(&format!("[탐색기] {}", p.display())); if std::env::var_os("PAS_NO_BROWSER").is_some() { return Ok(()); } std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn().map(|_| ()) }
    pub fn open_dir(d: &Path) -> std::io::Result<()> { super::note(&format!("[탐색기] {}", d.display())); if std::env::var_os("PAS_NO_BROWSER").is_some() { return Ok(()); } std::process::Command::new("xdg-open").arg(d).spawn().map(|_| ()) }
    pub fn hide_console() { super::note(&format!("[검은 창 숨김]")); }
    pub fn bring_front(_: &str) -> bool { false }
    /// 시험: PAS_PICK_DIR 에 적힌 폴더를 고른 것으로 (없으면 취소)
    pub fn pick_dir(title: &str, at: &Path) -> Result<Option<PathBuf>, String> { super::note(&format!("[폴더 창] {} ({})", title, at.display())); Ok(std::env::var_os("PAS_PICK_DIR").and_then(|f| std::fs::read_to_string(f).ok()).map(|t| PathBuf::from(t.trim())).filter(|p| !p.as_os_str().is_empty())) }
    pub fn folder(s: Spot) -> Option<PathBuf> { std::env::var_os("PAS_FAKE_LINKS").map(|p| PathBuf::from(p).join(if s == Spot::Desktop { "바탕화면" } else { "시작" })) }
    pub fn documents() -> Option<PathBuf> { std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents")) }
    pub fn write_link(at: &Path, exe: &Path) -> bool { std::fs::write(at, exe.to_string_lossy().as_bytes()).is_ok() }
    pub fn read_link(at: &Path) -> Option<PathBuf> { std::fs::read_to_string(at).ok().map(PathBuf::from) }
}
pub use win::{bring_front, documents, drop_console, hide_console, open_dir, pick_dir, reveal, say, Tray};

/// 한 줄 알림. println! 은 적을 곳이 가득 차면 프로그램을 멈춤
pub fn note(s: &str) { use std::io::Write; let _ = writeln!(std::io::stdout(), "{}", s); }
fn ours(target: &Path) -> bool { target.to_string_lossy().rsplit(['\\', '/']).next().map(|n| n.to_uppercase().starts_with("PAS")).unwrap_or(false) }
/// 바로가기 상태: None = 이 PC에서는 못 함, Some(None) = 없음, Some(Some((길, 우리 것인가)))
pub fn link(s: Spot) -> Option<Option<(PathBuf, bool)>> {
    let f = win::folder(s)?.join(LINK);
    if !f.exists() { return Some(None); }
    let t = win::read_link(&f).unwrap_or_default();
    let mine = ours(&t);
    Some(Some((t, mine)))
}
pub fn link_on(s: Spot, exe: &Path) -> Result<(), String> {
    let d = win::folder(s).ok_or("바로가기를 둘 자리를 찾지 못했습니다")?;
    if let Some(Some((_, false))) = link(s) { return Err(format!("같은 이름의 바로가기 「{}」가 이미 있어 바꾸지 않았습니다", LINK.trim_end_matches(".lnk"))); }
    std::fs::create_dir_all(&d).map_err(|e| crate::fsname::why(&e, &d))?;
    if win::write_link(&d.join(LINK), exe) { Ok(()) } else { Err("바로가기를 만들지 못했습니다".into()) }
}
pub fn link_off(s: Spot) -> Result<(), String> {
    match link(s) {
        Some(Some((_, true))) => { let p = win::folder(s).ok_or("자리를 찾지 못했습니다")?.join(LINK); std::fs::remove_file(&p).map_err(|e| crate::fsname::why(&e, &p)) }
        _ => Ok(()),
    }
}
