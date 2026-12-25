//! 바깥 프로그램 부르기 — 일부러 느리고 · 크고 · 죽고 · 입력을 안 읽는 가짜 프로그램(tests/fixtures/fake_mcp.py)과
#![cfg(unix)]
use pas_tools::ext::proc::*; use serde_json::json; use std::{path::PathBuf, time::{Duration, Instant}};
fn ent(mode: &str) -> Entry { Entry { id: "시험".into(), cmd: "/usr/bin/python3".into(), args: vec![concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp.py").into(), mode.into()], cwd: std::env::temp_dir(), on: true, allow: Default::default() } }
fn lim() -> Limits { Limits { start: Duration::from_secs(5), call: Duration::from_secs(1), line: 1 << 20, ..Default::default() } }
fn open(m: &str) -> Conn { let mut c = Conn::open(&ent(m), lim()).unwrap(); for t in c.tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>() { c.allow(&t); } c }
#[test] fn off_until_allowed() {
    let mut e = ent("x"); e.on = false; assert!(matches!(Conn::open(&e, lim()), Err(Fail::Off(_))));
    let mut c = Conn::open(&ent("x"), lim()).unwrap(); assert_eq!(c.tools.len(), 9);
    assert!(matches!(c.call("ok", json!({})), Err(Fail::NotAllowed(_)))); c.allow("ok"); assert_eq!(c.call("ok", json!({"a": "한글"})).unwrap().text.trim(), "좋음 한글");
}
#[test] fn changed_description_turns_off() {
    let old = Conn::open(&ent("x"), lim()).unwrap(); let mut e = ent("changed"); e.allow.insert("ok".into(), old.tools[0].mark.clone());
    assert!(matches!(Conn::open(&e, lim()).unwrap().call("ok", json!({})), Err(Fail::Changed(_))));
}
#[test] fn slow_call_times_out_and_next_works() {
    let mut c = open("x"); let t = Instant::now(); assert!(matches!(c.call("slow", json!({})), Err(Fail::Timeout(_)))); assert!(t.elapsed() < Duration::from_secs(2));
    std::thread::sleep(Duration::from_millis(2300)); assert_eq!(c.call("ok", json!({})).unwrap().text.trim(), "좋음"); // 늦게 온 답이 섞이지 않음
}
#[test] fn big_answers() {
    let r = open("x").call("long", json!({})).unwrap(); assert!(r.cut && r.text.len() <= 64 << 10);
    let mut c = open("x"); assert!(matches!(c.call("huge", json!({})), Err(Fail::TooBig(_)))); assert!(c.call("ok", json!({})).is_err());
}
#[test] fn images_filtered_errors_told() {
    let mut c = open("x"); let r = c.call("img", json!({})).unwrap(); assert_eq!((r.images.len(), r.dropped), (1, 2));
    assert_eq!(c.call("err", json!({})).unwrap_err(), Fail::Refused("파일이 없음".into()));
    assert!(c.call("die", json!({})).unwrap_err().say().contains("메모리 부족"));
}
#[test] fn secrets_not_passed() { std::env::set_var("ANTHROPIC_API_KEY", "비밀"); let t = open("x").call("env", json!({})).unwrap().text; assert!(!t.contains("ANTHROPIC") && t.contains("PATH"), "{}", t); }
#[test] fn bad_programs() {
    match Conn::open(&ent("die"), lim()) { Err(e) => assert!(e.say().contains("설정이 틀렸습니다"), "{:?}", e), _ => panic!() }
    let t = Instant::now(); let l = Limits { start: Duration::from_secs(1), ..lim() }; assert!(matches!(Conn::open(&ent("mute"), l), Err(Fail::Timeout(_)))); assert!(t.elapsed() < Duration::from_secs(5));
    for p in ["python3", "/없음/x.exe"] { let mut e = ent("x"); e.cmd = PathBuf::from(p); assert!(matches!(Conn::open(&e, lim()), Err(Fail::Start(_)))); }
}
#[test] fn process_gone_after_drop() { let c = open("x"); let p = c.pid(); assert!(std::path::Path::new(&format!("/proc/{}", p)).exists()); drop(c); assert!(!std::path::Path::new(&format!("/proc/{}", p)).exists()); }
#[test] fn program_not_reading_input_still_times_out() {
    let mut c = open("x"); let t = Instant::now(); let _ = c.call("slow", json!({}));
    assert!(matches!(c.call("ok", json!({"a": "x".repeat(1 << 20)})), Err(Fail::Timeout(_)))); assert!(t.elapsed() < Duration::from_millis(2600), "{:?}", t.elapsed());
}
