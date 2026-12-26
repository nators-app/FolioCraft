//! v2.6.13 업데이터 — 작가님 말씀 「EXE 파일 하나만 두고 … 업데이트 내용이 올라오면 프로그램이 인식해서 업데이트 파일을 실행하는 업데이터 장치」
//! 폴더 (작가님 말씀 「_Old에 안쓰는 올드 파일은 모아놔줘 · _Update 에 최종 업데이트 파일 5개만(커밋지점 대용)」):
//!   05_프로그램 제작(GUI_EXE)\PAS_포트폴리오.exe      ← 작가님이 켜는 실행 파일 하나
//!   05_프로그램 제작(GUI_EXE)\_Update\PAS_v2.6.13_1221-0330.exe …  ← 클로드가 넣는 업데이트 (가장 새 것 5개만 남김)
//!   05_프로그램 제작(GUI_EXE)\_Old\                     ← 쓰지 않는 옛 파일 (지우지 않고 모아 둠)
//! - 켜진 PAS가 15초마다 _Update 를 봄: 지금 판보다 높거나, 같은 판이라도 내용이 다른 가장 새 파일이 있으면 「새 버전」
//! - 화면 알림 「저장하고 새 버전으로」 → 자동 저장 → 지금 실행 파일을 _Old 로 옮기고(켜져 있어도 옮겨짐) 새 버전을 그 자리에 복사
//!   → 새 버전을 같은 화면 자리(포트)로 켜고 옛 버전은 닫힘 → 화면이 스스로 다시 불러옴 (고친 내용은 브라우저에 남아 그대로)
//! v2.6.20 안전하게 바꾸기
//! - 이름이 PAS_v0.0.0_… 꼴이고, 끝까지 온전하고, 화면 프로그램인 파일만. 지금보다 높은 버전(같으면 더 늦게 만든 것)만 권함
//! - 임시 이름에 다 쓴 뒤 바꾸고, 새 본체가 대답하는 것을 확인한 다음에야 옛 본체가 꺼짐. 아니면 원래대로 되돌림
//! - _Update 에 6개 넘게 쌓이면 오래된 것부터 _Old 로 옮김 (지우지 않음)
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const EXE: &str = "PAS_포트폴리오.exe";
pub const KEEP: usize = 5;

fn fnv(b: &[u8]) -> u64 { let mut h: u64 = 0xcbf29ce484222325; for x in b { h ^= *x as u64; h = h.wrapping_mul(0x100000001b3); } h }
fn ver_of(s: &str) -> Option<(u32, u32, u32)> {
    let i = s.find(|c: char| c.is_ascii_digit())?;
    let mut it = s[i..].split(|c: char| !c.is_ascii_digit()).map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}
