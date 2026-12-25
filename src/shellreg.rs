//! 윈도우 연결 — 확장자 연결 · 탐색기 우클릭 메뉴. 무엇을 쓸지는 순수 함수(plan)로, 실제 쓰기는 Reg 하나로 나눔
//! - 모두 HKEY_CURRENT_USER\Software\Classes 아래 (관리자 권한 없이, 이 계정에만). 작가가 설정 창의 단추를 눌렀을 때만 씀
//! - 우리가 만든 키에는 「PASOwner」 값(만든 버전)을 적고, 그 표시가 있는 키만 고치거나 지움
//! - 새 확장자 .folc 는 우리 것이라 두 번 눌러 열기까지 연결 (다른 프로그램이 이미 쓰면 건드리지 않음)
//! - 예전 .pas.json 은 겹확장자라 윈도우에는 .json 임 → 기본 연결을 빼앗지 않고, 이름이 .pas.json 으로 끝날 때만 보이는 우클릭 항목(AppliesTo)과 「연결 프로그램」 목록(OpenWithProgids)만
//! 키 구조: learn.microsoft.com/windows/win32/shell 의 context-menu-handlers · app-registration · fa-file-types · how-to-employ-the-verb-selection-model
use std::path::Path;

pub const BASE: &str = r"Software\Classes";
const SFA: &str = r"Software\Classes\SystemFileAssociations";
pub const PROGID: &str = "PAS.Document.1";
/// 새 확장자의 문서 종류
pub const FOLC: &str = "PAS.Folc.1";
pub const OWNER: &str = "PASOwner";
/// 이름 끝이 .pas.json 인 파일만 (canonical AQS 의 「~>」 = 끝이 같음)
pub const ONLY_PAS: &str = r#"System.FileName:~>".pas.json""#;
const HTML: [&str; 2] = [".html", ".htm"];
const PICS: [&str; 9] = [".jpg", ".jpeg", ".png", ".webp", ".bmp", ".gif", ".tif", ".tiff", ".jfif"];

