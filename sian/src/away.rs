//! 작은 창 닫기 한 곳 — 작가 12-25: 「화면 영역 밖 빈 곳을 클릭하면 마우스 우측클릭 창이 꺼지게끔」
//! 창마다 따로 듣던 때에는 긁어 고르기 · 안내선이 누르기를 먼저 가져가면 닫히지 않았음.
//! 여기서 누구보다 먼저 받고(lib.rs에서 맨 앞에 붙임), 누르기 자체는 그대로 흘려보냄. 새 작은 창은 표에 한 줄 넣기.
use super::*;

struct Pop { open: &'static str, keep: &'static str, shut: fn() }
/// (열려 있는 모습, 눌러도 닫히지 않는 자리, 닫기). 위에 뜨는 것이 앞
const POPS: [Pop; 11] = [
    Pop { open: "#dkFind", keep: "#dkFind", shut: valfind::close },
    Pop { open: "#dkMenu", keep: "#dkMenu, #dkbar [data-dkw]", shut: || { if let Some(m) = q("#dkMenu") { m.remove(); } } },
    Pop { open: "#ltPop.on", keep: "#ltPop, .ltb [data-col], [data-dkpop]", shut: tools::shut },
    Pop { open: "#rtb .rtfont.on", keep: "#rtb .rtfont, [data-rt=\"font\"]", shut: || off("#rtb .rtfont.on", "on") },
    Pop { open: "#pinsBar.open", keep: "#pinsBar", shut: || off("#pinsBar.open", "open") },
    Pop { open: "#snapPop.on", keep: "#snapPop, #snapBox", shut: || off("#snapPop.on", "on") },
    Pop { open: "#morePop.on", keep: "#morePop, #more, #snapPop, #tip", shut: bar::close_more },
    Pop { open: "#savePop.on", keep: "#savePop, #bSave", shut: || off("#savePop.on", "on") },
    Pop { open: "#loadPop.on", keep: "#loadPop, #bLoad", shut: || off("#loadPop.on", "on") },
    Pop { open: "#outPop.on", keep: "#outPop, #bOut", shut: || off("#outPop.on", "on") },
    Pop { open: "#propPop.on", keep: "#propPop, #bProp", shut: propose::close },
];
fn off(sel: &str, c: &str) { if let Some(e) = q(sel) { cls(&e, c, false); } }

pub fn wire() {
    if vq::print_win() { return; }
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let t = e.target();
        if closest(&t, ".mn, #mbar .mt").is_none() { menu::close(); }
        for p in POPS.iter() { if q(p.open).is_some() && closest(&t, p.keep).is_none() { (p.shut)(); } }
    });
    // Esc: 메뉴는 menu.rs가 한 단씩, 작은 창은 맨 위의 것부터 하나씩
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if e.key() != "Escape" || e.is_composing() || menu::is_open() || acts::covered() { return; }
        let Some(p) = POPS.iter().find(|p| q(p.open).is_some()) else { return };
        e.prevent_default(); e.stop_immediate_propagation();
        let more = p.open.starts_with("#morePop");
        (p.shut)();
        if more { if let Some(m) = q("#more") { let _ = he(&m).focus(); } }
    });
}
