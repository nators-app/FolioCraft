//! MCP 서버의 줄 읽기 (v2.6.20): 읽는 줄기와 일하는 줄기를 나눔 —
//! PDF를 만드는 동안에도 ping에 바로 답하고, 취소 알림이 오면 하던 일을 멈추고(띄운 브라우저도 끔), 진행 표를 준 부름에는 어디까지 했는지 알림.
use crate::mcp::{handle, Server};
use pas_tools::cdp::{with_ctl, Ctl};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::{mpsc, Arc, Mutex};

fn put(v: &Value) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", v); let _ = o.flush(); }

/// 부름의 이름표마다 손잡이 (기다리는 것 · 하는 중인 것)
type Jobs = Arc<Mutex<Vec<(Value, Arc<Ctl>)>>>;

fn ctl_of(m: &Value) -> Ctl {
    let tok = m["params"]["_meta"]["progressToken"].clone();
    let mut c = Ctl::default();
    if tok.is_string() || tok.is_number() {
        let k = std::sync::atomic::AtomicU64::new(0);
        c.on = Some(Box::new(move |say, _, _| {
            let i = k.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            put(&json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": tok, "progress": i, "message": say}}));
        }));
    }
    c
}

pub fn serve(s: &mut Server) {
    let (tx, rx) = mpsc::channel::<(Value, Arc<Ctl>)>();
    let jobs: Jobs = Arc::new(Mutex::new(vec![]));
    let j2 = jobs.clone();
    std::thread::spawn(move || {
        for line in crate::gate::lines() { // 글자가 깨진 줄도 끊지 않고 「JSON 아님」으로 답함 (v2.6.22)
            let line = line.trim();
            if line.is_empty() { continue; }
            let list = match serde_json::from_str::<Value>(line) {
                Ok(Value::Array(a)) => a,
                Ok(m) => vec![m],
                Err(e) => { put(&json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("JSON 아님: {}", e)}})); continue; }
            };
            for m in list {
                match m["method"].as_str().unwrap_or("") {
                    "ping" => if let Some(id) = m.get("id") { put(&json!({"jsonrpc": "2.0", "id": id, "result": {}})); },
                    "notifications/cancelled" => { let id = &m["params"]["requestId"]; if let Ok(j) = j2.lock() { for (_, c) in j.iter().filter(|(i, _)| i == id) { c.cancel(); } } }
                    _ => {
                        let c = Arc::new(ctl_of(&m));
                        if let (Some(id), Ok(mut j)) = (m.get("id"), j2.lock()) { j.push((id.clone(), c.clone())); }
                        if tx.send((m, c)).is_err() { return; }
                    }
                }
            }
        }
        // 입력이 끝나도 받아 둔 일은 마저 함 (tx가 버려지면 아래 되풀이가 끝남)
    });
    for (m, c) in rx {
        let r = if c.stopped() { None } else { with_ctl(c.clone(), || handle(s, &m)) };
        // 답을 보내기 전에 치움 — 취소된 부름에는 답하지 않음 (프로토콜 약속)
        if let Ok(mut j) = jobs.lock() { j.retain(|(_, x)| !Arc::ptr_eq(x, &c)); }
        if let Some(r) = r.filter(|_| !c.stopped()) { put(&r); }
    }
}
