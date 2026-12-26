//! v2.6.21 화면 설정을 이 PC에 기억 (검수 10-14)
//! 브라우저는 주소(포트)마다 따로 기억하므로, 포트가 바뀌면 패널 모양 · 어두운 화면 · 글자 크기가 처음으로 돌아가던 것
//! - 화면이 열릴 때 PC에 적어 둔 것이 더 새 것이면 그것으로 시작, 바뀌면 조금 뒤 PC에도 적음
//! - v2.6.28 적는 자리: 내 문서\Nators-app\FolioCraft\설정.json 의 「화면」 (웹 체험판과 함께 씀). 없으면 옛 화면설정.json 을 읽고, 쓸 때는 새 자리에만
//! - 문서 · 배치표에는 들어가지 않음. 아는 이름의 글자 값만 받음
use serde_json::{json, Value};
use std::{fs, path::Path};

pub const FILE: &str = "화면설정.json";
const MAX: usize = 256 * 1024;
const KEYS: [&str; 27] = ["pas-info", "pas-look", "pas-keys", "pas-ruler", "pas-dock", "pas-fold", "pas-fbar", "pas-theme", "pas-wheel", "pas-ui", "pas-ltb", "pas-side-hide", "pas-snap", "pas-inner", "pas-cl", "pas-view-q", "pas-upd", "pas-auto-on", "pas-auto-min", "pas-pre-hide", "pas-fonts", "pas-pal", "pas-set", "pas-newdoc", "pas-home", "pas-out-side", "pas-out-ltb"];

