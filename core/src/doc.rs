//! PAS 문서 (`*.pas.json`) — 단 하나의 기준 파일
//!
//! 읽을 수 있는 것: ① PAS 문서 ② 「저장하기」 파일(`배치표_저장_*.json` = 배치표 + 편집상태 + 추가그림_데이터) ③ 배치표 json.
//! 어느 것이든 같은 모양 `PasDoc`으로 맞춘다:
//!   배치표 = 칸 이름(「쪽_칸」)의 바탕. 편집 = 그 배치표 위에 덧씌우는 화면 St(geo img view add del lab txt tpl sty dat pan)
//!   + rt(서식 있는 글) · hd(머리 칸) · lock(잠금).
//! 저장 파일의 「배치표」는 화면이 손본 것을 이미 굳혀 넣은 것이라(build_plan), 변환하면 그것을 바탕으로 삼고
//! 편집은 그 바탕의 처음 상태(화면 fresh())로 둔다. 옛 편집상태는 `옛편집상태`에 그대로 남겨 잃지 않는다.
use crate::util::*;
use serde_json::{json, Map, Value};

pub const FORMAT: i64 = 1;
/// 화면 St 의 칸별 지도들 (+ v2.6.3 새 것)
/// v2.6.9: mm = 격자 밖 밀리미터 자리 [x, y, 너비, 높이] (판 왼쪽 위 기준), tag = 칸 이름표(문서 안에서 하나뿐)
pub const ED_MAPS: [&str; 16] = ["geo", "img", "view", "add", "del", "lab", "txt", "tpl", "sty", "dat", "rt", "hd", "lock", "그림목록", "mm", "tag"];
/// 글 모양 꾸밈 열쇠 (화면 kan.rs TXT_KEYS)
pub const TXT_KEYS: [&str; 11] = ["fw", "fi", "fu", "ls", "ff", "ta", "lh", "va", "pd", "ti", "tp"];
/// 그림 설명 띠 열쇠 (화면 kan.rs CAP_KEYS)
pub const CAP_KEYS: [&str; 15] = ["cap", "cpc", "cpos", "cns", "cbg", "cal", "cfs", "cvno", "cvnm", "cvrs", "cvrz", "ctno", "ctnm", "ctrs", "ctrz"];
/// 칸 꾸밈 기본 열쇠 (화면 kan.rs): 바탕 · 글씨 · 글자 크기(pt) · 테두리 · 테두리 색 · 이름 숨김 · 앞뒤 순서 · 글자 스타일
/// v2.6.8: sub = 부제 띠 {켬, pt, 모양, 색, 글색, 높이}
/// v2.6.9: ks = 칸 스타일 이름 (통합정보.칸스타일, 스타일을 고치면 그 스타일을 쓰는 칸이 모두 따라 바뀜)
/// v2.6.16: gp = 그룹 이름 (같은 쪽에서 이름이 같은 칸들이 한 그룹 — Ctrl+G)
/// v2.6.29: cn = 등록한 칸에서 붙인 칸의 여덟 자리 코드 (comp.rs)
/// v2.6.13: 칸 제목 꾸밈 — mk 표시 그림(data:image) · mkw 그림 폭 mm · mkg 그림과 글 사이 mm · mkc 막대 색 · lfs 제목 pt · lff 제목 글꼴 · lfw 제목 굵게 · lfc 제목 글색
pub const TTL_KEYS: [&str; 8] = ["mk", "mkw", "mkg", "mkc", "lfs", "lff", "lfw", "lfc"];
pub const STY_KEYS: [&str; 12] = ["bg", "fg", "fs", "bd", "bc", "lb", "z", "ts", "sub", "ks", "gp", "cn"];
/// 배치표 칸에 따로 이름이 있는 꾸밈 열쇠 — 나머지(fit · rad · op · ts · sub · ks …)는 모두 「칸꾸밈」 묶음으로 굳힘 (v2.6.9: 부제 띠가 다시 만들 때 사라지던 것 고침)
pub const STY_NAMED: [&str; 7] = ["bg", "fg", "bd", "bc", "lb", "fs", "z"];
/// 칸 스타일에 옮겨 적지 않는 열쇠 (칸마다 다른 앞뒤 순서 · 스타일 이름 자체)
pub const STY_NOT_STYLE: [&str; 4] = ["z", "ks", "gp", "cn"];
/// 칸 스타일 이름이 있는 꾸밈에 스타일 값을 밑에 깔아 실제 모양을 만듦 (칸 값이 이김)
pub fn sty_merge(own: &Value, styles: &Value) -> Value {
    let mut st = if own.is_object() { own.clone() } else { json!({}) };
    if let Some(def) = st["ks"].as_str().and_then(|n| styles.get(n)).and_then(|d| d.as_object()).cloned() {
        for (key, v) in def { if STY_NOT_STYLE.contains(&key.as_str()) || v.is_null() { continue; } if st.get(&key).map(|x| x.is_null()).unwrap_or(true) { st[&key] = v; } }
    }
    st
}
/// 글자 스타일을 지울 때: own(칸 꾸밈 · 칸 스타일 값)이 그 이름을 쓰면 같은 모양이 되게 값을 옮겨 적고 이름을 뗌.
/// merged = 칸에 지금 깔려 있는 값 (거기 이미 있는 것은 옮기지 않음). 바꿨으면 true
pub fn ts_drop(own: &mut Value, merged: &Value, name: &str, style: &Value) -> bool {
    if own["ts"].as_str() != Some(name) { return false; }
    let Some(o) = own.as_object_mut() else { return false };
    o.shift_remove("ts");
    for (key, f) in [("ff", "글꼴"), ("fs", "pt"), ("fw", "굵게"), ("fi", "기울임"), ("fg", "색"), ("lh", "줄간격")] {
        if !merged[key].is_null() { continue; }
        let v = &style[f];
        let v2 = match key {
            "lh" => v.as_f64().map(|x| json!((x * 100.0).round())),
            "fi" => v.as_bool().filter(|b| *b).map(|_| json!(true)),
            "ff" | "fg" => v.as_str().filter(|x| !x.is_empty()).map(|x| json!(x)),
            _ => if v.is_null() { None } else { Some(v.clone()) },
        };
        if let Some(v2) = v2 { o.insert(key.into(), v2); }
    }
    true
}
/// 이름표로 쓸 수 있는지 — 비지 않고, 칸 이름 꼴(「3_2」 · 「n…」)이 아니며, 40자 안
pub fn tag_ok(t: &str) -> Result<(), String> {
    let t2 = t.trim();
    if t2.is_empty() { return Err("이름표가 비었습니다".into()); }
    if t2 != t { return Err("이름표 앞뒤에 빈칸을 두지 마세요".into()); }
    if t.chars().count() > 40 { return Err("이름표는 40자 안".into()); }
    if is_orig(t) || (t.starts_with('n') && t[1..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)) { return Err(format!("「{}」은(는) 칸 이름 꼴이라 이름표로 쓸 수 없습니다", t)); }
    Ok(())
}

