//! v2.6.27 그림과 칸의 크기 맞춤 더하기: 그림을 칸 가운데로 · 칸을 그림 비율로 (인디자인의 「내용을 가운데로」 「프레임을 내용에 맞춤」)
//! 문서에는 이미 있는 값(칸 자리 mm · 그림 보기)만 고침
use super::*;

pub fn btns() -> String {
    r#"<div class="pg2"><button class="sdbtn" data-fit2="center" title="지금 크기 그대로 그림의 가운데가 칸의 가운데에 오게">그림을 가운데로</button><button class="sdbtn" data-fit2="frame" title="너비는 그대로 두고 칸 높이를 그림의 가로세로 비율에 맞춤 — 그림이 잘리지 않음">칸을 그림 비율로</button></div>"#.into()
}
/// 다룬 명령이면 true
pub fn act(what: &str) -> bool {
    if what != "center" && what != "frame" { return false; }
    let m = with(|a| {
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| a.live(k) && a.img_of(k).map(|s| a.imgs.contains_key(&s)).unwrap_or(false)).collect();
        if ks.is_empty() { return "그림이 든 칸을 고르세요".to_string(); }
        let free: Vec<String> = ks.iter().filter(|k| hub::lock_of(&a.s, k, a.page_of(k)) == "자유").cloned().collect();
        if free.is_empty() { return "잠긴 칸이라 바꾸지 않았습니다".to_string(); }
        a.snap();
        let ph = fv(&a.pan_eff()["h"]);
        for k in &free {
            let Some(src) = a.img_of(k) else { continue };
            let mut v = a.get_view(k, &src);
            if what == "frame" {
                let (bw, bh, ar, _) = a.base(k, &src);
                if ar <= 0.0 || bw <= 0.0 { continue; }
                let mut m = v269::seen(a, k);
                let (extra, ins) = (m[3] - bh, if kan::fit_of(a, k).as_deref() == Some("contain") { 1.0 } else { 0.0 }); // 칸 밖 이름 줄 · 다 보이기 안쪽 여백
                m[3] = (bw - ins) / ar + ins + extra;
                // 종이 아래로 나가면 높이를 줄이고 너비를 맞춤
                if ph > 0.0 && m[1] + m[3] > ph { m[3] = (ph - m[1]).max(5.0); m[2] = ((m[3] - extra - ins) * ar + ins).max(1.0); }
                multi::put_mm(a, k, m.map(|x| (x * 1000.0).round() / 1000.0));
                v.z = 1.0;
            }
            v.src = src; v.ox = 0.5; v.oy = 0.5;
            a.s.view.insert(k.clone(), v);
        }
        a.commit(); kan::draw_prop(a); edit::update_ftb(a);
        let lk = ks.len() - free.len();
        format!("{} ({}칸){}", if what == "frame" { "칸을 그림 비율에 맞췄습니다" } else { "그림을 칸 가운데로 옮겼습니다" }, free.len(), if lk > 0 { format!(" · 잠긴 {}칸은 그대로", lk) } else { String::new() })
    });
    if let Some(m) = m { toast(&m); }
    true
}
pub fn wire() {
    let Some(s) = q("#side") else { return };
    listen::<MouseEvent>(&s, "click", None, |e| { if let Some(b) = closest(&e.target(), "[data-fit2]") { act(&data(&b, "fit2")); } });
}
