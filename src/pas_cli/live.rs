//! 켜져 있는 PAS 화면에 붙는 MCP 도구 (screen_*) — 허브(src/hub.rs)의 AI용 주소를 부름
//! 허브를 찾는 법: 허브가 켜질 때 쓴 파일을 읽기만 함 (이쪽에서 만들거나 고치지 않음 — 스토어판 앱 안에서는 쓴 것이 다른 자리로 갈 수 있음)
use pas_tools::screen;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn http(link: &Value, method: &str, path: &str, body: &str, wait: u64) -> Result<Value, String> {
    let port = link["port"].as_u64().unwrap_or(0) as u16;
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(400)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(wait)));
    write!(s, "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-PAS-Agent: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", method, path, port, link["열쇠"].as_str().unwrap_or(""), body.len()).and_then(|_| s.write_all(body.as_bytes())).map_err(|e| e.to_string())?;
    let mut b = vec![];
    s.read_to_end(&mut b).map_err(|_| "PAS가 제때 답하지 않았습니다".to_string())?;
    let t = String::from_utf8_lossy(&b);
    let (h, j) = t.split_once("\r\n\r\n").ok_or("답이 이상합니다")?;
    let v: Value = serde_json::from_str(j).map_err(|_| "답이 이상합니다".to_string())?;
    if !h.contains(" 200 ") { return Err(v["까닭"].as_str().unwrap_or("거절됨").to_string()); }
    Ok(v)
}
/// 살아 있고 화면이 열린 허브. 없으면 그냥 살아 있는 허브
fn hub() -> Option<(Value, Value)> {
    let mut any = None;
    for l in pas_tools::hub::find_links() {
        if let Ok(w) = http(&l, "GET", "/api/agent/windows", "", 5) { if w["창들"].as_array().map(|a| !a.is_empty()).unwrap_or(false) { return Some((l, w)); } if any.is_none() { any = Some((l, w)); } }
    }
    any
}
const OFF: &str = "PAS 화면이 켜져 있지 않습니다. open_screen으로 켜거나, 화면 없이 open_doc · get_page · apply_commands로 일하세요.";
fn ask(who: &str, win: &Value, name: &str, val: Value) -> Result<Value, String> { let (l, _) = hub().ok_or(OFF)?; ask_at(&l, who, win, name, val) }
fn ask_at(l: &Value, who: &str, win: &Value, name: &str, val: Value) -> Result<Value, String> {
    let r = http(l, "POST", "/api/agent/call", &json!({"이름": name, "값": val, "누가": who, "창": win, "바깥": pas_tools::aitools::heard()}).to_string(), 75)?;
    if r["됨"] == true { let mut v = r["값"].clone(); if v.is_object() && v.get("창").is_none() { v["창"] = r["창"].clone(); } Ok(v) } else { Err(r["까닭"].as_str().unwrap_or("못 함").to_string()) }
}
pub fn call(name: &str, a: &Value, who: &str) -> Result<Value, String> {
    let go = |n: &str, v: Value| ask(who, &a["window"], n, v);
    let r = match name {
        "screen_look" => { let (_, ws) = hub().ok_or(OFF)?; let mut s = go("화면.보기", json!({}))?; s["열린창"] = ws["창들"].clone(); s["허용"] = ws["허용"].clone(); s }
        "screen_listen" => { let (l, _) = hub().ok_or(OFF)?; let s = a["wait"].as_u64().unwrap_or(0).min(50); http(&l, "GET", &format!("/api/agent/listen?since={}&wait={}", a["since"].as_u64().unwrap_or(0), s), "", s + 10)? }
        _ => return screen::run(name, a, &go),
    };
    Ok(json!({"content": [screen::text(&r)], "isError": false}))
}
/// 이 파일을 열어 둔 화면 (허브, 창 이름, 창 목록 답). 켜진 허브를 모두 보고, 폴더까지 견줌
fn screen_of(p: &std::path::Path) -> Option<(Value, Value, Value)> {
    let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (n, dir) = (p.file_name()?.to_string_lossy().to_string(), real(p.parent()?));
    for l in pas_tools::hub::find_links() {
        let Ok(w) = http(&l, "GET", "/api/agent/windows", "", 5) else { continue };
        if w["문서폴더"].as_str().map(|d| real(std::path::Path::new(d)) != dir).unwrap_or(true) { continue; }
        if let Some(x) = w["창들"].as_array().and_then(|a| a.iter().find(|x| x["파일"].as_str() == Some(n.as_str()))) { return Some((l, x["창"].clone(), w.clone())); }
    }
    None
}
/// 화면에 열린 문서면 저장 안 한 고침까지 담긴 지금 문서 (파일만 읽으면 방금 손으로 고친 글을 못 봄).
/// 화면이 AI에게 꺼져 있으면 None(파일을 읽음), 멈췄거나 답이 없으면 까닭 — 옛 내용을 지금 것처럼 돌려주지 않음
/// 칸 번호는 저장하면 될 번호 (파일을 읽을 때와 같게)
pub fn doc(p: &std::path::Path, who: &str) -> Result<Option<pas_core::PasDoc>, String> {
    let Some((l, win, w)) = screen_of(p) else { return Ok(None) };
    if w["허용"] == "끔" { return Ok(None); }
    let mut r = ask_at(&l, who, &win, "문서.꺼내기", json!({}));
    // 묻는 사이 그 창이 닫혔으면: 새로고침일 수 있어 잠깐 기다렸다가, 다시 뜬 창에 묻고 없으면 파일을 읽음
    let same = |x: &Option<(Value, Value, Value)>| x.as_ref().map(|x| x.1 == win).unwrap_or(false);
    if r.is_err() && !same(&screen_of(p)) {
        std::thread::sleep(Duration::from_millis(2500));
        match screen_of(p) { Some((l, win, _)) => r = ask_at(&l, who, &win, "문서.꺼내기", json!({})), None => return Ok(None) }
    }
    let v = r?["문서"].take();
    pas_core::doc::load_value(v, &crate::stamp()).map(|l| Some(l.doc))
}
/// 파일에 바로 저장해도 되나: 화면에 열린 문서면 안 됨 (작가가 화면에서 저장할 때 AI가 고친 것이 조용히 빠짐)
pub fn may_save(p: &std::path::Path) -> Result<(), String> {
    if screen_of(p).is_none() { return Ok(()); }
    Err("이 문서는 지금 PAS 화면에 열려 있어 파일에 바로 저장하지 않았습니다. 파일만 고치면 작가님이 화면에서 저장할 때 AI가 고친 것이 빠집니다. apply를 빼고 제안으로 내거나, screen_apply로 화면에 바로 적용하세요(작가님께 허락을 묻습니다).".into())
}
