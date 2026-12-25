//! 「쪽.차례」 명령 (v2.6.21) — 페이지 옮기기 · 새 페이지 · 복제 · 빼기를 명령줄 · MCP · AI 제안으로도.
//! 무엇을 어디로 보낼지는 `steps` 하나가 정하고, 배치표는 화면과 같이 `pages::arrange` 하나로 고친다.
//!   파일에 바로(명령줄 · MCP): `run` — 편집에 적힌 칸 이름(「쪽_칸」)도 새 페이지 번호로 옮김
//!   화면(제안 받기): `steps` 의 목록을 그대로 「저장하고 새 문서로 다시 열기」 길로 (sian pg.rs)
//! 페이지 번호가 모두 달라지는 일이라 다른 명령과 한 묶음에 섞지 않는다(`only`).
use crate::doc::{PasDoc, ED_MAPS};
use crate::find::page_num;
use crate::util::*;
use serde_json::{json, Map, Value};

pub const NAME: &str = "쪽.차례";
const DO: &str = "「할일」은 옮기기 · 새 페이지 · 복제 · 빼기 가운데 하나입니다";

/// 페이지 차례 명령만 모인 묶음인가. 다른 명령과 섞였으면 까닭
pub fn only(cmds: &[Value]) -> Result<bool, String> {
    let n = cmds.iter().filter(|c| sv(&c["명령"]) == NAME).count();
    if n > 0 && n < cmds.len() { return Err(format!("「{}」는 페이지 번호가 모두 달라지는 일이라 다른 명령과 함께 보낼 수 없습니다 — 따로 보내고, 바뀐 문서를 다시 읽은 뒤 나머지를 보내세요", NAME)); }
    Ok(n > 0)
}

/// 지금 페이지 하나: 이름 · 묶음 · 페이지 잠금 · 안에 든 잠긴 칸
#[derive(Clone, Default)]
pub struct Pg { pub name: String, pub grp: String, pub lock: bool, pub kan: Option<String> }
/// 문서 배치표의 p번째 페이지
pub fn page(doc: &PasDoc, p: usize) -> Pg {
    let pg = &doc.plan()["쪽"][p];
    let free = |l: &str| l.is_empty() || l == "자유";
    Pg {
        name: sv(&pg["이름"]), grp: sv(&pg["묶음"]),
        lock: !free(&sv(&doc.ed()["lock"][format!("p{}", p)])),
        kan: doc.page_keys(p).into_iter().find(|k| !free(&sv(&doc.ed()["lock"][k]))).map(|k| doc.label(&k)),
    }
}

/// arrange에 줄 목록 · 끝난 뒤 볼 페이지(0부터) · 사람이 읽는 말
pub struct Plan { pub list: Vec<Value>, pub go: usize, pub said: Vec<String> }
#[derive(Clone)]
struct It { src: usize, blank: bool, pg: Pg }

fn short(s: &str) -> &str { s.split(" · ").next().unwrap_or(s).trim() }
/// 이웃한 같은 묶음을 하나로 줄인 묶음 차례
fn runs(v: &[It]) -> Vec<&str> { let mut o: Vec<&str> = v.iter().map(|x| x.pg.grp.as_str()).collect(); o.dedup(); o }
/// 묶음이 갈라지거나 묶음 차례가 바뀌지 않았나 (after가 before에서 몇 개 빠진 것이면 됨)
fn kept(before: &[&str], after: &[&str]) -> bool { let mut b = before.iter(); after.iter().all(|x| b.any(|y| y == x)) }