/// 잠금 단계 (v2.6.8: 꾸밈만 더함) — 자유 · 꾸밈만(자리 · 크기 · 글은 막고 꾸밈만) · 글만(글 · 표 셀만) · 잠김
pub const LOCK_LEVELS: [&str; 4] = ["자유", "꾸밈만", "글만", "잠김"];
/// 단계 → (글을 고칠 수 있나, 꾸밈을 고칠 수 있나)
pub fn lock_flags(s: &str) -> (bool, bool) { match s { "잠김" => (false, false), "글만" => (true, false), "꾸밈만" => (false, true), _ => (true, true) } }
/// 두 잠금(칸 · 쪽)을 합침 — 둘 다 허락하는 것만 남김 (꾸밈만 + 글만 = 잠김)
pub fn lock_join(a: &str, b: &str) -> &'static str {
    let (x, y) = (lock_flags(a), lock_flags(b));
    match (x.0 && y.0, x.1 && y.1) { (true, true) => "자유", (true, false) => "글만", (false, true) => "꾸밈만", _ => "잠김" }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source { Pas, Save, Plan }

#[derive(Clone, Debug)]
pub struct PasDoc { pub v: Value }

/// 빈 문서 한 장 (A3 가로)
pub fn blank(now: &str) -> Value { blank_with(now, &Value::Null).unwrap_or_default() }
/// 새 문서 이름으로 쓸 글 (빈 글이면 「새 문서」)
pub fn new_name(spec: &Value) -> String {
    let s: String = sv(&spec["이름"]).chars().filter(|c| !c.is_control()).take(60).collect();
    if s.trim().is_empty() { "새 문서".into() } else { s.trim().into() }
}
/// 새 문서 창에서 정한 대로 빈 문서를. spec = {이름, 쪽수, w, h, hdrTop, mb, ml, mr, gut, rgut} (빠진 것은 A3 기본값). 편집용지 설정과 같은 값에 담김
pub fn blank_with(now: &str, spec: &Value) -> Result<Value, String> {
    let roles: Vec<Value> = [("title", "대제목", 25.0, true), ("meta", "프로젝트명 · 섹션 경로", 8.5, false), ("sub", "소제목", 12.5, true), ("body", "본문 · 도면 글", 9.6, false), ("cap", "캡션 · 표 · 숫자", 8.2, false), ("num", "쪽번호", 9.0, true)]
        .iter().map(|r| json!({"id": r.0, "name": r.1, "o": r.2, "p": r.2, "b": r.3})).collect();
    let mut p = json!({"w": 420, "h": 297, "ml": 20, "mr": 20, "mt": 45, "mb": 19, "gut": 4, "rgut": 4, "hdrTop": 13, "footY": 286.6, "cols": 12, "rows": 24, "머리높이": 26, "머리간격": 6});
    let given: Vec<(&str, f64)> = ["w", "h"].into_iter().chain(crate::paper::EDGES).filter_map(|k| spec[k].as_f64().map(|x| (k, x))).collect();
    if !given.is_empty() {
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        let was = p.clone();
        for (k, x) in given { if !(0.0..=2000.0).contains(&x) { return Err("크기와 여백은 0~2000mm 사이로 적어 주세요".into()); } p[k] = json!(r2(x)); }
        // 머리 높이는 작은 용지에서만 줄임 (글자 크기는 그대로라 커질 까닭이 없음)
        let (from, to) = ((fv(&was["w"]), fv(&was["h"])), (fv(&p["w"]), fv(&p["h"])));
        if to.0 * to.1 < from.0 * from.1 { p["머리높이"] = json!(crate::paper::scaled(26.0, from, to).max(14.0)); p["머리간격"] = json!(crate::paper::scaled(6.0, from, to).max(2.0)); }
        p["mt"] = json!(r2(fv(&p["hdrTop"]) + fv(&p["머리높이"]) + fv(&p["머리간격"])));
        p["footY"] = json!(r2(to.1 - fv(&p["mb"]) * 10.4 / 19.0));
        crate::paper::check(&p)?;
    }
    let n = match &spec["쪽수"] { Value::Null => 1, v => v.as_u64().filter(|n| (1..=300).contains(n)).ok_or("페이지 수는 1~300 사이로 적어 주세요")? };
    let pages: Vec<Value> = (0..n).map(|i| json!({"구역": "C", "묶음": "공통", "이름": if i == 0 { "첫 페이지" } else { "새 페이지" }, "블록": []})).collect();
    Ok(json!({"PAS문서": 1, "판번호": 1, "만든때": now, "고친때": now, "통합정보": {}, "그림": {}, "기록": [], "배치표": {
        "버전": new_name(spec), "설명": "", "글자위계": roles, "단계규칙": {"단계": []}, "판": p,
        "프로젝트": {"C": {"연번": "", "이름": "", "짧은이름": "", "연도": "", "역할": "", "선정이유": "", "색": "#1B272B"}},
        "쪽": pages,
        "묶음": [{"이름": "공통", "종류": "공통", "쪽": n}]
    }}))
}
/// 읽은 결과 — 저장 파일 안에 담겨 온 추가 그림(상대 경로 「추가그림/…」, data URL)도 함께
pub struct Loaded { pub doc: PasDoc, pub source: Source, pub images: Vec<(String, String)> }

/// 문자열 → PasDoc. when = 지금 시각 꼬리(YYYYMMDD-HHMMSS)
pub fn load_str(text: &str, when: &str) -> Result<Loaded, String> { load_str_with(text, when, &|_, _| None) }
/// ratio(문서의 「그림」 지도, 그림 지정) → 비율 (load_value_with)
pub fn load_str_with(text: &str, when: &str, ratio: &dyn Fn(&Value, &Value) -> Option<f64>) -> Result<Loaded, String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("JSON으로 읽지 못했습니다: {}", e))?;
    let gmap = v["그림"].clone();
    load_value_with(v, when, &|sp| ratio(&gmap, sp))
}

