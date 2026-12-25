//! 칸 프리셋 (v2.6.4) — 06\칸프리셋\ 폴더(목록.json + 레이아웃 파일들)를 P-002가 시안에 넣어 준 것을 읽음.
//!
//! - 오른쪽 견본 목록의 「칸 프리셋」: 분류 · PDF 묶음으로 골라 칸을 넣음(복합 칸 + 프리셋 정보)
//! - 고른 칸 패널: 그 칸의 프리셋 값(열 수 · 높이 몫 · 색 · 켬/끔)을 바꾸면 칸 안이 다시 나뉨.
//!   이미 넣은 그림 · 손본 글은 같은 자리(id)면 그대로 남음 (pas_core::preset::make_dat)
use super::*;
use pas_core::preset as core;

pub const PRESET: &str = "칸 프리셋";

thread_local! { static LIB: RefCell<Value> = RefCell::new(Value::Null); }

fn lib() -> Value {
    LIB.with(|l| {
        if l.borrow().is_null() {
            let v = q("#presetjson").and_then(|e| e.text_content()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({"레이아웃": [], "묶음": []}));
            *l.borrow_mut() = v;
        }
        l.borrow().clone()
    })
}
/// 새로 저장한 것을 다시 켜지 않고도 목록에 (v2.6.24)
pub fn put(p: &Value) { let mut l = lib(); if let Some(v) = l["레이아웃"].as_array_mut() { v.push(p.clone()); } LIB.with(|x| *x.borrow_mut() = l); }
pub fn items() -> Vec<Value> { lib()["레이아웃"].as_array().cloned().unwrap_or_default() }
pub fn find(id: &str) -> Option<Value> { items().into_iter().find(|p| p["id"] == id) }
/// 기본 레이아웃(옛 칸 견본 · 쪽 레이아웃)이 파일로 들어왔는지 — 들어왔으면 코드 안 것은 안 씀
pub fn has_base() -> bool { items().iter().any(|p| matches!(p["종류"].as_str(), Some("칸묶음") | Some("쪽"))) }