/// 명령들을 차례로 풀어 목록 하나로 (뒤 명령의 번호는 앞 명령까지 된 뒤의 차례)
pub fn steps(pages: &[Pg], cmds: &[Value]) -> Result<Plan, String> {
    let mut v: Vec<It> = pages.iter().enumerate().map(|(i, p)| It { src: i, blank: false, pg: p.clone() }).collect();
    let (mut go, mut said) = (0, vec![]);
    for (i, c) in cmds.iter().enumerate() {
        let (g, m) = step(&mut v, c).map_err(|e| if cmds.len() > 1 { format!("{}번째: {}", i + 1, e) } else { e })?;
        go = g;
        said.push(m);
    }
    let list = v.iter().map(|x| {
        let mut o = json!({ if x.blank { "빈" } else { "쪽" }: x.src });
        let was = pages.get(x.src);
        if x.blank || was.map(|p| p.name != x.pg.name).unwrap_or(true) { o["이름"] = json!(x.pg.name); }
        if was.map(|p| p.grp != x.pg.grp).unwrap_or(true) { o["묶음"] = json!(x.pg.grp); }
        o
    }).collect();
    Ok(Plan { list, go: go.min(v.len().saturating_sub(1)), said })
}
fn step(v: &mut Vec<It>, c: &Value) -> Result<(usize, String), String> {
    let act = sv(&c["할일"]);
    if !["옮기기", "새 페이지", "복제", "빼기"].contains(&act.as_str()) { return Err(DO.into()); }
    let i = page_num(&c["쪽"]).ok_or("「쪽」(0부터 세는 페이지 번호)이 필요합니다")?;
    let it = v.get(i).cloned().ok_or(format!("{}번째 페이지가 없습니다 (지금 {}장)", i + 1, v.len()))?;
    let what = format!("{}페이지 「{}」", i + 1, it.pg.name);
    if act != "새 페이지" && it.pg.lock { return Err(format!("{}은(는) 잠긴 페이지라 {} 수 없습니다 — {}", what, match act.as_str() { "옮기기" => "옮길", "복제" => "복제할", _ => "뺄" }, crate::rules::locked_note())); }
    if act == "빼기" {
        if v.len() < 2 { return Err("페이지는 한 장 이상 있어야 해서 마지막 한 장은 뺄 수 없습니다".into()); }
        if let Some(k) = &it.pg.kan { return Err(format!("{}에 잠긴 칸 「{}」이(가) 있어 뺄 수 없습니다 — {}", what, k, crate::rules::locked_note())); }
        v.remove(i);
        return Ok((i.min(v.len() - 1), format!("{} 빼기", what)));
    }
    let old = v.clone();
    let mut new = it.clone();
    // 묶음: 전체 이름이나 「·」 앞 이름
    let grp = match &c["묶음"] {
        Value::Null => None,
        Value::String(g) => {
            let mut l: Vec<&str> = old.iter().map(|x| x.pg.grp.as_str()).filter(|x| *x == g).collect();
            if l.is_empty() { l = old.iter().map(|x| x.pg.grp.as_str()).filter(|x| !x.is_empty() && short(x) == short(g)).collect(); }
            l.dedup();
            match l.as_slice() { [g] => Some(g.to_string()), _ => return Err(format!("묶음 「{}」에 든 페이지가 없습니다 (있는 묶음: {})", g, { let mut r = runs(&old); r.retain(|x| !x.is_empty()); r.join(", ") })) }
        }
        _ => return Err("「묶음」은 묶음 이름이어야 합니다".into()),
    };
    if let Some(g) = &grp { new.pg.grp = g.clone(); }
    match &c["이름"] {
        Value::Null => if act == "새 페이지" { new.pg.name = "새 페이지".into(); },
        Value::String(n) if !n.trim().is_empty() && n.chars().count() <= 200 => new.pg.name = n.trim().into(),
        _ => return Err("「이름」은 200자까지의 글이어야 합니다".into()),
    }
    if act == "옮기기" { v.remove(i); }
    let last = v.iter().rposition(|x| x.pg.grp == new.pg.grp).map(|x| x + 1);
    let to = match &c["자리"] {
        Value::Null if act == "옮기기" && grp.is_none() => return Err("「자리」(옮긴 뒤 몇 번째, 0부터)나 「묶음」이 필요합니다".into()),
        Value::Null if act == "옮기기" => last.unwrap_or(i),
        Value::Null if new.pg.grp != it.pg.grp => last.unwrap_or(v.len()),
        Value::Null => i + 1,
        x => page_num(x).filter(|x| *x <= v.len()).ok_or(format!("「자리」는 0~{} 사이의 수입니다", v.len()))?,
    };
    if act == "새 페이지" { new.blank = true; new.pg.lock = false; new.pg.kan = None; }
    let name = new.pg.name.clone();
    let g = new.pg.grp.clone();
    v.insert(to, new);
    if !kept(&runs(&old), &runs(v)) { return Err(format!("{}페이지 자리는 「{}」 묶음 밖입니다 — 다른 묶음으로 옮기려면 「묶음」을 함께 주세요 (묶음끼리의 차례는 「묶음.순서」)", to + 1, short(&g))); }
    let into = if g != it.pg.grp { format!(" (「{}」 묶음으로)", short(&g)) } else { String::new() };
    Ok((to, match act.as_str() {
        "옮기기" => format!("{} → {}페이지로 옮기기{}", what, to + 1, into),
        "복제" => format!("{} 복제 → {}페이지{}", what, to + 1, into),
        _ => format!("새 페이지 「{}」 → {}페이지{} ({}의 모양)", name, to + 1, into, what),
    }))
}