/// 화면 문서의 도장 → 굳힌 배치표 기준: 남은 배치표 칸(뺀 칸만큼 당겨짐) 다음에 새 칸이 차례로 옴
fn move_stamps(v: &Value) -> Vec<Value> {
    let ed = &v["편집"];
    let dead = |k: &str| ed["del"][k].as_bool().unwrap_or(false);
    ed["도장"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|mut s| {
        let k = sv(&s["칸"]);
        if k.is_empty() { return Some(s); }
        if dead(&k) { return None; }
        let (p, i) = if let Some(a) = ed["add"].get(&k) {
            let p = a["p"].as_u64()? as usize;
            let mine: Vec<&String> = ed["add"].as_object()?.iter().filter(|(x, a)| a["p"].as_u64() == Some(p as u64) && !dead(x)).map(|x| x.0).collect();
            let n = v["배치표"]["쪽"][p]["블록"].as_array()?.len();
            (p, n.checked_sub(mine.len())? + mine.iter().position(|x| **x == k)?)
        } else {
            let (p, i) = k.split_once('_')?;
            let (p, i): (usize, usize) = (p.parse().ok()?, i.parse().ok()?);
            (p, i - (0..i).filter(|j| dead(&format!("{}_{}", p, j))).count())
        };
        s["칸"] = json!(format!("{}_{}", p, i)); s["쪽"] = json!(p);
        Some(s)
    }).collect()
}
pub fn load_value(v: Value, when: &str) -> Result<Loaded, String> { load_value_with(v, when, &|_| None) }
/// ratio: 그림 지정 → 그림(자르기 · 돌리기까지)의 가로/세로 비. 「원본」을 적지 않던 예전 저장본에서 줄인 그림을 되찾을 때 씀
pub fn load_value_with(mut v: Value, when: &str, ratio: &dyn Fn(&Value) -> Option<f64>) -> Result<Loaded, String> {
    if !v.is_object() { return Err("문서가 아닙니다 (맨 바깥이 { } 가 아님)".into()); }
    if v.get("PAS문서").is_some() {
        // v2.6.7: 화면이 저장한 문서는 「배치표」가 이미 편집을 굳힌 것이고 「편집」은 바탕 시안 기준이다
        // (바탕 = {지문, 이름}, 지문 ≠ 지금 배치표 지문). 그 위에 편집을 또 굳히면 새 칸이 두 번 생기고
        // 뺀 칸 · 옮긴 칸의 번호가 어긋난다 → 굳힌 배치표를 바탕으로 삼고 편집은 새로 (판 설정만 이어받음).
        // 바탕은 명령줄 문서처럼 지문 글자로 바꿔 두어 다시 읽어도 또 바꾸지 않음.
        let screen_baked = v["바탕"].is_object()
            && !sv(&v["바탕"]["지문"]).is_empty()
            && v["배치표"]["쪽"].is_array()
            && sv(&v["바탕"]["지문"]) != base_sig(&v["배치표"]);
        if screen_baked {
            let pan = v["편집"]["pan"].clone();
            // v2.6.14 검수 도장: 편집에 있던 것을 굳힌 배치표의 칸 번호로 옮겨 살림 (예전엔 다시 열면 사라짐)
            let st = move_stamps(&v);
            if let Some(o) = v["배치표"].as_object_mut() { if st.is_empty() { o.shift_remove("도장"); } else { o.insert("도장".into(), Value::Array(st)); } }
            let old = v["편집"].take();
            let views = crate::unbake::restore_views(&old, &mut v["배치표"], ratio); // 굳힌 자르기 → 원본 그림 + 보이는 범위
            let mut ed = fresh_edit(&v["배치표"]);
            ed["view"] = Value::Object(views);
            ed["pan"] = pan;
            v["편집"] = ed;
            let sig = base_sig(&v["배치표"]);
            v["바탕"] = json!(sig);
        }
        let mut d = PasDoc { v };
        d.normalize(when);
        return Ok(Loaded { doc: d, source: Source::Pas, images: vec![] });
    }
    if !v["쪽"].is_array() { return Err("배치표가 아닙니다 (「쪽」이 없음)".into()); }
    let o = v.as_object_mut().unwrap();
    let es = o.shift_remove("편집상태");
    let imgs = o.shift_remove("추가그림_데이터");
    let source = if es.is_some() || imgs.is_some() { Source::Save } else { Source::Plan };
    let mut images = vec![];
    if let Some(Value::Object(m)) = imgs { for (k, u) in m { images.push((k, sv(&u))); } }
    let plan = v;
    let ed = fresh_edit(&plan);
    let info = default_info(&plan);
    let mut d = json!({
        "PAS문서": FORMAT, "판번호": 1, "만든때": when, "고친때": when,
        "바탕": base_sig(&plan),
        "배치표": plan, "편집": ed, "통합정보": info, "그림": {}, "기록": [],
    });
    if let Some(es) = es { d["옛편집상태"] = es; }
    let mut d = PasDoc { v: d };
    d.normalize(when);
    Ok(Loaded { doc: d, source, images })
}

/// 배치표 칸 꾸밈 → 편집.sty 값 (화면 kan.rs sty_of_block과 같음)
pub fn sty_of_block(b: &Value) -> Option<Value> {
    let mut o = Map::new();
    for (pk, k) in [("배경", "bg"), ("글씨", "fg"), ("테두리", "bd")] { if let Some(v) = b.get(pk).filter(|v| v.is_string()) { o.insert(k.into(), v.clone()); } }
    if b.get("글자꾸밈").is_some() { if let Some(v) = b.get("글자").filter(|v| v.is_number()) { o.insert("fs".into(), v.clone()); } }
    if let Some(z) = b.get("순서").and_then(|v| v.as_i64()) { o.insert("z".into(), json!(z)); }
    if let Some(g) = b.get("글모양").and_then(|v| v.as_object()) { for k in TXT_KEYS { if let Some(v) = g.get(k).filter(|v| !v.is_null()) { o.insert(k.into(), v.clone()); } } }
    if let Some(v) = b.get("테두리색").filter(|v| v.is_string()) { o.insert("bc".into(), v.clone()); }
    if b.get("이름보이기").and_then(|v| v.as_bool()) == Some(false) { o.insert("lb".into(), json!("숨김")); }
    if b.get("이름보이기").and_then(|v| v.as_str()) == Some("자리만") { o.insert("lb".into(), json!("자리만")); } // v2.6.13
    if let Some(g) = b.get("그림설명").and_then(|v| v.as_object()) { for k in CAP_KEYS { if let Some(v) = g.get(k).filter(|v| !v.is_null()) { o.insert(k.into(), v.clone()); } } }
    if let Some(v) = b.get("글자스타일").filter(|v| v.is_string()) { o.insert("ts".into(), v.clone()); }
    if let Some(g) = b.get("칸꾸밈").and_then(|v| v.as_object()) { for (k, v) in g { if !v.is_null() && !STY_NAMED.contains(&k.as_str()) { o.insert(k.clone(), v.clone()); } } }
    if o.is_empty() { None } else { Some(Value::Object(o)) }
}
/// 배치표 자료 → 편집.dat 값 (화면 kan.rs dat_of_block과 같음 — 복합 칸 그림은 src 「쪽_칸#j」)
pub fn dat_of_block(b: &Value, k: &str) -> Option<Value> {
    let mut d = b.get("자료").filter(|v| v.is_object())?.clone();
    if let Some(ps) = d.get_mut("칸").and_then(|v| v.as_array_mut()) {
        for (j, p) in ps.iter_mut().enumerate() { if p.get("그림").map(|g| g.is_object()).unwrap_or(false) { p["src"] = json!(format!("{}#{}", k, j)); } }
    }
    Some(d)
}

