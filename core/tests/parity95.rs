//! 명령 95묶음 비교 (v2.6.22) — 화면 · 명령줄 · AI가 같은 코어를 쓰게 된 뒤, 뜻이 다시 갈라지지 않게 결과를 못 박아 둠.
//! 자료: fixtures/parity95.json = {"배치표", "정의", "묶음": [{"명령": […], "됨": true|false, "바뀐": {…}}]}
//! 「바뀐」은 적용 앞뒤가 다른 곳(길 → 새 값). 일부러 뜻을 바꿨으면 `PARITY_WRITE=1` 로 다시 쓰고 차이를 읽어 볼 것.
//! 화면 쪽은 tests/ui/08_parity.js 가 같은 파일을 실제 화면에 넣어 견줌.
use pas_core::{cmd, doc};
use serde_json::{json, Map, Value};

const F: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/parity95.json");
fn diff(a: &Value, b: &Value, at: &str, out: &mut Map<String, Value>) {
    if a == b { return; }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in y { diff(x.get(k).unwrap_or(&Value::Null), v, &format!("{}/{}", at, k), out); }
            for k in x.keys().filter(|k| !y.contains_key(*k)) { out.insert(format!("{}/{}", at, k), json!("(없음)")); }
        }
        _ => { out.insert(at.into(), b.clone()); }
    }
}
#[test]
fn ninety_five() {
    let mut f: Value = serde_json::from_str(&std::fs::read_to_string(F).unwrap()).unwrap();
    let mut base = doc::load_value(f["배치표"].clone(), "20261224-120000").unwrap().doc;
    let def = f["정의"].clone();
    cmd::apply(&mut base, &json!({"명령": "칸.프리셋", "칸": "1_1", "정의": def}), "시험", "20261224-120000").unwrap();
    cmd::ensure_pal(&mut base);
    let write = std::env::var("PARITY_WRITE").is_ok();
    let mut bad = vec![];
    let list = f["묶음"].as_array_mut().unwrap();
    assert_eq!(list.len(), 95);
    for (i, g) in list.iter_mut().enumerate() {
        let mut cmds = g["명령"].clone();
        for c in cmds.as_array_mut().unwrap() { if c.get("id").is_some() { c["정의"] = def.clone(); } }
        let mut d = base.clone();
        let r = cmd::apply_all(&mut d, &cmds, "시험", "20261224-120000");
        if r.is_err() { assert_eq!(d.v, base.v, "{}번째: 실패했는데 문서가 바뀜", i); }
        let mut m = Map::new();
        for k in ["편집", "통합정보"] { diff(&base.v[k], &d.v[k], k, &mut m); }
        diff(&base.v["배치표"]["쪽"], &d.v["배치표"]["쪽"], "배치표/쪽", &mut m);
        if m.contains_key("배치표/쪽") { m.insert("배치표/쪽".into(), json!(d.page_count())); }
        let (ok, m) = (json!(r.is_ok()), Value::Object(m));
        if write { g["됨"] = ok; g["바뀐"] = m; if let Err(e) = &r { g["까닭"] = json!(e); } }
        else if g["됨"] != ok || g["바뀐"] != m { bad.push(format!("{} {}\n  기대 {} {}\n  지금 {} {}  {}", i, g["명령"], g["됨"], g["바뀐"], ok, m, r.err().unwrap_or_default())); }
        // 되돌리기 자료를 거꾸로 넣으면 처음 그대로
        if !write { if let Ok(done) = cmd::apply_all(&mut base.clone(), &cmds, "시험", "20261224-120000") {
            for a in done.iter().rev() { cmd::apply(&mut d, &a.inverse, "시험", "t").unwrap(); }
            let mut m = Map::new();
            for k in ["편집", "통합정보"] { diff(&base.v[k], &d.v[k], k, &mut m); }
            m.retain(|_, v| !v.as_object().map(|o| o.is_empty()).unwrap_or(false) && !v.is_null());
            if !m.is_empty() { bad.push(format!("{} {} 되돌려도 남음: {}", i, g["명령"], Value::Object(m))); }
        } }
    }
    if write { std::fs::write(F, serde_json::to_string(&f).unwrap()).unwrap(); return; }
    assert!(bad.is_empty(), "{}묶음이 다름\n{}", bad.len(), bad.join("\n"));
}
