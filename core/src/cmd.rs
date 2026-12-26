//! 명령 — 모든 변경의 한 단위. `{"명령":"이름", ...}`
//! 화면 · CLI · MCP가 같은 이름을 쓴다. 처리 순서: 잠금 검사 → 적용 → 기록 → 되돌리기용 반대 명령 돌려줌.
//! 반대 명령은 늘 `{"명령":"되돌리기","곳":[{"길":[..],"값":..} | {"길":[..],"없음":true}]}` — 바꾸기 전 값을 그대로 되돌려 놓는다.
use crate::doc::PasDoc;
use crate::util::*;
use serde_json::{json, Map, Value};

pub const KINDS: [&str; 6] = ["img", "dwg", "txt", "tbl", "acc", "mix"];
/// 기록은 최근 이만큼만
pub const LOG_MAX: usize = 500;

/// 명령 하나를 적용한 결과
#[derive(Debug, Clone)]
pub struct Applied {
    /// 되돌리기 명령
    pub inverse: Value,
    /// 돌려줄 값 (새 칸 이름 등)
    pub result: Value,
    /// 사람이 읽는 한 줄
    pub said: String,
}

fn s<'a>(c: &'a Value, k: &str) -> Result<String, String> {
    match &c[k] {
        Value::String(x) if !x.is_empty() => Ok(x.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(format!("「{}」 값이 필요합니다", k)),
    }
}
fn u(c: &Value, k: &str) -> Result<usize, String> {
    c[k].as_u64().map(|x| x as usize).or_else(|| c[k].as_str().and_then(|x| x.trim_start_matches('p').parse().ok())).ok_or(format!("「{}」 (0부터 세는 숫자)이 필요합니다", k))
}
fn geo4(c: &Value, k: &str) -> Result<[i64; 4], String> {
    let a = c[k].as_array().filter(|a| a.len() == 4).ok_or(format!("「{}」은 [열, 열수, 줄, 줄수] 네 숫자입니다", k))?;
    let mut g = [0i64; 4];
    for (i, x) in a.iter().enumerate() { g[i] = x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)).ok_or(format!("「{}」 {}번째가 숫자가 아님", k, i + 1))?; }
    if g[1] < 1 || g[3] < 1 { return Err("칸 크기(열수 · 줄수)는 1 이상이어야 합니다".into()); }
    Ok(g)
}

/// 명령이 건드리는 칸 (잠금 검사용): Some(칸) / 쪽 잠금만 볼 때는 Err(쪽)
enum Target { Kan(String), Page(usize), None }
fn target(c: &Value) -> Target {
    let n = sv(&c["명령"]);
    if n == "칸.주기" && sv(&c["칸"]).is_empty() { return c["쪽"].as_u64().map(|p| Target::Page(p as usize)).unwrap_or(Target::None); }
    if n.starts_with("칸.") && n != "칸.넣기" || n.starts_with("도형.") || n.starts_with("표.") { return Target::Kan(sv(&c["칸"])); }
    if n == "칸.넣기" || n == "쪽.머리" { return c["쪽"].as_u64().map(|p| Target::Page(p as usize)).unwrap_or(Target::None); }
    Target::None
}
fn text_only(n: &str) -> bool { matches!(n, "칸.글" | "칸.서식글" | "표.셀" | "도형.글") }
/// 「꾸밈만」 잠금에서 되는 명령 (v2.6.8): 칸 꾸밈 · 조각 설정 · 쪽 머리의 꾸밈 값만
pub const HEAD_DECOR: [&str; 8] = ["바탕", "글색", "ts", "정렬", "틀", "선자리", "선굵기", "선색"];
fn decor_only(c: &Value) -> bool {
    match sv(&c["명령"]).as_str() {
        "칸.꾸밈" | "칸.조각" | "칸.스타일" | "표.셀꾸밈" | "표.색맞추기" | "표.다듬기" => true,
        "쪽.머리" => c["값"].as_object().map(|o| o.keys().all(|k| HEAD_DECOR.contains(&k.as_str()))).unwrap_or(false),
        _ => false,
    }
}

/// 잠금 검사 — 통과하면 Ok
pub fn lock_check(doc: &PasDoc, c: &Value) -> Result<(), String> {
    let n = sv(&c["명령"]);
    if n == "잠금" || n == "되돌리기" { return Ok(()); }
    let (lv, what) = match target(c) {
        Target::Kan(k) => { if k.is_empty() { return Ok(()); } (doc.lock_of(&k), format!("칸 {}", k)) }
        Target::Page(p) => { let s = sv(&doc.ed()["lock"][format!("p{}", p)]); (if s.is_empty() { "자유".into() } else { s }, format!("{}페이지", p + 1)) }
        Target::None => return Ok(()),
    };
    match lv.as_str() {
        "잠김" => Err(format!("{}은(는) 잠겨 있어 바꿀 수 없습니다 — {}", what, crate::rules::locked_note())),
        "글만" if !text_only(&n) || matches!(target(c), Target::Page(_)) => Err(format!("{}은(는) 「글만」 잠금이라 글 · 표 셀만 고칠 수 있습니다", what)),
        "꾸밈만" if !decor_only(c) => Err(format!("{}은(는) 「꾸밈만」 잠금이라 꾸밈(색 · 글자 크기 · 띠 · 조각 설정)만 고칠 수 있습니다 — 자리 · 크기 · 글은 사람이 정한 그대로", what)),
        _ => Ok(()),
    }
}

/// 명령이 바꿀 곳 (되돌리기 사진을 찍을 곳)
fn touched(doc: &PasDoc, c: &Value, new_key: &str) -> Vec<Vec<String>> {
    let n = sv(&c["명령"]);
    let k = sv(&c["칸"]);
    let e = |f: &str, key: &str| path(&["편집", f, key]);
    match n.as_str() {
        "칸.자리" => vec![e("geo", &k), e("mm", &k)],
        "칸.넣기" => vec![e("add", new_key), e("geo", new_key), e("img", new_key), e("lab", new_key), e("tag", new_key), e("mm", new_key)],
        "칸.주기" if k.is_empty() => vec![e("add", new_key), e("geo", new_key), e("img", new_key), e("lab", new_key), e("tag", new_key), e("mm", new_key), e("dat", new_key), e("sty", new_key), e("txt", new_key)],
        "칸.주기" => vec![e("dat", &k), e("txt", &k), e("rt", &k), e("mm", &k), e("geo", &k)],
        "도형.글" => vec![e("dat", &k)],
        "칸.빼기" | "칸.되살리기" => ["del", "add", "geo", "img", "view", "lab", "txt", "sty", "dat", "rt", "lock", "mm", "tag"].iter().map(|f| e(f, &k)).collect(),
        "칸.이름표" => vec![e("tag", &k)],
        "칸.스타일" => vec![e("sty", &k)],
        "칸스타일.정의" => vec![path(&["통합정보", "칸스타일"])],
        "칸스타일.지움" => vec![path(&["통합정보", "칸스타일"]), path(&["편집", "sty"])],
        "칸.이름" => vec![e("lab", &k), e("sty", &k)],
        "칸.꾸밈" => vec![e("sty", &k)],
        "칸.글" | "칸.서식글" => vec![e("txt", &k), e("rt", &k)],
        "칸.그림" => vec![e("img", &k), e("view", &k), e("그림목록", &format!("g_{}", k))],
        "칸.보기" => vec![e("view", &k)],
        "칸.프리셋" if k.is_empty() => vec![e("add", new_key), e("geo", new_key), e("img", new_key), e("lab", new_key), e("dat", new_key), e("tag", new_key)],
        "칸.프리셋" => vec![e("dat", &k)],
        "칸.조각" | "칸.나눔" => vec![e("dat", &k)],
        "칸.자료" | "표.셀" | "표.줄넣기" | "표.줄빼기" | "표.열넣기" | "표.열빼기" => vec![e("dat", &k)],
        "쪽.머리" => vec![e("hd", &sv(&c["쪽"]))],
        "표.셀꾸밈" | "표.붙여넣기" => vec![e("dat", &k)],
        "표.색맞추기" | "표.다듬기" | "색.프리셋" | "색.프리셋고르기" => {
            let mut v = vec![path(&["통합정보", "색프리셋"])];
            if !doc.info()["색프리셋"]["목록"].is_array() { v.extend([path(&["편집", "sty"]), path(&["편집", "dat"]), path(&["통합정보", "칸스타일"])]); }
            if n == "표.색맞추기" || n == "표.다듬기" { v.push(e("dat", &k)); }
            v
        }
        "판.설정" => vec![path(&["편집", "pan"])],
        // v2.6.27 목차 번호도 함께 맞춤 (12-07)
        "묶음.빼기" | "묶음.되살리기" | "묶음.순서" | "목차.맞추기" => {
            let mut v = vec![path(&["통합정보", "묶음"])];
            for k in crate::toc::kans(doc) { v.extend(["dat", "txt", "rt", "lab"].iter().map(|f| e(f, &k))); }
            v
        }
        "칸.글자스타일" => vec![e("sty", &k), e("rt", &k)],
        "묶음.삭제" => vec![path(&["통합정보", "묶음"]), path(&["배치표", "쪽"]), path(&["편집"])],
        crate::pgcmd::NAME => vec![path(&["통합정보", "묶음"]), path(&["배치표", "쪽"]), path(&["배치표", "묶음"]), path(&["배치표", "도장"]), path(&["편집"])],
        "인적사항.값" => vec![path(&["통합정보", "인적사항"])],
        "인적사항.항목" => vec![path(&["통합정보", "인적사항항목"])],
        "프로젝트.정보" => vec![path(&["통합정보", "프로젝트정보"])],
        "글꼴.자주" => vec![path(&["통합정보", "글꼴"])],
        "글자스타일.정의" => vec![path(&["통합정보", "글자스타일"])],
        "글자스타일.지움" => vec![path(&["통합정보", "글자스타일"]), path(&["통합정보", "칸스타일"]), path(&["편집", "sty"])],
        "잠금" => vec![e("lock", &sv(&c["대상"]))],
        "도장.찍기" | "도장.옮기기" | "도장.그림" | "도장.메모" | "도장.답" | "도장.지움" => vec![path(&["편집", "도장"])],
        _ => { let _ = doc; vec![] }
    }
}

fn need_kan(doc: &PasDoc, k: &str) -> Result<(), String> {
    if k.is_empty() { return Err("「칸」 이름이 필요합니다 (예: \"3_2\")".into()); }
    if !doc.exists(k) { return Err(format!("칸 「{}」이(가) 문서에 없습니다", k)); }
    Ok(())
}
fn sty_set(ed: &mut Value, k: &str, key: &str, v: Value) {
    let mut st = ed["sty"].get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
    if v.is_null() { st.as_object_mut().unwrap().shift_remove(key); } else { st[key] = v; }
    if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { ed["sty"].as_object_mut().unwrap().shift_remove(k); } else { ed["sty"][k] = st; }
}
/// [x, y, 너비, 높이] mm (너비 · 높이 1mm 이상)
fn mm4(v: &Value) -> Result<[f64; 4], String> {
    let a = v.as_array().filter(|a| a.len() == 4).ok_or("「mm」은 [x, y, 너비, 높이] 네 숫자(mm, 판 왼쪽 위에서)입니다")?;
    let mut m = [0f64; 4];
    for (i, x) in a.iter().enumerate() { m[i] = x.as_f64().ok_or(format!("「mm」 {}번째가 숫자가 아님", i + 1))?; m[i] = (m[i] * 100.0).round() / 100.0; }
    if m[2] < 1.0 || m[3] < 1.0 { return Err("mm 너비 · 높이는 1mm 이상".into()); }
    Ok(m)
}
/// 새 칸 이름표: 준 「이름표」(겹치면 거절) 또는 보이는 이름에서
fn give_tag(doc: &mut PasDoc, k: &str, c: &Value) -> Result<String, String> {
    let used: std::collections::HashSet<String> = doc.ed()["tag"].as_object().map(|o| o.iter().filter(|(kk, _)| *kk != k).map(|(_, v)| sv(v)).collect()).unwrap_or_default();
    let t = match c["이름표"].as_str() {
        Some(t) => { crate::doc::tag_ok(t)?; if used.contains(t) { return Err(format!("이름표 「{}」은(는) 이미 씁니다", t)); } t.to_string() }
        None => doc.new_tag(&doc.label(k), &doc.kind(k), &used),
    };
    doc.v["편집"]["tag"][k] = json!(t);
    Ok(t)
}
fn new_id(doc: &PasDoc, when: &str) -> String {
    let digits: String = when.chars().filter(|c| c.is_ascii_digit()).collect();
    let base = digits.chars().rev().take(9).collect::<Vec<_>>().into_iter().rev().collect::<String>();
    let mut i = doc.ed()["add"].as_object().map(|o| o.len()).unwrap_or(0) + 1;
    loop {
        let k = format!("n{}c{}", base, to36(i));
        if !doc.exists(&k) { return k; }
        i += 1;
    }
}
fn to36(mut n: usize) -> String { let mut s = vec![]; loop { s.push(std::char::from_digit((n % 36) as u32, 36).unwrap()); n /= 36; if n == 0 { break; } } s.iter().rev().collect() }