/// 배치표의 처음 편집 상태 (화면 fresh(): geo · img · sty · dat 은 배치표 값, 나머지는 빔)
pub fn fresh_edit(plan: &Value) -> Value {
    let (mut geo, mut img, mut sty, mut dat) = (Map::new(), Map::new(), Map::new(), Map::new());
    let (mut mm, mut tag, mut lock) = (Map::new(), Map::new(), Map::new());
    // v2.6.22: 화면에서 건 잠금이 저장본을 다시 읽을 때 풀리지 않게 (칸 · 쪽)
    let locked = |v: &Value| v["잠금"].as_str().filter(|l| LOCK_LEVELS[1..].contains(l)).map(|l| json!(l));
    for (pi, pg) in plan["쪽"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        if let Some(l) = locked(pg) { lock.insert(format!("p{}", pi), l); }
        for (bi, b) in pg["블록"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let k = format!("{}_{}", pi, bi);
            if let Some(l) = locked(b) { lock.insert(k.clone(), l); }
            geo.insert(k.clone(), json!([b["c"].as_i64().unwrap_or(0), b["n"].as_i64().unwrap_or(1), b["r"].as_i64().unwrap_or(0), b["m"].as_i64().unwrap_or(1)]));
            img.insert(k.clone(), if b["그림"].is_object() { json!(k) } else { Value::Null });
            if let Some(s) = sty_of_block(b) { sty.insert(k.clone(), s); }
            if let Some(d) = dat_of_block(b, &k) { dat.insert(k.clone(), d); }
            if let Some(m) = mm_of(&b["mm"]) { mm.insert(k.clone(), json!(m)); }
            if let Some(t) = b["이름표"].as_str().filter(|t| !t.is_empty()) { tag.insert(k.clone(), json!(t)); }
        }
    }
    let mut e = json!({"geo": geo, "img": img, "view": {}, "add": {}, "del": {}, "lab": {}, "txt": {}, "tpl": {}, "sty": sty, "dat": dat, "pan": null,
           "rt": {}, "hd": {}, "lock": lock, "mm": mm, "tag": tag});
    if plan["도장"].as_array().map(|a| !a.is_empty()).unwrap_or(false) { e["도장"] = plan["도장"].clone(); }
    e
}

/// [x, y, 너비, 높이] mm 네 수 (너비 · 높이 > 0)
pub fn mm_of(v: &Value) -> Option<[f64; 4]> {
    let a = v.as_array().filter(|a| a.len() == 4)?;
    let m = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?];
    if m[2] > 0.0 && m[3] > 0.0 { Some(m) } else { None }
}

/// 배치표에서 통합정보 만들기 (화면 info.rs: 쪽배분설정이 있으면 그것, 없으면 구역 차례로)
pub fn default_info(plan: &Value) -> Value {
    let mut info = match plan.get("쪽배분설정").filter(|v| v.is_object()) {
        Some(s) => s.clone(),
        None => {
            let mut bundles: Vec<Value> = vec![];
            let mut last = String::new();
            for pg in plan["쪽"].as_array().cloned().unwrap_or_default() {
                let sec = sv(&pg["구역"]);
                if sec == last { if let Some(b) = bundles.last_mut() { let n = b["장수"].as_i64().unwrap_or(0) + 1; b["장수"] = json!(n); } continue; }
                last = sec.clone();
                bundles.push(match sec.as_str() { "C" => json!({"종류": "공통", "장수": 1}), "E" => json!({"종류": "마무리", "장수": 1}), s => json!({"종류": "프로젝트", "연번": s.trim_start_matches('P'), "장수": 1}) });
            }
            let mut pinfo = Map::new();
            if let Some(o) = plan["프로젝트"].as_object() { for (k, v) in o { if let Some(no) = k.strip_prefix('P') { pinfo.insert(no.into(), json!({"연번": no, "이름": v["이름"], "짧은이름": v["짧은이름"], "연도": v["연도"], "결과": v["결과"], "선정이유": ""})); } } }
            json!({"총쪽수": plan["쪽"].as_array().map(|a| a.len()).unwrap_or(0), "배분": "점수순", "최소점수": 50, "묶음": bundles, "프로젝트정보": pinfo, "인적사항": {"이름": plan["프로젝트"]["C"]["이름"]}})
        }
    };
    if !info["인적사항항목"].is_array() {
        let items: Vec<Value> = plan["인적사항칸"].as_array().cloned().unwrap_or_default().iter()
            .map(|p| json!({"키": sv(&p[0]), "이름": sv(&p[1]), "숨김": false})).collect();
        info["인적사항항목"] = Value::Array(items);
    }
    if !info["인적사항"].is_object() { info["인적사항"] = json!({}); }
    if !info["프로젝트정보"].is_object() { info["프로젝트정보"] = json!({}); }
    if !info["글꼴"].is_object() { info["글꼴"] = json!({"자주": []}); }
    if !info["글자스타일"].is_array() { info["글자스타일"] = json!([]); }
    if !info["칸스타일"].is_object() { info["칸스타일"] = json!({}); }
    // 묶음 이름 · 상태: 배치표 「묶음」 목록과 차례가 같으면 그 이름을 씀
    let names: Vec<String> = plan["묶음"].as_array().map(|a| a.iter().map(|b| sv(&b["이름"])).collect()).unwrap_or_default();
    if let Some(bs) = info["묶음"].as_array_mut() {
        let same = names.len() == bs.len();
        let mut pn = 0;
        for (i, b) in bs.iter_mut().enumerate() {
            let kind = sv(&b["종류"]);
            if kind == "프로젝트" { pn += 1; }
            if sv(&b["이름"]).is_empty() {
                let nm = if same && !names[i].is_empty() { names[i].clone() } else if kind == "프로젝트" { format!("프로젝트{}", pn) } else { kind.clone() };
                b["이름"] = json!(nm);
            }
            if !b["상태"].is_string() { b["상태"] = json!("쓰기"); }
        }
    }
    info
}