/// 업데이트 파일 이름: `PAS_v2.6.20.exe` · `PAS_v2.6.20_1226-0930.exe` 꼴만 (날짜가 든 다른 파일을 버전으로 읽지 않게)
fn name_ver(stem: &str) -> Option<(u32, u32, u32)> {
    let v = stem.strip_prefix("PAS_v")?.split('_').next()?;
    let n: Vec<u32> = v.split('.').map(|x| if x.bytes().all(|c| c.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<_>>()?;
    if n.len() == 3 { Some((n[0], n[1], n[2])) } else { None }
}
/// 실행 파일이 끝까지 있는가: 머리에 적힌 조각들이 파일 안에 다 들어 있는지 (반쯤 복사 · 0바이트를 거름)
pub fn whole(b: &[u8]) -> bool {
    let u = |at: usize, n: usize| -> Option<u64> { let s = b.get(at..at.checked_add(n)?)?; Some(s.iter().rev().fold(0u64, |a, x| (a << 8) | *x as u64)) };
    let inside = |off: u64, len: u64| off.checked_add(len).map(|e| e <= b.len() as u64).unwrap_or(false);
    let check = || -> Option<bool> {
        if b.starts_with(b"MZ") {
            let pe = u(0x3c, 4)? as usize;
            if b.get(pe..pe.checked_add(4)?)? != b"PE\0\0" { return Some(false); }
            let (n, opt) = (u(pe + 6, 2)? as usize, u(pe + 20, 2)? as usize);
            let mut ok = n > 0;
            for i in 0..n { let h = pe + 24 + opt + i * 40; ok &= inside(u(h + 20, 4)?, u(h + 16, 4)?); }
            Some(ok)
        } else if b.starts_with(b"\x7fELF") && b.get(4) == Some(&2) {
            let (off, size, n) = (u(0x28, 8)?, u(0x3a, 2)?, u(0x3c, 2)?);
            Some(n > 0 && inside(off, size * n))
        } else {
            Some(b.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])) // 맥
        }
    };
    check().unwrap_or(false)
}
/// PAS 화면 프로그램인가 (명령줄 도구나 다른 프로그램이 그 자리를 차지하지 않게). 표시는 src/bin/pas_web.rs
fn is_screen(b: &[u8]) -> bool {
    let mark = ["PAS-WEB-EXE", ":v1;"].concat().into_bytes(); // 붙여 적으면 이 라이브러리를 쓰는 다른 프로그램에도 표시가 생김
    let mut at = 0;
    while let Some(i) = b.get(at..).and_then(|r| r.iter().position(|x| *x == b'P')) {
        if b[at + i..].starts_with(&mark) { return true; }
        at += i + 1;
    }
    false
}
fn stamp() -> String {
    // 한국 시각 (UTC+9) 월일-시분
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) + 9 * 3600;
    let (days, sec) = (t / 86400, t % 86400);
    let (mut y, mut d) = (1970i64, days as i64);
    loop { let n = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 }; if d < n { break; } d -= n; y += 1; }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let ml = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0; while d >= ml[m] { d -= ml[m]; m += 1; }
    format!("{:02}{:02}-{:02}{:02}{:02}", m + 1, d + 1, sec / 3600, sec % 3600 / 60, sec % 60)
}
/// 지금 켜진 버전 · 실행 파일 내용 지문 · 만든 때, 그리고 확인해 둔 후보
pub struct Me { pub ver: (u32, u32, u32), pub hash: u64, made: SystemTime, cache: std::sync::Mutex<Vec<(PathBuf, u64, SystemTime, Option<u64>)>> }
impl Me {
    pub fn now() -> Option<Me> {
        let ver = ver_of(pas_core::CORE_VERSION)?;
        let exe = std::env::current_exe().ok()?;
        let made = fs::metadata(&exe).and_then(|m| m.modified()).ok()?;
        let hash = fnv(&fs::read(exe).ok()?);
        Some(Me { ver, hash, made, cache: std::sync::Mutex::new(vec![]) })
    }
    /// 온전한 화면 프로그램이면 내용 지문
    fn good(&self, p: &Path, len: u64, t: SystemTime) -> Option<u64> {
        if let Ok(c) = self.cache.lock() { if let Some(x) = c.iter().find(|x| x.0 == p && x.1 == len && x.2 == t) { return x.3; } }
        let b = fs::read(p).ok()?;
        let h = if whole(&b) && is_screen(&b) { Some(fnv(&b)) } else { None };
        if h.is_none() { println!("  업데이트 폴더의 파일을 건너뜁니다 (복사 중이거나 깨졌거나 PAS 화면 프로그램이 아님): {}", p.display()); }
        if let Ok(mut c) = self.cache.lock() { c.retain(|x| x.0 != p); c.push((p.to_path_buf(), len, t, h)); }
        h
    }
    /// 켜 보았더니 안 켜진 파일은 다시 권하지 않음
    fn reject(&self, p: &Path) {
        let Ok(m) = fs::metadata(p) else { return };
        let t = m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if let Ok(mut c) = self.cache.lock() { c.retain(|x| x.0 != p); c.push((p.to_path_buf(), m.len(), t, None)); }
    }
}
pub fn home(root: &Path) -> PathBuf { root.join("05_프로그램 제작(GUI_EXE)") }
pub fn shelf(root: &Path) -> PathBuf { home(root).join("_Update") }
pub fn old(root: &Path) -> PathBuf { home(root).join("_Old") }
/// _Update 의 업데이트 파일들 (버전, 고친 때, 길) — 오래된 것부터
fn list(root: &Path) -> Vec<((u32, u32, u32), SystemTime, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(shelf(root)).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if !p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false) { return None; }
        let name = p.file_stem()?.to_string_lossy().to_string();
        let ver = name_ver(&name)?;
        let t = e.metadata().ok()?.modified().ok()?;
        Some((ver, t, p))
    }).collect();
    v.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    v
}
/// _Update 를 가장 새 것 5개로 (나머지는 _Old 로 옮김)
pub fn prune(root: &Path) {
    let v = list(root);
    if v.len() <= KEEP { return; }
    let _ = fs::create_dir_all(old(root));
    for (_, _, p) in v.iter().take(v.len() - KEEP) {
        if let Some(n) = p.file_name() { let to = old(root).join(n); if !to.exists() { let _ = fs::rename(p, to); } }
    }
}
/// 새 버전 찾기 → (보이는 이름, 실행 파일 길). 높은 버전, 같은 버전이면 1분 넘게 늦게 만든 다른 내용만
pub fn find(root: &Path, me: &Me) -> Option<(String, PathBuf)> {
    for (v, t, exe) in list(root).into_iter().rev() {
        if v < me.ver { return None; }
        if v == me.ver && t.duration_since(me.made).unwrap_or(Duration::ZERO) < Duration::from_secs(60) { continue; }
        // 막 복사되는 중인 파일은 건너뜀 (10초 지나 그대로일 때만)
        if SystemTime::now().duration_since(t).unwrap_or(Duration::ZERO) < Duration::from_secs(10) { continue; }
        let Ok(m) = fs::metadata(&exe) else { continue };
        let Some(h) = me.good(&exe, m.len(), t) else { continue };
        if h == me.hash { continue; }
        return Some((exe.file_stem()?.to_string_lossy().to_string(), exe));
    }
    None
}

