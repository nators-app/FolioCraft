//! 명령 앞에서 살피는 규칙 (v2.6.22) — 누가 할 수 있나 · 잠금을 돌아가지 못하게 · 값의 범위
//! 화면 · 명령줄 · AI(MCP · 제안) 모두 `cmd::apply` 를 지나므로 여기 한 곳만 본다.
use crate::doc::{lock_flags, PasDoc};
use crate::find::page_num;
use crate::util::*;
use serde_json::{json, Value};

/// 작가님이 화면에서 직접 한 일인가. 잠금을 걸고 푸는 것 · 되돌리기 자료를 그대로 넣는 것은 여기서만
pub fn mine(who: &str) -> bool { matches!(who, "화면" | "작가" | "시험") }
/// 바깥(제안 파일 · AI 앱)이 적어 낸 이름 → 작가님 이름을 빌려 쓰지 못하게
pub fn outside(who: &str) -> String {
    let w = who.trim();
    if w.is_empty() || mine(w) || w == "CLI" { "AI".into() } else { w.chars().take(20).collect() }
}

/// 같은 뜻의 다른 꼴을 하나로 (쪽 "3" · 3.0 → 3, 프로젝트 번호 1 → "01", 항목 키 "{이름}" → "이름")
pub fn norm(doc: &PasDoc, c: &mut Value) {
    let n = sv(&c["명령"]);
    if let Some(p) = c.get("쪽").and_then(page_num) { c["쪽"] = json!(p); }
    if n == "프로젝트.정보" && !c["번호"].is_null() {
        let x = sv(&c["번호"]);
        let y = x.trim().trim_start_matches('P').to_string();
        let y = if y.len() == 1 && y.chars().all(|c| c.is_ascii_digit()) { format!("0{}", y) } else { y };
        if !doc.info()["프로젝트정보"][&x].is_object() { c["번호"] = json!(y); } else { c["번호"] = json!(x); }
    }
    if n.starts_with("인적사항.") { if let Some(k) = c["키"].as_str() { c["키"] = json!(k.trim().trim_matches(|x| x == '{' || x == '}')); } }
}

