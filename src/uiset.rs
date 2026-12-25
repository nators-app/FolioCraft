//! v2.6.21 화면 설정을 이 PC에 기억 (검수 10-14)
//! 브라우저는 주소(포트)마다 따로 기억하므로, 포트가 바뀌면 패널 모양 · 어두운 화면 · 글자 크기가 처음으로 돌아가던 것
//! - 화면이 열릴 때 PC에 적어 둔 것이 더 새 것이면 그것으로 시작, 바뀌면 조금 뒤 PC에도 적음
//! - 문서 · 배치표에는 들어가지 않음. 아는 이름의 글자 값만 받음
use serde_json::{json, Value};
use std::{fs, path::Path};

pub const FILE: &str = "화면설정.json";
const MAX: usize = 256 * 1024;
const KEYS: [&str; 21] = ["pas-look", "pas-keys", "pas-ruler", "pas-dock", "pas-fold", "pas-fbar", "pas-theme", "pas-wheel", "pas-ui", "pas-ltb", "pas-side-hide", "pas-snap", "pas-inner", "pas-cl", "pas-view-q", "pas-upd", "pas-auto-on", "pas-auto-min", "pas-pre-hide", "pas-out-side", "pas-out-ltb"];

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
pub fn store(p: &Path, body: &[u8]) -> Result<(), String> {
    if body.len() > MAX { return Err("화면 설정이 너무 큽니다".into()); }
    let v = serde_json::from_slice::<Value>(body).ok().and_then(|v| clean(&v)).ok_or("화면 설정을 읽을 수 없습니다")?;
    if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = p.with_extension("쓰는중");
    fs::write(&tmp, v.to_string()).and_then(|_| fs::rename(&tmp, p)).map_err(|e| e.to_string())
}
/// 화면이 시작하기 전에 도는 글 (프로그램이 설정을 읽기 전이라 깜빡임 없음)
pub fn page_js(p: &Path) -> String {
    let s = load(p).to_string().replace('<', "\\u003c").replace('\u{2028}', "").replace('\u{2029}', "");
    format!("(function(S){{var K={},W='pas-ui-when',L;try{{L=window.localStorage;if(S&&S.when>(+L.getItem(W)||0)){{K.forEach(function(k){{if(k in S.v)L.setItem(k,S.v[k])}});L.setItem(W,S.when)}}}}catch(e){{return}}\
function snap(){{var o={{}};K.forEach(function(k){{var v=L.getItem(k);if(v!==null)o[k]=v}});return o}}\
var last=S?JSON.stringify(snap()):'{{}}',bad=0;\
function send(){{if(bad>3)return;var o=snap(),j=JSON.stringify(o);if(j===last)return;var was=last,t=Date.now();last=j;L.setItem(W,t);\
fetch('/api/ui',{{method:'POST',keepalive:j.length<60000,headers:{{'x-pas-token':window.__pasToken||''}},body:JSON.stringify({{when:t,v:o}})}}).then(function(r){{if(!r.ok)throw 0;bad=0}}).catch(function(){{bad++;last=was}})}}\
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
        assert!(!page_js(&p).contains("</script>"));
        assert!(store(&p, b"[1]").is_err()); assert!(store(&p, b"{").is_err());
        assert_eq!(load(&p), v);
        fs::write(&p, "깨짐").unwrap(); assert!(load(&p).is_null());
        let _ = fs::remove_dir_all(d);
    }
}
