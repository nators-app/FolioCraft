use pas_calc::*;
use serde_json::{json, Value};
fn go(n: &str, a: Value) -> Value { font::set_pretendard(include_bytes!("../../v9/글꼴/PretendardVariable.woff2")); run(n, &a).unwrap().v }
fn near(a: &Value, b: f64, e: f64) { let x = a.as_f64().unwrap(); assert!((x - b).abs() <= e, "{} != {}", x, b); }
fn kinds(v: &Value) -> Vec<&str> { v["문제"].as_array().unwrap().iter().map(|x| x["종류"].as_str().unwrap()).collect() }

#[test] fn union_and_cut() {
    let (a, b) = ("M0 0H10V10H0Z", "M5 5h10v10h-10z");
    near(&go("calc_path", json!({"할일": "합치기", "d": [a, b]}))["넓이"], 175.0, 1e-6);
    near(&go("calc_path", json!({"할일": "빼기", "d": [a, b]}))["넓이"], 75.0, 1e-6);
    near(&go("calc_path", json!({"할일": "겹친곳", "d": [a, b]}))["넓이"], 25.0, 1e-6);
    near(&go("calc_path", json!({"할일": "겹친곳빼기", "d": [a, b]}))["넓이"], 150.0, 1e-6);
    // 도는 방향이 반대여도 합쳐짐
    near(&go("calc_path", json!({"할일": "합치기", "d": [a, "M5 5V15H15V5Z"]}))["넓이"], 175.0, 1e-6);
}
#[test] fn hole_kept_and_result_reads_back() {
    let r = go("calc_path", json!({"할일": "빼기", "d": ["M0 0H10V10H0Z", "M3 3H7V7H3Z"]}));
    near(&r["넓이"], 84.0, 1e-6); assert_eq!(r["구멍"], 1);
    near(&go("calc_path", json!({"할일": "재기", "d": r["d"]}))["넓이"], 84.0, 1e-6);
}
#[test] fn circle_area_and_scale() {
    let r = go("calc_path", json!({"할일": "재기", "d": "M10 0A10 10 0 1 1 -10 0A10 10 0 1 1 10 0Z", "축척": 100, "오차": 0.005}));
    near(&r["넓이"], std::f64::consts::PI * 100.0, 0.3); near(&r["실제㎡"], 3.1416, 0.005); near(&r["가운데"][0], 0.0, 0.01);
}
#[test] fn offset_both_ways() {
    near(&go("calc_path", json!({"할일": "간격", "d": "M0 0H10V10H0Z", "거리": 1}))["넓이"], 144.0, 0.01);
    near(&go("calc_path", json!({"할일": "간격", "d": "M0 0H10V10H0Z", "거리": -1}))["넓이"], 64.0, 0.01);
    near(&go("calc_path", json!({"할일": "간격", "d": "M0 0V10H10V0Z", "거리": 1, "모서리": "둥글", "오차": 0.002}))["넓이"], 140.0 + std::f64::consts::PI, 0.05);
    near(&go("calc_path", json!({"할일": "선을면으로", "d": "M0 0H10", "거리": 2}))["넓이"], 20.0, 0.01);
}
#[test] fn align_and_space() {
    let b = json!([{"이름": "a", "x": 0, "y": 3, "w": 10, "h": 5}, {"이름": "b", "x": 12, "y": 0, "w": 10, "h": 9}, {"이름": "c", "x": 40, "y": 1, "w": 10, "h": 2}]);
    let r = go("calc_align", json!({"상자": b, "할일": ["위", "가로간격"]}));
    near(&r["상자"][1]["x"], 20.0, 1e-9); near(&r["상자"][0]["y"], 0.0, 1e-9);
    near(&go("calc_align", json!({"상자": b, "할일": ["가로간격"], "간격": 2}))["상자"][2]["x"], 24.0, 1e-9);
}
#[test] fn grid_scale_contrast() {
    let g = go("calc_grid", json!({"자리": [0, 0, 420, 297], "열": 12, "줄": 12, "가로간격": 4, "세로간격": 4, "여백": [45, 20, 18, 20], "점": [[51, 80]]}));
    near(&g["열"][11][0], 420.0 - 20.0 - g["열"][11][1].as_f64().unwrap(), 0.002);
    let s = go("calc_scale", json!({"실제": [36.0, 24.0], "칸": [200, 150]}));
    assert_eq!(s["권하는축척"], 200.0); near(&s["종이mm"][0], 180.0, 1e-9);
    let c = go("calc_contrast", json!({"짝": [{"글색": "#000", "바탕": "#FFFFFF"}, {"글색": "#AAAAAA", "바탕": "#FFFFFF"}]}));
    assert_eq!(c["짝"][0]["대비"], 21.0); assert_eq!(c["짝"][1]["읽힘"], false);
    let f = c["짝"][1]["권하는글색"].as_str().unwrap(); assert_eq!(go("calc_contrast", json!({"짝": [{"글색": f, "바탕": "#FFFFFF"}]}))["짝"][0]["읽힘"], true);
}
#[test] fn text_wraps_and_fits() {
    let r = go("calc_text", json!({"글들": [{"글": "건축 포트폴리오 배치 시안을 만듭니다", "pt": 10, "너비": 30}, {"글": "건축 포트폴리오", "pt": 10, "너비": 30, "맞춤": true}]}));
    let l = r["글들"][0]["줄"].as_array().unwrap();
    assert!(l.len() > 1); assert!(l.iter().all(|x| x["너비"].as_f64().unwrap() <= 30.0));
    let pt = r["글들"][1]["맞춤pt"].as_f64().unwrap();
    let w = go("calc_text", json!({"글들": [{"글": "건축 포트폴리오", "pt": pt}]}));
    near(&w["글들"][0]["너비"], 30.0, 0.06);
}
#[test] fn check_finds_each_kind() {
    let svg = r##"<rect x="0" y="0" width="100" height="60" fill="#FFFFFF"/><text x="10" y="10" font-size="4">첫째 글</text><text x="14" y="11" font-size="4">둘째 글</text>
      <text x="92" y="30" font-size="4">밖으로 나감</text><text x="10" y="30" font-size="1">작은 글</text><line x1="0" y1="39" x2="60" y2="39" stroke="#000" stroke-width="0.3"/><text x="10" y="40" font-size="4">지나가는 선</text>
      <text x="10" y="55" font-size="4" fill="#EEEEEE">흐린 글</text><script>alert(1)</script><image href="https://x.y/z.png" width="5" height="5"/>"##;
    let r = go("calc_svg_check", json!({"svg": svg, "vb": [0, 0, 100, 60]}));
    let k = kinds(&r);
    for w in ["글겹침", "글잘림", "작은글자", "선이글을지남", "색대비", "빠짐"] { assert!(k.contains(&w), "{} 없음: {}", w, r); }
    assert_eq!(k.iter().filter(|x| **x == "글겹침").count(), 1, "{}", r);
}
#[test] fn check_is_quiet_when_fine() {
    // 선 위에 흰 바탕을 깔고 글을 얹음 · 글이 테두리 상자 안에 있음 → 문제 없음
    let svg = r##"<line x1="0" y1="20" x2="80" y2="20" stroke="#000"/><rect x="28" y="16" width="24" height="8" fill="#fff" stroke="#000"/><text x="40" y="21.4" font-size="4" text-anchor="middle">지상 3층</text>"##;
    let r = go("calc_svg_check", json!({"svg": svg, "vb": [0, 0, 80, 40]})); assert_eq!(r["문제수"], 0, "{}", r);
}
#[test] fn clean_keeps_picture() {
    let svg = r##"<defs><linearGradient id="g"><stop offset="0" stop-color="#f00"/><stop offset="1" stop-color="#00f"/></linearGradient></defs><g id="안씀" onclick="x()"><path d="M1.123456 2.654321L50.9999999 20.5.5 30-1.5e1 3z" fill="url(#g)"/><path d="M1.234567 2.345678L60.987654 40.123456"  stroke="#000"/></g>"##;
    let r = go("calc_svg_clean", json!({"svg": svg, "vb": [0, 0, 70, 50]}));
    let s = r["svg"].as_str().unwrap(); assert!(!s.contains("onclick") && !s.contains("안씀") && s.contains(r#"id="g""#) && s.contains("M1.23 2.35L60.99 40.12"), "{}", s);
}
#[test] fn refuses_bad_input() {
    for (n, a) in [("calc_svg_check", json!({"svg": "<g><path></g>", "vb": [0, 0, 1, 1]})), ("calc_svg_check", json!({"svg": "", "vb": [0, 0, 0, 1]})), ("calc_path", json!({"할일": "합치기", "d": "헛글"})), ("calc_path", json!({"할일": "간격", "d": "M0 0H1V1Z"})),
        ("calc_text", json!({"글들": [{"글": "가", "pt": -1}]})), ("calc_grid", json!({"자리": [0, 0, 10, 10], "열": 12, "가로간격": 4})), ("없음", json!({})),
        ("calc_svg_check", json!({"svg": "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg>&a;</svg>", "vb": [0, 0, 1, 1]}))] { assert!(run(n, &a).is_err(), "{} {}", n, a); }
}
#[test] fn no_file_reading() {
    let p = std::env::temp_dir().join("pas_calc_비밀.png"); std::fs::write(&p, b"x").unwrap();
    let r = go("calc_svg_check", json!({"svg": format!(r#"<image href="{}" width="5" height="5"/>"#, p.display()), "vb": [0, 0, 5, 5]}));
    assert!(kinds(&r).contains(&"빠짐"));
}
#[test] fn see_through_background() {
    let svg = r##"<text x="5" y="10" font-size="4" fill="#FFFFFF">흰 글</text>"##;
    assert_eq!(kinds(&go("calc_svg_check", json!({"svg": svg, "vb": [0, 0, 40, 20]}))), ["바탕모름"]);
    assert_eq!(go("calc_svg_check", json!({"svg": svg, "vb": [0, 0, 40, 20], "바탕": "#1B272B"}))["문제수"], 0);
    assert_eq!(kinds(&go("calc_svg_check", json!({"svg": svg, "vb": [0, 0, 40, 20], "바탕": "#FFFFFF"}))), ["색대비"]);
}
/// AI 서비스는 도구 입력 이름에 영문만 받음 — 한글이 하나라도 있으면 PAS 도구 전체가 거절됨
#[test]
fn input_names_are_ascii() {
    fn look(v: &Value, n: &mut usize) {
        if let Some(o) = v["properties"].as_object() { for (k, x) in o { *n += 1; assert!(!k.is_empty() && k.len() <= 64 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)), "{}", k); look(x, n); } for r in v["required"].as_array().into_iter().flatten() { assert!(o.contains_key(r.as_str().unwrap()), "{}", r); } }
        if v["items"].is_object() { look(&v["items"], n); }
    }
    let mut n = 0; for t in tools().as_array().unwrap() { look(&t["inputSchema"], &mut n); }
    assert!(n > 40);
    let ko = go("calc_text", json!({"글들": [{"글": "가나다 라마", "pt": 10, "너비": 12}]}));
    assert_eq!(ko, go("calc_text", json!({"texts": [{"text": "가나다 라마", "pt": 10, "width": 12}]})));
    assert_eq!(go("calc_scale", json!({"scale": 100, "real": [30]})), go("calc_scale", json!({"축척": 100, "실제": [30]})));
}