/// 업데이트 상태: 바꾸는 중 표시 · 켜 놓고 확인할 것 · 실패한 까닭
#[derive(Default)]
pub struct State { pub busy: std::sync::atomic::AtomicBool, pub pending: std::sync::Mutex<Option<Swap>>, pub error: std::sync::Mutex<Option<String>> }
pub struct Swap { main: PathBuf, backup: Option<PathBuf>, cand: PathBuf, child: std::process::Child }

/// 이름 바꾸기. 백신 · 동기화 프로그램이 잠깐 쥐고 있으면 조금씩 기다렸다 다시 (모두 6초쯤)
fn mv(a: &Path, b: &Path) -> std::io::Result<()> {
    let mut r = fs::rename(a, b);
    for i in 0..6 { if r.is_ok() || !a.exists() { break; } std::thread::sleep(Duration::from_millis(100 << i)); r = fs::rename(a, b); }
    r
}
/// _Old 안에서 아직 없는 이름
fn unused(dir: &Path, stem: &str) -> PathBuf {
    let mut p = dir.join(format!("{}.exe", stem));
    let mut n = 2;
    while p.exists() { p = dir.join(format!("{}_{}.exe", stem, n)); n += 1; }
    p
}
/// 후보를 확인해 임시 이름에 다 쓰고 디스크까지 → 임시 파일 길
fn stage(cand: &Path, main: &Path) -> Result<PathBuf, String> {
    let b = fs::read(cand).map_err(|e| format!("업데이트 파일을 읽지 못함: {}", e))?;
    if !whole(&b) || !is_screen(&b) { return Err("업데이트 파일이 온전하지 않아 바꾸지 않았습니다. 다시 받아 주세요".into()); }
    let tmp = main.with_file_name("PAS_새것.tmp");
    let write = || -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, &b)?;
        f.set_modified(fs::metadata(cand)?.modified()?)?; // 만든 때를 그대로 (같은 버전끼리 앞뒤를 가름)
        f.set_permissions(fs::metadata(cand)?.permissions())?;
        f.sync_all()
    };
    if let Err(e) = write() { let _ = fs::remove_file(&tmp); return Err(format!("새 버전 복사: {}", e)); }
    Ok(tmp)
}
/// 바꾸기 앞 절반: 지금 것은 _Old 로, 새것은 제자리에, 새 본체를 켬. 끝(대답 확인)은 watch
pub fn apply(cand: &Path, port: u16, root: &Path) -> Result<Swap, String> {
    let main = home(root).join(EXE);
    fs::create_dir_all(home(root)).map_err(|e| e.to_string())?;
    let tmp = stage(cand, &main)?;
    let me = ver_of(pas_core::CORE_VERSION).map(|v| format!("v{}.{}.{}", v.0, v.1, v.2)).unwrap_or_default();
    let mut backup = None;
    if main.exists() {
        fs::create_dir_all(old(root)).map_err(|e| e.to_string())?;
        let to = unused(&old(root), &format!("PAS_포트폴리오_{}_{}까지", me, stamp()));
        if let Err(e) = mv(&main, &to) { let _ = fs::remove_file(&tmp); return Err(format!("지금 실행 파일을 _Old 로 옮기기: {}", e)); }
        backup = Some(to);
    }
    let undo = |backup: &Option<PathBuf>| { if let Some(b) = backup { let _ = mv(b, &main); } };
    if let Err(e) = mv(&tmp, &main) { let _ = fs::remove_file(&tmp); undo(&backup); return Err(format!("새 버전 놓기: {}", e)); }
    let mut c = std::process::Command::new(&main);
    c.args(["--이어받기", &port.to_string(), "--폴더", &root.to_string_lossy()]);
    c.current_dir(home(root));
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0000_0010); } // 새 검은 창
    match c.spawn() {
        Ok(child) => Ok(Swap { main, backup, cand: cand.to_path_buf(), child }),
        Err(e) => { let _ = fs::remove_file(&main); undo(&backup); Err(format!("새 버전 켜기: {}", e)) }
    }
}
/// 새 본체가 그 자리에서 대답할 때까지 기다림. 대답하면 true. 꺼지거나 늦으면 원래대로 되돌리고 false
pub fn watch(mut sw: Swap, me: Option<&Me>, answers: impl Fn(u32) -> bool) -> bool {
    let limit = std::env::var("PAS_UPDATE_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(180u64);
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(limit) {
        if answers(sw.child.id()) { return true; }
        if !matches!(sw.child.try_wait(), Ok(None)) { break; }
        std::thread::sleep(Duration::from_millis(400));
    }
    let _ = sw.child.kill();
    let _ = sw.child.wait();
    let odir = sw.main.parent().map(|h| h.join("_Old")).unwrap_or_default();
    let _ = fs::create_dir_all(&odir);
    let bad = unused(&odir, &format!("PAS_포트폴리오_안켜진것_{}", stamp()));
    for _ in 0..20 { if fs::rename(&sw.main, &bad).is_ok() { break; } std::thread::sleep(Duration::from_millis(250)); }
    if let Some(b) = &sw.backup { if let Err(e) = mv(b, &sw.main) { eprintln!("원래 실행 파일을 되돌리지 못했습니다: {} — {} 를 {} 로 옮겨 주세요", e, b.display(), sw.main.display()); } }
    if let Some(m) = me { m.reject(&sw.cand); }
    false
}

/// 화면 쪽: 새 버전 알림 · 「저장하고 새 버전으로」 · 바뀐 뒤 다시 불러오기
pub const PAGE_JS: &str = r#"(function(){
// v2.6.14 화면이 떠 있는 동안 본체와 줄 하나를 이어 둠 → 마지막 화면을 닫으면 검은 창도 꺼짐. 창이 여럿이면 한 창만 이어 둠
(function(){
function hold(){return fetch('/api/here',{headers:{'x-pas-token':window.__pasToken||''},cache:'no-store'}).then(function(r){if(!r.ok||!r.body)throw 0;var d=r.body.getReader();return (function rd(){return d.read().then(function(x){if(!x.done)return rd()})})()}).catch(function(){}).then(function(){return new Promise(function(k){setTimeout(k,3000)})}).then(hold)}
if(window.__pasToken){if(navigator.locks)navigator.locks.request('pas-here',hold);else hold()}
})();
if(location.hash.indexOf('#print')==0)return;
var V=null,box=null,later=null,busy=false,hold=0,cand=null;
// 설정 창의 「자동 업데이트」를 끄면 알리지 않음
function told(u){return u&&!(window.__pasUpdMode&&window.__pasUpdMode()==='off')?u:null}
function el(){if(box)return box;box=document.createElement('div');box.id='updBar';
box.style.cssText='position:fixed;left:16px;bottom:16px;z-index:99999;background:#1B272B;color:#fff;border-radius:10px;padding:10px 14px;font:13px/1.4 sans-serif;box-shadow:0 6px 24px rgba(0,0,0,.35);display:none;max-width:420px';
document.body.appendChild(box);return box}
function show(t,btn){var b=el();b.innerHTML='';var s=document.createElement('div');s.textContent=t;b.appendChild(s);
if(btn){var r=document.createElement('div');r.style.cssText='margin-top:8px;display:flex;gap:6px';
var a=document.createElement('button');a.textContent='저장하고 새 버전으로';a.style.cssText='font:inherit;padding:4px 10px;border-radius:6px;border:0;background:#E0A23A;color:#1B272B;font-weight:700;cursor:pointer';a.onclick=go;
var c=document.createElement('button');c.textContent='나중에';c.style.cssText='font:inherit;padding:4px 10px;border-radius:6px;border:1px solid #6b7b7f;background:transparent;color:#fff;cursor:pointer';c.onclick=function(){later=btn;b.style.display='none'};
r.appendChild(a);r.appendChild(c);b.appendChild(r)}b.style.display='block'}
function ping(){return fetch('/api/ping',{cache:'no-store'}).then(function(r){return r.json()})}
var miss=0,downShown=false,rel=false;
var DOWN='PAS 본체(검은 창)가 꺼져 있습니다. 지금은 저장이 「다운로드」 폴더로만 되고 새 버전으로 바꿀 수도 없습니다. 05 폴더의 PAS_포트폴리오.exe 를 다시 켜 주세요. (검은 창은 닫지 마세요)';
function down(){miss++;if(miss>=2&&!busy){downShown=true;show(DOWN)}}
function tick(){if(busy)return;ping().then(function(j){if(downShown){downShown=false;miss=0;if(V!==null&&j.boot!==V){V=j.boot;rel=true;showReload();return}if(box)box.style.display='none'}miss=0;if(V===null)V=j.boot;cand=j.update||null;var u=told(j.update);if(u&&Date.now()<hold)return;if(u&&u!==later){show('새 버전이 들어왔습니다: '+u+' — 끄지 않고 바꿀 수 있습니다. 고친 내용은 그대로 남습니다.',u)}else if(!u&&box&&!busy&&!rel){box.style.display='none'}}).catch(down)}
function showReload(){var b=el();b.innerHTML='';var s=document.createElement('div');s.textContent='PAS 본체가 다시 켜졌습니다. 이 창을 다시 불러와야 저장 · 새 버전 바꾸기가 됩니다. (고친 내용은 브라우저에 남아 그대로)';b.appendChild(s);var a=document.createElement('button');a.textContent='다시 불러오기';a.style.cssText='margin-top:8px;font:inherit;padding:4px 10px;border-radius:6px;border:0;background:#E0A23A;color:#1B272B;font-weight:700;cursor:pointer';a.onclick=function(){location.reload()};b.appendChild(a);b.style.display='block'}
function go(){busy=true;show('저장하는 중…');
var S=window.__sian,sv;try{sv=(S&&S.autosave)?Promise.resolve(S.autosave()):Promise.resolve(0)}catch(e){sv=Promise.resolve(0)}
sv.catch(function(){return 0}).then(function(n){if(!n)throw '바꾸기 전 자동 저장이 되지 않았습니다. Ctrl+S로 저장한 뒤 다시 눌러 주세요';show('새 버전을 켜는 중… 화면을 새로 만드느라 잠시(10~30초) 걸립니다. 이 창을 닫지 마세요.');
return fetch('/api/update',{method:'POST',headers:{'x-pas-token':window.__pasToken||''}})}).then(function(r){if(!r.ok)return r.text().then(function(t){throw t})}).then(wait).catch(function(e){
 // 대답이 끊겼을 때: 본체가 꺼졌는지, 이미 바꾸는 중인지 먼저 봄
 if(e&&e.name==='TypeError'){var k=0;(function again(){ping().then(function(j){if(j.boot!==V){wait()}else{busy=false;show('새 버전으로 바꾸지 못했습니다: 본체가 대답하지 않았습니다 — 잠시 뒤 다시 눌러 보세요.',j.update||null)}}).catch(function(){if(++k<8){setTimeout(again,1500);return}busy=false;downShown=true;miss=2;show('새 버전으로 바꾸지 못했습니다. '+DOWN+' 다시 켜면 거기서 새 버전 알림이 뜹니다.')})})();return}
 busy=false;hold=Date.now()+60000;show('새 버전으로 바꾸지 못했습니다: '+e+(/^바꾸기 전/.test(e)?'':' — 클로드에게 이 글을 보내 주세요.'),told(cand))})}
function wait(){var n=0;var t=setInterval(function(){n++;ping().then(function(j){if(j.boot===V&&j.updateError){clearInterval(t);busy=false;hold=Date.now()+60000;show(j.updateError,told(cand));return}if(j.boot&&j.boot!==V){clearInterval(t);show('새 버전이 켜졌습니다. 다시 불러옵니다…');setTimeout(function(){window.__pasLeave=1;location.reload()},400)}}).catch(function(){});if(n>120){clearInterval(t);busy=false;show('새 버전이 아직 안 떴습니다. 05 폴더의 PAS_포트폴리오.exe 를 눌러 주세요.')}},1500)}
window.__pasUpdGo=function(){if(V===null){ping().then(function(j){V=j.boot;go()});return}go()};
setTimeout(tick,3000);setInterval(tick,5000);
})();"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_strict_names_are_versions() {
        assert_eq!(name_ver("PAS_v2.6.20_1226-0930"), Some((2, 6, 20)));
        assert_eq!(name_ver("PAS_v2.6.20"), Some((2, 6, 20)));
        for n in ["2025-01-05 백업", "PAS_v2.6", "pas_v9.9.9", "PAS_v2.6.20 복사본", "PAS_v+1.2.3"] { assert_eq!(name_ver(n), None, "{}", n); }
    }
    #[test]
    fn cut_files_are_not_whole() {
        let me = fs::read(std::env::current_exe().unwrap()).unwrap();
        assert!(whole(&me));
        for n in [0, 2, 64, me.len() / 2, me.len() - 1] { assert!(!whole(&me[..n]), "{}", n); }
        assert!(!whole(b"#!/bin/sh\nexit 1\n"));
        // 가장 작은 PE 모양: 머리 + 512바이트 자리에 16바이트 조각 하나
        let mut pe = vec![0u8; 528];
        pe[0] = b'M'; pe[1] = b'Z'; pe[0x3c] = 0x40; pe[0x40..0x44].copy_from_slice(b"PE\0\0"); pe[0x46] = 1;
        let h = 0x40 + 24; pe[h + 16] = 16; pe[h + 21] = 2;
        assert!(whole(&pe));
        assert!(!whole(&pe[..520]));
    }
    #[test]
    fn screen_mark() {
        assert!(is_screen(format!("abcP{}{}xyz", "PAS-WEB-EXE", ":v1;").as_bytes()));
        assert!(!is_screen(b"PAS-WEB-EXE:v2;"));
    }
}
