//! v2.6.20 그림 끌기 · 서랍 끌기 · 견본 끌기를 도중에 그만두기 (Esc · Ctrl+Z · Ctrl+Y · Delete · 창을 떠남). 칸 끌기(Drag::Move)는 여기서 다루지 않음
use super::*;

/// 둘레 안으로. 칸이 판보다 커서 hi < lo 여도 멈추지 않고 lo
pub fn bound(v: i64, lo: i64, hi: i64) -> i64 { v.min(hi).max(lo) }

/// 끌던 것이 있으면 끌기 전으로 돌리고 true
pub fn cancel(a: &mut App) -> bool {
    let Some(d) = a.drag.take() else { return false };
    match d {
        Drag::Move { .. } => { a.drag = Some(d); return false; }
        Drag::Tray { g, .. } | Drag::Swap { g, .. } => g.remove(),
        Drag::Smp { g, .. } => { if let Some(g) = g { g.remove(); } }
        Drag::Pan { .. } | Drag::PPan { .. } => {
            if let Some(st) = a.undo.pop().and_then(|t| serde_json::from_str::<St>(&t).ok()) { a.s = st; }
            a.render_all();
        }
    }
    clear_drop();
    true
}
pub fn wire() {
    hub::cap::<KeyboardEvent>("keydown", |e| {
        let c = e.ctrl_key() || e.meta_key();
        let hit = match e.key().as_str() { "Escape" | "Delete" | "Backspace" => true, "z" | "Z" | "y" | "Y" | "x" | "X" => c, _ => false };
        if hit && with(cancel).unwrap_or(false) { e.prevent_default(); e.stop_immediate_propagation(); }
    });
    hub::cap::<PointerEvent>("pointercancel", |_| { with(cancel); });
    hub::cap::<web_sys::Event>("blur", |e| { if e.target().map(|t| t.dyn_ref::<web_sys::Window>().is_some()).unwrap_or(false) { with(cancel); } });
}
