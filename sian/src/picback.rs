//! v2.6.20 저장한 문서를 다시 펼쳤을 때 칸의 「보기」(보이는 범위)를 처음 상태로 이어받음 — 원본 그림이 잘린 채 굳지 않게
use super::*;

thread_local! { static ORIG: RefCell<BTreeMap<String, Value>> = const { RefCell::new(BTreeMap::new()) }; }

/// 배치표에서 「보기」를 떼어 따로 둠 (저장하는 문서에는 들어가지 않음)
pub fn take(plan: &mut Value) {
    let Some(pages) = plan["쪽"].as_array_mut() else { return };
    let mut m = BTreeMap::new();
    for (p, pg) in pages.iter_mut().enumerate() {
        let Some(bs) = pg["블록"].as_array_mut() else { continue };
        for (i, b) in bs.iter_mut().enumerate() {
            if let Some(v) = b.as_object_mut().and_then(|o| o.shift_remove("보기")) { m.insert(format!("{}_{}", p, i), v); }
        }
    }
    ORIG.with(|o| *o.borrow_mut() = m);
}
fn view(k: &str, v: &Value) -> View { View { src: k.into(), z: fv(&v["z"]), ox: fv(&v["ox"]), oy: fv(&v["oy"]), r: v["r"].as_i64().unwrap_or(0) } }
/// 처음 상태의 보이는 범위
pub fn orig() -> BTreeMap<String, View> { ORIG.with(|o| o.borrow().iter().map(|(k, v)| (k.clone(), view(k, v))).collect()) }
/// 처음 상태와 보이는 범위가 다른가
pub fn changed(s: &St, k: &str) -> bool {
    let o = ORIG.with(|o| o.borrow().get(k).map(|v| view(k, v)));
    match (s.view.get(k), o) { (None, None) => false, (Some(a), Some(b)) => a.src != b.src || (a.z, a.ox, a.oy, a.r) != (b.z, b.ox, b.oy, b.r), _ => true }
}