/// 문서에 적용 (cmd::run이 부름)
pub fn run(doc: &mut PasDoc, c: &Value) -> Result<(Value, String), String> {
    let pages: Vec<Pg> = (0..doc.page_count()).map(|p| page(doc, p)).collect();
    let mut o = steps(&pages, std::slice::from_ref(c))?;
    let (before, n) = (doc.plan().clone(), pages.len());
    let from = crate::bake::bake(doc, &|_| None).0;
    crate::pages::arrange(&mut doc.v["배치표"], &o.list)?;
    let fresh: Vec<usize> = o.list.iter().enumerate().filter(|(_, x)| x["빈"].is_u64()).map(|(i, _)| i).collect();
    crate::pages::give_head_lines(&mut doc.v["배치표"], &from, &fresh);
    let now = doc.plan().clone();
    crate::pages::recount(&mut doc.v["통합정보"], &before, &now);
    // 편집: 원래 쪽 → 새 쪽 (두 번 나오면 앞의 것이 원래 것, 뒤의 것은 복제)
    let mut map: Vec<Option<usize>> = vec![None; n];
    let (mut dup, mut blank) = (vec![], vec![]);
    for (j, x) in o.list.iter().enumerate() {
        if let Some(i) = x["쪽"].as_u64().map(|i| i as usize) { match map.get_mut(i) { Some(m @ None) => *m = Some(j), _ => dup.push((i, j)) } }
        else if let Some(i) = x["빈"].as_u64() { blank.push((i as usize, j)); }
    }
    let hd = doc.ed()["hd"].clone();
    let after = doc.v["배치표"].take(); // 그림을 찾을 때는 바꾸기 전 배치표로
    doc.v["배치표"] = before;
    pin(doc, &map);
    doc.v["배치표"] = after;
    crate::cmd::remap_pages(doc, &map);
    stamps(doc, &map);
    for (i, j) in dup { if let Some(m) = map.get(i).copied().flatten() { copy(doc, m, j); } }
    // 새 페이지는 머리 모양만 이어받음 (글은 새 이름)
    for (i, j) in blank { if let Some(mut h) = hd.get(i.to_string()).cloned() { if let Some(o) = h.as_object_mut() { for k in ["글", "부", "숨김"] { o.shift_remove(k); } if !o.is_empty() { doc.v["편집"]["hd"][j.to_string()] = h; } } } }
    Ok((json!({"쪽": o.go, "쪽수": doc.page_count()}), o.said.pop().unwrap_or_default()))
}

