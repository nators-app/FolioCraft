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
/// 새 자리에 씀: 이 화면이 바꾼 것(「바뀐」)만 옮겨, 그 사이 다른 창이나 웹이 바꾼 것은 남김
pub fn store_near(p: &Path, old: &Path, body: &[u8]) -> Result<(), String> {
    let (raw, v) = got(body)?;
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
    let v = got(body)?.1;
    if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = p.with_extension("쓰는중");
    fs::write(&tmp, v.to_string()).and_then(|_| fs::rename(&tmp, p)).map_err(|e| e.to_string())
}
/// 화면이 시작하기 전에 도는 글 (프로그램이 설정을 읽기 전이라 깜빡임 없음)
pub fn page_js(near: Option<&Path>, old: &Path) -> String {
    let s = load2(near, old).to_string().replace('<', "\\u003c").replace('\u{2028}', "").replace('\u{2029}', "");
    format!("(function(S){{var K={},W='pas-ui-when',L;try{{L=window.localStorage;if(S&&S.when>(+L.getItem(W)||0)){{K.forEach(function(k){{if(k in S.v)L.setItem(k,S.v[k])}});L.setItem(W,S.when)}}}}catch(e){{return}}\
function snap(){{var o={{}};K.forEach(function(k){{var v=L.getItem(k);if(v!==null)o[k]=v}});return o}}\
var last=S?S.v:{{}},bad=0;\
function send(){{if(bad>3)return;var o=snap(),d=K.filter(function(k){{return o[k]!==last[k]}});if(!d.length)return;var was=last,p=+L.getItem(W)||0,t=Date.now();last=o;L.setItem(W,t);\
fetch('/api/ui',{{method:'POST',keepalive:JSON.stringify(o).length<60000,headers:{{'x-pas-token':window.__pasToken||''}},body:JSON.stringify({{when:t,v:o,'바뀐':d,'앞':p}})}}).then(function(r){{if(!r.ok)throw 0;bad=0}}).catch(function(){{bad++;last=was}})}}\
setInterval(send,1500);addEventListener('pagehide',send)}})({});", json!(KEYS), s)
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