/// 화면에 보이는 한 줄
pub struct Item { pub id: &'static str, pub name: &'static str, pub about: &'static str, kind: Kind }
enum Kind {
    /// 우클릭 항목: 확장자들 · 키 이름 · 메뉴 글 · 명령(%1 앞) · 여러 파일 · .pas.json 만
    Verb { exts: &'static [&'static str], key: &'static str, label: &'static str, args: &'static str, many: bool, only_pas: bool },
    OpenWith,
    /// .folc 를 두 번 눌러 열기
    Assoc,
}
pub const ITEMS: [Item; 8] = [
    Item { id: "folc.open", name: "PAS 문서(.folc): 두 번 눌러 PAS로 열기", about: "이름이 .folc 로 끝나는 문서가 PAS로 바로 열립니다. .json 과 다른 확장자는 그대로입니다.", kind: Kind::Assoc },
    Item { id: "pas.open", name: "예전 문서(.pas.json): 「PAS로 열기」", about: "이름이 .pas.json 으로 끝나는 파일에만 보입니다. 다른 .json 파일은 그대로입니다.", kind: Kind::Verb { exts: &[".json"], key: "PAS.Open", label: "PAS로 열기", args: "", many: false, only_pas: true } },
    Item { id: "pas.pdf", name: "PAS 문서: 「PDF로 저장」", about: "화면을 켜지 않고 문서 옆에 PDF를 만듭니다.", kind: Kind::Verb { exts: &[".json", ".folc"], key: "PAS.Pdf", label: "PDF로 저장 (PAS)", args: "--do pdf ", many: true, only_pas: true } },
    Item { id: "pas.with", name: "예전 문서(.pas.json): 「연결 프로그램」 목록", about: "우클릭 → 연결 프로그램에 PAS가 나옵니다. .json 의 기본 프로그램은 바꾸지 않습니다.", kind: Kind::OpenWith },
    Item { id: "html.pdf", name: "HTML: 「PDF로 저장」", about: "고른 파일마다 옆에 PDF를 하나씩 만듭니다. 원본은 그대로입니다.", kind: Kind::Verb { exts: &HTML, key: "PAS.Pdf", label: "PDF로 저장 (PAS)", args: "--do pdf ", many: true, only_pas: false } },
    Item { id: "html.join", name: "HTML: 「PDF 하나로 합치기」", about: "여러 개를 고르면 이름 차례로 PDF 하나가 됩니다 (한 번에 100개까지).", kind: Kind::Verb { exts: &HTML, key: "PAS.Join", label: "PDF 하나로 합치기 (PAS)", args: "--do join ", many: true, only_pas: false } },
    Item { id: "pic.join", name: "그림: 「PDF 하나로 합치기」", about: "그림을 이름 차례로 A4 한 장에 하나씩 넣습니다 (가로 · 세로는 그림에 맞춤).", kind: Kind::Verb { exts: &PICS, key: "PAS.Join", label: "PDF 하나로 합치기 (PAS)", args: "--do join ", many: true, only_pas: false } },
    Item { id: "pdf.join", name: "PDF: 「PDF 하나로 합치기」", about: "이미 있는 PDF 여러 개를 이름 차례로 하나로 합칩니다.", kind: Kind::Verb { exts: &[".pdf"], key: "PAS.Join", label: "PDF 하나로 합치기 (PAS)", args: "--do join ", many: true, only_pas: false } },
];
pub fn item(id: &str) -> Option<&'static Item> { ITEMS.iter().find(|i| i.id == id) }

/// 쓸 값 하나 (HKCU 아래). name 이 빈 글이면 키의 (기본값)
#[derive(Debug, Clone, PartialEq)]
pub struct Entry { pub key: String, pub name: String, pub val: String }
fn en(key: &str, name: &str, val: &str) -> Entry { Entry { key: key.into(), name: name.into(), val: val.into() } }

impl Item {
    /// 통째로 우리 것인 키들
    fn own(&self) -> Vec<String> {
        match &self.kind {
            Kind::Verb { exts, key, .. } => exts.iter().map(|e| format!(r"{}\{}\shell\{}", SFA, e, key)).collect(),
            Kind::OpenWith => vec![format!(r"{}\{}", BASE, PROGID)],
            Kind::Assoc => vec![format!(r"{}\{}", BASE, FOLC)],
        }
    }
    /// 남의 것일 수도 있는 키 안에 우리가 넣는 값 (키, 값 이름, 값)
    fn guest(&self) -> Vec<(String, String, String)> {
        match self.kind {
            Kind::OpenWith => vec![(format!(r"{}\.json\OpenWithProgids", BASE), PROGID.into(), String::new())],
            Kind::Assoc => vec![(format!(r"{}\.folc", BASE), String::new(), FOLC.into()), (format!(r"{}\.folc\OpenWithProgids", BASE), FOLC.into(), String::new())],
            _ => vec![],
        }
    }
    fn command(&self, key: &str) -> String { match self.kind { Kind::OpenWith | Kind::Assoc => format!(r"{}\shell\open\command", key), _ => format!(r"{}\command", key) } }
}
/// 이 항목을 켤 때 쓰는 값 모두 (차례대로). exe = 지금 실행 파일
pub fn plan(it: &Item, exe: &str, ver: &str) -> Vec<Entry> {
    let mut v = vec![];
    for k in it.own() {
        // 표시를 가장 먼저: 쓰다 멈춰도 지울 수 있게
        v.push(en(&k, OWNER, ver));
        match &it.kind {
            Kind::Verb { label, args, many, only_pas, .. } => {
                v.push(en(&k, "MUIVerb", label));
                v.push(en(&k, "Icon", &format!("\"{}\",0", exe)));
                v.push(en(&k, "MultiSelectModel", if *many { "Player" } else { "Single" }));
                if *only_pas && k.contains(r"\.json\") { v.push(en(&k, "AppliesTo", ONLY_PAS)); }
                v.push(en(&it.command(&k), "", &format!("\"{}\" {}\"%1\"", exe, args)));
            }
            Kind::OpenWith | Kind::Assoc => {
                v.push(en(&k, "", "PAS 문서"));
                v.push(en(&format!(r"{}\DefaultIcon", k), "", &format!("\"{}\",0", exe)));
                v.push(en(&it.command(&k), "", &format!("\"{}\" \"%1\"", exe)));
            }
        }
    }
    for (k, n, x) in it.guest() { v.push(en(&k, &n, &x)); }
    v
}

/// 레지스트리 (HKCU). 시험에서는 가짜
pub trait Reg {
    fn get(&self, key: &str, name: &str) -> Option<String>;
    fn has(&self, key: &str) -> bool;
    fn set(&mut self, e: &Entry) -> Result<(), String>;
    fn del_value(&mut self, key: &str, name: &str) -> Result<(), String>;
    fn del_tree(&mut self, key: &str) -> Result<(), String>;
    /// 비어 있을 때만 지움 (값도 하위 키도 없음)
    fn del_empty(&mut self, key: &str);
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State { Off, On, /** 우리가 썼지만 다른 자리의 실행 파일 · 일부만 */ Old, /** 같은 이름을 다른 프로그램이 씀 */ Foreign }
/// 명령 글 맨 앞의 실행 파일
pub fn exe_of(cmd: &str) -> Option<&str> { cmd.trim().strip_prefix('"')?.split('"').next().filter(|x| !x.is_empty()) }
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

pub fn state(r: &dyn Reg, it: &Item, exe: &str) -> State {
    // 기본 연결을 다른 프로그램이 이미 쓰고 있으면
    if it.guest().iter().any(|(k, n, x)| n.is_empty() && r.get(k, n).map(|v| !v.is_empty() && !same(&v, x)).unwrap_or(false)) { return State::Foreign; }
    let own = it.own();
    let here: Vec<&String> = own.iter().filter(|k| r.has(k)).collect();
    if here.is_empty() { return State::Off; }
    if here.iter().any(|k| r.get(k, OWNER).is_none()) { return State::Foreign; }
    let all = plan(it, exe, "").iter().filter(|e| e.name != OWNER).all(|e| r.get(&e.key, &e.name).map(|v| same(&v, &e.val)).unwrap_or(false));
    if all { State::On } else { State::Old }
}
pub fn turn_on(r: &mut dyn Reg, it: &Item, exe: &str, ver: &str) -> Result<(), String> {
    if exe.contains('"') || exe.is_empty() { return Err("실행 파일 자리를 알 수 없습니다".into()); }
    if state(r, it, exe) == State::Foreign { return Err("같은 이름의 메뉴를 다른 프로그램이 쓰고 있어 건드리지 않았습니다".into()); }
    for e in plan(it, exe, ver) { r.set(&e)?; }
    Ok(())
}
/// 우리 표시가 있는 키와 우리가 넣은 값만 지움. 지운 뒤 빈 껍데기 키는 비어 있을 때만 정리
pub fn turn_off(r: &mut dyn Reg, it: &Item) -> Result<(), String> {
    // 안쪽 키부터. 기본값은 아직 우리 것일 때만
    for (k, n, x) in it.guest().into_iter().rev() {
        if n.is_empty() && !r.get(&k, &n).map(|v| same(&v, &x)).unwrap_or(false) { continue; }
        r.del_value(&k, &n)?;
        r.del_empty(&k);
        if let Some((up, _)) = k.rsplit_once('\\') { r.del_empty(up); }
    }
    for k in it.own() {
        if !r.has(&k) || r.get(&k, OWNER).is_none() { continue; }
        r.del_tree(&k)?;
        // …\.html\shell → …\.html → SystemFileAssociations 까지, 비어 있을 때만
        let mut up = k.as_str();
        for _ in 0..3 { let Some((u, _)) = up.rsplit_once('\\') else { break }; if u.len() <= BASE.len() { break; } r.del_empty(u); up = u; }
    }
    Ok(())
}
fn ver3(s: &str) -> Vec<u32> { s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).take(3).collect() }
/// 켤 때: 켜 둔 항목이 옛 자리의 PAS를 가리키면 지금 자리로. 옛 파일이 없어졌거나 우리가 더 새 버전일 때만 (옛 버전을 잠깐 켜 본 것으로 바뀌지 않게)
pub fn refresh(r: &mut dyn Reg, exe: &str, ver: &str, there: &dyn Fn(&str) -> bool) -> usize {
    let mut n = 0;
    for it in &ITEMS {
        if state(r, it, exe) != State::Old { continue; }
        let olds: Vec<(Option<String>, String)> = it.own().iter().filter(|k| r.has(k)).map(|k| (r.get(&it.command(k), "").as_deref().and_then(exe_of).map(String::from), r.get(k, OWNER).unwrap_or_default())).collect();
        let ok = olds.iter().all(|(old, by)| match old {
            None => true,
            Some(o) if same(o, exe) => true,
            Some(o) => { let ours = o.rsplit(['\\', '/']).next().unwrap_or("").to_uppercase().starts_with("PAS"); ours && (!there(o) || ver3(by) < ver3(ver)) }
        });
        if ok && turn_on(r, it, exe, ver).is_ok() { n += 1; }
    }
    n
}

// ───────────────────────── 실제 레지스트리 ─────────────────────────
#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(key: isize, sub: *const u16, res: u32, class: *const u16, opt: u32, sam: u32, sec: *const c_void, out: *mut isize, disp: *mut u32) -> i32;
        fn RegOpenKeyExW(key: isize, sub: *const u16, opt: u32, sam: u32, out: *mut isize) -> i32;
        fn RegQueryValueExW(key: isize, name: *const u16, res: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegSetValueExW(key: isize, name: *const u16, res: u32, kind: u32, data: *const u8, len: u32) -> i32;
        fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
        fn RegDeleteTreeW(key: isize, sub: *const u16) -> i32;
        fn RegDeleteKeyW(key: isize, sub: *const u16) -> i32;
        fn RegQueryInfoKeyW(key: isize, class: *mut u16, class_len: *mut u32, res: *mut u32, subs: *mut u32, a: *mut u32, b: *mut u32, vals: *mut u32, c: *mut u32, d: *mut u32, e: *mut u32, f: *mut c_void) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" { fn SHChangeNotify(ev: i32, flags: u32, a: *const c_void, b: *const c_void); }
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    const READ: u32 = 0x0002_0019;
    const WRITE: u32 = 0x0002_0006;
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    struct Key(isize);
    impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
    fn open(k: &str, sam: u32) -> Option<Key> { let mut h = 0; if unsafe { RegOpenKeyExW(HKCU, w(k).as_ptr(), 0, sam, &mut h) } == 0 { Some(Key(h)) } else { None } }
    pub struct Hkcu;
    impl Reg for Hkcu {
        fn get(&self, key: &str, name: &str) -> Option<String> {
            let k = open(key, READ)?;
            let n = w(name);
            let (mut kind, mut len) = (0u32, 0u32);
            if unsafe { RegQueryValueExW(k.0, n.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut len) } != 0 { return None; }
            let mut b = vec![0u16; len as usize / 2 + 2];
            let mut cap = (b.len() * 2) as u32;
            if unsafe { RegQueryValueExW(k.0, n.as_ptr(), std::ptr::null_mut(), &mut kind, b.as_mut_ptr() as *mut u8, &mut cap) } != 0 { return None; }
            let v = b.get(..cap as usize / 2).unwrap_or(&[]);
            Some(String::from_utf16_lossy(v).trim_end_matches('\0').to_string())
        }
        fn has(&self, key: &str) -> bool { open(key, READ).is_some() }
        fn set(&mut self, e: &Entry) -> Result<(), String> {
            let mut h = 0;
            let r = unsafe { RegCreateKeyExW(HKCU, w(&e.key).as_ptr(), 0, std::ptr::null(), 0, WRITE, std::ptr::null(), &mut h, std::ptr::null_mut()) };
            if r != 0 { return Err(format!("윈도우 설정에 쓰지 못했습니다 (오류 {})", r)); }
            let k = Key(h);
            let v = w(&e.val);
            let r = unsafe { RegSetValueExW(k.0, w(&e.name).as_ptr(), 0, 1, v.as_ptr() as *const u8, (v.len() * 2) as u32) };
            if r == 0 { Ok(()) } else { Err(format!("윈도우 설정에 쓰지 못했습니다 (오류 {})", r)) }
        }
        fn del_value(&mut self, key: &str, name: &str) -> Result<(), String> {
            let Some(k) = open(key, READ | WRITE) else { return Ok(()) };
            match unsafe { RegDeleteValueW(k.0, w(name).as_ptr()) } { 0 | 2 => Ok(()), r => Err(format!("윈도우 설정을 지우지 못했습니다 (오류 {})", r)) }
        }
        fn del_tree(&mut self, key: &str) -> Result<(), String> {
            if !tree_ok(key) { return Err("우리 것이 아닌 설정이라 지우지 않았습니다".into()); }
            match unsafe { RegDeleteTreeW(HKCU, w(key).as_ptr()) } { 0 | 2 => Ok(()), r => Err(format!("윈도우 설정을 지우지 못했습니다 (오류 {})", r)) }
        }
        fn del_empty(&mut self, key: &str) {
            let (mut s, mut v) = (1u32, 1u32);
            let nu = std::ptr::null_mut::<u32>();
            {
                let Some(k) = open(key, READ) else { return };
                if unsafe { RegQueryInfoKeyW(k.0, std::ptr::null_mut(), nu, nu, &mut s, nu, nu, &mut v, nu, nu, nu, std::ptr::null_mut()) } != 0 { return; }
            }
            if s == 0 && v == 0 && key.len() > BASE.len() + 1 { unsafe { RegDeleteKeyW(HKCU, w(key).as_ptr()); } }
        }
    }
    /// 탐색기에 알림 (SHCNE_ASSOCCHANGED)
    pub fn announce() { unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()); } }
}
/// 통째로 지워도 되는 키: Software\Classes 아래이고 마지막 이름이 PAS. 로 시작
fn tree_ok(key: &str) -> bool { key.starts_with(&format!(r"{}\", BASE)) && key.rsplit('\\').next().map(|l| l.starts_with("PAS.")).unwrap_or(false) }

/// 시험용 가짜 레지스트리 (파일이 있으면 거기에 적음)
#[derive(Default)]
pub struct Fake { pub m: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>, pub file: Option<std::path::PathBuf> }
impl Fake {
    pub fn at(p: &Path) -> Fake { Fake { m: std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(), file: Some(p.into()) } }
    fn keep(&self) { if let Some(f) = &self.file { let _ = std::fs::write(f, serde_json::to_string_pretty(&self.m).unwrap_or_default()); } }
}
impl Reg for Fake {
    fn get(&self, key: &str, name: &str) -> Option<String> { self.m.get(key)?.get(name).cloned() }
    fn has(&self, key: &str) -> bool { let sub = format!(r"{}\", key); self.m.keys().any(|k| k == key || k.starts_with(&sub)) }
    fn set(&mut self, e: &Entry) -> Result<(), String> { self.m.entry(e.key.clone()).or_default().insert(e.name.clone(), e.val.clone()); self.keep(); Ok(()) }
    fn del_value(&mut self, key: &str, name: &str) -> Result<(), String> { if let Some(k) = self.m.get_mut(key) { k.remove(name); } self.keep(); Ok(()) }
    fn del_tree(&mut self, key: &str) -> Result<(), String> { if !tree_ok(key) { return Err("우리 것이 아님".into()); } let sub = format!(r"{}\", key); self.m.retain(|k, _| k != key && !k.starts_with(&sub)); self.keep(); Ok(()) }
    fn del_empty(&mut self, key: &str) { let sub = format!(r"{}\", key); if self.m.get(key).map(|v| v.is_empty()).unwrap_or(false) && !self.m.keys().any(|k| k.starts_with(&sub)) { self.m.remove(key); self.keep(); } }
}

/// 이 PC의 레지스트리. 윈도우가 아니면 없음 (시험은 PAS_FAKE_REG=<파일>)
pub fn open() -> Option<Box<dyn Reg>> {
    #[cfg(windows)]
    { Some(Box::new(win::Hkcu)) }
    #[cfg(not(windows))]
    { std::env::var_os("PAS_FAKE_REG").map(|p| Box::new(Fake::at(Path::new(&p))) as Box<dyn Reg>) }
}
pub fn announce() {
    #[cfg(windows)]
    win::announce();
}
/// 레지스트리에 적을 실행 파일 길 (\\?\ 를 뗌)
pub fn my_exe() -> String { std::env::current_exe().map(|e| e.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = r"C:\Dev\포트폴리오\05_프로그램 제작(GUI_EXE)\PAS_포트폴리오.exe";
    const B: &str = r"D:\새 폴더\PAS_포트폴리오.exe";
    fn other() -> Fake {
        let mut r = Fake::default();
        for (k, n, v) in [(r"Software\Classes\.json", "", "VSCode.json"), (r"Software\Classes\.json\OpenWithProgids", "VSCode.json", ""), (r"Software\Classes\SystemFileAssociations\.html\shell\Acrobat", "", "Adobe PDF로 변환"), (r"Software\Classes\SystemFileAssociations\.html\shell\Acrobat\command", "", "x")] { r.set(&en(k, n, v)).unwrap(); }
        r
    }
    #[test]
    fn all_on_then_off_leaves_others_untouched() {
        let mut r = other();
        let before = r.m.clone();
        for it in &ITEMS { assert_eq!(state(&r, it, A), State::Off, "{}", it.id); turn_on(&mut r, it, A, "2.6.23").unwrap(); assert_eq!(state(&r, it, A), State::On, "{}", it.id); }
        // .json 의 기본 연결은 그대로
        assert_eq!(r.get(r"Software\Classes\.json", "").unwrap(), "VSCode.json");
        assert!(r.m.keys().all(|k| k.starts_with(r"Software\Classes\")));
        for it in &ITEMS { turn_off(&mut r, it).unwrap(); }
        assert_eq!(r.m, before);
    }
    #[test]
    fn folc_opens_with_us_unless_taken() {
        let it = item("folc.open").unwrap();
        let mut r = Fake::default();
        turn_on(&mut r, it, A, "2.6.25").unwrap();
        assert_eq!(r.get(r"Software\Classes\.folc", "").unwrap(), FOLC);
        assert_eq!(r.get(r"Software\Classes\PAS.Folc.1\shell\open\command", "").unwrap(), format!("\"{}\" \"%1\"", A));
        // 그 뒤에 다른 프로그램이 가져갔으면 끌 때 그 값은 그대로
        r.set(&en(r"Software\Classes\.folc", "", "Other.App")).unwrap();
        assert_eq!(state(&r, it, A), State::Foreign);
        assert!(turn_on(&mut r, it, A, "2.6.25").is_err());
        turn_off(&mut r, it).unwrap();
        assert_eq!(r.get(r"Software\Classes\.folc", "").unwrap(), "Other.App");
        assert!(!r.has(r"Software\Classes\PAS.Folc.1"));
    }
    #[test]
    fn json_verbs_only_for_pas_docs() {
        for it in &ITEMS { for e in plan(it, A, "1") { if e.key.contains(r"\.json\shell\") && e.name == "MUIVerb" { assert_eq!(plan(it, A, "1").iter().find(|x| x.key == e.key && x.name == "AppliesTo").unwrap().val, ONLY_PAS); } } }
        assert!(!ITEMS.iter().flat_map(|i| plan(i, A, "1")).any(|e| e.key == r"Software\Classes\.json"));
    }
    #[test]
    fn commands_quote_paths() {
        let c = plan(item("html.join").unwrap(), A, "1").into_iter().find(|e| e.key.ends_with(r".htm\shell\PAS.Join\command")).unwrap();
        assert_eq!(c.val, format!("\"{}\" --do join \"%1\"", A));
        assert_eq!(exe_of(&c.val), Some(A));
        let many = |id| plan(item(id).unwrap(), A, "1").into_iter().find(|e| e.name == "MultiSelectModel").unwrap().val;
        assert_eq!((many("html.join").as_str(), many("pas.open").as_str()), ("Player", "Single"));
    }
    #[test]
    fn foreign_key_is_never_touched() {
        let mut r = Fake::default();
        let k = r"Software\Classes\SystemFileAssociations\.pdf\shell\PAS.Join";
        r.set(&en(k, "", "남의 것")).unwrap();
        let before = r.m.clone();
        let it = item("pdf.join").unwrap();
        assert_eq!(state(&r, it, A), State::Foreign);
        assert!(turn_on(&mut r, it, A, "1").is_err()); turn_off(&mut r, it).unwrap();
        assert_eq!(r.m, before);
        assert!(r.del_tree(r"Software\Classes\.pdf").is_err() && r.del_tree(r"Software\PAS.x").is_err());
    }
    #[test]
    fn moved_program_is_followed() {
        let it = item("html.pdf").unwrap();
        let mut r = Fake::default();
        assert_eq!(refresh(&mut r, B, "2.6.24", &|_| false), 0, "켜 둔 것이 없으면 아무것도 쓰지 않음");
        assert!(r.m.is_empty());
        turn_on(&mut r, it, A, "PAS v2.6.23").unwrap();
        assert_eq!(state(&r, it, B), State::Old);
        assert_eq!(refresh(&mut r, B, "PAS v2.6.22", &|_| true), 0, "더 옛 버전을 켜 본 것");
        assert_eq!(refresh(&mut r, B, "PAS v2.6.23", &|_| true), 0, "같은 버전의 사본");
        assert_eq!(refresh(&mut r, B, "PAS v2.6.24", &|_| true), 1);
        assert_eq!(state(&r, it, B), State::On);
        assert_eq!(refresh(&mut r, A, "PAS v2.6.20", &|_| false), 1, "옛 파일이 없어졌으면 버전과 상관없이");
        // 남의 실행 파일로 바뀌어 있으면 두지 않고 그대로
        r.set(&en(r"Software\Classes\SystemFileAssociations\.html\shell\PAS.Pdf\command", "", "\"C:\\other.exe\" \"%1\"")).unwrap();
        assert_eq!(refresh(&mut r, B, "PAS v3.0.0", &|_| false), 0);
    }
}