fn table<'a>(ed: &'a mut Value, k: &str) -> Result<&'a mut Vec<Value>, String> {
    let d = ed["dat"].get_mut(k).filter(|v| v.is_object()).ok_or(format!("칸 「{}」에는 표 자료가 없습니다 (먼저 「칸.자료」로 표를 넣으세요)", k))?;
    if !d["표"].is_array() { return Err(format!("칸 「{}」의 자료({})는 줄 · 열 표가 아닙니다", k, sv(&d["종류"]))); }
    Ok(d["표"].as_array_mut().unwrap())
}

/// 명령 하나 적용. who = 화면|CLI|Claude, when = 시각 꼬리
pub fn apply(doc: &mut PasDoc, c: &Value, who: &str, when: &str) -> Result<Applied, String> {
    let n = sv(&c["명령"]);
    if n.is_empty() { return Err("「명령」 이름이 없습니다".into()); }
    // v2.6.9: 「칸」(잠금은 「대상」)에 이름표를 줘도 됨 → 칸 이름으로 바꿔 처리. 모르는 이름표는 「찾지 못함」 (다른 칸을 고치지 않음)
    let mut c2 = c.clone();
    // 도장을 찍은 쪽 (AI · CLI가 찍으면 그 이름, 화면은 「작가」)
    if n == "도장.찍기" && sv(&c2["누가"]).is_empty() && !who.is_empty() { c2["누가"] = json!(who); }
    for f in ["칸", "대상"] {
        if let Some(x) = c[f].as_str() {
            if f == "대상" && (n != "잠금" || x.strip_prefix('p').map(|r| r.parse::<usize>().is_ok()).unwrap_or(false)) { continue; }
            let k = crate::find::kan(doc, x, crate::find::page_num(&c["쪽"]))?;
            if k != x { c2[f] = json!(k); c2["이름표로"] = json!(x); }
        }
    }
    crate::rules::norm(doc, &mut c2);
    let c = &c2;
    crate::rules::check(doc, c, who)?;
    lock_check(doc, c)?;
    let new_key = if n == "칸.넣기" || (matches!(n.as_str(), "칸.프리셋" | "칸.주기") && sv(&c["칸"]).is_empty()) { new_id(doc, when) } else { String::new() };
    // 되돌리기 사진
    let places = if n == "되돌리기" { c["곳"].as_array().cloned().unwrap_or_default().iter().map(|p| p["길"].as_array().map(|a| a.iter().map(sv).collect::<Vec<_>>()).unwrap_or_default()).collect() } else { touched(doc, c, &new_key) };
    if places.is_empty() && n != "되돌리기" { return Err(format!("모르는 명령입니다: 「{}」 (명령 목록: pas 명령 --목록)", n)); }
    let before: Vec<(Vec<String>, Option<Value>)> = places.iter().map(|p| (p.clone(), get_path(&doc.v, p).cloned())).collect();
    let mut work = doc.clone();
    let (result, mut said) = run(&mut work, c, &new_key)?;
    if matches!(n.as_str(), "묶음.빼기" | "묶음.되살리기" | "묶음.삭제" | "묶음.순서") { let m = crate::toc::said(&crate::toc::fix_now(&mut work)); if !m.is_empty() { said = format!("{} · {}", said, m); } }
    crate::rules::after(&mut work, c)?;
    // v2.6.29 기록은 칸의 이름표를 따라감 (페이지를 옮기거나 이름표를 고쳐도)
    let was = doc.tag(&sv(&c["칸"]));
    if doc.v["편집"]["tag"] != work.v["편집"]["tag"] {
        let map = |d: &PasDoc| -> std::collections::BTreeMap<String, String> { d.ed()["tag"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), sv(v))).collect() };
        let rename = n == "칸.이름표" || (n == "되돌리기" && places.iter().all(|p| p.len() == 3 && p[1] == "tag"));
        let (a, b) = (map(doc), map(&work));
        if let Some(l) = work.v["기록"].as_array_mut() { crate::trace::follow(l, &a, &b, rename); }
    }
    // 바뀐 것이 있는 곳만 되돌리기에 담음
    let mut back = vec![];
    for (p, old) in before {
        if get_path(&work.v, &p) == old.as_ref() { continue; }
        back.push(match old { Some(v) => json!({"길": p, "값": v}), None => json!({"길": p, "없음": true}) });
    }
    *doc = work;
    let inverse = json!({"명령": "되돌리기", "곳": back});
    // 기록
    let mut rec = c.clone();
    let tag = Some(doc.tag(if new_key.is_empty() { c["칸"].as_str().unwrap_or("") } else { &new_key })).filter(|t| !t.is_empty()).unwrap_or(was);
    if !new_key.is_empty() { rec["새칸"] = json!(new_key); }
    if let Some(a) = doc.v["기록"].as_array_mut() {
        a.push(crate::trace::mark(json!({"때": when, "누가": who, "명령": rec}), &tag));
        if a.len() > LOG_MAX { crate::trace::trim(a, LOG_MAX); }
    }
    doc.v["고친때"] = json!(when);
    Ok(Applied { inverse, result, said })
}

/// 여러 명령을 차례로 — 하나라도 틀리면 문서는 그대로 두고 몇 번째가 왜 틀렸는지 돌려줌
pub fn apply_all(doc: &mut PasDoc, cmds: &Value, who: &str, when: &str) -> Result<Vec<Applied>, String> {
    let list: Vec<Value> = match cmds {
        Value::Array(a) => a.clone(),
        Value::Object(o) if o.contains_key("명령들") => cmds["명령들"].as_array().cloned().unwrap_or_default(),
        Value::Object(_) => vec![cmds.clone()],
        _ => return Err("명령은 { } 하나 또는 [ ] 목록입니다".into()),
    };
    if list.is_empty() { return Err("명령이 없습니다".into()); }
    crate::pgcmd::only(&list)?;
    let mut work = doc.clone();
    let mut out = vec![];
    for (i, c) in list.iter().enumerate() {
        match apply(&mut work, c, who, when) {
            Ok(a) => out.push(a),
            Err(e) => return Err(format!("{}번째 명령({}): {}", i + 1, sv(&c["명령"]), e)),
        }
    }
    *doc = work;
    Ok(out)
}