/// 편집 안에서 그림을 가리키는 글(img 값 · view.src · dat 조각 src)마다
fn refs(f: &str, v: &mut Value, act: &mut dyn FnMut(&mut Value)) {
    match f {
        "img" => if v.is_string() { act(v); },
        "view" => if v["src"].is_string() { act(&mut v["src"]); },
        "dat" => for p in v.get_mut("칸").and_then(|x| x.as_array_mut()).into_iter().flatten() { if p["src"].is_string() { act(&mut p["src"]); } },
        _ => {}
    }
}
/// 페이지 번호가 바뀌어도 그림이 그대로이게: 칸 번호로 이름 붙은 그림(g_3_2)은 번호 없는 이름으로, 빠지는 페이지의 그림을 다른 페이지가 쓰면 그림목록에 남김
pub fn pin(doc: &mut PasDoc, map: &[Option<usize>]) {
    let orig = |s: &str| split_key(s.split('#').next().unwrap_or(s));
    let lost = |p: usize| map.get(p).copied().flatten().is_none();
    let mut names: Map<String, Value> = Map::new();
    let mut n = 0;
    let mut fresh = |doc: &PasDoc| loop { n += 1; let k = format!("gp{}", n); if doc.ed()["그림목록"].get(&k).is_none() { return k; } };
    let have: Vec<String> = doc.ed()["그림목록"].as_object().map(|o| o.keys().filter(|k| k.strip_prefix("g_").and_then(orig).is_some()).cloned().collect()).unwrap_or_default();
    for k in have {
        let to = fresh(doc);
        if let Some(sp) = doc.v["편집"]["그림목록"].as_object_mut().and_then(|o| o.shift_remove(&k)) { doc.v["편집"]["그림목록"][&to] = sp; names.insert(k, json!(to)); }
    }
    let mut want: Vec<String> = vec![];
    for f in ["img", "view", "dat"] {
        for (k, v) in doc.ed()[f].as_object().into_iter().flatten() {
            if doc.page_of(k).map(lost).unwrap_or(true) { continue; }
            refs(f, &mut v.clone(), &mut |s| { let s = sv(s); if orig(&s).map(|x| lost(x.0)).unwrap_or(false) && !want.contains(&s) { want.push(s); } });
        }
    }
    for s in want { if let Some(sp) = doc.img_spec(&s) { let to = fresh(doc); if !doc.ed()["그림목록"].is_object() { doc.v["편집"]["그림목록"] = json!({}); } doc.v["편집"]["그림목록"][&to] = sp; names.insert(s, json!(to)); } }
    if names.is_empty() { return; }
    for f in ["img", "view", "dat"] {
        for (_, v) in doc.v["편집"][f].as_object_mut().into_iter().flatten() { refs(f, v, &mut |s| if let Some(t) = s.as_str().and_then(|x| names.get(x)).cloned() { *s = t; }); }
    }
}
/// 검수 도장도 페이지를 따라감 (빠진 페이지의 도장은 없앰)
pub fn stamps(doc: &mut PasDoc, map: &[Option<usize>]) {
    let to = |p: usize| map.get(p).copied().flatten();
    let Some(l) = doc.v["편집"]["도장"].as_array().cloned() else { return };
    doc.v["편집"]["도장"] = Value::Array(l.into_iter().filter_map(|mut s| {
        let k = sv(&s["칸"]);
        let p = match split_key(&k) { Some((p, b)) => { let q = to(p)?; s["칸"] = json!(format!("{}_{}", q, b)); q } None => to(s["쪽"].as_u64()? as usize)? };
        s["쪽"] = json!(p);
        Some(s)
    }).collect());
}
/// 복제한 페이지 j에 m페이지의 편집을 그대로 (새 칸은 새 이름, 이름표는 새로)
fn copy(doc: &mut PasDoc, m: usize, j: usize) {
    let mut names: Map<String, Value> = Map::new();
    let added: Vec<String> = doc.ed()["add"].as_object().map(|o| o.iter().filter(|(k, a)| !is_orig(k) && a["p"].as_u64() == Some(m as u64)).map(|x| x.0.clone()).collect()).unwrap_or_default();
    for k in added { let mut i = 1; let to = loop { let t = format!("{}x{}", k, i); if !doc.exists(&t) && !names.values().any(|v| *v == t) { break t; } i += 1; }; names.insert(k, json!(to)); }
    let here = |k: &str| -> Option<String> {
        if let Some(t) = names.get(k) { return Some(sv(t)); }
        let (a, tail) = match k.split_once('#') { Some((a, t)) => (a, format!("#{}", t)), None => (k, String::new()) };
        split_key(a).filter(|x| x.0 == m).map(|x| format!("{}_{}{}", j, x.1, tail))
    };
    for f in ED_MAPS {
        if matches!(f, "tag" | "그림목록") { continue; }
        let Some(o) = doc.ed()[f].as_object() else { continue };
        let mut new = vec![];
        for (k, v) in o {
            let key = if matches!(f, "hd" | "tpl") { if *k == m.to_string() { j.to_string() } else { continue } } else { match here(k) { Some(x) => x, None => continue } };
            let mut v = v.clone();
            if f == "add" { v["p"] = json!(j); if let Some(x) = v["from"].as_str().and_then(here) { v["from"] = json!(x); } }
            refs(f, &mut v, &mut |s| if let Some(t) = s.as_str().and_then(here) { *s = json!(t); });
            new.push((key, v));
        }
        if let Some(o) = doc.v["편집"][f].as_object_mut() { for (k, v) in new { o.insert(k, v); } }
    }
    for k in doc.page_keys(j) {
        let used = doc.ed()["tag"].as_object().map(|o| o.values().map(sv).collect()).unwrap_or_default();
        let t = doc.new_tag(&doc.label(&k), &doc.kind(&k), &used);
        doc.v["편집"]["tag"][&k] = json!(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::{apply, apply_all};
    fn doc() -> PasDoc {
        let b = |t: &str| json!({"k": "txt", "label": t, "text": t, "c": 0, "n": 4, "r": 0, "m": 2, "이름표": t});
        let pic = json!({"k": "img", "label": "그림", "c": 4, "n": 4, "r": 0, "m": 2, "그림": {"파일": "a.jpg"}, "이름표": "그림"});
        let mut d = crate::doc::load_value(json!({
            "쪽": [{"이름": "표지", "구역": "C", "묶음": "공통", "대제목": "표지", "블록": [b("가")]},
                {"이름": "구조", "구역": "P01", "묶음": "프로젝트1 · 집", "대제목": "구조", "블록": [b("나"), pic]},
                {"이름": "단면", "구역": "P01", "묶음": "프로젝트1 · 집", "대제목": "단면", "블록": [b("다")]},
                {"이름": "맺음", "구역": "E", "묶음": "마무리", "대제목": "맺음", "블록": [b("라")]}],
            "묶음": [{"이름": "공통", "쪽": 1}, {"이름": "프로젝트1 · 집", "쪽": 2}, {"이름": "마무리", "쪽": 1}]}), "t").unwrap().doc;
        let c = json!([
            {"명령": "칸.글", "칸": "1_0", "글": "고친 나"}, {"명령": "쪽.머리", "쪽": 1, "값": {"글": "머리 글", "바탕": "#112233"}},
            {"명령": "칸.넣기", "쪽": 1, "종류": "txt", "자리": [0, 3, 6, 2], "이름": "새", "이름표": "새칸"}, {"명령": "칸.글", "칸": "새칸", "글": "새 글"},
            {"명령": "칸.그림", "칸": "2_0", "그림": "1_1"}, {"명령": "칸.그림", "칸": "3_0", "그림": {"파일": "b.jpg"}},
            {"명령": "도장.찍기", "칸": "1_0", "자리": [0.5, 0.5, 0.0, 0.0], "메모": "봐 줘"}, {"명령": "칸.빼기", "칸": "0_0"}]);
        apply_all(&mut d, &c, "시험", "20261224-120000").unwrap();
        d
    }
    fn go(d: &mut PasDoc, c: Value) -> Result<crate::cmd::Applied, String> { let mut c = c; c["명령"] = json!(NAME); apply(d, &c, "AI", "t") }
    fn names(d: &PasDoc) -> String { d.plan()["쪽"].as_array().unwrap().iter().map(|p| sv(&p["이름"])).collect::<Vec<_>>().join("|") }
    fn file(d: &PasDoc, k: &str) -> String { d.img_of(k).and_then(|s| d.img_spec(&s)).map(|s| sv(&s["파일"])).unwrap_or_default() }
    #[test]
    fn move_follows_edits_and_undo() {
        let mut d = doc();
        let was = d.v.clone();
        let r = go(&mut d, json!({"할일": "옮기기", "쪽": 1, "자리": 2})).unwrap();
        assert_eq!(names(&d), "표지|단면|구조|맺음"); assert_eq!(r.result, json!({"쪽": 2, "쪽수": 4}));
        assert_eq!(d.text("2_0"), "고친 나"); assert_eq!(d.ed()["hd"]["2"]["글"], "머리 글"); assert!(d.ed()["hd"].get("1").is_none());
        let k = d.find_tag("새칸").unwrap(); assert_eq!(d.page_of(&k), Some(2)); assert_eq!(d.text(&k), "새 글");
        assert_eq!((file(&d, "1_0"), file(&d, "2_1"), file(&d, "3_0")), ("a.jpg".into(), "a.jpg".into(), "b.jpg".into()));
        assert_eq!((d.ed()["도장"][0]["칸"].clone(), d.ed()["도장"][0]["쪽"].clone()), (json!("2_0"), json!(2)));
        assert!(d.deleted("0_0"));
        apply(&mut d, &r.inverse, "시험", "t").unwrap();
        for f in ["배치표", "편집", "통합정보"] { assert_eq!(d.v[f], was[f], "{}", f); }
    }
    /// 명령으로 고친 문서를 굳힌 것 = 굳힌 문서의 차례를 화면 길(pages::arrange)로 고친 것
    #[test]
    fn same_as_screen() {
        let bake = |d: &PasDoc| crate::bake::bake(d, &|_: &Value| Some(1.5)).0;
        for c in [json!({"할일": "옮기기", "쪽": 1, "자리": 2}), json!({"할일": "옮기기", "쪽": 3, "묶음": "프로젝트1"}), json!({"할일": "빼기", "쪽": 1}), json!({"할일": "복제", "쪽": 1}), json!({"할일": "새 페이지", "쪽": 1})] {
            let mut d = doc();
            let pages: Vec<Pg> = (0..4).map(|p| page(&d, p)).collect();
            let list = steps(&pages, std::slice::from_ref(&c)).unwrap().list;
            let mut b = bake(&d);
            crate::pages::arrange(&mut b, &list).unwrap();
            go(&mut d, c.clone()).unwrap();
            let mut a = bake(&d);
            // 이름표는 복제한 칸에만 새로 붙음
            for v in [&mut a, &mut b] { for k in v["쪽"].as_array_mut().unwrap().iter_mut().flat_map(|p| p["블록"].as_array_mut().unwrap()) { k.as_object_mut().unwrap().shift_remove("이름표"); } }
            for (i, (x, y)) in a["쪽"].as_array().unwrap().iter().zip(b["쪽"].as_array().unwrap()).enumerate() { assert_eq!(x, y, "{} {}페이지", c, i + 1); }
            let st = |v: &Value| v["도장"].as_array().cloned().unwrap_or_default();
            assert_eq!((a["쪽"].as_array().unwrap().len(), st(&a)), (b["쪽"].as_array().unwrap().len(), st(&b)), "{}", c);
        }
    }
    #[test]
    fn dup_new_del() {
        let mut d = doc();
        go(&mut d, json!({"할일": "복제", "쪽": 1})).unwrap();
        assert_eq!(names(&d), "표지|구조|구조|단면|맺음"); assert_eq!((d.text("1_0"), d.text("2_0")), ("고친 나".into(), "고친 나".into()));
        assert_eq!(d.page_keys(2).len(), 3); assert_eq!(file(&d, "2_1"), "a.jpg"); assert_eq!(d.ed()["hd"]["2"]["글"], "머리 글");
        let mut t: Vec<String> = (0..5).flat_map(|p| d.page_keys(p)).map(|k| d.tag(&k)).collect(); let n = t.len(); t.sort(); t.dedup(); assert_eq!(t.len(), n, "이름표가 겹침 {:?}", t);
        // 복제한 것을 고쳐도 원래 것은 그대로
        apply(&mut d, &json!({"명령": "칸.글", "칸": "2_0", "글": "따로"}), "AI", "t").unwrap(); assert_eq!(d.text("1_0"), "고친 나");
        go(&mut d, json!({"할일": "새 페이지", "쪽": 1, "이름": "입면"})).unwrap();
        assert_eq!(names(&d), "표지|구조|입면|구조|단면|맺음"); assert!(d.page_keys(2).is_empty()); assert_eq!(d.ed()["hd"]["2"], json!({"바탕": "#112233"})); assert_eq!(d.text("3_0"), "따로");
        // 그림을 빌려준 페이지를 빼도 다른 페이지의 그림은 남음
        for p in [3, 1] { go(&mut d, json!({"할일": "빼기", "쪽": p})).unwrap(); }
        assert_eq!(names(&d), "표지|입면|단면|맺음"); assert_eq!(file(&d, "2_0"), "a.jpg"); assert!(d.ed()["도장"].as_array().unwrap().is_empty());
        // 옮긴 뒤 그림을 바꿔도 다른 칸 그림이 따라 바뀌지 않음
        assert_eq!(file(&d, "3_0"), "b.jpg");
        assert_eq!(d.plan()["묶음"][1]["쪽"], 2);
    }
    #[test]
    fn bundles() {
        let mut d = doc();
        assert!(go(&mut d, json!({"할일": "옮기기", "쪽": 1, "자리": 3})).unwrap_err().contains("묶음 밖"));
        assert!(go(&mut d, json!({"할일": "옮기기", "쪽": 0, "자리": 3})).is_err());
        go(&mut d, json!({"할일": "옮기기", "쪽": 3, "묶음": "프로젝트1"})).unwrap();
        assert_eq!(names(&d), "표지|구조|단면|맺음"); assert_eq!(d.plan()["쪽"][3]["구역"], "P01"); assert_eq!(d.plan()["쪽"][3]["묶음"], "프로젝트1 · 집");
        assert!(go(&mut d, json!({"할일": "옮기기", "쪽": 3, "묶음": "없는 묶음"})).is_err());
    }
    /// 묶음을 지울 때도 도장과 빌려 쓴 그림이 제자리에
    #[test]
    fn bundle_delete_keeps_stamps_and_pics() {
        let mut d = doc();
        apply_all(&mut d, &json!([{"명령": "도장.찍기", "칸": "3_0", "자리": [0.5, 0.5, 0.0, 0.0], "메모": "맺음에"}, {"명령": "칸.넣기", "쪽": 3, "종류": "img", "자리": [0, 3, 6, 2], "이름표": "빌림"}, {"명령": "칸.그림", "칸": "빌림", "그림": "1_1"}, {"명령": "묶음.삭제", "묶음": "프로젝트1"}]), "작가", "20261224-120001").unwrap();
        assert_eq!(names(&d), "표지|맺음");
        assert_eq!(d.ed()["도장"].as_array().unwrap().iter().map(|s| (sv(&s["칸"]), s["쪽"].clone())).collect::<Vec<_>>(), vec![("1_0".to_string(), json!(1))]);
        assert_eq!((file(&d, "1_0"), file(&d, &d.find_tag("빌림").unwrap())), ("b.jpg".into(), "a.jpg".into()));
    }
    #[test]
    fn refused() {
        let mut d = doc();
        apply_all(&mut d, &json!([{"명령": "잠금", "대상": "p2", "단계": "글만"}, {"명령": "잠금", "대상": "1_0", "단계": "잠김"}]), "작가", "t").unwrap();
        let was = d.v.clone();
        for (c, why) in [
            (json!({"할일": "빼기", "쪽": 9}), "없습니다"), (json!({"할일": "옮기기", "쪽": 1, "자리": 9}), "0~3"), (json!({"할일": "옮기기", "쪽": 1}), "필요합니다"),
            (json!({"할일": "섞기", "쪽": 1}), "할일"), (json!({"할일": "빼기"}), "「쪽」"), (json!({"할일": "새 페이지", "쪽": 0, "이름": ["x"]}), "이름"),
            (json!({"할일": "옮기기", "쪽": 2, "자리": 1}), "잠긴"), (json!({"할일": "빼기", "쪽": 2}), "잠긴"), (json!({"할일": "복제", "쪽": 2}), "잠긴"), (json!({"할일": "빼기", "쪽": 1}), "잠긴 칸"),
        ] { let e = go(&mut d, c.clone()).unwrap_err(); assert!(e.contains(why), "{} → {}", c, e); }
        // 여럿은 모두 되거나 하나도 안 됨 · 마지막 한 장 · 다른 명령과 섞기
        let del = json!({"명령": NAME, "할일": "빼기", "쪽": 0});
        let mut one = doc();
        let e = apply_all(&mut one, &json!([del, del, del, del]), "AI", "t").unwrap_err();
        assert!(e.contains("4번째") && e.contains("마지막 한 장"), "{}", e); assert_eq!(one.page_count(), 4);
        let mix = json!([del, {"명령": "칸.글", "칸": "1_0", "글": "x"}]);
        assert!(apply_all(&mut d, &mix, "AI", "t").unwrap_err().contains("함께 보낼 수 없습니다"));
        assert!(crate::find::marks(&d, mix.as_array().unwrap()).is_err());
        assert_eq!(d.v, was);
        // 잠긴 페이지의 모양으로 새 페이지는 됨 (잠긴 것은 그대로)
        go(&mut d, json!({"할일": "새 페이지", "쪽": 2})).unwrap(); assert_eq!(d.lock_of("2_0"), "글만"); assert!(d.ed()["lock"].get("p3").is_none());
    }
}