pub fn slots_of(p: &Value) -> Vec<Slot> {
    p["슬롯"].as_array().cloned().unwrap_or_default().iter().filter_map(|s| { let s = s.as_array()?; Some((sv(&s[0]), s[1].as_i64()?, s[2].as_i64()?, s[3].as_i64()?, s[4].as_i64()?)) }).collect()
}
/// 프리셋 정의 + 값 → 복합 칸 자료 (정의도 함께 담아 다른 PC · CLI에서도 다시 나눌 수 있게)
pub fn dat_for(p: &Value, vals: &Value, old: Option<&Value>) -> Value {
    let mut d = core::make_dat(p, vals, old);
    // v2.6.12: 들어갈 자리가 없던 글 · 그림 수 — 알리고 문서에는 남기지 않음
    let lost = d.get("못옮김").and_then(|v| v.as_i64()).unwrap_or(0);
    if let Some(o) = d.as_object_mut() { o.remove("못옮김"); }
    if lost > 0 { toast(&format!("값을 바꾼 새 나눔에 자리가 없어 글 · 그림 {}개가 빠졌습니다 — 되돌리기(Ctrl+Z)로 돌아갈 수 있습니다", lost)); }
    let mut def = p.clone();
    if let Some(o) = def.as_object_mut() { o.remove("미리보기"); o.remove("파일"); }
    d["프리셋"]["정의"] = def;
    if let Some(g) = old.and_then(|o| o["간격"].as_f64()) { d["간격"] = json!(g); }
    d
}
/// 견본 목록에 넣을 것들: (칸 프리셋 Pat들, 기본 레이아웃 Pat들)
pub fn pats() -> (Vec<Pat>, Vec<Pat>) {
    let (mut kan, mut base) = (vec![], vec![]);
    for p in items() {
        let name = sv(&p["이름"]);
        match p["종류"].as_str() {
            Some("칸") => {
                let sz = p["크기"].as_array().cloned().unwrap_or_default();
                let (w, h) = (sz.first().and_then(|v| v.as_i64()).unwrap_or(6), sz.get(1).and_then(|v| v.as_i64()).unwrap_or(4));
                let d = dat_for(&p, &json!({}), None);
                kan.push(Pat { name, slots: vec![("mix".into(), 0, w, 0, h)], page: false, from: sv(&p["묶음"]), cat: PRESET, arr: sv(&p["분류"]),
                    dat: vec![d], sty: vec![Value::Null], user: None, bundle: sv(&p["묶음"]), pv: p["미리보기"].as_str().map(|s| s.to_string()), inner: Value::Null });
            }
            Some(k @ ("칸묶음" | "쪽")) => {
                let slots = slots_of(&p);
                if slots.is_empty() { continue; }
                base.push(mk_pat(name, slots, k == "쪽", if k == "쪽" { "페이지 레이아웃" } else { "칸 견본" }));
            }
            _ => {}
        }
    }
    (kan, base)
}
/// 견본 목록 상자 안 그림: 부분 칸 모양
pub fn boxes(d: &Value) -> String {
    d["칸"].as_array().cloned().unwrap_or_default().iter().map(|p| {
        let c = match p["k"].as_str().unwrap_or("") { "dwg" => "d", "img" => "p", "tbl" => "b", "bar" => "h", "cap" => "c", "num" | "arr" | "kpi" => "n", "acc" => "c", _ => "t" };
        format!(r#"<i class="{}" style="left:{:.2}%;width:{:.2}%;top:{:.2}%;height:{:.2}%"></i>"#, c, fv(&p["x"]) * 100.0, fv(&p["w"]) * 100.0, fv(&p["y"]) * 100.0, fv(&p["h"]) * 100.0)
    }).collect()
}
/// 분류 · PDF 묶음 드롭다운 (값 앞에 c: / b:)
pub fn arr_options(pats: &[&Pat]) -> String {
    let mut cats: Vec<String> = vec![]; let mut buns: Vec<String> = vec![];
    for p in pats { if !cats.contains(&p.arr) { cats.push(p.arr.clone()); } if !buns.contains(&p.bundle) { buns.push(p.bundle.clone()); } }
    cats.sort();
    let mut h = format!(r#"<option value="">분류 · PDF 묶음 · 전체 ({})</option><optgroup label="분류">"#, pats.len());
    for c in &cats { h += &format!(r#"<option value="c:{0}">{0} ({1})</option>"#, esc(c), pats.iter().filter(|p| &p.arr == c).count()); }
    h += r#"</optgroup><optgroup label="PDF 묶음">"#;
    for b in &buns { h += &format!(r#"<option value="b:{0}">{0} ({1})</option>"#, esc(b), pats.iter().filter(|p| &p.bundle == b).count()); }
    h + "</optgroup>"
}
pub fn matches(p: &Pat, f: &str) -> bool {
    if f.is_empty() { return true; }
    if let Some(c) = f.strip_prefix("c:") { return p.arr == c; }
    if let Some(b) = f.strip_prefix("b:") { return p.bundle == b; }
    p.arr == f
}
/// 무엇으로 묶어 보일지: 분류로 골랐으면 PDF 묶음별, 아니면 분류별 (전체면 PDF 묶음별)
pub fn group_key(p: &Pat, f: &str) -> String { if f.starts_with("b:") { p.arr.clone() } else { p.bundle.clone() } }

// ───────── 고른 칸 패널 ─────────
fn def_of(d: &Value) -> Option<Value> {
    let pr = &d["프리셋"];
    if pr["정의"].is_object() { return Some(pr["정의"].clone()); }
    find(&sv(&pr["id"]))
}
pub fn panel_html(d: &Value) -> String {
    let Some(def) = def_of(d) else { return String::new() };
    let vals = &d["프리셋"]["값"];
    let mut h = format!(r#"<details class="kdat kpre" open><summary>칸 프리셋 · {}</summary><div class="sd-note">{} · {}{}</div>"#,
        esc(&sv(&def["이름"])), esc(&sv(&def["묶음"])), esc(&sv(&def["분류"])),
        def["출처"]["쪽"].as_i64().map(|n| format!(" · 원본 {}페이지", n)).unwrap_or_default());
    if d["프리셋"]["나눔손봄"].as_bool().unwrap_or(false) { h += r#"<div class="sd-note warn">「칸 안 나누기 편집」으로 나눔을 직접 바꿨습니다. 아래 값을 바꾸면 프리셋 나눔으로 다시 나뉩니다 (같은 자리의 그림 · 글 · 조각 설정은 남음).</div>"#; }
    if let Some(pv) = find(&sv(&def["id"])).and_then(|p| p["미리보기"].as_str().map(|s| s.to_string())) { h += &format!(r#"<img class="kpre-pv" src="{}" title="원본 PDF에서 오린 모양">"#, pv); }
    let full = core::with_auto(&def);
    let mut auto_head = false;
    for v in full["값"].as_array().cloned().unwrap_or_default() {
        let key = sv(&v["키"]); let name = sv(&v["이름"]);
        let auto = v["자동"].as_bool().unwrap_or(false);
        if auto && !auto_head { auto_head = true; }
        let cur = vals.get(&key).cloned().unwrap_or(v["기본"].clone());
        let row = match v["종류"].as_str().unwrap_or("") {
            "수" | "비율" => {
                let (lo, hi) = (v["최소"].as_f64().unwrap_or(0.0), v["최대"].as_f64().unwrap_or(100.0));
                let step = if v["종류"] == "수" { "1" } else { "0.5" };
                let c = cur.as_f64().unwrap_or(0.0);
                format!(r#"<label class="pvrow"><span>{}</span><input type="range" data-pv="{}" min="{}" max="{}" step="{}" value="{}"><input type="number" data-pv="{}" min="{}" max="{}" step="{}" value="{}"></label>"#,
                    esc(&name), esc(&key), lo, hi, step, c, esc(&key), lo, hi, step, c)
            }
            "켬" => format!(r#"<label class="pvrow"><span>{}</span><input type="checkbox" data-pv="{}"{}></label>"#, esc(&name), esc(&key), if cur.as_bool().unwrap_or(false) { " checked" } else { "" }),
            "색" => format!(r#"<label class="pvrow"><span>{}</span><input type="color" data-pv="{}" value="{}"></label>"#, esc(&name), esc(&key), esc(&sv(&cur))),
            _ => format!(r#"<label class="pvrow"><span>{}</span><input data-pv="{}" value="{}"></label>"#, esc(&name), esc(&key), esc(&sv(&cur))),
        };
        h += &if auto { row.replacen(r#"<label class="pvrow">"#, r#"<label class="pvrow" data-tip="칸 안 줄 높이 — 몫(비율)이라 한 줄을 키우면 나머지 줄이 그만큼 줄어듭니다">"#, 1) } else { row };
    }
    h += r#"<div class="pg2"><button class="sdbtn" id="kpPvReset" title="값만 처음대로 — 넣은 그림 · 글은 그대로">값 처음대로</button></div><div class="sd-note">값을 바꾸면 칸 안이 다시 나뉩니다. 넣은 그림과 직접 고친 글은 같은 자리에 남습니다.</div></details>"#;
    h
}
/// 값 하나 바꾸기 (key가 빈 글이면 모든 값을 처음대로)
pub fn set_val(a: &mut App, k: &str, key: &str, val: &str, checked: bool) {
    let Some(old) = a.s.dat.get(k).cloned() else { return };
    let Some(def) = def_of(&old) else { return };
    let mut vals = if key.is_empty() { json!({}) } else { old["프리셋"]["값"].clone() };
    if !key.is_empty() {
        let kind = core::with_auto(&def)["값"].as_array().and_then(|a| a.iter().find(|v| v["키"] == key)).map(|v| sv(&v["종류"])).unwrap_or_default();
        vals[key] = match kind.as_str() { "수" | "비율" => val.parse::<f64>().map(|x| json!(x)).unwrap_or(Value::Null), "켬" => json!(checked), _ => json!(val) };
    }
    a.s.dat.insert(k.to_string(), dat_for(&def, &vals, Some(&old)));
}

// ───────────────────────── v2.6.25 목록에서 빼기 · 되살리기 ─────────────────────────
// 작가 12-25 「칸프리셋은 지금 지울수도 없고 추가할수도 없는거잖아」. 파일은 지우지 않고 이 PC의 목록에서만 뺌 (화면설정.json에 남음)
const HIDE: &str = "pas-pre-hide";
pub fn key_of(p: &Pat) -> String { format!("{}|{}|{}", p.cat, p.bundle, p.name) }
pub fn hidden() -> Vec<String> { serde_json::from_str(&view::get(HIDE, "[]")).unwrap_or_default() }
fn keep(v: &[String]) { view::put(HIDE, &serde_json::to_string(v).unwrap_or_else(|_| "[]".into())); }
/// 하나(열쇠) 또는 묶음 전체(제목 줄의 ×)를 뺌
pub fn hide(a: &App, keys: &[String]) {
    let mut v = hidden();
    let n = v.len();
    for k in keys { if !v.contains(k) { v.push(k.clone()); } }
    keep(&v);
    a.draw_pats(true);
    toast(&format!("견본 {}개를 목록에서 뺐습니다. 목록 맨 아래에서 되살릴 수 있습니다", v.len() - n));
}
pub fn show(a: &App, key: &str) {
    let mut v = hidden();
    if let Some(cat) = key.strip_prefix("*") { v.retain(|k| !k.starts_with(&format!("{}|", cat))); } else { v.retain(|k| k != key); }
    keep(&v);
    a.draw_pats(true);
}
/// 목록 맨 아래: 이 갈래에서 뺀 것
pub fn hidden_html(cat: &str, all: &[&Pat], hid: &[String]) -> String {
    let l: Vec<&&Pat> = all.iter().filter(|p| hid.contains(&key_of(p))).collect();
    if l.is_empty() { return String::new(); }
    let mut h = format!(r#"<details class="phid"><summary>목록에서 뺀 견본 {}개</summary><button type="button" class="sdbtn" data-pshow="*{}">모두 되살리기</button>"#, l.len(), esc(cat));
    for p in l { h += &format!(r#"<div><span>{}{}</span><button type="button" class="sm" data-pshow="{}">되살리기</button></div>"#, esc(&p.name), if p.bundle.is_empty() { String::new() } else { format!(" <small>{}</small>", esc(&p.bundle)) }, esc(&key_of(p))); }
    h + "</details>"
}
