//! 12-01 글자 스타일을 지워도 쓰던 칸의 모양은 그대로
use pas_core::{cmd, doc};
use serde_json::json;

#[test]
fn text_style_delete_keeps_look() {
    let plan = json!({"판": {}, "쪽": [{"이름": "가", "블록": [
        {"종류": "text", "이름": "글", "text": "본문", "c": [0, 4], "r": [0, 2]},
        {"종류": "text", "이름": "글2", "text": "본문", "c": [4, 4], "r": [0, 2]}]}]});
    let mut d = doc::load_value(plan, "20261224-000000").unwrap().doc;
    let ap = |d: &mut doc::PasDoc, c: serde_json::Value| cmd::apply(d, &c, "CLI", "t").map(|_| ()).unwrap();
    ap(&mut d, json!({"명령": "글자스타일.정의", "이름": "큰 글", "값": {"pt": 13.0, "굵게": true, "줄간격": 1.6, "색": "#203040"}}));
    ap(&mut d, json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"ts": "큰 글", "fg": "#FF0000"}}));
    ap(&mut d, json!({"명령": "칸스타일.정의", "이름": "띠", "값": {"ts": "큰 글"}}));
    ap(&mut d, json!({"명령": "칸.스타일", "칸": "0_1", "이름": "띠"}));
    ap(&mut d, json!({"명령": "글자스타일.지움", "이름": "큰 글"}));
    for k in ["0_0", "0_1"] {
        let st = d.sty_eff(k);
        assert!(st["ts"].is_null(), "{}: {}", k, st);
        assert_eq!(st["fs"], 13.0, "{}: {}", k, st);
        assert_eq!(st["fw"], true);
        assert_eq!(st["lh"], 160.0);
    }
    assert_eq!(d.sty_eff("0_0")["fg"], "#FF0000"); // 칸에서 직접 정한 것이 이김
    assert_eq!(d.sty_eff("0_1")["fg"], "#203040");
}