const ASK: &str = "작가님이 잠근 것이라 바꾸지 않습니다. 꼭 필요하면 작가님께 화면에서 풀어 달라고 말씀드리세요";
/// 쪽들 안에서 need(글, 꾸밈) 가운데 하나라도 막힌 칸
fn locked_in(doc: &PasDoc, pages: &[usize], keys: Option<&[String]>, text: bool, decor: bool) -> Option<String> {
    let bad = |lv: &str| { let (t, d) = lock_flags(lv); (text && !t) || (decor && !d) };
    if keys.is_none() { if let Some(p) = pages.iter().find(|p| bad(&sv(&doc.ed()["lock"][format!("p{}", p)]))) { return Some(format!("{}페이지", p + 1)); } }
    let l: Vec<String> = match keys { Some(k) => k.to_vec(), None => pages.iter().flat_map(|p| doc.page_keys(*p)).collect() };
    l.into_iter().find(|k| bad(&doc.lock_of(k))).map(|k| format!("칸 {}", k))
}
/// 이 명령이 누가 해도 되는 일인지 · 잠긴 칸을 돌아서 바꾸지 않는지 (칸 하나를 바로 고치는 것은 cmd::lock_check)
fn gate(doc: &PasDoc, c: &Value, who: &str) -> Result<(), String> {
    let n = sv(&c["명령"]);
    // 새 칸을 만드는 프리셋도 그 페이지 잠금을 봄 (누구든)
    if n == "칸.프리셋" && sv(&c["칸"]).is_empty() {
        if let Some(p) = page_num(&c["쪽"]) { if !["", "자유"].contains(&sv(&doc.ed()["lock"][format!("p{}", p)]).as_str()) { return Err(format!("{}페이지는 잠겨 있어 새 칸을 넣지 않습니다 — {}", p + 1, ASK)); } }
    }
    if mine(who) { return Ok(()); }
    let all: Vec<usize> = (0..doc.page_count()).collect();
    let hit = match n.as_str() {
        "잠금" => return Err("잠금을 걸거나 푸는 것은 작가님만 화면에서 합니다".into()),
        "되돌리기" => {
            if who != "CLI" { return Err("「되돌리기」 명령은 쓸 수 없습니다 — 화면의 되돌리기(Ctrl+Z)나 앞 버전 파일을 쓰세요".into()); }
            return undo_ok(doc, c);
        }
        "묶음.삭제" => doc.find_bundle(&sv(&c["묶음"])).and_then(|i| doc.bundle_names().get(i).cloned()).and_then(|b| locked_in(doc, &doc.bundle_pages(&b), None, true, true)),
        // 판 모양이 바뀌면 모든 칸의 자리가 달라짐
        "판.설정" if c["값"].as_object().map(|o| o.keys().any(|k| k != "색" && k != "쪽번호")).unwrap_or(false) => locked_in(doc, &all, None, true, true),
        "칸스타일.정의" => { let u = doc.style_users(&sv(&c["이름"])); locked_in(doc, &[], Some(&u), false, true) }
        "글자스타일.정의" | "글자스타일.지움" => {
            let name = sv(&c["이름"]);
            let u: Vec<String> = all.iter().flat_map(|p| doc.page_keys(*p)).filter(|k| doc.sty_eff(k)["ts"].as_str() == Some(name.as_str())).collect();
            locked_in(doc, &[], Some(&u), false, true)
        }
        // 색 프리셋을 고치면 그 프리셋을 쓰는 페이지 색이 함께 바뀜
        "색.프리셋" | "색.프리셋고르기" => {
            let at = if n == "색.프리셋" && !c["색"].is_null() { c["번호"].as_u64().map(|x| x as usize) } else { None };
            let pick = sv(&c["묶음"]);
            let ps: Vec<usize> = all.iter().copied().filter(|p| { let b = crate::pal::page_bundle(doc.plan(), *p); (!pick.is_empty() && b == pick) || at.map(|i| crate::pal::idx_of(doc.info(), &b) + 1 == i).unwrap_or(false) }).collect();
            locked_in(doc, &ps, None, false, true)
        }
        _ => None,
    };
    match hit { Some(w) => Err(format!("이 명령은 잠긴 {}도 함께 바꿉니다 — {}", w, ASK)), None => Ok(()) }
}
/// 명령줄의 되돌리기: 잠금 자체나 잠긴 칸이 걸리면 안 됨
fn undo_ok(doc: &PasDoc, c: &Value) -> Result<(), String> {
    let any_lock = doc.ed()["lock"].as_object().map(|o| !o.is_empty()).unwrap_or(false);
    for p in c["곳"].as_array().into_iter().flatten() {
        let g: Vec<String> = p["길"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
        let g: Vec<&str> = g.iter().map(|s| s.as_str()).collect();
        let bad = match g.as_slice() {
            ["편집", "lock", ..] => true,
            ["편집", "hd", p, ..] => !["", "자유"].contains(&sv(&doc.ed()["lock"][format!("p{}", p)]).as_str()),
            ["편집", "그림목록" | "pan" | "도장", ..] => false,
            ["편집", _, k, ..] => doc.exists(k) && doc.lock_of(k) != "자유",
            ["편집", ..] | ["배치표", ..] => any_lock,
            _ => false,
        };
        if bad { return Err(format!("잠긴 칸이나 잠금 자체를 되돌리려 합니다 — {}", ASK)); }
    }
    Ok(())
}

// ───────────────────────── 값 ─────────────────────────
fn num(name: &str, v: &Value, a: f64, b: f64) -> Result<(), String> {
    if v.is_null() { return Ok(()); }
    match v.as_f64() { Some(f) if (a..=b).contains(&f) => Ok(()), Some(_) => Err(format!("{}은(는) {}~{} 사이여야 합니다", name, a, b)), None => Err(format!("{}은(는) 숫자여야 합니다", name)) }
}
fn whole(name: &str, v: &Value, a: i64, b: i64) -> Result<(), String> {
    if v.is_null() || v.as_i64().map(|x| (a..=b).contains(&x)).unwrap_or(false) { Ok(()) } else { Err(format!("{}은(는) {}~{} 정수여야 합니다", name, a, b)) }
}
fn plain(name: &str, v: &Value, max: usize) -> Result<(), String> {
    match v { Value::Array(_) | Value::Object(_) => Err(format!("{}은(는) 글이어야 합니다", name)), Value::String(s) if s.chars().count() > max => Err(format!("{}이(가) 너무 깁니다 ({}자까지)", name, max)), _ => Ok(()) }
}
fn flag(name: &str, v: &Value) -> Result<(), String> { if v.is_null() || v.is_boolean() { Ok(()) } else { Err(format!("{}은(는) true 또는 false", name)) } }
/// 색 글: #RRGGBB · $1~$10, 화면이 쓰는 낱말(없음 · 투명 …)은 그대로 둠
fn color(name: &str, v: &Value) -> Result<(), String> {
    match v { Value::Null => Ok(()), Value::String(s) if s.is_empty() || crate::pal::ok(s) || ["없음", "투명", "기본"].contains(&s.as_str()) => Ok(()), _ => Err(format!("{}은(는) #RRGGBB 또는 $1~$10", name)) }
}
/// 꾸밈 값 (칸.꾸밈 · 칸스타일.정의)
fn look(o: &serde_json::Map<String, Value>) -> Result<(), String> {
    for (k, v) in o {
        match k.as_str() {
            "bg" => color("bg(바탕색)", v)?, "fg" => color("fg(글씨색)", v)?, "bc" => color("bc(테두리 색)", v)?,
            "bd" => if !(v.is_null() || v.as_str().map(|s| s.is_empty() || crate::pal::ok(s) || ["기본", "없음", "얇게", "보통", "굵게"].contains(&s)).unwrap_or(false)) { return Err("bd(테두리)는 기본 · 없음 · 얇게 · 보통 · 굵게".into()); },
            "fs" | "pt" => num("글자 크기(fs)", v, 1.0, 200.0)?,
            "ls" => num("ls(자간 %)", v, -50.0, 300.0)?,
            "lh" => num("lh(줄 간격 %)", v, 30.0, 1000.0)?,
            "pd" => num("pd(안쪽 여백 mm)", v, 0.0, 100.0)?,
            "ti" => num("ti(들여쓰기 mm)", v, -100.0, 200.0)?,
            "z" => whole("z(앞뒤 순서)", v, -9999, 9999)?,
            "fw" | "fi" | "fu" => flag(k, v)?,
            "ta" => if !(v.is_null() || matches!(v.as_str(), Some("" | "왼쪽" | "가운데" | "오른쪽" | "양쪽"))) { return Err("ta(정렬)는 왼쪽 · 가운데 · 오른쪽 · 양쪽".into()); },
            "va" => if !(v.is_null() || matches!(v.as_str(), Some("" | "위" | "가운데" | "아래"))) { return Err("va(세로 자리)는 위 · 가운데 · 아래".into()); },
            "ff" | "ts" | "ks" | "gp" | "lb" => plain(k, v, 200)?,
            "cn" => if !(v.is_null() || v.as_str().and_then(crate::comp::split).is_some()) { return Err("cn(등록한 칸 코드)은 0~9 · A~Z 여덟 자리".into()); },
            _ => {}
        }
    }
    Ok(())
}
fn place(v: &Value) -> Result<(), String> {
    let Some(a) = v.as_array() else { return Ok(()) };
    if a.iter().any(|x| x.as_f64().map(|f| !(-200.0..=400.0).contains(&f)).unwrap_or(false)) { return Err("「자리」의 열 · 줄이 판에서 너무 멉니다 (-200~400)".into()); }
    Ok(())
}
const ROWS: usize = 500;
const COLS: usize = 100;
fn table(t: &Value) -> Result<(), String> {
    let Some(rs) = t.as_array() else { return if t.is_null() { Ok(()) } else { Err("「표」는 [[글, …], …] 입니다".into()) } };
    if rs.len() > ROWS || rs.iter().any(|r| r.as_array().map(|a| a.len()).unwrap_or(0) > COLS) { return Err(format!("표는 {}줄 × {}열까지입니다", ROWS, COLS)); }
    if rs.iter().any(|r| !r.is_array()) { return Err("「표」의 줄마다 [글, …] 목록이어야 합니다".into()); }
    Ok(())
}
/// 자료 소스 기준 상대 경로만 — 다른 폴더 · 인터넷 주소는 안 됨
fn file(v: &Value) -> Result<(), String> {
    let Some(f) = v.as_str() else { return Ok(()) };
    let up = f.split(['/', '\\']).any(|p| p == "..");
    if up || f.starts_with(['/', '\\']) || f.contains(':') { return Err(format!("그림 「{}」: 자료소스나 문서 폴더 안의 상대 경로만 됩니다", f)); }
    Ok(())
}
/// 명령 값의 종류와 범위. 없어서 틀린 것은 명령마다 자세히 알려 주므로 여기서는 있는 값만 봄
fn vals(c: &Value) -> Result<(), String> {
    let n = sv(&c["명령"]);
    let v = &c["값"];
    match n.as_str() {
        "칸.자리" | "칸.넣기" => { place(&c["자리"])?; if n == "칸.넣기" { plain("「이름」", &c["이름"], 200)?; } }
        "칸.프리셋" => place(&c["자리"])?,
        "칸.주기" => {
            for x in c["끝"].as_array().into_iter().flatten().chain(c.get("mm")) { for y in x.as_array().into_iter().flatten() { num("주기 자리(mm)", y, -2000.0, 4000.0)?; } }
            num("굵기", &c["굵기"], 0.01, 10.0)?;
        }
        "칸.꾸밈" | "칸스타일.정의" => if let Some(o) = v.as_object() { look(o)?; },
        "칸.글" => plain("「글」", &c["글"], 200_000)?,
        "칸.이름" => plain("「이름」", &c["이름"], 500)?,
        "칸.보기" => { for f in ["ox", "oy"] { num(f, &c[f], -5.0, 6.0)?; } num("z(확대)", &c["z"], 0.05, 50.0)?; }
        "칸.그림" => file(&c["그림"]["파일"])?,
        "칸.자료" => if let Some(d) = c["자료"].as_object() {
            if let Some(t) = d.get("표") { table(t)?; }
            if d.get("칸").filter(|x| !x.is_null()).map(|x| !x.as_array().map(|a| a.len() <= 200 && a.iter().all(|p| p.is_object())).unwrap_or(false)).unwrap_or(false) { return Err("「자료」의 「칸」은 조각 묶음 { } 의 목록(200개까지)입니다".into()); }
            for p in d.get("칸").and_then(|x| x.as_array()).into_iter().flatten() { file(&p["그림"]["파일"])?; }
            if d.get("svg").map(|x| !x.is_string()).unwrap_or(false) { return Err("「svg」는 글이어야 합니다".into()); }
        },
        "표.셀" => plain("「값」", v, 20_000)?,
        "표.붙여넣기" => {
            table(&c["표"])?;
            if let Some(a) = c["자리"].as_array() { let g = |i: usize| a.get(i).and_then(|x| x.as_u64()).unwrap_or(0); if g(0) >= ROWS as u64 || g(1) >= COLS as u64 { return Err(format!("표는 {}줄 × {}열까지입니다", ROWS, COLS)); } }
            for m in c["합침"].as_array().into_iter().flatten().flat_map(|m| m.as_array().into_iter().flatten()) { whole("「합침」", m, 0, ROWS as i64)?; }
        }
        "표.셀꾸밈" => {
            // 범위를 펼치기 전에 끝 번호부터 — 큰 수 하나로 메모리를 다 쓰지 않게
            for t in c["범위"].as_str().unwrap_or("").split('-') { for (i, x) in t.split(',').enumerate() { if x.trim().parse::<f64>().map(|f| f >= if i == 0 { ROWS as f64 } else { COLS as f64 }).unwrap_or(false) { return Err(format!("표는 {}줄 × {}열까지입니다", ROWS, COLS)); } } }
        }
        "쪽.머리" => if let Some(o) = v.as_object() { if let Some(x) = o.get("높이") { num("머리 높이(mm)", x, 0.0, 200.0)?; } for f in ["글", "부"] { if let Some(x) = o.get(f) { plain(f, x, 2000)?; } } for f in ["바탕", "글색"] { if let Some(x) = o.get(f) { color(f, x)?; } } },
        "판.설정" => for (k, x) in v.as_object().into_iter().flatten() {
            match k.as_str() {
                "w" | "h" => num(&format!("판 {}(mm)", k), x, 50.0, 2000.0)?,
                "cols" | "rows" => whole(&format!("판 {}", k), x, 1, 200)?,
                "gut" | "rgut" | "ml" | "mr" | "mt" | "mb" | "hdrTop" | "머리높이" | "머리간격" => num(k, x, 0.0, 100.0)?,
                "footY" => num(k, x, 0.0, 2000.0)?,
                "색" => if !(x.is_null() || x.is_object()) { return Err("판 「색」은 { } 묶음입니다".into()); },
                _ => {}
            }
        },
        "글자스타일.정의" => { num("pt", &v["pt"], 1.0, 200.0)?; num("줄간격", &v["줄간격"], 0.1, 1000.0)?; color("색", &v["색"])?; plain("글꼴", &v["글꼴"], 200)?; }
        "인적사항.값" => plain("「값」", v, 20_000)?,
        "인적사항.항목" if sv(&c["할일"]) == "추가" => { let k = sv(&c["키"]); if k.is_empty() || k.contains(char::is_whitespace) || k.chars().count() > 20 { return Err("키는 띄어쓰기 없이 20자까지 (예: 블로그)".into()); } }
        "도장.찍기" | "도장.옮기기" => { for x in c["자리"].as_array().into_iter().flatten() { num("도장 자리", x, -2000.0, 4000.0)?; } plain("「메모」", &c["메모"], 20_000)?; }
        "도장.메모" => plain("「메모」", &c["메모"], 20_000)?,
        "도장.답" => plain("「답」", &c["답"], 20_000)?,
        _ => {}
    }
    Ok(())
}
/// 명령을 적용하기 전 검사 모두
pub fn check(doc: &PasDoc, c: &Value, who: &str) -> Result<(), String> { gate(doc, c, who)?; vals(c) }
/// 적용한 뒤: null로 지운 값 치우기 · 판에 칸이 남는지
pub fn after(doc: &mut PasDoc, c: &Value) -> Result<(), String> {
    let tidy = |v: &mut Value| if let Some(o) = v.as_object_mut() { o.retain(|k, x| !(x.is_null() && c["값"].get(k).map(|y| y.is_null()).unwrap_or(false))); };
    match sv(&c["명령"]).as_str() {
        "프로젝트.정보" => tidy(&mut doc.v["통합정보"]["프로젝트정보"][&sv(&c["번호"])]),
        "글자스타일.정의" => { let n = sv(&c["이름"]); for s in doc.v["통합정보"]["글자스타일"].as_array_mut().into_iter().flatten() { if sv(&s["이름"]) == n { tidy(s); } } }
        "판.설정" => { let g = doc.grid(); if g.cw < 0.5 || g.rh < 0.5 { return Err("그 설정이면 칸이 들어갈 자리가 남지 않습니다 (여백 · 간격 · 줄 수를 줄이세요)".into()); } }
        _ => {}
    }
    Ok(())
}
pub fn locked_note() -> &'static str { ASK }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::{apply, apply_all};
    fn doc() -> PasDoc {
        let b = |t: &str, r: i64| json!({"k": "txt", "label": t, "text": t, "c": 0, "n": 4, "r": r, "m": 2, "이름표": t});
        let mut t = b("표", 4); t["자료"] = json!({"종류": "표", "표": [["a", "b"], ["c", "d"]]});
        crate::doc::load_value(json!({"쪽": [{"이름": "표지", "구역": "C", "묶음": "공통", "블록": [b("가", 0)]}, {"이름": "구조", "구역": "P01", "묶음": "프로젝트1", "블록": [b("나", 0), b("다", 2), t]}],
            "묶음": [{"이름": "공통"}, {"이름": "프로젝트1"}]}), "t").unwrap().doc
    }
    fn lock(d: &mut PasDoc, t: &str, l: &str) { apply(d, &json!({"명령": "잠금", "대상": t, "단계": l}), "화면", "t").unwrap(); }
    /// 잠긴 칸을 돌아서 바꾸는 길은 모두 막히고, 거절 글이 푸는 법을 알려 주지 않음
    #[test]
    fn no_way_round_a_lock() {
        let mut d = doc();
        apply(&mut d, &json!({"명령": "칸스타일.정의", "이름": "띠", "값": {"bg": "#112233"}}), "화면", "t").unwrap();
        apply(&mut d, &json!({"명령": "칸.스타일", "칸": "1_1", "이름": "띠"}), "화면", "t").unwrap();
        lock(&mut d, "p1", "잠김");
        let before = d.v.clone();
        for c in [
            json!([{"명령": "잠금", "대상": "p1", "단계": "자유"}, {"명령": "칸.글", "칸": "1_0", "글": "몰래"}]),
            json!([{"명령": "잠금", "대상": "0_0", "단계": "글만"}, {"명령": "칸.글", "칸": "1_0", "글": "몰래"}]),
            json!({"명령": "되돌리기", "곳": [{"길": ["편집", "txt", "1_0"], "값": "몰래"}]}),
            json!({"명령": "되돌리기", "곳": [{"길": ["편집"], "없음": true}]}),
            json!({"명령": "되돌리기", "곳": [{"길": ["편집", "lock"], "값": {}}]}),
            json!({"명령": "쪽.머리", "쪽": "1", "값": {"글": "몰래"}}),
            json!({"명령": "칸.넣기", "쪽": "1", "종류": "txt", "자리": [0, 1, 0, 1]}),
            json!({"명령": "칸.넣기", "쪽": 1.0, "종류": "txt", "자리": [0, 1, 0, 1]}),
            json!({"명령": "칸.프리셋", "쪽": 1, "자리": [0, 4, 0, 4], "정의": {}}),
            json!({"명령": "묶음.삭제", "묶음": "프로젝트1"}),
            json!({"명령": "칸스타일.정의", "이름": "띠", "값": {"bg": "#FF0000"}}),
            json!({"명령": "판.설정", "값": {"gut": 9}}),
        ] {
            for who in ["Claude", "CLI", "AI"] {
                let e = apply_all(&mut d, &c, who, "t").unwrap_err();
                assert!(!e.contains("\"명령\"") && !e.contains("자유"), "{}", e);
                assert_eq!(d.v, before, "{}", c);
            }
        }
        assert_eq!((outside("화면"), outside("CLI"), outside(""), outside("Claude")), ("AI".into(), "AI".into(), "AI".into(), "Claude".into()));
        // 잠기지 않은 칸의 명령줄 되돌리기는 됨
        let r = apply(&mut d, &json!({"명령": "칸.글", "칸": "0_0", "글": "새"}), "CLI", "t").unwrap();
        apply(&mut d, &r.inverse, "CLI", "t").unwrap();
        assert_eq!(d.text("0_0"), "가");
        assert!(apply(&mut d, &r.inverse, "Claude", "t").is_err());
    }
    #[test]
    fn big_and_wrong_values_are_refused() {
        let mut d = doc();
        let before = d.v.clone();
        for c in [
            json!({"명령": "판.설정", "값": {"rows": 100000000}}), json!({"명령": "판.설정", "값": {"cols": 0}}), json!({"명령": "판.설정", "값": {"w": -5}}), json!({"명령": "판.설정", "값": {"ml": "14"}}),
            json!({"명령": "판.설정", "값": {"w": 60, "ml": 40, "mr": 40}}),
            json!({"명령": "표.셀꾸밈", "칸": "1_2", "범위": "0,0-40000,40000", "값": {"b": true}}), json!({"명령": "표.붙여넣기", "칸": "1_2", "표": [["a"]], "자리": [200000000, 0]}),
            json!({"명령": "칸.자료", "칸": "1_2", "자료": {"표": "글"}}), json!({"명령": "칸.자리", "칸": "0_0", "자리": [0, 100000, 0, 1]}),
            json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"bg": "빨강"}}), json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"fs": "12"}}), json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"lh": 100000}}), json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"ta": "center"}}),
            json!({"명령": "칸.그림", "칸": "0_0", "그림": {"파일": "../../비밀.png"}}), json!({"명령": "칸.그림", "칸": "0_0", "그림": {"파일": "C:/x.png"}}), json!({"명령": "칸.그림", "칸": "0_0", "그림": {"파일": "https://x/y.png"}}),
        ] { assert!(apply(&mut d, &c, "Claude", "t").is_err(), "{}", c); assert_eq!(d.v, before, "{}", c); }
        for c in [json!({"명령": "칸.꾸밈", "칸": "0_0", "값": {"bd": "#D3DBDD", "pt": 9, "bg": "$3", "lh": 140, "z": 3}}), json!({"명령": "프로젝트.정보", "번호": 1, "값": {"설명": "x"}}), json!({"명령": "판.설정", "값": {"gut": 5, "rows": 14}})] { apply(&mut d, &c, "Claude", "t").unwrap(); }
        assert_eq!(d.sty("0_0")["fs"], 9);
        assert!(d.info()["프로젝트정보"]["01"]["설명"] == "x" && d.info()["프로젝트정보"].get("1").is_none());
    }
    /// 화면에서 건 잠금이 저장본을 다시 읽어도 남음 (17-02)
    /// 도형 · 표만 든 자료: 「칸」이 없거나 비어(null) 있어도 됨 (v2.6.26 — 화면이 null을 만들어 제안이 모두 떨어졌음)
    #[test]
    fn shape_without_pieces_is_fine() {
        for d in [json!({"종류": "도형", "vb": [0, 0, 9, 9], "svg": "<g/>"}), json!({"종류": "도형", "vb": [0, 0, 9, 9], "svg": "<g/>", "칸": null}), json!({"종류": "복합", "칸": []})] { vals(&json!({"명령": "칸.자료", "칸": "1_1", "자료": d})).unwrap(); }
        assert!(vals(&json!({"명령": "칸.자료", "칸": "1_1", "자료": {"종류": "복합", "칸": "x"}})).is_err());
    }
    #[test]
    fn lock_survives_reload() {
        let mut p = doc().plan().clone();
        p["쪽"][1]["블록"][0]["잠금"] = json!("잠김"); p["쪽"][0]["잠금"] = json!("꾸밈만");
        let v = json!({"PAS문서": 1, "바탕": {"지문": "처음 시안", "이름": "x"}, "배치표": p, "편집": {"lock": {"1_1": "잠김"}}, "통합정보": {}});
        let mut d = crate::doc::load_value(v, "t").unwrap().doc;
        assert_eq!((d.lock_of("1_0"), d.lock_of("0_0"), d.lock_of("1_1")), ("잠김".into(), "꾸밈만".into(), "자유".into()));
        assert!(apply(&mut d, &json!({"명령": "칸.글", "칸": "1_0", "글": "x"}), "Claude", "t").is_err());
    }
}