/// v2.6.13 색 프리셋이 없는 문서: 화면이 처음 열 때와 같이 쓰인 색으로 첫 프리셋을 만들고 칸 색을 번호로 (작가 승인 12-20)
pub fn ensure_pal(doc: &mut PasDoc) {
    if doc.info()["색프리셋"]["목록"].as_array().map(|a| !a.is_empty()).unwrap_or(false) { return; }
    let mut sty = std::mem::take(doc.v["편집"]["sty"].as_object_mut().unwrap_or(&mut Map::new()));
    let mut dat = std::mem::take(doc.v["편집"]["dat"].as_object_mut().unwrap_or(&mut Map::new()));
    let mut styles = doc.v["통합정보"]["칸스타일"].take();
    let (p, _, _) = crate::pal::migrate(&mut sty, &mut dat, &mut styles);
    doc.v["편집"]["sty"] = Value::Object(sty);
    doc.v["편집"]["dat"] = Value::Object(dat);
    if !styles.is_null() { doc.v["통합정보"]["칸스타일"] = styles; } else if let Some(o) = doc.v["통합정보"].as_object_mut() { o.shift_remove("칸스타일"); }
    doc.v["통합정보"]["색프리셋"] = json!({"목록": [p], "묶음": {}});
}
fn run(doc: &mut PasDoc, c: &Value, new_key: &str) -> Result<(Value, String), String> {
    let n = sv(&c["명령"]);
    let k = sv(&c["칸"]);
    match n.as_str() {
        "되돌리기" => {
            let places = c["곳"].as_array().ok_or("「곳」 목록이 필요합니다")?;
            for p in places.iter().rev() {
                let pth: Vec<String> = p["길"].as_array().ok_or("「길」이 필요합니다")?.iter().map(sv).collect();
                if pth.is_empty() || !["배치표", "편집", "통합정보"].contains(&pth[0].as_str()) { return Err("되돌릴 수 없는 곳입니다".into()); }
                set_path(&mut doc.v, &pth, if p["없음"].as_bool() == Some(true) { None } else { Some(p["값"].clone()) });
            }
            Ok((json!(null), format!("{}곳을 되돌림", places.len())))
        }
        "칸.자리" => {
            need_kan(doc, &k)?;
            // v2.6.9: 「mm」 [x, y, 너비, 높이] = 격자 밖 밀리미터 자리 그대로. 「mm」: null = 격자에 맞추기(가장 가까운 격자 칸으로). 「자리」를 주면 mm는 지움
            if let Some(m) = c.get("mm") {
                if m.is_null() {
                    let r = doc.rect(&k);
                    let g = doc.grid().snap(r);
                    if let Some(o) = doc.v["편집"]["mm"].as_object_mut() { o.shift_remove(&k); }
                    doc.v["편집"]["geo"][&k] = json!(g);
                    return Ok((json!({"자리": g}), format!("칸 {} 격자에 맞춤 → {:?}", k, g)));
                }
                let mv = mm4(m)?;
                let pe = doc.pan_eff();
                let (pw, ph) = (fv(&pe["w"]), fv(&pe["h"]));
                if mv[0] < -pw || mv[1] < -ph || mv[0] > pw * 2.0 || mv[1] > ph * 2.0 || mv[2] > pw * 3.0 || mv[3] > ph * 3.0 { return Err(format!("mm 자리가 판({}×{}mm)에서 너무 멉니다", pw, ph)); }
                let g = doc.grid().snap(mv);
                doc.v["편집"]["mm"][&k] = json!(mv);
                doc.v["편집"]["geo"][&k] = json!(g);
                return Ok((json!({"mm": mv, "가까운격자": g}), format!("칸 {} 자리 → {:?}mm", k, mv)));
            }
            let g = geo4(c, "자리")?;
            doc.v["편집"]["geo"][&k] = json!(g);
            if let Some(o) = doc.v["편집"]["mm"].as_object_mut() { o.shift_remove(&k); }
            Ok((json!(null), format!("칸 {} 자리 → {:?}", k, g)))
        }
        "칸.넣기" => {
            let p = u(c, "쪽")?;
            if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다 (0부터 {}까지)", p, doc.page_count().saturating_sub(1))); }
            let kind = s(c, "종류")?;
            if !KINDS.contains(&kind.as_str()) { return Err(format!("칸 종류는 {} 가운데 하나입니다", KINDS.join(" · "))); }
            let g = geo4(c, "자리")?;
            let label = c["이름"].as_str().map(|x| x.to_string()).unwrap_or_else(|| kind_name(&kind).to_string());
            let ed = &mut doc.v["편집"];
            ed["add"][new_key] = json!({"p": p, "kind": kind, "label": label});
            ed["geo"][new_key] = json!(g);
            ed["img"][new_key] = Value::Null;
            let t = give_tag(doc, new_key, c)?;
            Ok((json!({"칸": new_key, "이름표": t}), format!("{}쪽에 새 칸 {} ({}, 이름표 「{}」)", p + 1, new_key, kind_name(&kind), t)))
        }
        // v2.6.14 꺾쇠 주기: 글 칸 + 가리키는 곳(쪽 위 mm). 「칸」이 없으면 새로 만듦
        "칸.주기" => {
            let fresh = k.is_empty();
            let key = if fresh { new_key.to_string() } else { need_kan(doc, &k)?; k.clone() };
            let mut d = if fresh { json!({"종류": "꺾쇠", "꼴": "자동", "색": "#1B272B", "굵기": 0.25, "머리": "점"}) } else {
                let d = doc.v["편집"]["dat"].get(&key).cloned().unwrap_or(Value::Null);
                if d["종류"] != "꺾쇠" { return Err(format!("칸 「{}」은(는) 꺾쇠 주기가 아닙니다", key)); } d
            };
            for f in ["끝", "꼴", "색", "굵기", "머리", "밑줄", "점선"] { if let Some(v) = c.get(f) { if v.is_null() { if let Some(o) = d.as_object_mut() { o.shift_remove(f); } } else { d[f] = v.clone(); } } }
            crate::lead::check(&d)?;
            let mm = if c["mm"].is_array() { Some(mm4(&c["mm"])?) } else if fresh { return Err("새 주기에는 글 자리 「mm」 [x, y, 너비, 높이]가 필요합니다".into()); } else { None };
            if fresh {
                let p = u(c, "쪽")?;
                if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다 (0부터 {}까지)", p, doc.page_count().saturating_sub(1))); }
                let ed = &mut doc.v["편집"];
                ed["add"][&key] = json!({"p": p, "kind": "txt", "label": "꺾쇠 주기"}); ed["geo"][&key] = json!([0, 1, 0, 1]); ed["img"][&key] = Value::Null;
                ed["sty"][&key] = json!({"lb": "숨김", "bd": "없음", "nobg": true, "ov": true, "fs": 8.0, "pdl": [0.4, 0.8, 0.4, 0.8], "wb": true, "z": 900});
            }
            if let Some(m) = mm {
                let pe = doc.pan_eff(); let g = Grid::new(&pe).snap(m);
                let ed = &mut doc.v["편집"]; ed["mm"][&key] = json!(m); ed["geo"][&key] = json!(g);
            }
            if let Some(t) = c["글"].as_str() { doc.v["편집"]["txt"][&key] = json!(t); if let Some(o) = doc.v["편집"]["rt"].as_object_mut() { o.shift_remove(&key); } }
            doc.v["편집"]["dat"][&key] = d;
            let t = if fresh { give_tag(doc, &key, c)? } else { String::new() };
            Ok((json!({"칸": key, "이름표": t}), format!("꺾쇠 주기 {} {}", key, if fresh { "넣음" } else { "고침" })))
        }
        // v2.6.14 도형(SVG) 안 글 하나 바꾸기: 「찾기」와 똑같은 글을 「글」로. 여럿이면 「번째」(1부터)
        "도형.글" => {
            need_kan(doc, &k)?;
            let (old, new) = (s(c, "찾기")?, s(c, "글")?);
            let d = doc.v["편집"]["dat"].get_mut(&k).filter(|d| d["종류"] == "도형").ok_or(format!("칸 「{}」에는 도형이 없습니다", k))?;
            let x = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let svg = sv(&d["svg"]);
            let mut at: Vec<usize> = ["</text>", "</tspan>"].iter().flat_map(|e| svg.match_indices(&format!(">{}{}", x(&old), e)).map(|m| m.0 + 1).collect::<Vec<_>>()).collect();
            at.sort();
            let i = match (at.len(), c["번째"].as_u64()) {
                (0, _) => return Err(format!("도형 안에 「{}」이라는 글이 없습니다", old)),
                (n, Some(i)) if i >= 1 && i as usize <= n => at[i as usize - 1],
                (1, None) => at[0],
                (n, _) => return Err(format!("「{}」이(가) {}곳 있습니다 — 「번째」(1~{})를 주세요", old, n, n)),
            };
            let o = x(&old).len();
            d["svg"] = json!(format!("{}{}{}", &svg[..i], x(&new), &svg[i + o..]));
            Ok((json!(null), format!("도형 글 「{}」 → 「{}」", old, new)))
        }
        "칸.빼기" => {
            need_kan(doc, &k)?;
            let ed = &mut doc.v["편집"];
            if is_orig(&k) { ed["del"][&k] = json!(true); } else {
                for f in ["add", "geo", "img", "view", "lab", "txt", "sty", "dat", "rt", "lock", "del", "mm", "tag"] { if let Some(o) = ed[f].as_object_mut() { o.shift_remove(&k); } }
            }
            Ok((json!(null), format!("칸 {} 뺌", k)))
        }
        "칸.되살리기" => {
            if !is_orig(&k) && !doc.exists(&k) { return Err(format!("새 칸 「{}」은(는) 빼면서 지워져 되살릴 수 없습니다 — 되돌리기 명령을 쓰세요", k)); }
            need_kan(doc, &k)?;
            if let Some(o) = doc.v["편집"]["del"].as_object_mut() { o.shift_remove(&k); }
            Ok((json!(null), format!("칸 {} 되살림", k)))
        }
        "칸.이름" => {
            need_kan(doc, &k)?;
            if let Some(nm) = c.get("이름").filter(|v| !v.is_null()) { doc.v["편집"]["lab"][&k] = json!(sv(nm)); }
            match &c["보이기"] { Value::Bool(b) => sty_set(&mut doc.v["편집"], &k, "lb", if *b { Value::Null } else { json!("숨김") }), Value::String(s) if s == "자리만" => sty_set(&mut doc.v["편집"], &k, "lb", json!("자리만")), Value::Null => {}, _ => return Err("보이기는 true | false(안 보이고 칸을 늘려 채움) | \"자리만\"(안 보이지만 자리는 둠)".into()) }
            Ok((json!(null), format!("칸 {} 이름", k)))
        }
        "칸.꾸밈" => {
            need_kan(doc, &k)?;
            let vals = c["값"].as_object().ok_or("「값」 { } 가 필요합니다 (예: {\"bg\":\"#F2F4F4\",\"fs\":9})")?;
            let mut unknown = vec![];
            for (key, v) in vals {
                let key = if key == "pt" { "fs" } else { key.as_str() }; // 명세의 pt = 화면의 fs
                if !(crate::doc::STY_KEYS.contains(&key) || crate::doc::TXT_KEYS.contains(&key) || crate::doc::CAP_KEYS.contains(&key) || crate::doc::TTL_KEYS.contains(&key)) { unknown.push(key.to_string()); }
                if crate::doc::TTL_KEYS.contains(&key) { crate::layout::check_ttl(key, v)?; }
                if key == "fs" { if let Some(f) = v.as_f64() { if !(1.0..=200.0).contains(&f) { return Err("글자 크기(fs)는 1~200pt".into()); } } }
                if key == "sub" { crate::layout::check_sub(v)?; }
                if key == "ks" && !v.is_null() && !doc.kan_styles()[sv(v)].is_object() { return Err(format!("칸 스타일 「{}」이(가) 없습니다 (먼저 칸스타일.정의)", sv(v))); }
                if key == "ts" && !v.is_null() {
                    let name = sv(v);
                    if !doc.info()["글자스타일"].as_array().map(|a| a.iter().any(|s| sv(&s["이름"]) == name)).unwrap_or(false) { return Err(format!("글자 스타일 「{}」이(가) 없습니다 (먼저 글자스타일.정의)", name)); }
                }
                sty_set(&mut doc.v["편집"], &k, key, v.clone());
            }
            Ok((if unknown.is_empty() { json!(null) } else { json!({"모르는꾸밈": unknown}) }, format!("칸 {} 꾸밈", k)))
        }
        "칸.글" => {
            need_kan(doc, &k)?;
            let t = c.get("글").filter(|v| v.is_string()).ok_or("「글」이 필요합니다")?;
            doc.v["편집"]["txt"][&k] = t.clone();
            if let Some(o) = doc.v["편집"]["rt"].as_object_mut() { o.shift_remove(&k); }
            Ok((json!(null), format!("칸 {} 글", k)))
        }
        "칸.서식글" => {
            need_kan(doc, &k)?;
            let parts = c["조각"].as_array().ok_or("「조각」 [ {\"t\":\"글\",\"b\":true} … ] 가 필요합니다")?;
            for p in parts { if !p["t"].is_string() { return Err("조각마다 「t」(글)가 있어야 합니다".into()); } }
            let plain: String = parts.iter().map(|p| sv(&p["t"])).collect();
            doc.v["편집"]["rt"][&k] = Value::Array(parts.clone());
            doc.v["편집"]["txt"][&k] = json!(plain);
            Ok((json!(null), format!("칸 {} 서식 있는 글 ({}조각)", k, parts.len())))
        }
        "칸.그림" => {
            need_kan(doc, &k)?;
            let g = &c["그림"];
            match g {
                Value::Null => { doc.v["편집"]["img"][&k] = Value::Null; }
                Value::String(src) => {
                    if doc.img_spec(src).is_none() { return Err(format!("그림 「{}」을(를) 찾지 못했습니다 — 그림이 든 칸 이름(예: \"3_1\")이나 {{\"파일\":..}} 을 주세요", src)); }
                    doc.v["편집"]["img"][&k] = json!(src);
                }
                Value::Object(o) => {
                    if !o.get("파일").map(|v| v.is_string()).unwrap_or(false) { return Err("그림 지정에는 「파일」이 있어야 합니다".into()); }
                    let id = format!("g_{}", k);
                    doc.v["편집"]["그림목록"][&id] = g.clone();
                    doc.v["편집"]["img"][&k] = json!(id);
                }
                _ => return Err("「그림」은 칸 이름 · {\"파일\":..} · null 가운데 하나".into()),
            }
            if let Some(o) = doc.v["편집"]["view"].as_object_mut() { o.shift_remove(&k); }
            Ok((json!(null), format!("칸 {} 그림", k)))
        }
        "칸.보기" => {
            need_kan(doc, &k)?;
            let src = doc.img_of(&k).ok_or(format!("칸 {}에 그림이 없습니다", k))?;
            // z · ox · oy가 모두 비면 보이는 범위를 지워 처음 상태로 (원본의 「위치」 · 「맞춤」대로, v2.6.30). 화면의 되돌리기도 이렇게 적음
            if ["z", "ox", "oy", "돌림"].iter().all(|f| c[*f].is_null() || (*f == "돌림" && c[*f] == 0)) {
                if let Some(o) = doc.v["편집"]["view"].as_object_mut() { o.shift_remove(&k); }
                return Ok((json!(null), format!("칸 {} 보이는 범위를 처음대로", k)));
            }
            let z = c["z"].as_f64().unwrap_or(1.0);
            if !(0.05..=50.0).contains(&z) { return Err("확대(z)는 0.05~50".into()); }
            // 「돌림」(시계 방향 0 · 90 · 180 · 270)을 적지 않으면 지금 돌림을 그대로 둠 (v2.6.16)
            let old = &doc.v["편집"]["view"][&k];
            let r = if c["돌림"].is_null() { if sv(&old["src"]) == src { old["r"].as_i64().unwrap_or(0) } else { 0 } } else { crate::util::turn_num(&c["돌림"])? };
            doc.v["편집"]["view"][&k] = json!({"src": src, "z": z, "ox": c["ox"].as_f64().unwrap_or(0.5), "oy": c["oy"].as_f64().unwrap_or(0.5)});
            if r != 0 { doc.v["편집"]["view"][&k]["r"] = json!(r); }
            Ok((json!(null), format!("칸 {} 보이는 범위", k)))
        }
        "칸.프리셋" => {
            // 정의가 없으면 그 칸에 이미 든 프리셋 정의를 다시 씀 (값만 바꿀 때)
            let mut key = k.clone();
            if key.is_empty() {
                let p = u(c, "쪽").map_err(|_| "「칸」(이미 있는 칸) 또는 「쪽」+「자리」(새 칸)가 필요합니다".to_string())?;
                if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다 (0부터 {}까지)", p, doc.page_count().saturating_sub(1))); }
                let g = geo4(c, "자리")?;
                key = new_key.to_string();
                let ed = &mut doc.v["편집"];
                ed["add"][&key] = json!({"p": p, "kind": "mix", "label": ""});
                ed["geo"][&key] = json!(g);
                ed["img"][&key] = Value::Null;
                give_tag(doc, &key, c)?;
            } else { need_kan(doc, &key)?; }
            let old = doc.v["편집"]["dat"].get(&key).cloned().filter(|d| d["종류"] == "복합");
            let def = if c["정의"].is_object() { c["정의"].clone() } else {
                old.as_ref().map(|o| o["프리셋"]["정의"].clone()).filter(|d| d.is_object())
                    .ok_or("「정의」(프리셋 파일 내용)가 필요합니다 — pas는 「id」만 줘도 칸프리셋 폴더에서 찾아 채웁니다")?
            };
            let errs = crate::preset::check(&def);
            if !errs.is_empty() { return Err(format!("프리셋 정의에 고칠 점: {}", errs.join(" / "))); }
            if def["종류"].as_str() != Some("칸") { return Err("「칸」 종류 프리셋만 칸 안에 넣을 수 있습니다 (칸묶음 · 쪽 레이아웃은 화면에서)".into()); }
            let mut given = old.as_ref().map(|o| o["프리셋"]["값"].clone()).filter(|v| v.is_object()).unwrap_or(json!({}));
            if c["정의"].is_object() && old.as_ref().map(|o| o["프리셋"]["id"] != def["id"]).unwrap_or(true) { given = json!({}); }
            if let Some(m) = c["값"].as_object() { for (a, b) in m { given[a] = b.clone(); } }
            let mut d = crate::preset::make_dat(&def, &given, old.as_ref());
            let lost = d.get("못옮김").and_then(|v| v.as_i64()).unwrap_or(0);
            if let Some(o) = d.as_object_mut() { o.remove("못옮김"); }
            let mut keep = def.clone();
            if let Some(o) = keep.as_object_mut() { o.remove("미리보기"); o.remove("파일"); }
            d["프리셋"]["정의"] = keep;
            if let Some(g) = old.as_ref().and_then(|o| o["간격"].as_f64()) { d["간격"] = json!(g); }
            let n = d["칸"].as_array().map(|a| a.len()).unwrap_or(0);
            let vals = d["프리셋"]["값"].clone();
            doc.v["편집"]["dat"][&key] = d;
            let warn = if lost > 0 { format!(" — 새 나눔에 자리가 없어 글 · 그림 {}개가 빠짐", lost) } else { String::new() };
            Ok((json!({"칸": key, "부분칸": n, "값": vals, "빠짐": lost}), format!("칸 {}에 프리셋 「{}」 ({}칸){}", key, sv(&def["이름"]), n, warn)))
        }
        "칸.조각" => {
            need_kan(doc, &k)?;
            let d = doc.v["편집"]["dat"].get_mut(&k).filter(|d| d["종류"] == "복합").ok_or(format!("칸 「{}」은(는) 안을 나눈(복합) 칸이 아닙니다", k))?;
            let ts = crate::preset::part_targets(d, &c["조각"])?;
            let n = crate::preset::part_set(d, &ts, &c["값"])?;
            let ks: Vec<String> = c["값"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            Ok((json!({"칸": k, "조각": ts}), format!("칸 {} 조각 {}개: {}", k, n, ks.join(" · "))))
        }
        "칸.나눔" => {
            need_kan(doc, &k)?;
            let d = doc.v["편집"]["dat"].get_mut(&k).filter(|d| d["종류"] == "복합").ok_or(format!("칸 「{}」은(는) 안을 나눈(복합) 칸이 아닙니다", k))?;
            let mut said = vec![];
            for (f, ax) in [("줄", 'y'), ("열", 'x')] {
                if c.get(f).is_none() { continue; }
                let v = crate::preset::track_check(d, ax, &c[f])?;
                if v.is_null() { if let Some(o) = d.as_object_mut() { o.shift_remove(f); } } else { d[f] = v; }
                said.push(f);
            }
            if said.is_empty() { return Err("「줄」 또는 「열」이 필요합니다 (예: {\"줄\":[{\"방식\":\"mm\",\"값\":8},{\"방식\":\"채움\"}]})".into()); }
            d["프리셋"]["나눔손봄"] = json!(true);
            Ok((json!({"칸": k}), format!("칸 {} 안 {} 크기", k, said.join(" · "))))
        }
        "칸.자료" => {
            need_kan(doc, &k)?;
            match &c["자료"] {
                Value::Null => { if let Some(o) = doc.v["편집"]["dat"].as_object_mut() { o.shift_remove(&k); } }
                d @ Value::Object(_) => { doc.v["편집"]["dat"][&k] = d.clone(); }
                _ => return Err("「자료」는 {\"종류\":..,\"표\":[[..]]} 또는 null".into()),
            }
            Ok((json!(null), format!("칸 {} 자료", k)))
        }
        "표.셀" => {
            need_kan(doc, &k)?;
            let (r, col) = (u(c, "줄")?, u(c, "열")?);
            let val = sv(&c["값"]);
            let t = table(&mut doc.v["편집"], &k)?;
            let row = t.get_mut(r).and_then(|x| x.as_array_mut()).ok_or(format!("{}줄이 없습니다", r))?;
            if col >= row.len() { if col < 64 { row.resize(col + 1, json!("")); } else { return Err(format!("{}열이 없습니다", col)); } }
            row[col] = json!(val);
            Ok((json!(null), format!("칸 {} 표 {}줄 {}열", k, r, col)))
        }
        "표.줄넣기" | "표.줄빼기" | "표.열넣기" | "표.열빼기" => {
            need_kan(doc, &k)?;
            let at = u(c, "자리")?;
            let t = table(&mut doc.v["편집"], &k)?;
            let width = t.iter().map(|r| r.as_array().map(|a| a.len()).unwrap_or(0)).max().unwrap_or(1);
            match n.as_str() {
                "표.줄넣기" => { if at > t.len() { return Err(format!("자리는 0~{}", t.len())); } t.insert(at, Value::Array(vec![json!(""); width])); }
                "표.줄빼기" => { if at >= t.len() { return Err(format!("{}줄이 없습니다", at)); } t.remove(at); }
                "표.열넣기" => { if at > width { return Err(format!("자리는 0~{}", width)); } for r in t.iter_mut() { if let Some(a) = r.as_array_mut() { let i = at.min(a.len()); a.insert(i, json!("")); } } }
                _ => { if at >= width { return Err(format!("{}열이 없습니다", at)); } for r in t.iter_mut() { if let Some(a) = r.as_array_mut() { if at < a.len() { a.remove(at); } } } }
            }
            // v2.6.13 셀 꾸밈 자리도 함께
            let (row, delta) = match n.as_str() { "표.줄넣기" => (true, 1), "표.줄빼기" => (true, -1), "표.열넣기" => (false, 1), _ => (false, -1) };
            if let Some(d) = doc.v["편집"]["dat"].get_mut(&k) { crate::pal::shift_cells(d, row, at, delta); }
            Ok((json!(null), format!("칸 {} {}", k, n)))
        }
        // ───── v2.6.13 색 묶음 · 셀 꾸밈 ─────
        "표.붙여넣기" => {
            need_kan(doc, &k)?;
            let rows: Vec<Vec<String>> = c["표"].as_array().ok_or("「표」 [[글, …], …] 가 필요합니다")?.iter().map(|r| r.as_array().map(|a| a.iter().map(|x| match x { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() }).collect()).unwrap_or_default()).collect();
            if rows.is_empty() || rows.len() > 500 { return Err("표 줄이 없거나 너무 많습니다(500줄까지)".into()); }
            let w = rows.iter().map(|r| r.len()).max().unwrap_or(0);
            let grid: Vec<Vec<String>> = rows.into_iter().map(|mut r| { r.resize(w, String::new()); r }).collect();
            let merges = crate::xl::merges_of(&json!({"합침": c["합침"].clone()}));
            let looks = c["셀꾸밈"].as_object().cloned().unwrap_or_default();
            for (_, v) in &looks { crate::pal::check_cell(v)?; }
            let b = crate::xl::Built { grid, merges, looks };
            let at = c["자리"].as_array().and_then(|a| Some((a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize)));
            let mut d = doc.v["편집"]["dat"].get(&k).cloned().unwrap_or(Value::Null);
            let fresh = at.is_none() || !d["표"].is_array();
            crate::xl::put(&mut d, &b, at.unwrap_or((0, 0)), fresh);
            if !doc.v["편집"]["dat"].is_object() { doc.v["편집"]["dat"] = json!({}); }
            doc.v["편집"]["dat"][&k] = d;
            Ok((json!({"줄": b.grid.len(), "열": w}), format!("칸 {}에 표 {}줄 × {}열{}", k, b.grid.len(), w, if fresh { " (새 표 칸)" } else { "" })))
        }
        "표.셀꾸밈" => {
            need_kan(doc, &k)?;
            let d = doc.v["편집"]["dat"].get(&k).filter(|v| v.is_object()).ok_or(format!("칸 「{}」에는 표 자료가 없습니다", k))?;
            if !d["표"].is_array() { return Err(format!("칸 「{}」의 자료({})는 줄 · 열 표가 아닙니다", k, sv(&d["종류"]))); }
            let cells: Vec<(usize, usize)> = match (&c["셀"], c["범위"].as_str()) {
                (Value::Array(a), _) => a.iter().filter_map(|x| Some((x.get(0)?.as_u64()? as usize, x.get(1)?.as_u64()? as usize))).collect(),
                (_, Some(r)) => {
                    let pt = |s: &str| -> Option<(usize, usize)> { let (a, b) = s.split_once(',')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) };
                    let (a, b) = r.split_once('-').map(|(a, b)| (pt(a), pt(b))).unwrap_or((pt(r), pt(r)));
                    let (a, b) = (a.ok_or("범위는 \"줄,열-줄,열\" (예: \"1,0-3,2\")")?, b.ok_or("범위는 \"줄,열-줄,열\"")?);
                    let mut v = vec![]; for r in a.0.min(b.0)..=a.0.max(b.0) { for cc in a.1.min(b.1)..=a.1.max(b.1) { v.push((r, cc)); } } v
                }
                _ => return Err("「셀」 [[줄,열], …] 이나 「범위」 \"줄,열-줄,열\" 이 필요합니다 (줄 · 열은 0부터, 머리 줄이 0)".into()),
            };
            if cells.is_empty() || cells.len() > 2000 { return Err("셀이 없거나 너무 많습니다".into()); }
            let d = doc.v["편집"]["dat"].get_mut(&k).unwrap();
            if c["값"].is_null() { crate::pal::set_cells(d, &cells, "*", &Value::Null); return Ok((json!(null), format!("칸 {} 셀 {}개 꾸밈 지움", k, cells.len()))); }
            crate::pal::check_cell(&c["값"])?;
            for (key, v) in c["값"].as_object().unwrap() { crate::pal::set_cells(d, &cells, key, v); }
            Ok((json!(null), format!("칸 {} 셀 {}개 꾸밈", k, cells.len())))
        }
        "표.색맞추기" | "표.다듬기" => {
            need_kan(doc, &k)?;
            ensure_pal(doc);
            let p = doc.page_of(&k).ok_or("칸의 쪽을 찾지 못함")?;
            let b = crate::pal::page_bundle(doc.plan(), p);
            let pi = crate::pal::idx_of(doc.info(), &b);
            // 이 묶음에서 이미 쓴 번호 (이 칸 빼고)
            let mut used = std::collections::BTreeSet::new();
            for q in doc.bundle_pages_key(&b) { for kk in doc.page_keys(q) { if kk == k { continue; } crate::pal::used_slots(&doc.sty_eff(&kk), &doc.ed()["dat"][&kk], &mut used); } }
            let fill = c["남은번호"].as_bool().unwrap_or(true);
            let mut pr = doc.info()["색프리셋"]["목록"][pi].clone();
            let mut d = doc.v["편집"]["dat"].get(&k).cloned().filter(|v| v.is_object()).ok_or(format!("칸 「{}」에는 자료가 없습니다", k))?;
            let (n, filled) = crate::pal::snap_rule(&mut d, &mut pr, &used, fill);
            doc.v["편집"]["dat"][&k] = d;
            if !filled.is_empty() { doc.v["통합정보"]["색프리셋"]["목록"][pi] = pr; }
            let said = if filled.is_empty() { format!("칸 {} 색 {}자리를 프리셋({}) 가까운 번호로", k, n, b) } else { format!("칸 {} 색 {}자리를 프리셋으로 — 강조 계열은 안 쓴 {}번에 넣음", k, n, filled.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" · ")) };
            Ok((json!({"바꾼자리": n, "새로채운번호": filled, "묶음": b, "프리셋": pi + 1}), said))
        }
        "색.프리셋" => {
            ensure_pal(doc);
            let list = doc.info()["색프리셋"]["목록"].as_array().cloned().unwrap_or_default();
            let at = c["번호"].as_u64().map(|x| x as usize);
            if let Some(i) = at { if i == 0 || i > list.len() { return Err(format!("번호는 1~{} (새로 만들려면 번호 없이)", list.len())); } }
            let mut pr = at.map(|i| list[i - 1].clone()).unwrap_or_else(|| crate::pal::fresh(&format!("프리셋 {}", list.len() + 1)));
            if let Some(nm) = c["이름"].as_str() { pr["이름"] = json!(nm); }
            if let Some(cs) = c["색"].as_array() {
                if cs.len() != crate::pal::N || !cs.iter().all(|x| x.as_str().map(crate::pal::is_hex).unwrap_or(false)) { return Err("「색」은 #RRGGBB 열 개 (1~10번 차례)".into()); }
                pr["색"] = json!(cs);
            }
            if let Some(rs) = c["역할"].as_array() {
                if rs.len() != crate::pal::N || !rs.iter().all(|x| x.as_str().map(|r| crate::pal::ROLE_NAMES.contains(&r)).unwrap_or(false)) { return Err(format!("「역할」은 열 개 ({})", crate::pal::ROLE_NAMES.join(" · "))); }
                pr["역할"] = json!(rs);
            }
            if let Some(x) = c.get("제한").filter(|v| !v.is_null()) { let n = x.as_u64().ok_or("「제한」은 0~10 (0 = 열 개 다)")?; if n > 10 { return Err("「제한」은 0~10".into()); } pr["제한"] = json!(n); }
            if let Some(x) = c["기준"].as_str() { pr["기준"] = json!(x); }
            let i = match at { Some(i) => { doc.v["통합정보"]["색프리셋"]["목록"][i - 1] = pr; i } None => { doc.v["통합정보"]["색프리셋"]["목록"].as_array_mut().unwrap().push(pr); list.len() + 1 } };
            if let Some(b) = c["묶음"].as_str() { doc.v["통합정보"]["색프리셋"]["묶음"][b] = json!(i - 1); }
            Ok((json!({"번호": i}), format!("색 프리셋 {}번 {}", i, if at.is_some() { "고침" } else { "새로 만듦" })))
        }
        "색.프리셋고르기" => {
            ensure_pal(doc);
            let b = sv(&c["묶음"]);
            if b.is_empty() { return Err("「묶음」(P01 · 공통 · 마무리 …)이 필요합니다".into()); }
            let n = doc.info()["색프리셋"]["목록"].as_array().map(|a| a.len()).unwrap_or(1);
            let i = c["프리셋"].as_u64().map(|x| x as usize).ok_or("「프리셋」 번호(1부터)가 필요합니다")?;
            if i == 0 || i > n { return Err(format!("프리셋은 1~{}", n)); }
            if !doc.info()["색프리셋"]["묶음"].is_object() { doc.v["통합정보"]["색프리셋"]["묶음"] = json!({}); }
            doc.v["통합정보"]["색프리셋"]["묶음"][&b] = json!(i - 1);
            Ok((json!(null), format!("묶음 {} → 색 프리셋 {}번", b, i)))
        }
        "쪽.머리" => {
            let p = u(c, "쪽")?;
            if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다", p)); }
            let vals = c["값"].as_object().ok_or("「값」 {글,부,높이,정렬,바탕,글색,숨김,ts} 가 필요합니다")?;
            if let Some(a) = vals.get("정렬").and_then(|v| v.as_str()) { if !["왼쪽", "가운데", "오른쪽"].contains(&a) { return Err("정렬은 왼쪽 · 가운데 · 오른쪽".into()); } }
            for f in ["선자리", "선굵기", "선색"] { if let Some(x) = vals.get(f) { crate::layout::check_line(f, x)?; } }
            if let Some(x) = vals.get("넣기") { if !(x.is_boolean() || x.is_null()) { return Err("넣기는 true|false (머리 없는 쪽에 머리 넣기)".into()); } }
            let key = p.to_string();
            let mut h = doc.ed()["hd"].get(&key).cloned().filter(|v| v.is_object()).unwrap_or(json!({}));
            for (kk, v) in vals { if v.is_null() { h.as_object_mut().unwrap().shift_remove(kk); } else { h[kk] = v.clone(); } }
            if h.as_object().unwrap().is_empty() { doc.v["편집"]["hd"].as_object_mut().unwrap().shift_remove(&key); } else { doc.v["편집"]["hd"][&key] = h; }
            Ok((json!(null), format!("{}쪽 머리", p + 1)))
        }
        "판.설정" => {
            let vals = c["값"].as_object().ok_or("「값」 {gut,rgut,ml,mr,mt,mb,...} 가 필요합니다")?;
            let mut pan = doc.ed()["pan"].clone();
            if !pan.is_object() { pan = json!({}); }
            for (kk, v) in vals {
                if ["gut", "rgut", "ml", "mr", "mb", "hdrTop", "머리높이", "머리간격"].contains(&kk.as_str()) { if let Some(f) = v.as_f64() { if !(0.0..=100.0).contains(&f) { return Err(format!("{}는 0~100mm", kk)); } } }
                if kk == "없는쪽" && !v.is_null() && !matches!(v.as_str(), Some("늘림" | "빈자리")) { return Err("없는쪽(머리 없는 쪽 · 표지)은 늘림 · 빈자리".into()); }
                if kk == "머리띠" || kk == "쪽번호" {
                    crate::layout::check_set(kk, v)?;
                    // 묶음 값은 합침 (준 것만 바뀜, null = 그 값 지움)
                    if let Some(o) = v.as_object() {
                        let mut cur = pan[kk.as_str()].clone(); if !cur.is_object() { cur = json!({}); }
                        for (a, b) in o { if b.is_null() { cur.as_object_mut().unwrap().shift_remove(a); } else { cur[a] = b.clone(); } }
                        pan[kk.as_str()] = cur; continue;
                    }
                }
                if v.is_null() { pan.as_object_mut().unwrap().shift_remove(kk); } else { pan[kk] = v.clone(); }
            }
            doc.v["편집"]["pan"] = if pan.as_object().unwrap().is_empty() { Value::Null } else { pan };
            Ok((json!(null), "판 설정".into()))
        }
        "묶음.빼기" | "묶음.되살리기" => {
            let name = s(c, "묶음")?;
            let i = doc.find_bundle(&name).ok_or(format!("묶음 「{}」이(가) 없습니다 (있는 것: {})", name, doc.bundle_names().join(", ")))?;
            doc.v["통합정보"]["묶음"][i]["상태"] = json!(if n == "묶음.빼기" { "빼기" } else { "쓰기" });
            Ok((json!(null), format!("묶음 {} {}", name, if n == "묶음.빼기" { "뺌" } else { "되살림" })))
        }
        "묶음.삭제" => {
            let name = s(c, "묶음")?;
            let i = doc.find_bundle(&name).ok_or(format!("묶음 「{}」이(가) 없습니다", name))?;
            let full = doc.bundle_names()[i].clone();
            let pages = doc.bundle_pages(&full);
            remove_pages(doc, &pages);
            doc.v["통합정보"]["묶음"].as_array_mut().unwrap().remove(i);
            Ok((json!({"지운쪽": pages}), format!("묶음 {} 삭제 (쪽 {}장)", full, pages.len())))
        }
        crate::pgcmd::NAME => crate::pgcmd::run(doc, c),
        "묶음.순서" => {
            let order = c["순서"].as_array().ok_or("「순서」 [묶음 이름…] 가 필요합니다")?;
            let bs = doc.info()["묶음"].as_array().cloned().unwrap_or_default();
            let mut idx = vec![];
            for o in order { let i = doc.find_bundle(&sv(o)).ok_or(format!("묶음 「{}」이(가) 없습니다", sv(o)))?; if !idx.contains(&i) { idx.push(i); } }
            // v2.6.22 화면과 같게: 말한 것끼리만 자리를 바꾸고 말하지 않은 묶음은 제자리
            let mut slots = idx.clone(); slots.sort();
            let mut new = bs.clone();
            for (to, from) in slots.iter().zip(idx.iter()) { new[*to] = bs[*from].clone(); }
            doc.v["통합정보"]["묶음"] = Value::Array(new);
            Ok((json!(null), "묶음 순서".into()))
        }
        "인적사항.값" => {
            let key = s(c, "키")?;
            doc.v["통합정보"]["인적사항"][&key] = json!(sv(&c["값"]));
            Ok((json!(null), format!("인적사항 {}", key)))
        }
        "인적사항.항목" => {
            let what = s(c, "할일")?;
            let items = doc.v["통합정보"]["인적사항항목"].as_array_mut().ok_or("인적사항 항목 목록이 없습니다")?;
            match what.as_str() {
                "순서" => {
                    let order: Vec<String> = c["순서"].as_array().ok_or("「순서」 [키…] 가 필요합니다")?.iter().map(sv).collect();
                    let mut new: Vec<Value> = order.iter().filter_map(|k| items.iter().find(|x| sv(&x["키"]) == *k).cloned()).collect();
                    for x in items.iter() { if !order.contains(&sv(&x["키"])) { new.push(x.clone()); } }
                    *items = new;
                }
                _ => {
                    let key = s(c, "키")?;
                    let pos = items.iter().position(|x| sv(&x["키"]) == key);
                    match (what.as_str(), pos) {
                        ("추가", None) => items.push(json!({"키": key, "이름": c["이름"].as_str().unwrap_or(&key), "숨김": false})),
                        ("추가", Some(_)) => return Err(format!("항목 「{}」은(는) 이미 있습니다", key)),
                        ("숨김", Some(i)) => items[i]["숨김"] = json!(true),
                        ("보임", Some(i)) => items[i]["숨김"] = json!(false),
                        ("이름", Some(i)) => items[i]["이름"] = json!(s(c, "이름")?),
                        (_, None) => return Err(format!("항목 「{}」이(가) 없습니다", key)),
                        _ => return Err("할일은 추가 · 숨김 · 보임 · 순서 · 이름".into()),
                    }
                }
            }
            Ok((json!(null), format!("인적사항 항목 {}", what)))
        }
        "프로젝트.정보" => {
            let no = s(c, "번호")?;
            let vals = c["값"].as_object().ok_or("「값」 {번호,짧은이름,설명,결과} 가 필요합니다")?;
            if !doc.v["통합정보"]["프로젝트정보"][&no].is_object() { doc.v["통합정보"]["프로젝트정보"][&no] = json!({"연번": no}); }
            for (kk, v) in vals { doc.v["통합정보"]["프로젝트정보"][&no][kk] = v.clone(); }
            Ok((json!(null), format!("프로젝트 {} 정보", no)))
        }
        "글꼴.자주" => {
            let l = c["목록"].as_array().ok_or("「목록」 [글꼴 이름…] 이 필요합니다")?;
            doc.v["통합정보"]["글꼴"]["자주"] = Value::Array(l.iter().map(|x| json!(sv(x))).collect());
            Ok((json!(null), "자주 쓰는 글꼴".into()))
        }
        "글자스타일.정의" => {
            let name = s(c, "이름")?;
            let vals = c["값"].as_object().cloned().unwrap_or_default();
            let list = doc.v["통합정보"]["글자스타일"].as_array_mut().unwrap();
            let mut st = Map::new();
            st.insert("이름".into(), json!(name));
            for (kk, v) in vals { if kk != "이름" { st.insert(kk, v); } }
            match list.iter().position(|x| sv(&x["이름"]) == name) {
                Some(i) => { for (kk, v) in st { list[i][kk] = v; } }
                None => list.push(Value::Object(st)),
            }
            Ok((json!(null), format!("글자 스타일 {}", name)))
        }
        "글자스타일.지움" => {
            let name = s(c, "이름")?;
            let list = doc.v["통합정보"]["글자스타일"].as_array_mut().ok_or(format!("글자 스타일 「{}」이(가) 없습니다", name))?;
            let i = list.iter().position(|x| sv(&x["이름"]) == name).ok_or(format!("글자 스타일 「{}」이(가) 없습니다", name))?;
            let style = list.remove(i);
            // 쓰던 칸은 모양을 그대로 둠 (칸 스타일.지움과 같음)
            let mut used = vec![];
            for p in 0..doc.page_count() { for k in doc.page_keys(p) {
                let mut own = doc.sty(&k);
                let merged = doc.sty_eff(&k);
                if crate::doc::ts_drop(&mut own, &merged, &name, &style) { doc.v["편집"]["sty"][&k] = own; used.push(k); }
            } }
            if let Some(defs) = doc.v["통합정보"]["칸스타일"].as_object_mut() { for (_, d) in defs.iter_mut() { let m = d.clone(); let mut m2 = m.clone(); if let Some(o) = m2.as_object_mut() { o.shift_remove("ts"); } crate::doc::ts_drop(d, &m2, &name, &style); } }
            Ok((json!({"떼어낸칸": used}), format!("글자 스타일 {} 지움 (쓰던 칸 {}개는 모양 그대로)", name, used.len())))
        }
        "목차.맞추기" => {
            let f = crate::toc::fix_now(doc);
            let m = crate::toc::said(&f);
            Ok((json!({"고친곳": f.changed, "잠긴곳": f.locked, "뺀묶음": f.off, "칸": f.kans}), if m.is_empty() { "목차 번호가 이미 맞습니다".into() } else { m }))
        }
        "칸.글자스타일" => {
            need_kan(doc, &k)?;
            let name = sv(&c["이름"]);
            // 아직 정한 스타일이 없으면 화면은 배치표 「글자위계」의 이름을 처음 목록으로 보여 줌
            let known = match doc.info()["글자스타일"].as_array() { Some(a) => a.iter().any(|s| sv(&s["이름"]) == name), None => doc.plan()["글자위계"].as_array().into_iter().flatten().any(|g| sv(&g["name"]).replace('▌', "") == name) };
            if !name.is_empty() && !known { return Err(format!("글자 스타일 「{}」이(가) 없습니다 (먼저 글자스타일.정의)", name)); }
            let mut st = doc.sty(&k);
            let mut rt = doc.ed()["rt"].get(&k).filter(|v| v.is_array()).cloned();
            crate::tfit::apply(&mut st, rt.as_mut(), &name, c["모두"].as_bool() == Some(true));
            doc.v["편집"]["sty"][&k] = st;
            let left = rt.as_ref().map(crate::tfit::differs).unwrap_or(0);
            if let Some(v) = rt { doc.v["편집"]["rt"][&k] = v; }
            Ok((json!({"다른조각": left}), if name.is_empty() { format!("칸 {} 글자 스타일 뗌", k) } else { format!("칸 {} 글자 스타일 「{}」{}", k, name, if left > 0 { format!(" (따로 꾸민 글 {}곳은 그대로)", left) } else { String::new() }) }))
        }
        "칸.이름표" => {
            need_kan(doc, &k)?;
            match c.get("이름표").filter(|v| !v.is_null()) {
                None => {
                    // 지우면 보이는 이름으로 새로 붙임 (이름표 없는 칸은 두지 않음)
                    if let Some(o) = doc.v["편집"]["tag"].as_object_mut() { o.shift_remove(&k); }
                    let t = give_tag(doc, &k, &json!({}))?;
                    Ok((json!({"이름표": t}), format!("칸 {} 이름표 다시 붙임 → {}", k, t)))
                }
                Some(t) => {
                    let t = sv(t);
                    crate::doc::tag_ok(&t)?;
                    if let Some(o) = doc.find_tag(&t).filter(|o| *o != k) { return Err(format!("이름표 「{}」은(는) 이미 칸 {}이(가) 씁니다 — 문서 안에서 하나뿐이어야 합니다", t, o)); }
                    if doc.exists(&t) { return Err(format!("「{}」은(는) 칸 이름이라 이름표로 쓸 수 없습니다", t)); }
                    doc.v["편집"]["tag"][&k] = json!(t);
                    Ok((json!({"이름표": t}), format!("칸 {} 이름표 {}", k, t)))
                }
            }
        }
        "칸스타일.정의" => {
            let name = s(c, "이름")?;
            if name.chars().count() > 30 { return Err("칸 스타일 이름은 30자 안".into()); }
            let vals = c["값"].as_object().ok_or("「값」 { } 가 필요합니다 (칸.꾸밈과 같은 열쇠: bg · fg · fs · bd · bc · sub …)")?;
            let mut st = doc.kan_styles()[&name].clone();
            if !st.is_object() || c["바꿈"].as_bool() == Some(true) { st = json!({}); }
            for (key, v) in vals {
                let key = if key == "pt" { "fs" } else { key.as_str() };
                if crate::doc::STY_NOT_STYLE.contains(&key) { continue; }
                if !(crate::doc::STY_KEYS.contains(&key) || crate::doc::TXT_KEYS.contains(&key) || crate::doc::CAP_KEYS.contains(&key) || crate::doc::TTL_KEYS.contains(&key) || ["fit", "rad", "op"].contains(&key)) { return Err(format!("모르는 꾸밈 열쇠 「{}」", key)); }
                if crate::doc::TTL_KEYS.contains(&key) { crate::layout::check_ttl(key, v)?; }
                if key == "sub" && !v.is_null() { crate::layout::check_sub(v)?; }
                if key == "fs" { if let Some(f) = v.as_f64() { if !(1.0..=200.0).contains(&f) { return Err("글자 크기(fs)는 1~200pt".into()); } } }
                if v.is_null() { st.as_object_mut().unwrap().shift_remove(key); } else { st[key] = v.clone(); }
            }
            if !doc.v["통합정보"]["칸스타일"].is_object() { doc.v["통합정보"]["칸스타일"] = json!({}); }
            doc.v["통합정보"]["칸스타일"][&name] = st;
            let users = doc.style_users(&name);
            let locked: Vec<String> = users.iter().filter(|k| doc.lock_of(k) != "자유").cloned().collect();
            let said = if locked.is_empty() { format!("칸 스타일 {} — 쓰는 칸 {}개가 함께 바뀜", name, users.len()) } else { format!("칸 스타일 {} — 쓰는 칸 {}개가 함께 바뀜 (잠긴 칸 {}개도 바뀜: {})", name, users.len(), locked.len(), locked.join(", ")) };
            Ok((json!({"쓰는칸": users, "잠긴칸": locked}), said))
        }
        "칸스타일.지움" => {
            let name = s(c, "이름")?;
            let def = doc.kan_styles()[&name].clone();
            if !def.is_object() { return Err(format!("칸 스타일 「{}」이(가) 없습니다", name)); }
            // 쓰던 칸은 모양을 그대로 둠: 스타일 값을 칸 값으로 옮겨 적고 스타일 이름만 뗌
            let users = doc.style_users(&name);
            for k in &users { let eff = doc.sty_eff(k); let mut st = eff; st.as_object_mut().unwrap().shift_remove("ks"); doc.v["편집"]["sty"][k] = st; }
            doc.v["통합정보"]["칸스타일"].as_object_mut().unwrap().shift_remove(&name);
            Ok((json!({"떼어낸칸": users}), format!("칸 스타일 {} 지움 (쓰던 칸 {}개는 모양 그대로)", name, users.len())))
        }
        "칸.스타일" => {
            need_kan(doc, &k)?;
            match c.get("이름").filter(|v| !v.is_null()) {
                Some(nm) => {
                    let name = sv(nm);
                    let def = doc.kan_styles()[&name].clone();
                    let def = def.as_object().ok_or(format!("칸 스타일 「{}」이(가) 없습니다 (먼저 칸스타일.정의)", name))?;
                    // 스타일을 붙이면 스타일이 정한 값은 칸에서 지움 → 스타일을 고치면 이 칸도 따라 바뀜. 「남김」:true면 칸 값을 그대로 둠
                    let mut st = doc.sty(&k);
                    if c["남김"].as_bool() != Some(true) { for key in def.keys() { st.as_object_mut().unwrap().shift_remove(key); } }
                    st["ks"] = json!(name);
                    doc.v["편집"]["sty"][&k] = st;
                    Ok((json!(null), format!("칸 {} → 칸 스타일 {}", k, name)))
                }
                None => {
                    // 떼기: 지금 모양을 칸 값으로 옮겨 적고 스타일 이름만 뗌
                    let mut st = doc.sty_eff(&k);
                    st.as_object_mut().unwrap().shift_remove("ks");
                    if st.as_object().unwrap().is_empty() { doc.v["편집"]["sty"].as_object_mut().unwrap().shift_remove(&k); } else { doc.v["편집"]["sty"][&k] = st; }
                    Ok((json!(null), format!("칸 {} 칸 스타일 뗌 (모양 그대로)", k)))
                }
            }
        }
        "잠금" => {
            let t = s(c, "대상")?;
            let lv = s(c, "단계")?;
            if !crate::doc::LOCK_LEVELS.contains(&lv.as_str()) { return Err("단계는 자유 · 꾸밈만 · 글만 · 잠김".into()); }
            if let Some(p) = t.strip_prefix('p') { let p: usize = p.parse().map_err(|_| "쪽 잠금 대상은 \"p<쪽>\" (예: \"p3\")".to_string())?; if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다", p)); } } else { need_kan(doc, &t)?; }
            if lv == "자유" { doc.v["편집"]["lock"].as_object_mut().unwrap().shift_remove(&t); } else { doc.v["편집"]["lock"][&t] = json!(lv); }
            Ok((json!(null), format!("{} 잠금 {}", t, lv)))
        }
        "도장.찍기" | "도장.옮기기" | "도장.그림" | "도장.메모" | "도장.답" | "도장.지움" => crate::stamp::run(doc, c, &n),
        _ => Err(format!("모르는 명령입니다: 「{}」", n)),
    }
}