/// 받은 것 가운데 쓸 수 있는 것만 (꼴이 다르면 없음)
pub fn clean(v: &Value) -> Option<Value> {
    let when = v["when"].as_f64().filter(|w| w.is_finite() && *w > 0.0)?;
    let o = v["v"].as_object()?;
    let kept: serde_json::Map<String, Value> = o.iter().filter(|(k, x)| KEYS.contains(&k.as_str()) && x.is_string()).map(|(k, x)| (k.clone(), x.clone())).collect();
    Some(json!({"when": when, "v": kept}))
}
pub fn load(p: &Path) -> Value {
    fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).and_then(|v| clean(&v)).unwrap_or(Value::Null)
}
/// 새 자리 → 옛 자리
pub fn load2(near: Option<&Path>, old: &Path) -> Value {
    near.and_then(|p| crate::natdir::read(p).ok().flatten()).and_then(|v| clean(&v["화면"])).unwrap_or_else(|| load(old))
}
fn got(body: &[u8]) -> Result<(Value, Value), String> {
    if body.len() > MAX { return Err("화면 설정이 너무 큽니다".into()); }
    let raw = serde_json::from_slice::<Value>(body).unwrap_or(Value::Null);
    let v = clean(&raw).ok_or("화면 설정을 읽을 수 없습니다")?;
    Ok((raw, v))
}
/// 한 번에 하나씩 쓰고, 같은 창이 먼저 보낸 것이 뒤늦게 오면 쓰지 않음 (닫을 때 보낸 것을 앞의 것이 덮어 옛 모양이 되살아나던 것)
fn turn(raw: &Value) -> Option<std::sync::MutexGuard<'static, Vec<(String, f64)>>> {
    static SEEN: std::sync::Mutex<Vec<(String, f64)>> = std::sync::Mutex::new(Vec::new());
    let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let (Some(id), Some(t)) = (raw["창"].as_str().filter(|x| x.len() <= 40), raw["when"].as_f64()) else { return Some(s) };
    match s.iter_mut().find(|x| x.0 == id) {
        Some(x) => { if t <= x.1 { return None; } x.1 = t; }
        None => { if s.len() >= 64 { s.remove(0); } s.push((id.into(), t)); }
    }
    Some(s)
}
/// 새 자리에 씀: 이 화면이 바꾼 것(「바뀐」)만 옮겨, 그 사이 다른 창이나 웹이 바꾼 것은 남김
pub fn store_near(p: &Path, old: &Path, body: &[u8]) -> Result<(), String> {
    let (raw, v) = got(body)?;
    let Some(_one) = turn(&raw) else { return Ok(()) };
    let names: Vec<&str> = match raw["바뀐"].as_array() { Some(l) => l.iter().filter_map(|k| k.as_str()).filter(|k| KEYS.contains(k)).collect(), None => KEYS.to_vec() };
    let first = || { let o = load(old); if o.is_null() { json!({"버전": 1}) } else { json!({"버전": 1, "화면": o}) } };
    crate::natdir::update(p, first, |f| {
        let (had, t) = (f["화면"]["when"].as_f64(), v["when"].as_f64().unwrap_or(0.0));
        let was = f.clone();
        if !f["화면"].is_object() { f["화면"] = json!({}); }
        if !f["화면"]["v"].is_object() { f["화면"]["v"] = json!({}); }
        if let Some(o) = f["화면"]["v"].as_object_mut() { for k in &names { match v["v"].get(*k) { Some(x) => { o.insert(k.to_string(), x.clone()); } None => { o.shift_remove(*k); } } } }
        if f["화면"]["v"] == was["화면"]["v"] { *f = was; return; }
        // 이 화면이 모르는 것이 파일에 있었으면 때를 더 늦게 → 다음에 켤 때 합친 것을 받아 감
        f["화면"]["when"] = json!(match had { Some(h) if raw["앞"].as_f64() != Some(h) => h.max(t) + 1.0, _ => t });
    }).map(|_| ())
}
pub fn store(p: &Path, body: &[u8]) -> Result<(), String> {
    let (raw, v) = got(body)?;
    let Some(_one) = turn(&raw) else { return Ok(()) };
    if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = p.with_extension("쓰는중");
    fs::write(&tmp, v.to_string()).and_then(|_| fs::rename(&tmp, p)).map_err(|e| e.to_string())
}
// ───── 스킨 그림 (화면 설정 옆 「스킨그림」 폴더. 이름은 내용으로 지은 것) ─────
const PIC: usize = 4 << 20;
/// 스킨 그림을 모두 합친 한도 (내 문서가 OneDrive로 올라가는 PC가 많아 작게)
const PICS: u64 = 50 << 20;
pub const FULL: &str = "스킨 그림 자리가 찼습니다";
fn pic_path(p: &Path, id: &str) -> Option<std::path::PathBuf> { if (33..=48).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_hexdigit()) { Some(p.with_file_name("스킨그림").join(id)) } else { None } }
/// 그림으로 알아보는 것만 (svg는 받지 않음)
fn pic_kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") } else if b.starts_with(b"\xff\xd8\xff") { Some("image/jpeg") } else if b.starts_with(b"GIF8") { Some("image/gif") } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { Some("image/webp") } else { None }
}
pub fn pic(p: &Path, id: &str) -> Option<(&'static str, Vec<u8>)> { let b = fs::read(pic_path(p, id)?).ok()?; Some((pic_kind(&b)?, b)) }
pub fn put_pic(p: &Path, id: &str, b: &[u8]) -> Result<(), String> { put_in(p, id, b, PICS, std::time::Duration::from_secs(60)) }
/// 한도를 넘으면 어느 스킨에도 없는 그림만 비우고(설정에 아직 안 적혔을 수 있는 `fresh` 안의 것은 빼고), 그래도 넘으면 담지 않고 알림
fn put_in(p: &Path, id: &str, b: &[u8], cap: u64, fresh: std::time::Duration) -> Result<(), String> {
    let f = pic_path(p, id).ok_or("그림 이름")?;
    if b.len() > PIC || pic_kind(b).is_none() { return Err("스킨 그림이 아닙니다".into()); }
    if f.is_file() { return Ok(()); }
    let d = f.parent().ok_or("폴더")?; fs::create_dir_all(d).map_err(|e| e.to_string())?;
    let l: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; pic_path(p, &e.file_name().to_string_lossy())?; Some((m.modified().ok()?, m.len(), e.path())) }).collect();
    let mut n: u64 = l.iter().map(|x| x.1).sum::<u64>() + b.len() as u64;
    if n > cap {
        // 설정을 읽지 못하면 무엇을 쓰는지 모르므로 아무것도 비우지 않음
        let used = fs::read_to_string(p).ok().filter(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).is_ok());
        if let Some(t) = used { for x in &l { if x.0.elapsed().is_ok_and(|e| e >= fresh) && !x.2.file_name().is_some_and(|f| t.contains(&*f.to_string_lossy())) && fs::remove_file(&x.2).is_ok() { n -= x.1; } } }
        if n > cap { return Err(FULL.into()); }
    }
    let tmp = f.with_extension("쓰는중");
    fs::write(&tmp, b).and_then(|_| fs::rename(&tmp, &f)).map_err(|e| e.to_string())
}
/// 화면이 시작하기 전에 도는 글 (프로그램이 설정을 읽기 전이라 깜빡임 없음)
pub fn page_js(near: Option<&Path>, old: &Path) -> String {
    let s = load2(near, old).to_string().replace('<', "\\u003c").replace('\u{2028}', "").replace('\u{2029}', "");
    format!("(function(S){{var K={},W='pas-ui-when',L;try{{L=window.localStorage;if(S&&S.when>(+L.getItem(W)||0)){{K.forEach(function(k){{if(k in S.v)L.setItem(k,S.v[k])}});L.setItem(W,S.when)}}}}catch(e){{return}}\
function snap(){{var o={{}};K.forEach(function(k){{var v=L.getItem(k);if(v!==null)o[k]=v}});return o}}\
var last=S?S.v:{{}},bad=0,busy=0,more=0,T=0,at=0,id=Math.random().toString(36).slice(2);\
function send(end){{if(!end&&(bad>3||busy)){{more=busy;return}}clearTimeout(T);var o=snap(),d=K.filter(function(k){{return o[k]!==last[k]}});if(!d.length)return;var p=+L.getItem(W)||0,t=at=Math.max(Date.now(),at+1);L.setItem(W,t);busy=1;\
fetch('/api/ui',{{method:'POST',keepalive:JSON.stringify(o).length<60000,headers:{{'x-pas-token':window.__pasToken||''}},body:JSON.stringify({{when:t,v:o,'바뀐':d,'앞':p,'창':id}})}}).then(function(r){{if(!r.ok)throw 0;bad=0;last=o}}).catch(function(){{bad++}}).then(function(){{busy=0;if(more){{more=0;send()}}}})}}
window.__pasUiNow=function(){{clearTimeout(T);T=setTimeout(send,120)}};\
setInterval(send,1500);addEventListener('pagehide',function(){{send(1)}})}})({});", json!(KEYS), s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_known_strings_only() {
        let d = std::env::temp_dir().join(format!("pas_uiset_{}", std::process::id()));
        let p = d.join("안").join(FILE);
        assert!(load(&p).is_null());
        store(&p, json!({"when": 5, "v": {"pas-theme": "dark</script>", "pas-dock": 3, "남": "x"}}).to_string().as_bytes()).unwrap();
        let v = load(&p);
        assert_eq!(v["v"], json!({"pas-theme": "dark</script>"}));
        assert!(!page_js(None, &p).contains("</script>"));
        assert!(store(&p, b"[1]").is_err()); assert!(store(&p, b"{").is_err());
        assert_eq!(load(&p), v);
        fs::write(&p, "깨짐").unwrap(); assert!(load(&p).is_null());
        let id = "0123456789abcdef0123456789abcdef1f";
        put_pic(&p, id, b"GIF89a....").unwrap(); assert_eq!(pic(&p, id).unwrap(), ("image/gif", b"GIF89a....".to_vec()));
        for (i, b) in [("../../x", &b"GIF89a"[..]), (id, b"<svg onload=1>")] { assert!(put_pic(&p, i, b).is_err()); }
        assert!(pic(&p, "../화면설정.json").is_none());
        // 한도: 쓰는 그림은 지우지 않고 알림. 어느 스킨에도 없는 것만 비움
        let (two, zero) = (id.replace("1f", "2f"), std::time::Duration::ZERO);
        fs::write(&p, "깨짐").unwrap(); assert_eq!(put_in(&p, &two, b"GIF89a....", 12, zero).unwrap_err(), FULL); assert!(pic(&p, id).is_some());
        fs::write(&p, json!({"v": {"pas-look": format!("{{\"id\":\"{id}\"}}")}}).to_string()).unwrap(); assert_eq!(put_in(&p, &two, b"GIF89a....", 12, zero).unwrap_err(), FULL); assert!(pic(&p, id).is_some());
        fs::write(&p, "{}").unwrap(); assert!(put_in(&p, &two, b"GIF89a....", 12, std::time::Duration::from_secs(60)).is_err());
        put_in(&p, &two, b"GIF89a....", 12, zero).unwrap(); assert!(pic(&p, id).is_none() && pic(&p, &two).is_some());
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn late_send_from_same_window_is_dropped() {
        let d = std::env::temp_dir().join(format!("pas_uiset3_{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        let (old, near) = (d.join(FILE), d.join("설정.json"));
        let b = |t: i64, look: &str, id: &str| json!({"when": t, "앞": 0, "바뀐": ["pas-look"], "v": {"pas-look": look}, "창": id}).to_string();
        store_near(&near, &old, b(20, "처음", "가3").as_bytes()).unwrap(); store_near(&near, &old, b(10, "스킨", "가3").as_bytes()).unwrap();
        assert_eq!(load2(Some(&near), &old)["v"]["pas-look"], "처음", "먼저 보낸 것이 늦게 옴");
        store_near(&near, &old, b(11, "다른 창", "나3").as_bytes()).unwrap(); assert_eq!(load2(Some(&near), &old)["v"]["pas-look"], "다른 창");
        store(&old, b(30, "처음", "다3").as_bytes()).unwrap(); store(&old, b(29, "스킨", "다3").as_bytes()).unwrap(); assert_eq!(load(&old)["v"]["pas-look"], "처음");
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn new_place_reads_old_and_merges() {
        let d = std::env::temp_dir().join(format!("pas_uiset2_{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        let (old, near) = (d.join(FILE), d.join("새").join("설정.json"));
        store(&old, json!({"when": 5, "v": {"pas-theme": "dark", "pas-look": "a"}}).to_string().as_bytes()).unwrap();
        let bytes = fs::read(&old).unwrap();
        assert_eq!(load2(Some(&near), &old)["v"]["pas-theme"], "dark", "새 자리에 없으면 옛 자리");
        store_near(&near, &old, json!({"when": 9, "앞": 5, "바뀐": ["pas-look"], "v": {"pas-look": "b", "pas-theme": "낡은 값"}}).to_string().as_bytes()).unwrap();
        let v = load2(Some(&near), &old); assert_eq!((&v["when"], &v["v"]["pas-look"], &v["v"]["pas-theme"]), (&json!(9.0), &json!("b"), &json!("dark")), "바뀐 것만");
        assert_eq!(fs::read(&old).unwrap(), bytes, "옛 파일은 그대로");
        // 웹이 모르는 칸과 다른 값을 적음 → 남고, 때는 더 늦어짐
        let mut w: Value = serde_json::from_slice(&fs::read(&near).unwrap()).unwrap(); w["웹만"] = json!([1]); w["화면"]["when"] = json!(50); w["화면"]["v"]["pas-dock"] = json!("웹"); w["화면"]["v"]["새이름"] = json!("x"); fs::write(&near, w.to_string()).unwrap();
        store_near(&near, &old, json!({"when": 20, "앞": 9, "바뀐": ["pas-theme"], "v": {"pas-look": "b"}}).to_string().as_bytes()).unwrap();
        let w: Value = serde_json::from_slice(&fs::read(&near).unwrap()).unwrap();
        assert_eq!((&w["웹만"], &w["화면"]["v"]["pas-dock"], &w["화면"]["v"]["새이름"], &w["화면"]["when"]), (&json!([1]), &json!("웹"), &json!("x"), &json!(51.0)));
        assert!(w["화면"]["v"].get("pas-theme").is_none(), "처음 값으로 돌린 것은 빠짐");
        fs::write(&near, "{깨짐").unwrap(); assert_eq!(load2(Some(&near), &old)["v"]["pas-theme"], "dark"); assert!(store_near(&near, &old, br#"{"when":1,"v":{"pas-look":"c"}}"#).is_err()); assert_eq!(fs::read_to_string(&near).unwrap(), "{깨짐");
        let _ = fs::remove_dir_all(d);
    }
}
