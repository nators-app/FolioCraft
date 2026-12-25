//! v2.6.10 화면 다듬기 — 단추 그림표 · 설명 풍선 · 위 도구줄 묶음
//! 작가님 2026-12-20: 「아이콘화 할수 있는건 아이콘화 하고 마우스를 위에 두면 이게 무슨 기능이다 알려주게 하던지 …
//! 직관적으로 아이콘화 하고 AI스러움을 줄여야」.
//! 단추가 하는 일은 그대로 두고 겉모습만 바꿉니다. 어느 단추에 어떤 그림표 · 설명이 붙는지는 words.rs 의 BTN_LOOK 표,
//! 그림표 모양은 아래 ICONS 표 한 곳에 있습니다 (디자인 영역 — 바꾸려면 표만 고침).
use super::*;
use std::cell::Cell;

/// 그림표 모양 (24칸 바탕 · 선 그림, Lucide 꼴)
const ICONS: &[(&str, &str)] = &[
    ("open", r#"<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>"#),
    ("save", r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>"#),
    ("export", r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>"#),
    ("print", r#"<path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><path d="M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6"/><rect x="6" y="14" width="12" height="8" rx="1"/>"#),
    ("undo", r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#),
    ("redo", r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>"#),
    ("reset", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#),
    ("eye", r#"<path d="M2.06 12.35a1 1 0 0 1 0-.7 10.75 10.75 0 0 1 19.88 0 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-19.88 0"/><circle cx="12" cy="12" r="3"/>"#),
    ("eyeoff", r#"<path d="M10.73 5.08a10.74 10.74 0 0 1 11.2 6.57 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-1.44 2.49"/><path d="M14.08 14.16a3 3 0 0 1-4.24-4.24"/><path d="M17.48 17.5a10.75 10.75 0 0 1-15.42-5.15 1 1 0 0 1 0-.7 10.75 10.75 0 0 1 4.45-5.14"/><path d="m2 2 20 20"/>"#),
    ("image", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.09-3.09a2 2 0 0 0-2.82 0L6 21"/>"#),
    ("layout", r#"<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>"#),
    ("pages2", r#"<rect width="8" height="16" x="2.5" y="4" rx="1"/><rect width="8" height="16" x="13.5" y="4" rx="1"/>"#),
    ("tag", r#"<path d="M12.59 2.59A2 2 0 0 0 11.17 2H4a2 2 0 0 0-2 2v7.17a2 2 0 0 0 .59 1.42l8.7 8.7a2.43 2.43 0 0 0 3.42 0l6.58-6.58a2.43 2.43 0 0 0 0-3.42z"/><circle cx="7.5" cy="7.5" r="1"/>"#),
    ("dashed", r#"<path d="M5 3a2 2 0 0 0-2 2"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M9 3h1"/><path d="M9 21h1"/><path d="M14 3h1"/><path d="M14 21h1"/><path d="M3 9v1"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M21 14v1"/>"#),
    ("zoomin", r#"<circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/><path d="M11 8v6"/><path d="M8 11h6"/>"#),
    ("zoomout", r#"<circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/><path d="M8 11h6"/>"#),
    ("stamp", r#"<path d="M5 22h14"/><path d="M19.27 13.73A2.5 2.5 0 0 0 17.5 13h-11A2.5 2.5 0 0 0 4 15.5V17a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-1.5c0-.66-.26-1.3-.73-1.77Z"/><path d="M14 13V8.5C14 7 15 7 15 5a3 3 0 0 0-3-3c-1.66 0-3 1-3 3s1 2 1 3.5V13"/>"#),
    ("check", r#"<path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/>"#),
    ("inbox", r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#),
    ("help", r#"<circle cx="12" cy="12" r="9.5"/><path d="M9.1 9a3 3 0 0 1 5.82 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>"#),
    ("chev", r#"<path d="m6 9 6 6 6-6"/>"#),
    ("tick", r#"<path d="m5 12.500 4.500 4.500L19 7.500"/>"#),
    ("pages", r#"<rect width="11" height="14" x="8" y="3" rx="1.5"/><path d="M5 7v12a2 2 0 0 0 2 2h9"/>"#),
    ("up", r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#),
    ("down", r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#),
    ("up1", r#"<path d="m18 15-6-6-6 6"/>"#),
    ("down1", r#"<path d="m6 9 6 6 6-6"/>"#),
    ("tofront", r#"<path d="M5 3h14"/><path d="m18 13-6-6-6 6"/><path d="M12 7v14"/>"#),
    ("toback", r#"<path d="M12 17V3"/><path d="m6 11 6 6 6-6"/><path d="M19 21H5"/>"#),
    ("trash", r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>"#),
    ("plus", r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
    ("plusbox", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M8 12h8"/><path d="M12 8v8"/>"#),
    ("pointer", r#"<path d="M4.04 4.66a.5.5 0 0 1 .62-.62l15.5 6.12a.5.5 0 0 1-.06.95l-6.07 1.57a2 2 0 0 0-1.44 1.44l-1.57 6.07a.5.5 0 0 1-.95.06z"/>"#),
    ("frame", r#"<rect width="18" height="14" x="3" y="5" rx="1"/><path d="M3 9h18"/>"#),
    ("find", r#"<circle cx="10" cy="10" r="6"/><path d="m20 20-5.6-5.6"/>"#),
    ("copy", r#"<rect width="13" height="13" x="9" y="9" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#),
    ("copyall", r#"<rect width="8" height="8" x="3" y="3" rx="1"/><rect width="8" height="8" x="13" y="3" rx="1"/><rect width="8" height="8" x="3" y="13" rx="1"/><rect width="8" height="8" x="13" y="13" rx="1"/>"#),
    ("cut", r#"<circle cx="6" cy="6" r="3"/><path d="M8.12 8.12 12 12"/><path d="M20 4 8.12 15.88"/><circle cx="6" cy="18" r="3"/><path d="M14.8 14.8 20 20"/>"#),
    ("paste", r#"<rect width="8" height="4" x="8" y="2" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>"#),
    ("type", r#"<path d="M4 7V4h16v3"/><path d="M9 20h6"/><path d="M12 4v16"/>"#),
    ("pilcrow", r#"<path d="M13 4v16"/><path d="M17 4v16"/><path d="M19 4H9.5a4.5 4.5 0 0 0 0 9H13"/>"#),
    ("textdown", r#"<path d="M3.5 13h6"/><path d="m2 16 4.5-9 4.5 9"/><path d="M18 7v9"/><path d="m14 12 4 4 4-4"/>"#),
    ("textup", r#"<path d="M3.5 13h6"/><path d="m2 16 4.5-9 4.5 9"/><path d="M18 16V7"/><path d="m14 11 4-4 4 4"/>"#),
    ("sliders", r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#),
    ("alignl", r#"<path d="M15 12H3"/><path d="M17 18H3"/><path d="M21 6H3"/>"#),
    ("alignc", r#"<path d="M17 12H7"/><path d="M19 18H5"/><path d="M21 6H3"/>"#),
    ("alignr", r#"<path d="M21 12H9"/><path d="M21 18H7"/><path d="M21 6H3"/>"#),
    ("alignj", r#"<path d="M3 12h18"/><path d="M3 18h18"/><path d="M3 6h18"/>"#),
    ("lock", r#"<rect width="16" height="10" x="4" y="11" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#),
    ("unlock", r#"<rect width="16" height="10" x="4" y="11" rx="2"/><path d="M8 11V7a4 4 0 0 1 7.9-1"/>"#),
    ("brush", r#"<path d="m9.06 11.9 8.07-8.06a2.85 2.85 0 1 1 4.03 4.03l-8.06 8.08"/><path d="M7.07 14.94c-1.66 0-3 1.35-3 3.02 0 1.33-2.5 1.52-2 2.02 1.08 1.1 2.49 2.02 4 2.02 2.2 0 4-1.8 4-4.04a3.01 3.01 0 0 0-3-3.02z"/>"#),
    // v2.6.14 꺾쇠 · 도형
    ("leada", r#"<path d="M20 5h-7"/><path d="M13 5v0c-5 0-8 5-8 13"/><circle cx="5" cy="19" r="2"/>"#),
    ("leadg", r#"<path d="M21 5H6v13"/><circle cx="6" cy="19" r="2"/>"#),
    ("leadn", r#"<path d="M18 4v13H7"/><circle cx="5.500" cy="17" r="2"/>"#),
    ("leads", r#"<path d="M21 6h-7L6 18"/><circle cx="5.500" cy="19" r="2"/>"#),
    ("leadl", r#"<path d="M20 5 6 18"/><circle cx="5.500" cy="18.500" r="2"/>"#),
    ("hdot", r#"<path d="M21 12H8"/><circle cx="6" cy="12" r="3" fill="currentColor"/>"#),
    ("harrow", r#"<path d="M21 12H9"/><path d="m11 7-8 5 8 5z" fill="currentColor"/>"#),
    ("hring", r#"<path d="M21 12H9"/><circle cx="6" cy="12" r="3"/>"#),
    ("hnone", r#"<path d="M21 12H3"/>"#),
    ("pen", r#"<path d="M21.17 6.81a2.83 2.83 0 0 0-4-4L3.84 16.17a2 2 0 0 0-.5.83l-1.32 4.35a.5.5 0 0 0 .62.62l4.35-1.32a2 2 0 0 0 .83-.5z"/><path d="m15 5 4 4"/>"#),
    // v2.6.16 그림 돌리기 · 그룹 · 화면
    ("rotr", r#"<path d="M12 5H6a2 2 0 0 0-2 2v3"/><path d="m9 8 3-3-3-3"/><path d="M4 14v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2"/>"#),
    ("rotl", r#"<path d="M20 10V7a2 2 0 0 0-2-2h-6"/><path d="m15 2-3 3 3 3"/><path d="M20 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h2"/>"#),
    ("rot180", r#"<path d="M4 12a8 8 0 0 1 14-5.3L20 9"/><path d="M20 4v5h-5"/><path d="M20 12a8 8 0 0 1-14 5.3L4 15"/><path d="M4 20v-5h5"/>"#),
    ("group", r#"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><rect width="7" height="5" x="7" y="7" rx="1"/><rect width="7" height="5" x="10" y="12" rx="1"/>"#),
    ("ungroup", r#"<rect width="8" height="6" x="5" y="4" rx="1"/><rect width="8" height="6" x="11" y="14" rx="1"/>"#),
    ("fitpg", r#"<path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/><path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/><rect width="8" height="6" x="8" y="9" rx=".5"/>"#),
    ("poly", r#"<path d="M5 8 14 4l6 8-5 8H6z"/><circle cx="5" cy="8" r="1.500" fill="currentColor"/><circle cx="14" cy="4" r="1.500" fill="currentColor"/><circle cx="20" cy="12" r="1.500" fill="currentColor"/>"#),
    ("grid", r#"<path d="M4 4h16v16H4z"/><path d="M4 9.300h16"/><path d="M4 14.700h16"/><path d="M9.300 4v16"/><path d="M14.700 4v16"/>"#),
    ("marquee", r#"<path d="M4 7V4h3"/><path d="M10.500 4h3"/><path d="M17 4h3v3"/><path d="M20 10.500v3"/><path d="M20 17v3h-3"/><path d="M13.500 20h-3"/><path d="M7 20H4v-3"/><path d="M4 13.500v-3"/>"#),
    ("ellipse", r#"<ellipse cx="12" cy="12" rx="9" ry="7"/>"#),
    ("tablei", r#"<rect width="18" height="16" x="3" y="4" rx="1"/><path d="M3 9.500h18"/><path d="M3 14.700h18"/><path d="M10 4v16"/>"#),
    ("move", r#"<path d="M12 3v18"/><path d="M3 12h18"/><path d="m9 6 3-3 3 3"/><path d="m9 18 3 3 3-3"/><path d="m6 9-3 3 3 3"/><path d="m18 9 3 3-3 3"/>"#),
    ("mirror", r#"<path d="M12 3v18" stroke-dasharray="2.500 2.500"/><path d="M9 7v10H3z"/><path d="M15 7v10h6z"/>"#),
    ("scale", r#"<rect width="8" height="8" x="3" y="13" rx=".5"/><path d="M8 3h13v13"/><path d="m13 11 4-4"/><path d="M13.500 7H17v3.500"/>"#),
    ("pipette", r#"<path d="m12 9 3 3-8 8H4v-3z"/><path d="m10.500 7.500 6 6"/><path d="m14 7 2.500-2.500a2.120 2.120 0 0 1 3 3L17 10"/>"#),
    ("hand", r#"<path d="M18 11V6.500a1.500 1.500 0 0 0-3 0V11"/><path d="M15 10V4.500a1.500 1.500 0 0 0-3 0V10"/><path d="M12 10V5.500a1.500 1.500 0 0 0-3 0V13"/><path d="M18 9a1.500 1.500 0 0 1 3 0v5a7 7 0 0 1-7 7h-1.500a7 7 0 0 1-5.300-2.400L3.500 14.500a1.500 1.500 0 0 1 2.300-2L9 15"/>"#),
    ("terminal", r#"<path d="m5 7 5 5-5 5"/><path d="M12.500 18H20"/>"#),
    ("chevl", r#"<path d="m14.500 6-6 6 6 6"/>"#),
    ("chevr", r#"<path d="m9.500 6 6 6-6 6"/>"#),
    ("rect", r#"<rect width="18" height="13" x="3" y="5.500" rx=".5"/>"#),
    ("line", r#"<path d="M4 20 20 4"/>"#),
    ("arrow", r#"<path d="M4 20 20 4"/><path d="M11 4h9v9"/>"#),
    ("dim", r#"<path d="M3 12h18"/><path d="M4 7v10"/><path d="M20 7v10"/>"#),
    ("numc", r#"<circle cx="12" cy="12" r="9"/><path d="M10 9.500 12.500 8v8"/>"#),
];

/// 그림표 한 개의 SVG
pub fn svg(name: &str) -> String {
    let body = ICONS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b).unwrap_or("");
    format!(r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true" data-ic="{}">{}</svg>"#, name, body)
}

thread_local! {
    static BUSY: Cell<bool> = Cell::new(false);
    static TIP_EL: RefCell<Option<Element>> = RefCell::new(None);
    static TIP_TIMER: Cell<i32> = Cell::new(0);
    static TIP_LAST: Cell<f64> = Cell::new(0.0);
}

/// 단추 글 (그림표 · 뒤에 붙은 작은 글 빼고)
fn label_of(b: &Element) -> String {
    if let Some(l) = b.get_attribute("data-lbl") { return l; }
    b.text_content().unwrap_or_default().trim().to_string()
}

fn find_row(b: &Element) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    let id = b.id();
    if !id.is_empty() { if let Some(r) = words::BTN_LOOK.iter().find(|r| r.0.strip_prefix('#') == Some(id.as_str())) { return Some(r); } }
    if let Some(act) = b.get_attribute("data-act") { if let Some(r) = words::BTN_LOOK.iter().find(|r| r.0.strip_prefix('@') == Some(act.as_str())) { return Some(r); } }
    let t = label_of(b);
    if t.is_empty() { return None; }
    words::BTN_LOOK.iter().find(|r| r.0.strip_prefix('=') == Some(t.as_str()))
}

/// 단추 하나에 그림표 · 설명 붙이기 (여러 번 불러도 같음)
pub fn deco(b: &Element) {
    let Some(row) = find_row(b) else { return };
    let (key, icon, show0, tip) = *row;
    // 같은 일(data-act)이라도 떠 있는 도구줄에서는 그림표만, 패널 · 메뉴에서는 그림표 + 글
    let in_ftb = b.closest("#ftb").ok().flatten().is_some();
    let show = if key.starts_with('@') && !in_ftb && !key.starts_with("@fs") { "l" } else { show0 };
    // v2.6.14 글이 기호 한 글자(⤒ ⧉ …)면 그림표와 겹쳐 보이므로 그림표만
    let show = if show == "l" && !icon.is_empty() && { let t = label_of(b); t.chars().count() == 1 && !t.chars().all(|c| c.is_alphanumeric()) } { "i" } else { show };
    let has_ic = b.query_selector(":scope > svg.ic:not(.chev)").ok().flatten().is_some();
    if !icon.is_empty() && !has_ic {
        if show == "i" && b.child_element_count() == 0 {
            // 글만 있는 단추 → 그림표 + 숨긴 글 (글은 화면 읽기 · 찾기에 그대로 남음)
            let t = label_of(b);
            b.set_inner_html(&format!(r#"{}<span class="lbl">{}</span>"#, svg(icon), esc(&t)));
        } else {
            let _ = b.insert_adjacent_html("afterbegin", &svg(icon));
        }
    }
    cls(b, "ico", !icon.is_empty());
    cls(b, "icoonly", show == "i");
    if !tip.is_empty() {
        // 설명 풍선이 이미 가져간 설명은 data-tip 에 있음
        if b.get_attribute("data-tip").as_deref() != Some(tip) { b.remove_attribute("title").ok(); b.set_attribute("data-tip", tip).ok(); }
    } else if show == "i" && b.get_attribute("title").is_none() && b.get_attribute("data-tip").is_none() {
        let t = label_of(b);
        if !t.is_empty() { b.set_attribute("data-tip", &t).ok(); }
    }
    if show == "i" && b.get_attribute("aria-label").is_none() {
        let t = b.get_attribute("data-tip").unwrap_or_else(|| label_of(b));
        b.set_attribute("aria-label", t.split(" — ").next().unwrap_or(&t)).ok();
    }
}

fn deco_in(root: &Element) {
    if root.closest(".sheet").ok().flatten().is_some() { return; }
    let tag = root.tag_name();
    if tag == "BUTTON" || root.get_attribute("data-act").is_some() || has(root, "sd-add") { deco(root); }
    if root.child_element_count() == 0 { return; }
    if let Ok(list) = root.query_selector_all("button, [data-act], label.sd-add") {
        for i in 0..list.length() { if let Some(n) = list.item(i) { if let Ok(e) = n.dyn_into::<Element>() { deco(&e); } } }
    }
}

/// 위 도구줄을 묶음으로 다시 놓기 (단추 · id · 하는 일은 그대로)
fn top() {
    let Some(row) = q("header.top .row1") else { return };
    // 이름 자리
    if let Some(h) = q("header.top h1") { h.set_text_content(Some(words::BRAND)); h.set_attribute("data-tip", words::BRAND_TIP).ok(); }
    let meta = create("div", "tmeta");
    for sel in [".ver", "#baseNm", "#docNm"] { if let Some(e) = q(&format!("header.top {}", sel)) { meta.append_child(&e).ok(); } }
    if let Some(h) = q("header.top h1") { row.insert_before(&meta, h.next_sibling().as_ref()).ok(); }
    // 일하는 방식 글을 짧게
    for (id, t) in [("#mView", "보기"), ("#mImg", "그림"), ("#mBlk", "칸")] { if let Some(b) = q(id) { b.set_text_content(Some(t)); } }
    // 크기: − 막대 + 과 몇 %
    let zoom = create("div", "tg tg-zoom");
    if let Some(z) = q("#z") {
        let zo = create("button", ""); zo.set_id("zOut");
        let zi = create("button", ""); zi.set_id("zIn");
        let zp = create("span", "zpct"); zp.set_id("zPct");
        zoom.append_child(&zo).ok(); zoom.append_child(&z).ok(); zoom.append_child(&zi).ok(); zoom.append_child(&zp).ok();
        if let Some(l) = q("header.top label") { if l.query_selector("input").ok().flatten().is_none() { l.remove(); } }
        listen::<MouseEvent>(&zo, "click", None, |_| view::step(-1));
        listen::<MouseEvent>(&zi, "click", None, |_| view::step(1));
        let zf = create("button", ""); zf.set_id("zFit"); zoom.append_child(&zf).ok();
        listen::<MouseEvent>(&zf, "click", None, |_| view::fit_page());
        let show = || { if let (Some(z), Some(p)) = (q("#z"), q("#zPct")) { let i: web_sys::HtmlInputElement = z.dyn_into().unwrap(); p.set_text_content(Some(&format!("{}%", (i.value().parse::<f64>().unwrap_or(0.75) * 100.0).round()))); } };
        show();
        if let Some(z) = q("#z") { listen::<web_sys::Event>(&z, "input", None, move |_| show()); z.set_attribute("data-tip", "보는 크기").ok(); z.remove_attribute("title").ok(); }
    }
    // 도움말 단추
    let help = create("button", ""); help.set_id("bHelp");
    // 묶음
    let grp = |c: &str, ids: &[&str]| -> Element {
        let g = create("div", &format!("tg {}", c));
        for id in ids { if let Some(e) = q(id) { g.append_child(&e).ok(); } }
        g
    };
    let g_file = grp("tg-file", &["#bLoad", "#bSave", "#bOut", "#bPrint"]);
    let g_hist = grp("tg-hist", &["#bUndo", "#bRedo"]);
    let g_mode = grp("tg-mode", &["header.top .seg", "#cnt"]);
    let g_view = grp("tg-view", &["#b2", "#bl", "#bs"]);
    let g_chk = grp("tg-chk", &["#bChk", "#bProp"]);
    g_chk.append_child(&help).ok();
    let g_end = grp("tg-end", &["#bReset"]);
    // 남은 것 비우고 차례대로
    let sp = q("header.top .sp").unwrap_or_else(|| create("span", "sp"));
    for g in [&g_file, &g_hist, &g_mode] { row.append_child(g).ok(); }
    row.append_child(&sp).ok();
    for g in [&g_view, &zoom, &g_chk, &g_end] { row.append_child(g).ok(); }
    // 펼침 단추 표시 (▾ 글 → 작은 꺾쇠)
    for id in ["#bSave", "#bLoad", "#bOut"] {
        if let Some(b) = q(id) {
            if let Some(t) = b.first_child().filter(|n| n.node_type() == 3) { t.set_text_content(Some("")); }
            if id == "#bOut" { b.set_text_content(Some("")); }
            if id == "#bSave" { if let Some(d) = q("#expDir") { cls(&d, "hidedir", true); } }
            if b.query_selector(".chev").ok().flatten().is_none() { let _ = b.insert_adjacent_html("beforeend", &svg("chev").replace(r#"class="ic""#, r#"class="ic chev""#)); }
        }
    }
    for id in ["#bUndo", "#bRedo", "#bPrint", "#bChk", "#b2", "#bl", "#bs", "#bReset"] { if let Some(b) = q(id) { b.set_text_content(Some("")); } }
    if let Some(b) = q("#bProp") {
        // 「제안 <b>0</b>」 → 그림표 + 숫자 점
        if let Some(t) = b.first_child().filter(|n| n.node_type() == 3) { t.set_text_content(Some("")); }
    }
    // 그림표 · 설명 붙이기 (빈 단추는 data-lbl 로 이름을 남겨 둠)
    for (id, l) in [("#bLoad", "열기"), ("#bSave", "저장"), ("#bOut", "내보내기"), ("#bPrint", "인쇄용 PDF"), ("#bUndo", "되돌리기"), ("#bRedo", "다시 하기"), ("#bReset", "처음으로"), ("#b2", "2페이지씩"), ("#bl", "이름표"), ("#bs", "빈칸 상태"), ("#bChk", "검사"), ("#bProp", "제안"), ("#bHelp", "도움말"), ("#zOut", "작게"), ("#zIn", "크게")] {
        if let Some(b) = q(id) { b.set_attribute("data-lbl", l).ok(); deco(&b); }
    }
    // 저장 단추: 고른 폴더 이름은 설명에 함께
    if let (Some(b), Some(d)) = (q("#bSave"), q("#expDir")) {
        let upd = move || {
            let Some(b) = q("#bSave") else { return };
            let f = q("#expDir").and_then(|d| d.text_content()).unwrap_or_default();
            let f = f.trim().trim_start_matches('·').trim().trim_start_matches('→').trim().to_string();
            let base = words::BTN_LOOK.iter().find(|r| r.0 == "#bSave").map(|r| r.3).unwrap_or("");
            let t = if f.is_empty() { base.to_string() } else { format!("{}\n지금 폴더: {}", base, f) };
            b.set_attribute("data-tip", &t).ok();
        };
        upd();
        let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::MutationObserver)>::new(move |_: js_sys::Array, _: web_sys::MutationObserver| upd());
        if let Ok(mo) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
            let o = web_sys::MutationObserverInit::new(); o.set_child_list(true); o.set_character_data(true); o.set_subtree(true);
            let _ = mo.observe_with_options(&d, &o);
        }
        cb.forget();
        let _ = b;
    }
}

// ───────────────────────── 설명 풍선 ─────────────────────────

fn tip_el() -> Element {
    TIP_EL.with(|t| {
        if let Some(e) = t.borrow().as_ref() { return e.clone(); }
        let e = create("div", ""); e.set_id("tip"); e.set_attribute("role", "tooltip").ok();
        doc().body().unwrap().append_child(&e).ok();
        *t.borrow_mut() = Some(e.clone());
        e
    })
}

/// 설명 글 → 풍선 HTML (끝의 「(Ctrl+Z)」 같은 줄임 글쇠는 글쇠 모양으로)
fn tip_html(t: &str) -> String {
    let mut out = String::new();
    for (i, line) in t.split('\n').enumerate() {
        if i > 0 { out += "<br>"; }
        let (head, rest) = match line.split_once(" — ") { Some((a, b)) if i == 0 && a.chars().count() <= 24 => (a, Some(b)), _ => (line, None) };
        let mut keys = String::new();
        let mut head = head.to_string();
        if let Some(p) = head.rfind(" (") {
            let inner = head[p + 2..].trim_end_matches(')').to_string();
            if head.ends_with(')') && ["Ctrl", "Alt", "Shift", "Delete", "Esc"].iter().any(|k| inner.starts_with(k)) {
                for k in inner.split(" · ") { keys += &format!("<kbd>{}</kbd>", esc(k)); }
                head.truncate(p);
            }
        }
        match rest {
            Some(r) => out += &format!(r#"<b>{}</b>{}<span>{}</span>"#, esc(&head), keys, esc(r)),
            None => out += &format!("{}{}", if i == 0 && rest.is_none() && t.contains('\n') { format!("<b>{}</b>", esc(&head)) } else { esc(&head) }, keys),
        }
    }
    out
}

fn tip_target(t: &Option<web_sys::EventTarget>) -> Option<Element> {
    let e = closest(t, "[title], [data-tip]")?;
    if e.closest("#tip").ok().flatten().is_some() { return None; }
    Some(e)
}

pub fn hide_tip() {
    let id = TIP_TIMER.with(|c| c.replace(0));
    if id != 0 { win().clear_timeout_with_handle(id); }
    let t = tip_el();
    if has(&t, "on") { TIP_LAST.with(|c| c.set(js_sys::Date::now())); }
    cls(&t, "on", false);
}

pub fn show_tip(el: Element) {
    let html = if el.id() == "bHelp" {
        // 지금 방식의 쓰는 법
        let body = doc().body().unwrap();
        let h = if has(&body, "m-img") { q(".help.h-img") } else if has(&body, "m-blk") { q(".help.h-blk") } else { None };
        h.map(|h| h.inner_html()).unwrap_or_else(|| words::HELP_VIEW.to_string())
    } else {
        let t = el.get_attribute("data-tip").unwrap_or_default();
        if t.trim().is_empty() { return; }
        tip_html(&t)
    };
    let t = tip_el();
    t.set_inner_html(&html);
    cls(&t, "wide", el.id() == "bHelp" || html.len() > 160);
    cls(&t, "on", true);
    let r = el.get_bounding_client_rect();
    let tr = t.get_bounding_client_rect();
    let (vw, vh) = (win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0), win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0));
    let mut x = r.left() + r.width() / 2.0 - tr.width() / 2.0;
    x = x.clamp(8.0, (vw - tr.width() - 8.0).max(8.0));
    let mut y = r.bottom() + 8.0;
    if el.closest(".mn").ok().flatten().is_some() { let at = menu::tip_at(&r, tr.width(), vw); x = at.0; y = at.1; } // v2.6.21 메뉴 설명은 줄 옆에
    if y + tr.height() > vh - 8.0 { y = r.top() - tr.height() - 8.0; }
    let s = he(&t).style();
    let _ = s.set_property("left", &format!("{}px", x.round()));
    let _ = s.set_property("top", &format!("{}px", y.max(8.0).round()));
}

fn wire_tip() {
    let d: web_sys::EventTarget = doc().into();
    listen::<PointerEvent>(&d, "pointerover", None, |e| {
        if e.pointer_type() == "touch" { return; }
        let Some(el) = tip_target(&e.target()) else { return };
        // 브라우저 기본 풍선 대신 (설명은 data-tip 으로 옮김)
        if let Some(t) = el.get_attribute("title") { el.remove_attribute("title").ok(); if !t.is_empty() { el.set_attribute("data-tip", &t).ok(); } }
        if let Some(rt) = e.related_target() { if let Ok(n) = rt.dyn_into::<web_sys::Node>() { if el.contains(Some(&n)) { return; } } }
        hide_tip();
        let recent = js_sys::Date::now() - TIP_LAST.with(|c| c.get()) < 500.0;
        let el2 = el.clone();
        let cb = Closure::once_into_js(move || { TIP_TIMER.with(|c| c.set(0)); show_tip(el2); });
        if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), if recent { 60 } else { 420 }) { TIP_TIMER.with(|c| c.set(id)); }
    });
    listen::<PointerEvent>(&d, "pointerout", None, |e| {
        let Some(el) = tip_target(&e.target()) else { return };
        if let Some(rt) = e.related_target() { if let Ok(n) = rt.dyn_into::<web_sys::Node>() { if el.contains(Some(&n)) { return; } } }
        hide_tip();
    });
    for ev in ["pointerdown", "keydown"] { listen::<web_sys::Event>(&d, ev, None, |_| hide_tip()); }
    listen::<web_sys::Event>(&win().into(), "scroll", Some(true), |_| hide_tip());
    listen::<web_sys::Event>(&win().into(), "wheel", Some(true), |_| hide_tip());
}

/// 새로 생기는 단추에도 그림표 (패널 · 떠 있는 도구줄은 자주 다시 그려짐)
fn watch() {
    let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::MutationObserver)>::new(|recs: js_sys::Array, _: web_sys::MutationObserver| {
        if BUSY.with(|b| b.replace(true)) { return; }
        for r in recs.iter() {
            let Ok(r) = r.dyn_into::<web_sys::MutationRecord>() else { continue };
            if let Some(t) = r.target() { if let Ok(e) = t.dyn_into::<Element>() { if e.tag_name() == "BUTTON" { deco(&e); } } }
            let added = r.added_nodes();
            for i in 0..added.length() {
                if let Some(n) = added.item(i) { if let Ok(e) = n.dyn_into::<Element>() { if e.tag_name() != "svg" { deco_in(&e); } } }
            }
        }
        BUSY.with(|b| b.set(false));
    });
    if let Ok(mo) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
        let o = web_sys::MutationObserverInit::new(); o.set_child_list(true); o.set_subtree(true);
        let _ = mo.observe_with_options(&doc().body().unwrap(), &o);
    }
    cb.forget();
}

/// 맨 처음 한 번 (다른 단추가 모두 놓인 뒤)
/// v2.6.13 오른쪽 도구 탭 접기 — 작가님 「확대해서 고칠 때 칸 모드 오른쪽 탭이 화면을 가려 … 수동으로 감추기」
/// 오른쪽 가장자리 손잡이(또는 F4)로 접고 폄. 접으면 쪽이 화면 끝까지 넓어짐. 이 PC에 기억.
const SIDE_KEY: &str = "pas-side-hide";
fn side_set(hide: bool) {
    let Some(b) = doc().body() else { return };
    cls(&b, "sidehide", hide);
    if let Some(ls) = win().local_storage().ok().flatten() { let _ = ls.set_item(SIDE_KEY, if hide { "1" } else { "0" }); }
    if let Some(t) = q("#sideTog") {
        t.set_inner_html(if hide { "◀<span>도구</span>" } else { "▶" });
        t.set_attribute("title", if hide { "오른쪽 도구 펴기 (F4)" } else { "오른쪽 도구 접기 — 페이지를 넓게 보고 고칠 때 (F4)" }).ok();
        t.set_attribute("aria-pressed", if hide { "true" } else { "false" }).ok();
    }
}
pub fn side_toggle() { let h = doc().body().map(|b| has(&b, "sidehide")).unwrap_or(false); side_set(!h); }
fn side_init() {
    let Some(body) = doc().body() else { return };
    let t = create("button", ""); t.set_id("sideTog"); t.set_attribute("type", "button").ok();
    body.append_child(&t).ok();
    listen::<MouseEvent>(&t, "click", None, |e| { e.stop_propagation(); side_toggle(); });
    let d: web_sys::EventTarget = doc().into();
    listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.key() == "F4" && !e.ctrl_key() && !e.alt_key() { e.prevent_default(); side_toggle(); } });
    let hide = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(SIDE_KEY).ok().flatten()).map(|v| v == "1").unwrap_or(false);
    side_set(hide);
}
// ───────── v2.6.13 글 쓰는 동안 화면 멈춤 ─────────
// 칸 안에서 엔터로 줄을 바꾸면 브라우저가 글자 자리를 보이게 하려고 칸 · 쪽 · 화면을 스스로 굴림 → 화면이 흔들림.
// 글을 쓰는 칸에서 키를 누르기 직전 굴림 자리를 적어 두고, 글이 바뀐 뒤 그대로 돌려놓음.
thread_local! { static STILL: RefCell<Option<(f64, f64, Vec<(Element, i32, i32)>)>> = RefCell::new(None); }
fn editing(t: &Option<web_sys::EventTarget>) -> Option<Element> {
    let el = t.as_ref()?.dyn_ref::<Element>()?.clone();
    el.closest("[contenteditable=\"true\"]").ok().flatten().filter(|e| e.closest("#pages, .sheet").ok().flatten().is_some())
}
fn still_save(ed: &Element) {
    let w = win();
    let mut v = vec![];
    let mut cur = ed.parent_element();
    while let Some(e) = cur { v.push((e.clone(), e.scroll_top(), e.scroll_left())); cur = e.parent_element(); }
    v.push((ed.clone(), ed.scroll_top(), ed.scroll_left()));
    STILL.with(|s| *s.borrow_mut() = Some((w.scroll_x().unwrap_or(0.0), w.scroll_y().unwrap_or(0.0), v)));
}
fn still_back() {
    if Reflect::get(&win(), &"__noStill".into()).map(|v| v.is_truthy()).unwrap_or(false) { return; } // 시험용: 멈춤 끄고 비교
    let Some((x, y, v)) = STILL.with(|s| s.borrow().clone()) else { return };
    for (e, t, l) in &v { if e.scroll_top() != *t { e.set_scroll_top(*t); } if e.scroll_left() != *l { e.set_scroll_left(*l); } }
    let w = win();
    if (w.scroll_x().unwrap_or(0.0) - x).abs() > 0.5 || (w.scroll_y().unwrap_or(0.0) - y).abs() > 0.5 { w.scroll_to_with_x_and_y(x, y); }
}
fn wire_still() {
    let d: web_sys::EventTarget = doc().into();
    listen::<KeyboardEvent>(&d, "keydown", Some(true), |e| { if let Some(ed) = editing(&e.target()) { still_save(&ed); } });
    let back = |e: &web_sys::Event| {
        if editing(&e.target()).is_none() { return; }
        still_back();
        let c = Closure::once_into_js(|| { still_back(); });
        let _ = win().request_animation_frame(c.unchecked_ref());
    };
    listen::<web_sys::Event>(&d, "input", Some(true), move |e| back(&e));
    listen::<KeyboardEvent>(&d, "keyup", Some(true), move |e| { back(&e); STILL.with(|s| *s.borrow_mut() = None); });
}
pub fn init() {
    side_init();
    wire_still();
    top();
    if let Some(b) = doc().body() { cls(&b, "v2610", true); deco_in(&b); }
    wire_tip();
    watch();
}