/// 쪽들을 문서에서 지움 — 뒤 쪽의 칸 이름(「쪽_칸」)과 편집 지도를 새 쪽 번호로 옮김
pub fn remove_pages(doc: &mut PasDoc, pages: &[usize]) {
    if pages.is_empty() { return; }
    let n = doc.page_count();
    let mut map: Vec<Option<usize>> = vec![None; n];
    let mut j = 0;
    for (i, m) in map.iter_mut().enumerate() { if !pages.contains(&i) { *m = Some(j); j += 1; } }
    crate::pgcmd::pin(doc, &map);
    remap_pages(doc, &map);
    crate::pgcmd::stamps(doc, &map);
    if let Some(a) = doc.v["배치표"]["쪽"].as_array_mut() {
        let mut i = 0;
        a.retain(|_| { let keep = !pages.contains(&i); i += 1; keep });
    }
}
/// 편집 지도의 칸 이름을 새 쪽 번호로 (map[원래 쪽] = 새 쪽, 없으면 빠진 쪽)
pub fn remap_pages(doc: &mut PasDoc, map: &[Option<usize>]) {
    let re = |k: &str| -> Option<String> {
        if let Some((p, b)) = split_key(k) { return map.get(p).copied().flatten().map(|q| format!("{}_{}", q, b)); }
        if let Some((kk, jj)) = k.split_once('#') { if let Some((p, b)) = split_key(kk) { return map.get(p).copied().flatten().map(|q| format!("{}_{}#{}", q, b, jj)); } }
        Some(k.to_string())
    };
    let ed = doc.v["편집"].clone();
    let mut ned = ed.clone();
    for f in crate::doc::ED_MAPS {
        let Some(o) = ed[f].as_object() else { continue };
        let mut no = Map::new();
        for (k, v) in o {
            let mut v = v.clone();
            let key = match f {
                "hd" | "tpl" => k.parse::<usize>().ok().and_then(|p| map.get(p).copied().flatten()).map(|q| q.to_string()),
                "lock" if k.starts_with('p') => k[1..].parse::<usize>().ok().and_then(|p| map.get(p).copied().flatten()).map(|q| format!("p{}", q)),
                _ => re(k),
            };
            let Some(key) = key else { continue };
            if f == "add" { let p = v["p"].as_u64().unwrap_or(0) as usize; match map.get(p).copied().flatten() { Some(q) => v["p"] = json!(q), None => continue } }
            if f == "add" && !is_orig(&key) { if let Some(fr) = v["from"].as_str() { match re(fr) { Some(x) => v["from"] = json!(x), None => { v.as_object_mut().unwrap().shift_remove("from"); } } } }
            if f == "img" { if let Some(src) = v.as_str() { v = re(src).map(|x| json!(x)).unwrap_or(Value::Null); } }
            if f == "view" { if let Some(src) = v["src"].as_str() { match re(src) { Some(x) => v["src"] = json!(x), None => continue } } }
            if f == "dat" { if let Some(ps) = v["칸"].as_array_mut() { for pt in ps { if let Some(src) = pt["src"].as_str().map(|s| s.to_string()) { match re(&src) { Some(x) => pt["src"] = json!(x), None => { pt.as_object_mut().unwrap().shift_remove("src"); } } } } } }
            no.insert(key, v);
        }
        ned[f] = Value::Object(no);
    }
    // 새 칸 가운데 지운 쪽에 있던 것 → geo 등에서도 빠짐 (re는 새 칸 이름을 그대로 두므로 따로)
    let gone: Vec<String> = ed["add"].as_object().map(|o| o.iter().filter(|(_, a)| map.get(a["p"].as_u64().unwrap_or(0) as usize).copied().flatten().is_none()).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    for k in gone { for f in crate::doc::ED_MAPS { if let Some(o) = ned[f].as_object_mut() { o.shift_remove(&k); } } }
    doc.v["편집"] = ned;
}

pub fn kind_name(k: &str) -> &'static str {
    match k { "img" => "그림", "dwg" => "도면", "txt" => "글", "tbl" => "표", "acc" => "강조", "mix" => "복합", "role" => "역할", _ => "칸" }
}

