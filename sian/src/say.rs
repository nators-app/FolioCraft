//! 명령을 작가님이 읽는 말로 (v2.6.22) — 「AI 제안」 창 · 지난 도장 기록. 안쪽 번호 · 프로그램 원문은 보이지 않게, 페이지는 1부터
use super::*;

/// 명령 하나가 다루는 쪽 (0부터)
pub fn page_of(c: &Value) -> Option<usize> {
    if sv(&c["명령"]) == pas_core::pgcmd::NAME { return None; }
    if let Some(p) = pas_core::find::page_num(&c["쪽"]) { return Some(p); }
    let k = sv(&c["칸"]);
    if k.is_empty() { return None; }
    with(|a| a.page_of(&key(a, &k))).filter(|p| *p != usize::MAX)
}
fn key(a: &App, k: &str) -> String { if a.s.geo.contains_key(k) { k.to_string() } else { a.s.tag.iter().find(|(kk, t)| *t == k && a.live(kk)).map(|x| x.0.clone()).unwrap_or(k.to_string()) } }
pub fn page_head(p: usize) -> String { with(|a| format!("{:02} 페이지 · {}", p + 1, sv(&a.plan["쪽"][p]["이름"]))).unwrap_or_default() }
fn short(s: &str) -> String { let s = s.split_whitespace().collect::<Vec<_>>().join(" "); let t: String = s.chars().take(40).collect(); if s.chars().count() > 40 { format!("{}…", t) } else { t } }
/// 칸을 부르는 말: 보이는 이름, 없으면 「이름 없는 글 칸」 + 글 앞부분
fn kan(c: &Value) -> String {
    let x = sv(&c["칸"]);
    if x.is_empty() { return String::new(); }
    with(|a| {
        let k = key(a, &x);
        if !a.s.geo.contains_key(&k) { return if is_orig(&x) || x.starts_with('n') { "없어진 칸".to_string() } else { format!("「{}」 칸", x) }; } // 이 제안이 새로 만드는 칸의 이름표
        let l = a.s.lab.get(&k).cloned().unwrap_or_else(|| if is_orig(&k) { sv(&a.ob(&k)["label"]) } else { a.s.add.get(&k).map(|x| x.label.clone()).unwrap_or_default() });
        if !l.trim().is_empty() { return format!("「{}」", short(&l)); }
        let kind = if is_orig(&k) { sv(&a.ob(&k)["k"]) } else { a.s.add.get(&k).map(|x| x.kind.clone()).unwrap_or_default() };
        let t = kan::text_of(a, &k);
        format!("이름 없는 {} 칸{}", kn(&kind), if t.trim().is_empty() { String::new() } else { format!(" (「{}」)", t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(16).collect::<String>()) })
    }).unwrap_or_default()
}
fn pas_shape(d: &Value) -> bool { v2614::is_shape(d) && d["svg"].is_string() }
/// 그 칸에 지금 보이는 자료
fn now<'a>(a: &'a App, c: &Value) -> Option<(String, &'a Value)> {
    let k = key(a, &sv(&c["칸"]));
    if !a.s.geo.contains_key(&k) { return None; }
    let d = a.s.dat.get(&k).filter(|d| d.is_object()).or_else(|| if is_orig(&k) { Some(&a.ob(&k)["자료"]) } else { None })?;
    Some((k, d)).filter(|x| pas_shape(x.1) && x.1["svg"] != "")
}
fn had(c: &Value) -> bool { with(|a| now(a, c).is_some()).unwrap_or(false) }
/// AI가 통째로 다시 낸 도형이 지금 것과 많이 다르면 그 사실. 막지는 않음 (제안 창이 다시 그려질 때마다 견주지 않게 기억)
pub fn far(c: &Value) -> Option<String> {
    thread_local! { static OLD: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new()); }
    if sv(&c["명령"]) != "칸.자료" || !pas_shape(&c["자료"]) { return None; }
    let t = with(|a| {
        let (k, d) = now(a, c)?;
        let (x, y) = (pool::svg(d), pool::svg(&c["자료"]));
        if x.is_empty() { return None; } // 알맹이를 아직 못 받음
        let id = format!("{}|{}|{}|{}|{}", k, pas_core::find::hash(&x), pas_core::find::hash(&y), d["vb"], c["자료"]["vb"]);
        if let Some(t) = OLD.with(|o| o.borrow().get(&id).cloned()) { return t; }
        let t = pas_core::pic::far(d, &x, &c["자료"], &y);
        OLD.with(|o| { let mut o = o.borrow_mut(); if o.len() > 200 { o.clear(); } o.insert(id, t.clone()); });
        t
    }).flatten()?;
    Some(format!("{}의 새 그림이 원래와 많이 다릅니다: {}", kan(c), t))
}
fn onoff(v: &Value) -> &'static str { if v.as_bool() == Some(false) || v.is_null() { "끔" } else { "켬" } }
fn col(v: &Value) -> String { let s = sv(v); match s.strip_prefix('$') { Some(n) => format!("색 묶음 {}번", n), None => s } }
/// 꾸밈 값 하나
fn look_one(k: &str, v: &Value) -> String {
    let (name, val) = match k {
        "bg" => ("바탕", col(v)), "fg" => ("글씨 색", col(v)), "bc" => ("테두리 색", col(v)), "bd" => ("테두리", col(v)),
        "fs" | "pt" => ("글자 크기", format!("{}pt", v)), "z" => ("앞뒤 순서", sv(v)),
        "lb" => ("이름표", match v.as_str() { Some("숨김") => "숨김".into(), Some("자리만") => "숨기고 자리는 둠".into(), _ => "보임".into() }),
        "ts" => ("글자 스타일", sv(v)), "ks" => ("칸 스타일", sv(v)), "ff" => ("글꼴", sv(v)),
        "fw" => ("굵게", onoff(v).into()), "fi" => ("기울임", onoff(v).into()), "fu" => ("밑줄", onoff(v).into()),
        "ls" => ("자간", format!("{}%", v)), "lh" => ("줄 간격", format!("{}%", v)), "ta" | "al" => ("가로 정렬", sv(v)), "va" => ("세로 자리", sv(v)),
        "pd" => ("안쪽 여백", format!("{}mm", v)), "pdl" => ("안쪽 여백", "바꿈".into()), "ti" => ("들여쓰기", format!("{}mm", v)), "b" => ("굵게", onoff(v).into()),
        "보임" => ("보이기", onoff(v).into()), "이름" => ("이름", if v.is_boolean() { onoff(v).into() } else { sv(v) }),
        _ => return if k == "sub" { "부제 띠".into() } else if k == "gp" { "그룹".into() } else if k == "cn" { "등록한 칸 이음".into() } else if k.starts_with('c') { "그림 설명 띠".into() } else if k.starts_with("mk") || k.starts_with("lf") { "제목 꾸밈".into() } else { String::new() },
    };
    if v.is_null() { format!("{} 처음대로", name) } else { format!("{} {}", name, short(&val)) }
}
fn look(v: &Value) -> String {
    let mut l: Vec<String> = vec![];
    let mut more = 0;
    for (k, x) in v.as_object().into_iter().flatten() { let s = look_one(k, x); if s.is_empty() { more += 1; } else if !l.contains(&s) { l.push(s); } }
    if l.len() > 5 { more += l.len() - 5; l.truncate(5); }
    match (l.is_empty(), more) { (true, _) => "꾸밈 바꿈".into(), (_, 0) => l.join(" · "), (_, n) => format!("{} · 그 밖 {}가지", l.join(" · "), n) }
}
fn nn(v: &Value) -> String { v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).map(|x| (x + 1).to_string()).unwrap_or("?".into()) }
/// 한 명령을 한 줄로
pub fn line(c: &Value) -> String {
    let n = sv(&c["명령"]);
    let k = kan(c);
    let pg = pas_core::find::page_num(&c["쪽"]).map(|p| format!("{}페이지", p + 1)).unwrap_or("페이지".into());
    let stamp = || { let no = sv(&c["번호"]); if no == "모두" { "도장 모두".to_string() } else { format!("{}번 도장", no.trim_start_matches('#')) } };
    let val = &c["값"];
    match n.as_str() {
        "칸.자리" if c.get("mm").map(|m| m.is_null()).unwrap_or(false) => format!("{} 격자에 맞추기", k),
        "칸.자리" => format!("{} 자리 · 크기 바꿈", k),
        "칸.넣기" => { let l = sv(&c["이름"]); format!("{}에 새 {} 칸{}", pg, kn(&sv(&c["종류"])), if l.is_empty() { String::new() } else { format!(" 「{}」", short(&l)) }) }
        "칸.빼기" => format!("{} 빼기", k),
        "칸.되살리기" => format!("{} 되살리기", k),
        "칸.이름" if c["이름"].is_null() => format!("{} 이름 {}", k, match &c["보이기"] { Value::Bool(true) => "보이기", _ => "숨기기" }),
        "칸.이름" => format!("{} 이름 → 「{}」", k, short(&sv(&c["이름"]))),
        "칸.이름표" => format!("{} 이름표 → 「{}」", k, short(&sv(&c["이름표"]))),
        "칸.꾸밈" => format!("{} {}", k, look(val)),
        "칸.스타일" if c["이름"].is_null() => format!("{} 칸 스타일 떼기", k),
        "칸.스타일" => format!("{} 칸 스타일 → 「{}」", k, sv(&c["이름"])),
        "칸.글" if sv(&c["글"]).trim().is_empty() => format!("{} 글 비우기", k),
        "칸.글" => format!("{} 글 → 「{}」", k, short(&sv(&c["글"]))),
        "칸.서식글" => format!("{} 글 → 「{}」", k, short(&c["조각"].as_array().map(|a| a.iter().map(|p| sv(&p["t"])).collect::<String>()).unwrap_or_default())),
        "칸.그림" => match &c["그림"] {
            Value::Null => format!("{} 그림 빼기", k),
            g @ Value::Object(_) => format!("{} 새 그림으로 바꿈: {}", k, short(sv(&g["파일"]).rsplit(['/', '\\']).next().unwrap_or(""))),
            _ => format!("{} 그림 바꿈", k),
        },
        "칸.보기" => format!("{} 그림에서 보이는 범위 바꿈", k),
        "칸.자료" if c["자료"].is_null() => format!("{} 표 · 자료 비우기", k),
        "칸.자료" if pas_shape(&c["자료"]) && had(c) => format!("{} 도형 바꾸기", k),
        "칸.자료" => format!("{} {} 새로 넣기", k, if c["자료"]["표"].is_array() { "표" } else if c["자료"]["svg"].is_string() { "도형" } else { "안 내용" }),
        "칸.나눔" => format!("{} 안 줄 · 열 크기", k),
        "칸.조각" => format!("{} 안 {} — {}", k, match &c["조각"] { Value::Number(x) => format!("{}번째 조각", x.as_u64().unwrap_or(0) + 1), Value::String(s) if s != "모두" => format!("「{}」 조각", s), Value::Array(a) => format!("조각 {}개", a.len()), _ => "조각 모두".into() }, look(val)),
        "칸.프리셋" => {
            let name = if c["정의"].is_object() { sv(&c["정의"]["이름"]) } else { c["id"].as_str().and_then(preset::find).map(|p| sv(&p["이름"])).unwrap_or_default() };
            let what = if name.is_empty() { "나눔 값 바꿈".to_string() } else { format!("「{}」 틀로 나눔", name) };
            if k.is_empty() { format!("{}에 새 칸 · {}", pg, what) } else { format!("{} 안을 {}", k, what) }
        }
        "칸.주기" if k.is_empty() => format!("{}에 새 주기 「{}」", pg, short(&sv(&c["글"]))),
        "칸.주기" => format!("{} 주기 고침", k),
        "도형.글" => format!("{} 도형 안 글 「{}」 → 「{}」", k, short(&sv(&c["찾기"])), short(&sv(&c["글"]))),
        "표.셀" => format!("{} 표 {}째 줄 {}째 칸 → 「{}」", k, nn(&c["줄"]), nn(&c["열"]), short(&sv(val))),
        "표.줄넣기" => format!("{} 표에 줄 넣기 ({}째)", k, nn(&c["자리"])),
        "표.줄빼기" => format!("{} 표에서 {}째 줄 빼기", k, nn(&c["자리"])),
        "표.열넣기" => format!("{} 표에 열 넣기 ({}째)", k, nn(&c["자리"])),
        "표.열빼기" => format!("{} 표에서 {}째 열 빼기", k, nn(&c["자리"])),
        "표.셀꾸밈" => format!("{} 표 칸 꾸밈 — {}", k, if val.is_null() { "지움".into() } else { look(val) }),
        "표.붙여넣기" => format!("{} 표 붙여 넣기 ({}줄)", k, c["표"].as_array().map(|a| a.len()).unwrap_or(0)),
        "표.다듬기" | "표.색맞추기" => format!("{} 표 색을 색 묶음에 맞추기", k),
        "쪽.머리" => { let t = sv(&val["글"]); if t.is_empty() { format!("{} 머리 바꿈", pg) } else { format!("{} 머리 → 「{}」", pg, short(&t)) } }
        "판.설정" => {
            let l: Vec<&str> = val.as_object().into_iter().flatten().map(|(k, _)| match k.as_str() { "gut" => "가로 간격", "rgut" => "세로 간격", "ml" => "왼쪽 여백", "mr" => "오른쪽 여백", "mb" => "아래 여백", "mt" | "hdrTop" => "위 여백", "w" | "h" => "페이지 크기", "cols" => "열 수", "rows" => "줄 수", "색" => "색", "쪽번호" => "페이지 번호", _ => "머리" }).collect();
            let mut u: Vec<&str> = vec![]; for x in l { if !u.contains(&x) { u.push(x); } }
            format!("모든 페이지 설정 — {}", u.join(" · "))
        }
        pas_core::pgcmd::NAME => { let m = sv(&c["말"]); if m.is_empty() { format!("{}페이지 {}", nn(&c["쪽"]), sv(&c["할일"])) } else { m } }
        "묶음.빼기" => format!("묶음 「{}」 빼기", sv(&c["묶음"])),
        "묶음.되살리기" => format!("묶음 「{}」 되살리기", sv(&c["묶음"])),
        "묶음.삭제" => format!("묶음 「{}」 삭제", sv(&c["묶음"])),
        "묶음.순서" => format!("묶음 순서 → {}", c["순서"].as_array().map(|a| a.iter().map(sv).collect::<Vec<_>>().join(" · ")).unwrap_or_default()),
        "목차.맞추기" => "목차 번호를 지금 페이지 번호로 맞추기".into(),
        "칸.글자스타일" if sv(&c["이름"]).is_empty() => format!("{} 글자 스타일 떼기", k),
        "칸.글자스타일" => format!("{} 글자 스타일 → 「{}」{}", k, sv(&c["이름"]), if c["모두"] == true { " (따로 꾸민 글까지)" } else { "" }),
        "인적사항.값" => format!("인적사항 「{}」 → 「{}」", sv(&c["키"]), short(&sv(val))),
        "인적사항.항목" => format!("인적사항 항목 {} {}", sv(&c["할일"]), sv(&c["키"])),
        "프로젝트.정보" => format!("프로젝트 {} 정보 — {}", sv(&c["번호"]), val.as_object().into_iter().flatten().map(|(k, v)| format!("{} 「{}」", k, short(&sv(v)))).collect::<Vec<_>>().join(" · ")),
        "글꼴.자주" => "자주 쓰는 글꼴 바꿈".into(),
        "글자스타일.정의" => format!("글자 스타일 「{}」 정함", sv(&c["이름"])),
        "글자스타일.지움" => format!("글자 스타일 「{}」 지움", sv(&c["이름"])),
        "칸스타일.정의" => format!("칸 스타일 「{}」 — {}", sv(&c["이름"]), look(val)),
        "칸스타일.지움" => format!("칸 스타일 「{}」 지움", sv(&c["이름"])),
        "색.프리셋" => format!("색 묶음 {}", { let l = sv(&c["이름"]); if l.is_empty() { "고침".into() } else { format!("「{}」 정함", l) } }),
        "색.프리셋고르기" => format!("「{}」에 쓸 색 묶음 → {}번", sv(&c["묶음"]), sv(&c["프리셋"])),
        "도장.지움" => format!("{} 지우기 (부탁을 마침)", stamp()),
        "도장.답" => format!("{}에 답: 「{}」", stamp(), short(&sv(&c["답"]))),
        "도장.찍기" => format!("새 도장 「{}」", short(&sv(&c["메모"]))),
        "도장.옮기기" | "도장.그림" | "도장.메모" => format!("{} 고침", stamp()),
        "잠금" => format!("잠금 바꿈 (작가님만 할 수 있어 받을 수 없음)"),
        "되돌리기" => "예전 값 그대로 넣기 (받을 수 없음)".into(),
        _ => "그 밖의 바꿈 1개".into(),
    }
}
/// 만든 때 「20261225-035817」 → 「12월 25일 03:58」
pub fn when(s: &str) -> String {
    let d: Vec<char> = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() < 12 { return s.to_string(); }
    let g = |a: usize| d[a..a + 2].iter().collect::<String>();
    format!("{}월 {}일 {}:{}", g(4).trim_start_matches('0'), g(6).trim_start_matches('0'), g(8), g(10))
}
