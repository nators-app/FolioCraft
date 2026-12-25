//! v2.6.27 목차 번호를 화면의 페이지 차례로 맞춤 (12-07) — 고치는 셈은 코어 toc 하나
use super::*;
use pas_core::toc;

fn nums(d: &pas_core::PasDoc) -> Vec<Option<usize>> { toc::numbers(d, &bundle::page_order()) }
/// 명령 길(take)에서: 이미 만든 문서를 고침 → 덧붙일 말
pub fn fix(d: &mut pas_core::PasDoc) -> toc::Fixed { let n = nums(d); toc::fix(d, &n) }
/// 목차의 줄들과 지금 번호 (검사 · 책갈피용)
pub fn rows(a: &App) -> Vec<toc::Row> { let d = take::doc_now(a, &[]); let n = nums(&d); toc::rows(&d, &n) }
/// 화면 단추로 묶음을 고친 뒤: 목차 칸을 바로 고쳐 적음 (되돌리기 자리는 부른 쪽이 이미 만듦) → 알릴 말
pub fn after_bundle() -> String {
    with(|a| {
        let mut d = take::doc_now(a, &[]);
        let f = fix(&mut d);
        for k in &f.kans {
            let ed = d.ed();
            if let Some(v) = ed["dat"].get(k).filter(|v| v.is_object()) { a.s.dat.insert(k.clone(), v.clone()); }
            if let Some(v) = ed["rt"].get(k).filter(|v| v.is_array()) { a.s.rt.insert(k.clone(), v.clone()); }
            if let Some(v) = ed["txt"].get(k).and_then(|v| v.as_str()) { a.s.txt.insert(k.clone(), v.into()); }
            if let Some(v) = ed["lab"].get(k).and_then(|v| v.as_str()) { a.s.lab.insert(k.clone(), v.into()); }
        }
        if !f.kans.is_empty() { a.commit(); }
        toc::said(&f)
    }).unwrap_or_default()
}
/// 검사 목록의 「목차 번호 맞추기」
pub fn now() {
    info::snap_all();
    let m = after_bundle();
    if m.is_empty() { info::drop_snap(); toast("목차 번호가 이미 맞습니다"); } else { toast(&m); }
}