/// 모든 명령의 모양 (MCP list_commands · CLI --목록)
pub fn schema() -> Value {
    let c = |n: &str, f: Value, d: &str| json!({"명령": n, "필드": f, "설명": d});
    json!([
        c("칸.자리", json!({"칸": "칸 이름 (예 \"3_2\" = 4번째 쪽의 3번째 칸, 새 칸은 \"n…\") 또는 이름표 — 모든 명령의 「칸」에 이름표를 줘도 됨", "자리?": "[열, 열수, 줄, 줄수] 격자 칸 단위(보통 12×12, 0부터) — 주면 mm 자리는 지워짐", "mm?": "[x, y, 너비, 높이] mm (판 왼쪽 위에서) = 격자 밖 그 숫자 그대로 고정 | null = 격자에 맞추기(가장 가까운 격자 칸)"}), "칸을 옮기거나 크기를 바꿈 (격자 또는 밀리미터)"),
        c("칸.넣기", json!({"쪽": "쪽(0부터)", "종류": "img|dwg|txt|tbl|acc|mix", "자리": "[열, 열수, 줄, 줄수]", "이름?": "보이는 칸 이름", "이름표?": "명령에서 부를 이름표 (없으면 보이는 이름에서, 겹치면 번호)"}), "새 칸을 넣음. 결과로 새 칸 이름 · 이름표를 돌려줌"),
        c("칸.빼기", json!({"칸": "칸 이름"}), "칸을 뺌 (배치표 칸은 되살리기 가능)"),
        c("칸.되살리기", json!({"칸": "칸 이름"}), "뺀 배치표 칸을 되살림"),
        c("칸.이름", json!({"칸": "칸 이름", "이름?": "새 보이는 이름 글", "보이기?": "true | false(안 보이고 그만큼 칸을 늘려 채움) | \"자리만\"(안 보이지만 자리는 둠 · 칸이 커지지 않음)"}), "칸에 보이는 이름 글 · 보이기 (이름표는 칸.이름표)"),
        c("칸.이름표", json!({"칸": "칸 이름 또는 지금 이름표", "이름표": "새 이름표 (문서 안에서 하나뿐, 「3_2」 같은 칸 이름 꼴은 안 됨) | null = 보이는 이름으로 다시 붙임"}), "명령에서 칸을 부르는 이름표 — 보이는 이름과 따로. 모르는 이름표를 주면 어느 명령이든 「찾지 못함」으로 멈춤"),
        c("칸.스타일", json!({"칸": "칸 이름", "이름": "칸 스타일 이름 | null = 떼기(지금 모양은 칸 값으로 남김)", "남김?": "true = 칸에서 직접 정한 값을 지우지 않음 (기본은 스타일이 정한 값은 칸에서 지워 스타일을 따름)"}), "칸에 칸 스타일을 붙이거나 뗌 (꾸밈만 잠금에서도 됨)"),
        c("칸스타일.정의", json!({"이름": "칸 스타일 이름", "값": "칸.꾸밈과 같은 열쇠 {bg, fg, fs, bd, bc, lb, sub, fw, ta, …} (null = 그 값 지움)", "바꿈?": "true = 합치지 않고 통째로 바꿈"}), "칸 스타일 만들기 · 고치기 — 고치면 그 스타일을 쓰는 칸이 모두 함께 바뀜 (결과에 쓰는 칸 · 잠긴 칸)"),
        c("칸스타일.지움", json!({"이름": "칸 스타일 이름"}), "칸 스타일 지움 — 쓰던 칸은 지금 모양을 칸 값으로 옮겨 적어 그대로 둠"),
        c("색.프리셋", json!({"번호?": "고칠 프리셋 번호(1부터) | 없으면 새로 만듦", "이름?": "프리셋 이름", "색?": "#RRGGBB 열 개 — 1~10번 차례 (주조 3 · 보조 3 · 강조 2 · 글자 2 처럼 역할과 짝)", "역할?": "열 개: 주조|보조|강조|글자|바탕", "제한?": "0~10 — 공모전 등 색 수 제한 (0 = 열 개 다, N이면 1~N번만 씀)", "기준?": "공모전 색 기준 · 배색 메모 (AI가 읽음)", "묶음?": "이 프리셋을 바로 쓸 묶음 이름 (P01 · 공통 · 마무리 …)"}), "AI 테마 시안 — 색 프리셋 만들기 · 고치기 (통합정보 8번 「색상 프리셋」). 칸 색은 「$n」(n번 색)으로 적어 두면 프리셋을 바꿀 때 함께 바뀜"),
        c("색.프리셋고르기", json!({"묶음": "묶음 이름 (P01 · 공통 · 마무리 …)", "프리셋": "프리셋 번호 (1부터)"}), "프로젝트(묶음)에 쓸 색 프리셋 고르기 — 화면 맨 위 드롭다운과 같음"),
        c("도장.찍기", json!({"칸?": "칸 이름 (붙일 칸)", "쪽?": "칸이 없을 때 쪽(0부터)", "자리": "[x, y, 너비, 높이] — 칸이 있으면 칸 안 비율 0~1, 없으면 쪽 위 mm (점 도장은 너비 · 높이 0)", "메모": "AI에게 할 말"}), "검수 도장 찍기 — 화면에만 보이고 출력 · 내보내기에는 안 나옴"),
        c("도장.옮기기", json!({"번호": "도장 번호", "칸?": "새로 붙일 칸", "쪽?": "칸이 없을 때 쪽(0부터)", "자리": "[x, y, 너비, 높이] — 도장.찍기와 같음"}), "도장을 다른 자리 · 다른 쪽으로 옮기기 (메모 · 답 · 붙인 그림은 그대로)"),
        c("도장.그림", json!({"번호": "도장 번호", "넣기?": "[그림 파일 이름 — 문서 폴더의 「도장그림」 안]", "빼기?": "뺄 파일 이름"}), "도장에 참고 그림 붙이기 · 떼기 (20장까지)"),
        c("도장.메모", json!({"번호": "도장 번호", "메모": "새 메모"}), "도장 메모 고치기"),
        c("도장.답", json!({"번호": "도장 번호", "답": "AI의 답 (질문 도장에 글로만 답할 때)"}), "도장에 답 달기 — 화면 도장 풍선에 보임"),
        c("도장.지움", json!({"번호": "도장 번호 | \"모두\""}), "도장 지우기 — AI는 도장이 부탁한 일을 고친 제안에 이 명령을 함께 넣음: 작가님이 제안을 받으면 도장이 사라짐"),
        c("표.셀꾸밈", json!({"칸": "칸 이름", "셀?": "[[줄,열], …] (0부터, 머리 줄이 0)", "범위?": "\"줄,열-줄,열\" 네모 범위", "값": "{bg: 바탕, fg: 글씨, b: 굵게 true|false, al: 왼쪽|가운데|오른쪽} — 색은 $1~$10(프리셋 번호) 권장 · #RRGGBB = 직접 지정 | null = 그 셀들 꾸밈 지움"}), "표 셀 골라 꾸미기 (꾸밈만 잠금에서도 됨)"),
        c("표.다듬기", json!({"칸": "칸 이름", "남은번호?": "true(기본)"}), "엑셀에서 붙여 넣은 표를 공통 규격으로 — 엑셀 색(#hex)을 그 묶음 색 프리셋 가까운 번호로, 강조 계열은 안 쓴 번호를 차례로 (표.색맞추기와 같음 · 작가 승인 12-21)"),
        c("표.붙여넣기", json!({"칸": "칸 이름", "표": "[[글, …], …] 줄마다", "합침?": "[[줄, 열, 줄 수, 열 수], …]", "셀꾸밈?": "{\"줄,열\": {bg, fg, b, al}}", "자리?": "[줄, 열] — 있는 표의 이 셀부터 덮어 채움 (없으면 새 표 칸)"}), "엑셀에서 복사한 표처럼 글 · 합친 칸 · 꾸밈을 그대로 넣음 (색은 엑셀 값 그대로 — 다듬기는 표.다듬기)"),
        c("표.색맞추기", json!({"칸": "칸 이름", "남은번호?": "true(기본) = 강조 계열 색은 이 묶음에서 안 쓴 번호를 차례대로 그 색으로 바꿔 씀 · false = 늘 가까운 번호로"}), "붙여 넣은 엑셀 색(#hex)을 그 묶음 색 프리셋 안으로 맞춤 — 가까운 색은 그 번호로, 강조 계열은 남은 번호로 (작가 결정 12-20)"),
        c("칸.꾸밈", json!({"칸": "칸 이름", "값": {"bg": "바탕색 #RRGGBB", "fg": "글씨색", "fs": "글자 크기 pt (pt로 줘도 됨)", "bd": "기본|없음|얇게|보통|굵게", "bc": "테두리 색", "lb": "\"숨김\"=이름 숨김(칸 늘려 채움) · \"자리만\"=안 보이지만 자리는 둠", "z": "앞뒤 순서 숫자", "gp": "그룹 이름 (같은 쪽에서 이름이 같은 칸끼리 한 그룹)", "ts": "글자 스타일 이름",
            "sub": "부제 띠(칸 이름표를 부제로) {\"켬\":true, \"pt\":9, \"모양\":\"막대|띠|밑줄|윗줄|글자만\", \"색\":\"#띠색\", \"글색\":\"#글씨색\", \"높이\":\"mm\"}",
            "fw": "굵게 true", "fi": "기울임 true", "fu": "밑줄 true", "ls": "자간 %", "ff": "글꼴 이름", "ta": "가운데|오른쪽|양쪽", "lh": "줄 간격 %", "va": "가운데|아래", "pd": "안쪽 여백 mm", "ti": "들여쓰기 mm",
            "cap…": "그림 설명 띠: cap cpc cpos cns cbg cal cfs cvno cvnm cvrs cvrz ctno ctnm ctrs ctrz",
            "mk…": "제목 꾸밈: mk 제목 앞 표시 그림(data:image/svg+xml · png · jpg) · mkw 그림 폭 mm · mkg 그림과 글 사이 mm · mkc 막대 색 · lfs 제목 pt · lff 제목 글꼴 · lfw 제목 굵게 · lfc 제목 글색",
            "색": "색은 #RRGGBB(직접 지정 — 프리셋을 바꿔도 그대로) 또는 $1~$10(색 묶음의 그 번호 색 — 프리셋을 바꾸면 따라 바뀜)", "(null)": "값을 지움"}}), "칸 꾸밈 (화면 편집.sty와 같은 열쇠)"),
        c("칸.글", json!({"칸": "칸 이름", "글": "맨글 (줄바꿈 \\n, 인적사항은 {이름} 같은 자리표)"}), "칸 글을 바꿈 (서식 있는 글은 지워짐)"),
        c("칸.서식글", json!({"칸": "칸 이름", "조각": [{"t": "글", "b": "굵게", "i": "기울임", "u": "밑줄", "c": "#색", "f": "글꼴", "pt": "크기"}]}), "부분마다 꾸민 글"),
        c("칸.그림", json!({"칸": "칸 이름", "그림": "그림이 든 칸 이름(그 그림을 씀) | {\"파일\":\"자료소스 기준 경로\",\"쪽\":1,\"자르기\":[x0,y0,x1,y1],\"맞춤\":\"cover|contain\",\"추가\":true면 문서 옆 그림} | null(뺌)"}), "칸 그림을 바꿈"),
        c("칸.보기", json!({"칸": "칸 이름", "z": "확대 (1 = 꽉 참, 1보다 작으면 줄임)", "ox": "가로 가운데 0~1", "oy": "세로 가운데 0~1 (z · ox · oy가 모두 null이면 처음 자리로)", "돌림?": "그림 회전 0 · 90 · 180 · 270 (오른쪽으로, 안 적으면 지금 그대로)"}), "그림의 보이는 범위 · 회전"),
        c("칸.자료", json!({"칸": "칸 이름", "자료": {"종류": "경력|면적표|개요|타임라인|복합…", "표": [["머리1", "머리2"], ["값", "값"]]}}), "자료 칸 내용을 통째로 (null = 뺌)"),
        c("칸.프리셋", json!({"칸?": "이미 있는 칸 이름 (안을 프리셋으로 나눔)", "쪽?": "새 칸을 만들 쪽 (칸 대신)", "자리?": "새 칸 자리 [열, 열수, 줄, 줄수]", "id?": "프리셋 id (pas가 칸프리셋 폴더에서 정의를 찾아 채움, 목록은 pas 프리셋 목록 · MCP list_presets)", "정의?": "프리셋 파일 내용 통째 (id 대신)", "값?": {"열": 3, "강조색": "#C8102E", "…": "프리셋마다 다름 — 범위 밖은 최소/최대로 맞춤"}}),
            "칸 안을 참고 레이아웃 프리셋으로 나눔. 값만 주면 그 칸 프리셋을 다시 나눔(그림 · 손본 글은 그대로)"),
        c("칸.조각", json!({"칸": "복합(프리셋) 칸 이름", "조각?": "0부터 번호 | [번호…] | \"모두\"(기본) | 종류(글 · 그림 · 도면 · 띠 · 설명 · 번호 …)", "값": {"보임": "true/false 조각 전체", "이름": "true/false 이름 글씨", "띠": "true/false 이름 앞 ■", "va": "위|가운데|아래 (글 시작)", "al": "왼쪽|가운데|오른쪽", "wr": "자동|낱말|글자|안함 (줄바꿈)", "lh": "줄 간격 0.8~3", "fs": "글자 pt", "fit": "그림 조각 맞춤 채움|좌우(너비 맞춤 · 세로 위치)|상하(높이 맞춤 · 가로 위치)|다보임|직접", "px": "그림 가로 위치 0~100 (50 = 가운데)", "py": "그림 세로 위치 0~100", "zm": "그림 크기 % 20~400 (100 = 맞춤 크기)", "rot": "그림 조각 회전 0 · 90 · 180 · 270", "(null)": "그 설정 지움"}}),
            "복합 칸 안 조각마다 따로 켜고 끄기 · 문단 설정 (프리셋 값을 바꿔 다시 나눠도 같은 자리면 남음)"),
        c("칸.주기", json!({"칸?": "고칠 꺾쇠 주기 칸 (없으면 새로)", "쪽?": "새로 만들 쪽(0부터)", "mm?": "글 자리 [x, y, 너비, 높이] (새로 만들 때 꼭)", "끝": "가리키는 곳 [[x, y], …] 쪽 위 mm", "글?": "주기 글", "꼴?": "자동|가로(ㄱ)|세로(ㄴ)|사선|곧게", "머리?": "점|화살|동그라미|없음", "색?": "#RRGGBB|$1~$10", "굵기?": "mm", "밑줄?": "참|거짓", "점선?": "참|거짓"}), "ㄱ · ㄴ 꺾쇠로 이어진 주기 넣기 · 고치기"),
        c("도형.글", json!({"칸": "도형 칸", "찾기": "지금 글(똑같이)", "글": "새 글", "번째?": "같은 글이 여럿일 때 몇 번째(1부터)"}), "다시 그린 단면 · 평면 안의 글 바꾸기"),
        c("칸.나눔", json!({"칸": "복합(프리셋) 칸 이름", "줄?": [{"방식": "비율|mm|채움", "값": "비율 = 칸 전체 높이의 %, mm = 고정 높이, 채움 = 남은 자리를 (지금 크기 비율로) 나눠 가짐"}], "열?": "줄과 같은 꼴 (왼쪽부터)", "(null)": "그 축 설정 지움 = 처음 비율"}),
            "복합 칸 안 줄(가로 경계로 나뉜 띠, 위부터) · 열(세로 경계로 나뉜 띠, 왼쪽부터) 크기. 띠 수는 지금 나눔과 같아야 함 (get_page의 조각 x·y·w·h로 셈). 예: 위 띠 8mm 고정 · 그림 채움 · 아래 글 20mm 고정"),
        c("표.셀", json!({"칸": "칸 이름", "줄": "0부터", "열": "0부터", "값": "글"}), "표 셀 하나"),
        c("표.줄넣기", json!({"칸": "칸 이름", "자리": "넣을 줄 번호"}), "빈 줄 넣기"),
        c("표.줄빼기", json!({"칸": "칸 이름", "자리": "뺄 줄 번호"}), "줄 빼기"),
        c("표.열넣기", json!({"칸": "칸 이름", "자리": "넣을 열 번호"}), "빈 열 넣기"),
        c("표.열빼기", json!({"칸": "칸 이름", "자리": "뺄 열 번호"}), "열 빼기"),
        c("쪽.머리", json!({"쪽": "쪽(0부터)", "값": {"글": "대제목", "부": "작은 줄", "높이": "mm", "정렬": "왼쪽|가운데|오른쪽", "바탕": "#색", "글색": "#색", "숨김": "true|false", "ts": "글자 스타일", "틀": "이 쪽 머리 틀 id (기본 = 예전 머리, 없으면 판.설정 머리띠.틀)", "칩": "칩 글 (PROJECT 01 같은 꼬리표)", "넣기": "true = 머리 없는 쪽에 머리를 넣음 (false/null = 뺌)", "선자리": "아래|위|위아래|없음 (머리줄 선)", "선굵기": "mm 0.1~3", "선색": "#색"}}), "쪽 머리 칸 (null = 그 값 지움)"),
        c("판.설정", json!({"값": {"gut": "칸 사이 가로 간격 mm", "rgut": "세로 간격 mm", "ml": "왼 여백", "mr": "오른 여백", "mb": "아래 여백", "hdrTop": "머리 위 여백", "머리높이": "mm", "머리간격": "mm", "없는쪽": "늘림|빈자리 — 머리 규칙이 꺼져 있을 때 머리 없는 쪽(표지)을 머리 자리까지 늘릴지", "색": {}, "머리": {}, "머리띠": {"줄수": "머리 줄 0|1|2 (기본 2 = 상단바 + 타이틀)", "줄": "[윗줄mm, 아랫줄mm] (같게가 아닐 때)", "같게": "true = 머리 줄도 본문 칸과 같은 높이", "전체줄": "머리 포함 전체 줄 수 (기본 14 = 머리2 + 본문12)", "줄사이": "머리 두 줄 사이 mm", "틀": "머리 틀 id (pas 프리셋 목록 --찾기 머리)", "윗줄pt": "", "아랫줄pt": "", "글자맞춤": "true = 줄 높이에 맞춰 글자 크기", "없는쪽": "늘림|빈자리 (머리 없는 쪽 칸)", "선": "머리 아래 선 색 (빈 글 = 없음)", "선자리": "아래|위|위아래|없음", "선굵기": "mm 0.1~3"}, "쪽번호": {"켬": "true|false", "표지마무리": "표기|셈만|제외", "모양": "01|1|-1-|(1)|p.1|1 / N|01 / N", "가로": "가운데|왼쪽|오른쪽|바깥", "세로": "여백에|칸 안", "pt": "", "굵게": "", "기울임": "", "밑줄": "", "색": "", "시작": "첫 번호"}}}), "판 전체 설정"),
        c("묶음.빼기", json!({"묶음": "묶음 이름 (예 \"프로젝트3\" 또는 전체 이름)"}), "묶음을 잠시 뺌 (전체 출력 · 쪽번호에서 빠짐)"),
        c("묶음.되살리기", json!({"묶음": "묶음 이름"}), "뺀 묶음을 되살림"),
        c("묶음.삭제", json!({"묶음": "묶음 이름"}), "묶음과 그 쪽들을 문서에서 지움 (되돌리기 가능)"),
        c(crate::pgcmd::NAME, json!({"할일": "옮기기|새 페이지|복제|빼기", "쪽": "쪽(0부터). 새 페이지는 모양(바탕 · 머리)을 이어받을 쪽", "자리?": "끝난 뒤 몇 번째 쪽인지(0부터). 옮기기는 자리나 묶음이 꼭 필요, 새 페이지 · 복제는 없으면 그 쪽 바로 뒤", "묶음?": "다른 묶음으로 보낼 때 그 묶음 이름 (자리가 없으면 그 묶음 끝)", "이름?": "페이지 이름"}), "페이지 차례. 여럿이면 차례로 되고 뒤 명령의 쪽은 앞 명령까지 된 뒤의 번호. 쪽 번호가 모두 달라지므로 다른 명령과 섞지 말고 따로 보낸 뒤 문서를 다시 읽을 것. 없는 쪽 · 마지막 한 장 빼기 · 잠긴 쪽은 거절"),
        c("묶음.순서", json!({"순서": ["묶음 이름…"]}), "묶음 차례 (말한 것끼리 자리를 바꾸고, 말하지 않은 묶음은 제자리)"),
        c("목차.맞추기", json!({}), "목차에 손으로 적은 「… 9쪽」 번호를 지금 페이지 번호로 고침 (묶음 순서 · 빼기 · 되살리기 · 삭제 때는 저절로)"),
        c("인적사항.값", json!({"키": "이름|연락처|…", "값": "글"}), "인적사항 값"),
        c("인적사항.항목", json!({"할일": "추가|숨김|보임|순서|이름", "키": "항목 키", "이름?": "보이는 이름", "순서?": ["키…"]}), "인적사항 항목 목록"),
        c("프로젝트.정보", json!({"번호": "\"01\" 같은 연번", "값": {"번호": "보이는 번호", "짧은이름": "", "설명": "", "결과": ""}}), "프로젝트 정보"),
        c("글꼴.자주", json!({"목록": ["Pretendard", "Noto Sans KR"]}), "자주 쓰는 글꼴"),
        c("글자스타일.정의", json!({"이름": "본문", "값": {"글꼴": "Pretendard", "pt": 7.5, "굵게": false, "기울임": false, "색": "#1B272B", "줄간격": 1.5}}), "이름 붙은 글자 스타일 만들기 · 고치기"),
        c("칸.글자스타일", json!({"칸": "칸 이름", "이름": "글자 스타일 이름 | null = 떼기", "모두?": "true = 따로 꾸민 글(제목 줄 · 강조)까지 스타일대로 (기본은 가장 많이 쓴 모양만 스타일을 따름)"}), "칸 글에 글자 스타일을 입힘 — 서식 든 글에도 먹음"),
        c("글자스타일.지움", json!({"이름": "본문"}), "글자 스타일 지움"),
        c("잠금", json!({"대상": "칸 이름 또는 \"p<쪽>\"", "단계": "자유|꾸밈만|글만|잠김"}), "잠김 = 모든 명령 거부, 글만 = 칸.글 · 칸.서식글 · 표.셀만, 꾸밈만 = 칸.꾸밈 · 칸.조각 · 쪽.머리의 꾸밈 값(바탕 · 글색 · ts · 정렬 · 틀 · 선자리 · 선굵기 · 선색)만 — 사람이 정한 자리 · 크기 · 글은 고정. 잠금을 걸고 푸는 것은 작가님만(화면) — AI의 「잠금」 명령은 거절"),
        c("되돌리기", json!({"곳": [{"길": ["편집", "geo", "3_2"], "값": "바꾸기 전 값 | 없음:true"}]}), "명령을 적용하면 돌려주는 반대 명령 — 화면 · 명령줄 전용, AI는 쓸 수 없음 (잠긴 칸은 명령줄도 안 됨)"),
    ])
}