impl PasDoc {
    /// 빠진 칸을 채워 늘 같은 모양으로
    pub fn normalize(&mut self, when: &str) {
        let v = &mut self.v;
        if !v["판번호"].is_i64() { v["판번호"] = json!(1); }
        if !v["만든때"].is_string() { v["만든때"] = json!(when); }
        if !v["고친때"].is_string() { v["고친때"] = json!(when); }
        if !v["배치표"].is_object() { v["배치표"] = json!({"쪽": []}); }
        if !v["배치표"]["쪽"].is_array() { v["배치표"]["쪽"] = json!([]); }
        if !v["편집"].is_object() { v["편집"] = fresh_edit(&v["배치표"]); }
        for k in ED_MAPS { if k != "그림목록" && !v["편집"][k].is_object() { v["편집"][k] = json!({}); } }
        if v["편집"].get("pan").is_none() { v["편집"]["pan"] = Value::Null; }
        if !v["통합정보"].is_object() { let i = default_info(&v["배치표"]); v["통합정보"] = i; } else {
            // 모자란 것만 채움
            let base = default_info(&v["배치표"]);
            for k in ["인적사항항목", "인적사항", "프로젝트정보", "글꼴", "글자스타일", "칸스타일", "묶음"] { if v["통합정보"].get(k).map(|x| x.is_null()).unwrap_or(true) { v["통합정보"][k] = base[k].clone(); } }
        }
        crate::mend::shapes(v); // v2.6.22
        if !v["그림"].is_object() { v["그림"] = json!({}); }
        if !v["기록"].is_array() { v["기록"] = json!([]); }
        self.fill_tags();
    }
    /// 이름표가 없는 칸에 보이는 이름으로 이름표를 채움 — 같은 이름이 있으면 뒤에 번호 (v2.6.9)
    pub fn fill_tags(&mut self) {
        let mut used: std::collections::HashSet<String> = self.ed()["tag"].as_object().map(|o| o.values().map(sv).collect()).unwrap_or_default();
        let mut keys = vec![];
        for p in 0..self.page_count() { keys.extend(self.page_keys(p)); }
        let mut fresh = vec![];
        for k in keys {
            if self.ed()["tag"].get(&k).and_then(|t| t.as_str()).map(|t| !t.is_empty()).unwrap_or(false) { continue; }
            let t = self.new_tag(&self.label(&k), &self.kind(&k), &used);
            used.insert(t.clone());
            self.v["편집"]["tag"][&k] = json!(t);
            fresh.push((k, t));
        }
        if let Some(l) = self.v["기록"].as_array_mut() { crate::trace::forget(l, &fresh); } // 지운 칸이 쓰던 이름이면 그 기록은 이 칸 것이 아님
    }
    /// 보이는 이름 → 아직 안 쓴 이름표 (빈 이름은 종류 이름, 겹치면 「이름 2」 「이름 3」…)
    pub fn new_tag(&self, label: &str, kind: &str, used: &std::collections::HashSet<String>) -> String {
        let mut base: String = label.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| *c != '▌').take(30).collect::<String>().trim().to_string();
        if base.is_empty() || tag_ok(&base).is_err() { base = crate::cmd::kind_name(kind).to_string(); }
        if !used.contains(&base) { return base; }
        (2..).map(|i| format!("{} {}", base, i)).find(|t| !used.contains(t)).unwrap()
    }
    pub fn tag(&self, k: &str) -> String { sv(&self.ed()["tag"][k]) }
    /// 이름표 → 칸 이름 (살아 있는 칸만)
    pub fn find_tag(&self, t: &str) -> Option<String> {
        self.ed()["tag"].as_object()?.iter().find(|(k, v)| v.as_str() == Some(t) && self.live(k)).map(|(k, _)| k.clone())
    }
    /// 명령의 「칸」 값 → 칸 이름 (칸 이름 그대로 · 이름표). 모르면 「찾지 못함」 — 다른 칸을 고치지 않음
    pub fn resolve(&self, x: &str) -> Result<String, String> {
        if x.is_empty() || self.exists(x) { return Ok(x.to_string()); }
        crate::find::kan(self, x, None)
    }
    /// 밀리미터로 정한 자리 (없으면 격자 자리)
    pub fn mm(&self, k: &str) -> Option<[f64; 4]> { mm_of(&self.ed()["mm"][k]) }
    /// 칸의 실제 자리 mm [x, y, 너비, 높이]
    pub fn rect(&self, k: &str) -> [f64; 4] {
        if let Some(m) = self.mm(k) { return m; }
        let g = self.geo(k).unwrap_or([0, 1, 0, 1]);
        let gr = self.grid();
        [gr.x(g[0]), gr.y(g[2]), gr.ww(g[1]), gr.hh(g[3])]
    }
    /// 칸 스타일 정의들 (이름 → 꾸밈 값)
    pub fn kan_styles(&self) -> &Value { &self.info()["칸스타일"] }
    /// 실제 꾸밈 = 칸 스타일 위에 칸 값
    pub fn sty_eff(&self, k: &str) -> Value { sty_merge(&self.sty(k), self.kan_styles()) }
    /// 이 칸 스타일을 쓰는 칸들
    pub fn style_users(&self, name: &str) -> Vec<String> {
        let mut out = vec![];
        for p in 0..self.page_count() { for k in self.page_keys(p) { if self.sty(&k)["ks"].as_str() == Some(name) { out.push(k); } } }
        out
    }
    pub fn plan(&self) -> &Value { &self.v["배치표"] }
    pub fn ed(&self) -> &Value { &self.v["편집"] }
    pub fn info(&self) -> &Value { &self.v["통합정보"] }
    pub fn version_no(&self) -> i64 { self.v["판번호"].as_i64().unwrap_or(1) }
    pub fn to_pretty(&self) -> String { serde_json::to_string_pretty(&self.v).unwrap_or_default() }
    pub fn page_count(&self) -> usize { self.plan()["쪽"].as_array().map(|a| a.len()).unwrap_or(0) }
    /// 배치표 칸 (원래 칸)
    pub fn block(&self, k: &str) -> Option<&Value> {
        let (p, b) = split_key(k)?;
        self.plan()["쪽"].get(p)?["블록"].get(b)
    }
    pub fn is_added(&self, k: &str) -> bool { self.ed()["add"].get(k).map(|v| v.is_object()).unwrap_or(false) }
    /// 칸이 있는지 (뺀 칸도 있음으로 봄)
    pub fn exists(&self, k: &str) -> bool { self.block(k).is_some() || self.is_added(k) }
    pub fn deleted(&self, k: &str) -> bool { self.ed()["del"][k].as_bool().unwrap_or(false) }
    pub fn live(&self, k: &str) -> bool { self.exists(k) && !self.deleted(k) }
    pub fn page_of(&self, k: &str) -> Option<usize> {
        if let Some((p, _)) = split_key(k) { return Some(p); }
        self.ed()["add"][k]["p"].as_u64().map(|p| p as usize)
    }
    /// 그 쪽의 살아 있는 칸 이름들 (원래 칸 차례 → 새 칸)
    pub fn page_keys(&self, p: usize) -> Vec<String> {
        let mut ks = vec![];
        let nb = self.plan()["쪽"].get(p).and_then(|pg| pg["블록"].as_array()).map(|a| a.len()).unwrap_or(0);
        for b in 0..nb { let k = format!("{}_{}", p, b); if !self.deleted(&k) { ks.push(k); } }
        if let Some(o) = self.ed()["add"].as_object() { for (k, a) in o { if a["p"].as_u64() == Some(p as u64) && !self.deleted(k) { ks.push(k.clone()); } } }
        ks
    }
    pub fn geo(&self, k: &str) -> Option<[i64; 4]> {
        if let Some(a) = self.ed()["geo"][k].as_array() { if a.len() == 4 { return Some([a[0].as_i64().unwrap_or(0), a[1].as_i64().unwrap_or(1), a[2].as_i64().unwrap_or(0), a[3].as_i64().unwrap_or(1)]); } }
        let b = self.block(k)?;
        Some([b["c"].as_i64().unwrap_or(0), b["n"].as_i64().unwrap_or(1), b["r"].as_i64().unwrap_or(0), b["m"].as_i64().unwrap_or(1)])
    }
    pub fn kind(&self, k: &str) -> String {
        if let Some(a) = self.ed()["add"].get(k).filter(|v| v.is_object()) { return sv(&a["kind"]); }
        self.block(k).map(|b| sv(&b["k"])).unwrap_or_default()
    }
    pub fn label(&self, k: &str) -> String {
        if let Some(l) = self.ed()["lab"].get(k).filter(|v| v.is_string()) { return sv(l); }
        if let Some(a) = self.ed()["add"].get(k).filter(|v| v.is_object()) { return sv(&a["label"]); }
        self.block(k).map(|b| sv(&b["label"])).unwrap_or_default()
    }
    pub fn text(&self, k: &str) -> String {
        if let Some(t) = self.ed()["txt"].get(k).filter(|v| v.is_string()) { return sv(t); }
        if let Some(r) = self.ed()["rt"].get(k).and_then(|v| v.as_array()) { return r.iter().map(|x| sv(&x["t"])).collect(); }
        self.block(k).map(|b| sv(&b["text"])).unwrap_or_default()
    }
    pub fn sty(&self, k: &str) -> Value { self.ed()["sty"].get(k).cloned().filter(|v| v.is_object()).unwrap_or(json!({})) }
    pub fn img_of(&self, k: &str) -> Option<String> { self.ed()["img"].get(k).and_then(|v| v.as_str()).map(|s| s.to_string()) }
    /// 잠금 단계 (칸 자체 · 그 쪽 가운데 더 센 것)
    pub fn lock_of(&self, k: &str) -> String {
        let a = sv(&self.ed()["lock"][k]);
        let b = self.page_of(k).map(|p| sv(&self.ed()["lock"][format!("p{}", p)])).unwrap_or_default();
        lock_join(&a, &b).into()
    }
    /// 지금 판 = 배치표 「판」 + 손본 판 설정 (화면 pan_eff와 같은 식)
    pub fn pan_eff(&self) -> Value {
        let mut p = self.plan()["판"].clone();
        if !p.is_object() { p = json!({"w": 297, "h": 210, "ml": 14, "mr": 14, "mt": 34, "mb": 17.5, "gut": 3, "rgut": 3, "hdrTop": 16.5, "footY": 201.5, "cols": 12, "rows": 12}); }
        let (top0, mt0) = (fv(&p["hdrTop"]), fv(&p["mt"]));
        if p.get("머리높이").is_none() { p["머리높이"] = json!(((mt0 - top0) * 0.86 * 100.0).round() / 100.0); }
        if p.get("머리간격").is_none() { p["머리간격"] = json!(((mt0 - top0) * 0.14 * 100.0).round() / 100.0); }
        if let Value::Object(o) = &self.ed()["pan"] {
            for (k, v) in o {
                if (k == "색" || k == "머리" || k == "머리띠" || k == "쪽번호") && v.is_object() {
                    if !p[k].is_object() { p[k] = json!({}); }
                    for (kk, vv) in v.as_object().unwrap() { p[k][kk] = vv.clone(); }
                } else { p[k] = v.clone(); }
            }
            if o.contains_key("mb") { p["footY"] = json!(fv(&p["h"]) - fv(&p["mb"]) / 2.0); }
        }
        p["mt"] = json!(fv(&p["hdrTop"]) + fv(&p["머리높이"]) + fv(&p["머리간격"]));
        crate::layout::derive(&mut p); // v2.6.4 머리 띠 · 전체 줄 수 · 쪽번호
        p
    }
    pub fn grid(&self) -> Grid { Grid::new(&self.pan_eff()) }
    /// 칸 글자 크기(pt) — 꾸밈 fs → 글자 스타일 → 배치표 「글자」 → 글자위계(본문 · 표는 캡션)
    pub fn font_pt(&self, k: &str) -> f64 {
        let st = self.sty_eff(k);
        if let Some(f) = st["fs"].as_f64() { return f; }
        if let Some(ts) = st["ts"].as_str() {
            if let Some(s) = self.info()["글자스타일"].as_array().and_then(|a| a.iter().find(|s| sv(&s["이름"]) == ts)) { if let Some(f) = s["pt"].as_f64() { return f; } }
        }
        if let Some(f) = self.block(k).and_then(|b| b["글자"].as_f64()) { return f; }
        let role = if self.kind(k) == "tbl" { "cap" } else { "body" };
        self.plan()["글자위계"].as_array().and_then(|a| a.iter().find(|r| sv(&r["id"]) == role)).and_then(|r| r["p"].as_f64()).unwrap_or(7.5)
    }
    /// 묶음 이름 목록 (통합정보 차례)
    pub fn bundle_names(&self) -> Vec<String> { self.info()["묶음"].as_array().map(|a| a.iter().map(|b| sv(&b["이름"])).collect()).unwrap_or_default() }
    /// 이름(전체 이름 · 「·」 앞 짧은 이름 · 종류)으로 묶음 찾기
    pub fn find_bundle(&self, name: &str) -> Option<usize> {
        let ns = self.bundle_names();
        let short = |s: &str| s.split(" · ").next().unwrap_or(s).trim().to_string();
        ns.iter().position(|n| n == name).or_else(|| ns.iter().position(|n| short(n) == short(name)))
            .or_else(|| { let ks: Vec<usize> = self.info()["묶음"].as_array().map(|a| a.iter().enumerate().filter(|(_, b)| sv(&b["종류"]) == name).map(|(i, _)| i).collect()).unwrap_or_default(); if ks.len() == 1 { Some(ks[0]) } else { None } })
    }
    /// 묶음에 든 쪽들 (쪽마다 「묶음」 이름으로)
    pub fn bundle_pages(&self, name: &str) -> Vec<usize> {
        let short = |s: &str| s.split(" · ").next().unwrap_or(s).trim().to_string();
        self.plan()["쪽"].as_array().map(|a| a.iter().enumerate().filter(|(_, pg)| { let b = sv(&pg["묶음"]); !b.is_empty() && (b == name || short(&b) == short(name)) }).map(|(i, _)| i).collect()).unwrap_or_default()
    }

    /// v2.6.13 묶음 이름(P01 · 공통 · 마무리 …, 색 프리셋 고르는 이름)의 쪽들
    pub fn bundle_pages_key(&self, key: &str) -> Vec<usize> { (0..self.page_count()).filter(|p| crate::pal::page_bundle(self.plan(), *p) == key).collect() }
    /// 칸 하나 요약 (MCP · CLI가 보여 줌)
    pub fn kan_info(&self, k: &str) -> Value {
        let g = self.geo(k).unwrap_or([0, 1, 0, 1]);
        let gr = self.grid();
        let _ = &gr;
        let m = self.rect(k);
        let mut o = json!({"칸": k, "이름표": self.tag(k), "종류": self.kind(k), "이름": self.label(k), "자리": g,
            "mm": {"x": r1(m[0]), "y": r1(m[1]), "w": r1(m[2]), "h": r1(m[3])},
            "글": self.text(k), "글자pt": self.font_pt(k), "잠금": self.lock_of(k)});
        if let Some(s) = self.img_of(k) { o["그림"] = json!(s); if let Some(f) = self.img_spec(&s) { o["그림파일"] = f["파일"].clone(); } }
        let st = self.sty(k);
        if st.as_object().map(|x| !x.is_empty()).unwrap_or(false) { o["꾸밈"] = st.clone(); }
        if let Some(ks) = st["ks"].as_str() { o["칸스타일"] = json!(ks); o["실제꾸밈"] = self.sty_eff(k); }
        if self.mm(k).is_some() { o["mm고정"] = json!(true); }
        if let Some(d) = self.ed()["dat"].get(k).filter(|v| v.is_object()) { o["자료종류"] = d["종류"].clone(); if d["표"].is_array() { o["표크기"] = json!([d["표"].as_array().unwrap().len(), d["표"][0].as_array().map(|a| a.len()).unwrap_or(0)]); } }
        if let Some(z) = crate::pic::size(self, k) { o["자료종류"] = json!("도형"); o["도형"] = z; }
        if let Some(b) = self.block(k) { for f in ["특수", "준비", "메모"] { if !b[f].is_null() { o[f] = b[f].clone(); } } }
        if self.is_added(k) { o["새칸"] = json!(true); }
        if self.ed()["rt"].get(k).is_some() { o["서식글"] = self.ed()["rt"][k].clone(); }
        o
    }
    /// 그림 id → 배치표 그림 지정 (칸 이름 「쪽_칸」, 복합 칸 「쪽_칸#j」, CLI가 넣은 그림목록)
    pub fn img_spec(&self, src: &str) -> Option<Value> {
        if let Some(sp) = self.ed().get("그림목록").and_then(|m| m.get(src)).filter(|v| v.is_object()) { return Some(sp.clone()); }
        if let Some((k, j)) = src.split_once('#') { return self.block(k)?["자료"]["칸"].get(j.parse::<usize>().ok()?)?["그림"].as_object().map(|o| Value::Object(o.clone())); }
        self.block(src).and_then(|b| b["그림"].as_object().map(|o| Value::Object(o.clone())))
    }
    /// 쪽 하나 자세히
    pub fn page_detail(&self, p: usize) -> Option<Value> {
        let pg = self.plan()["쪽"].get(p)?;
        let kans: Vec<Value> = self.page_keys(p).iter().map(|k| self.kan_info(k)).collect();
        let lk = { let s = sv(&self.ed()["lock"][format!("p{}", p)]); if s.is_empty() { "자유".to_string() } else { s } };
        let mut o = json!({"쪽": p, "쪽번호": p + 1, "이름": pg["이름"], "구역": pg["구역"], "묶음": pg["묶음"], "대제목": pg["대제목"], "틀": pg["틀"],
            "잠금": lk, "칸": kans});
        if let Some(h) = self.ed()["hd"].get(p.to_string()) { o["머리"] = h.clone(); }
        let g = self.pan_eff();
        o["판"] = json!({"w": g["w"], "h": g["h"], "cols": g["cols"], "rows": g["rows"]});
        Some(o)
    }
    /// 문서 요약 (쪽 · 칸 목록)
    pub fn summary(&self) -> Value {
        let mut pages = vec![];
        for p in 0..self.page_count() {
            let pg = &self.plan()["쪽"][p];
            let kans: Vec<Value> = self.page_keys(p).iter().map(|k| {
                let mut t = self.text(k);
                if t.chars().count() > 40 { t = t.chars().take(40).collect::<String>() + "…"; }
                { let mut o = json!({"칸": k, "이름표": self.tag(k), "종류": self.kind(k), "이름": self.label(k), "자리": self.geo(k).unwrap_or([0, 1, 0, 1]), "글": t}); if let Some(m) = self.mm(k) { o["mm"] = json!(m.map(r1)); } o }
            }).collect();
            pages.push(json!({"쪽": p, "쪽번호": p + 1, "이름": pg["이름"], "묶음": pg["묶음"], "대제목": pg["대제목"], "칸": kans}));
        }
        let g = self.pan_eff();
        json!({"판번호": self.v["판번호"], "고친때": self.v["고친때"], "쪽수": self.page_count(),
            "판": {"w": g["w"], "h": g["h"], "cols": g["cols"], "rows": g["rows"], "ml": g["ml"], "mr": g["mr"], "mt": g["mt"], "mb": g["mb"], "gut": g["gut"], "rgut": g["rgut"]},
            "묶음": self.info()["묶음"].as_array().map(|a| a.iter().map(|b| json!({"이름": b["이름"], "종류": b["종류"], "상태": b["상태"]})).collect::<Vec<_>>()).unwrap_or_default(),
            "쪽": pages, "기록수": self.v["기록"].as_array().map(|a| a.len()).unwrap_or(0)})
    }
}
fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }

/// 추가 그림 데이터(data URL) → `그림/<파일>` 파일들. 문서 「그림」 지도에 「추가그림/…」 → 「그림/…」을 적는다.
/// 돌려주는 것: (문서 폴더 기준 상대 경로, 파일 내용). 쓰기는 부르는 쪽이 한다(WASM에서도 쓰게).
pub fn externalize_images(doc: &mut PasDoc, images: &[(String, String)]) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let mut files = vec![];
    let mut warn = vec![];
    for (rel, url) in images {
        let name = rel.rsplit('/').next().unwrap_or(rel).to_string();
        if name.is_empty() { warn.push(format!("이름 없는 추가 그림 하나는 건너뜀 ({})", rel)); continue; }
        match crate::b64::decode(url) {
            Ok(bytes) if !bytes.is_empty() => {
                let out = format!("그림/{}", safe_name(&name));
                doc.v["그림"][rel.as_str()] = json!(out);
                files.push((out, bytes));
            }
            Ok(_) => warn.push(format!("빈 그림 데이터: {}", rel)),
            Err(e) => warn.push(format!("{}: {}", rel, e)),
        }
    }
    (files, warn)
}
pub fn safe_name(n: &str) -> String { n.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect() }
/// 배치표가 쓰는 추가 그림 경로 전부 (「추가그림/…」)
pub fn added_image_paths(plan: &Value) -> Vec<String> {
    let mut v = vec![];
    for pg in plan["쪽"].as_array().cloned().unwrap_or_default() { for b in pg["블록"].as_array().cloned().unwrap_or_default() {
        let mut push = |sp: &Value| if sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let f = sv(&sp["파일"]); if !f.is_empty() && !v.contains(&f) { v.push(f); } };
        push(&b["그림"]);
        if let Some(ps) = b["자료"]["칸"].as_array() { for pt in ps { push(&pt["그림"]); } }
    } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_doc_follows_the_window() {
        let d = blank_with("t", &json!({"이름": " 가\n나 ", "쪽수": 5, "w": 210, "h": 297, "ml": 15})).unwrap();
        assert_eq!((d["배치표"]["버전"].as_str(), d["배치표"]["쪽"].as_array().unwrap().len(), d["배치표"]["묶음"][0]["쪽"].as_u64(), fv(&d["배치표"]["판"]["ml"])), (Some("가나"), 5, Some(5), 15.0));
        assert_eq!(blank("t")["배치표"]["판"]["footY"], 286.6);
        for bad in [json!({"쪽수": 0}), json!({"쪽수": 301}), json!({"쪽수": "3"}), json!({"w": 10}), json!({"w": 1e9}), json!({"ml": 300, "mr": 200}), json!({"w": -5})] { assert!(blank_with("t", &bad).is_err(), "{}", bad); }
    }
    /// v2.6.7: 화면이 저장한 문서(배치표 = 굳힌 것, 바탕 = {지문}) 를 다시 굳혀도 새 칸이 두 번 생기지 않음
    #[test]
    fn screen_saved_doc_not_baked_twice() {
        let base = json!({"쪽": [{"이름": "가", "블록": []}]});
        let baked = json!({"쪽": [{"이름": "가", "블록": [{"k": "txt", "label": "새", "c": 0, "n": 4, "r": 0, "m": 4, "text": "", "새칸": true}]}]});
        let mut ed = fresh_edit(&base);
        ed["add"] = json!({"nX": {"p": 0, "kind": "txt"}});
        ed["geo"]["nX"] = json!([0, 4, 0, 4]);
        let v = json!({"PAS문서": 1, "바탕": {"지문": base_sig(&base), "이름": "x"}, "배치표": baked, "편집": ed});
        let d = load_value(v, "20261215-000000").unwrap().doc;
        assert!(d.ed()["add"].as_object().unwrap().is_empty());
        let (plan, _) = crate::bake::bake(&d, &|_| None);
        assert_eq!(plan["쪽"][0]["블록"].as_array().unwrap().len(), 1);
        // 다시 읽어도 그대로 (바탕이 지문 글자로 바뀜)
        let d2 = load_value(d.v.clone(), "20261215-000001").unwrap().doc;
        assert_eq!(d2.v["바탕"], d.v["바탕"]);
    }
}

#[cfg(test)]
mod stamp_keep {
    use super::*;
    #[test]
    fn moves_with_blocks() {
        let b = |n: usize| (0..n).map(|_| json!({"k": "txt", "c": 0, "n": 1, "r": 0, "m": 1})).collect::<Vec<_>>();
        let v = json!({"PAS문서": 1, "바탕": {"지문": "x", "이름": "a"}, "배치표": {"쪽": [{"블록": b(4)}], "판": {}},
            "편집": {"del": {"0_1": true}, "add": {"n1": {"p": 0}, "n2": {"p": 0}}, "도장": [{"번호": 1, "쪽": 0, "칸": "0_2", "자리": [0,0,1,1]}, {"번호": 2, "쪽": 0, "칸": "n2", "자리": [0,0,1,1]}, {"번호": 3, "쪽": 0, "칸": "0_1", "자리": [0,0,1,1]}]}});
        let d = load_value(v, "t").unwrap().doc;
        let s = d.ed()["도장"].as_array().unwrap();
        assert_eq!(s.iter().map(|x| sv(&x["칸"])).collect::<Vec<_>>(), ["0_1", "0_3"]);
    }
}
