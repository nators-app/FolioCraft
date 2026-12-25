//! 설정 창의 「윈도우 연결」: 지금 상태 읽기 · 항목 켜고 끄기 · 바로가기 · 모두 되돌리기
//! 화면은 항목 이름(id)만 보냄. 무엇을 쓰는지는 shellreg.rs · winsys.rs 의 표에 있는 것뿐
use crate::shellreg::{self as reg, State};
use crate::winsys::{self, Spot};
use serde_json::{json, Value};
use std::path::Path;

const LINKS: [(&str, Spot, &str, &str); 2] = [("link.desktop", Spot::Desktop, "바탕화면 바로가기", "바탕화면에 「PAS 포트폴리오」를 둡니다."), ("link.start", Spot::Start, "시작 메뉴 바로가기", "시작 메뉴에서 「PAS」로 찾을 수 있습니다.")];

/// 검은 창 숨기기: 이 계정 폴더에 빈 파일 하나로 기억 (있으면 켬)
const HIDE: &str = "win.hide";
fn hide_mark() -> std::path::PathBuf { crate::web::pas_home().join("검은창_숨김") }
/// 화면이 처음 이어졌을 때만 숨김 — 켜지지 못하면 까닭이 적힌 창이 그대로 보이게
pub fn screen_on() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| if hide_mark().is_file() { winsys::hide_console(); }); }

fn row(id: &str, kind: &str, name: &str, about: &str, state: &str, why: &str) -> Value { json!({"id": id, "갈래": kind, "이름": name, "설명": about, "상태": state, "까닭": why}) }
pub fn state() -> Value {
    let exe = reg::my_exe();
    let mut l = vec![];
    if let Some(r) = reg::open() {
        for it in &reg::ITEMS {
            let (s, why) = match reg::state(&*r, it, &exe) { State::On => ("켬", ""), State::Off => ("끔", ""), State::Old => ("다름", "다른 자리의 PAS를 가리킵니다. 켜면 지금 PAS로 바꿉니다."), State::Foreign => ("남", "같은 이름을 다른 프로그램이 쓰고 있어 건드리지 않습니다.") };
            l.push(row(it.id, "메뉴", it.name, it.about, s, why));
        }
    }
    for (id, spot, name, about) in LINKS {
        let Some(x) = winsys::link(spot) else { continue };
        let (s, why) = match x { None => ("끔", String::new()), Some((_, false)) => ("남", "같은 이름의 다른 바로가기가 있어 건드리지 않습니다.".into()), Some((t, true)) if t.to_string_lossy().to_lowercase() == exe.to_lowercase() => ("켬", String::new()), Some((t, true)) => ("다름", format!("다른 자리의 PAS를 가리킵니다: {}", t.display())) };
        l.push(row(id, "바로가기", name, about, s, &why));
    }
    if !l.is_empty() { l.push(row(HIDE, "창", "검은 창 숨기기", "화면이 뜨면 검은 창을 숨깁니다. PAS 화면을 닫으면 함께 꺼집니다. 다음에 켤 때부터 적용합니다.", if hide_mark().is_file() { "켬" } else { "끔" }, "")); }
    json!({"됨": !l.is_empty(), "실행파일": exe, "항목": l})
}
fn set(id: &str, on: bool, ver: &str) -> Result<(), String> {
    let exe = reg::my_exe();
    if let Some((_, spot, ..)) = LINKS.iter().find(|x| x.0 == id) { return if on { winsys::link_on(*spot, Path::new(&exe)) } else { winsys::link_off(*spot) }; }
    if id == HIDE {
        let f = hide_mark();
        let r = if on { f.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| std::fs::write(&f, "")) } else if f.is_file() { std::fs::remove_file(&f) } else { Ok(()) };
        return r.map_err(|e| crate::fsname::why(&e, &f));
    }
    let it = reg::item(id).ok_or("모르는 항목입니다")?;
    let mut r = reg::open().ok_or("윈도우에서만 할 수 있습니다")?;
    let done = if on { reg::turn_on(&mut *r, it, &exe, ver) } else { reg::turn_off(&mut *r, it) };
    reg::announce();
    done
}
/// GET = 상태, POST {"id","켬"} 또는 {"모두되돌리기":true} → 바꾼 뒤의 상태
pub fn api(method: &str, body: &[u8], ver: &str) -> Result<Value, String> {
    if method == "GET" { return Ok(state()); }
    let v: Value = serde_json::from_slice(body).map_err(|_| "요청을 읽지 못했습니다")?;
    if v["모두되돌리기"] == true {
        let bad: Vec<String> = reg::ITEMS.iter().map(|i| i.id).chain(LINKS.iter().map(|l| l.0)).chain([HIDE]).filter_map(|id| set(id, false, ver).err()).collect();
        if !bad.is_empty() { return Err(format!("되돌리지 못한 것이 있습니다: {}", bad.join(" · "))); }
    } else { set(v["id"].as_str().unwrap_or(""), v["켬"].as_bool().ok_or("켤지 끌지 알 수 없습니다")?, ver)?; }
    Ok(state())
}
/// 본체가 켜질 때: 켜 둔 항목이 옮겨 간 PAS를 따라오게 (켜 둔 것이 없으면 아무것도 쓰지 않음)
pub fn on_start(ver: &str) {
    let Some(mut r) = reg::open() else { return };
    let n = reg::refresh(&mut *r, &reg::my_exe(), ver, &|p| Path::new(p).exists());
    if n > 0 { reg::announce(); println!("  윈도우 우클릭 메뉴 {}개를 지금 PAS 자리로 바꿨습니다", n); }
}
