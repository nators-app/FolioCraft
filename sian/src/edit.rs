//! 편집 도구 (시안 v9)
//! - 겹친 칸의 앞뒤 순서 (맨 앞 · 앞으로 · 뒤로 · 맨 뒤)
//! - 복사 · 잘라내기 · 붙여넣기 — 붙여 넣으면 바로 들어가지 않고 놓을 자리를 마우스로 고름, 붙여 넣은 칸은 늘 맨 앞
//!   (윈도우에서 복사한 그림 · 글도 Ctrl+V로 붙여 넣음)
//! - 칸을 끌어 다른 쪽으로 · 둘째 탭줄에 잠깐 머물면 그 탭으로 넘어감
//! - 오른쪽 클릭 메뉴 · 글자 모양 / 문단 모양 창 · 고른 칸 위에 떠 있는 작은 도구줄
use super::*;

thread_local! {
    static HOVER: RefCell<Option<(String, f64)>> = RefCell::new(None);
    static DLG: RefCell<Option<String>> = RefCell::new(None);
    static FTB: RefCell<String> = const { RefCell::new(String::new()) };
    static TOUCH: RefCell<HashSet<String>> = RefCell::new(HashSet::new()); // v2.6.20 창에서 만진 자리만 씀
}

// ───────────────────────── 앞뒤 순서 ─────────────────────────
impl App {
    pub(crate) fn z_of(&self, k: &str) -> i64 { self.s.sty.get(k).and_then(|s| s["z"].as_i64()).unwrap_or(0) }
    fn set_z(&mut self, k: &str, z: i64) { kan::sty_set(self, k, "z", if z == 0 { Value::Null } else { json!(z) }); }
    /// 쪽 안의 칸을 화면에 쌓인 차례대로 (아래 → 위)
    pub(crate) fn stack(&self, p: usize) -> Vec<String> {
        let dom: Vec<String> = qa(".blk[data-k]").iter().map(|e| data(e, "k")).collect();
        let mut ks = self.page_keys(p);
        ks.sort_by_key(|k| (self.z_of(k), dom.iter().position(|d| d == k).unwrap_or(usize::MAX)));
        ks
    }
    /// 보이는 자리로 따짐 (mm 자리 칸도)
    fn overlap(&self, a: &str, b: &str) -> bool {
        let (x, y) = (super::v269::rect(self, a), super::v269::rect(self, b));
        const E: f64 = 0.05;
        x[0] + E < y[0] + y[2] && y[0] + E < x[0] + x[2] && x[1] + E < y[1] + y[3] && y[1] + E < x[1] + x[3]
    }
    pub(crate) fn top_z(&self, p: usize, except: &str) -> i64 { self.page_keys(p).iter().filter(|k| k.as_str() != except).map(|k| self.z_of(k)).max().unwrap_or(0) }
    /// how: front · up · down · back — 여러 칸 · 그룹은 서로의 앞뒤를 지킨 한 덩어리로 (v2.6.20)
    pub(crate) fn z_move(&mut self, ks: &[String], how: &str) -> &'static str {
        let Some(p) = ks.first().map(|k| self.page_of(k)) else { return "이미 맨 앞입니다" };
        let st = self.stack(p);
        let me: Vec<usize> = (0..st.len()).filter(|&i| ks.contains(&st[i])).collect();
        let (Some(&lo), Some(&hi)) = (me.first(), me.last()) else { return "이미 맨 앞입니다" };
        let zs: Vec<i64> = st.iter().map(|x| self.z_of(x)).collect();
        let rest = || (0..st.len()).filter(|i| !me.contains(i));
        let (at, up, msg) = match how {
            "front" => { if lo + me.len() == st.len() { return "이미 맨 앞입니다"; } (rest().map(|i| zs[i]).max().unwrap_or(0) + 1, true, "맨 앞으로") }
            "back" => { if hi + 1 == me.len() { return "이미 맨 뒤입니다"; } (rest().map(|i| zs[i]).min().unwrap_or(0) - 1, false, "맨 뒤로") }
            "up" => match rest().find(|&j| j > lo && me.iter().any(|&i| i < j && self.overlap(&st[i], &st[j]))) {
                Some(j) => (zs[j] + 1, true, "앞으로"),
                None => return "앞에 겹친 칸이 없습니다",
            },
            _ => match rest().filter(|&j| j < hi && me.iter().any(|&i| i > j && self.overlap(&st[i], &st[j]))).last() {
                Some(j) => (zs[j] - 1, false, "뒤로"),
                None => return "뒤에 겹친 칸이 없습니다",
            },
        };
        // 숫자가 같으면 문서 차례가 앞뒤를 정하므로, 그 차례가 어긋날 때만 숫자를 하나씩 벌림
        let dom: Vec<String> = qa(".blk[data-k]").iter().map(|e| data(e, "k")).collect();
        let pos = |i: usize| dom.iter().position(|d| *d == st[i]).unwrap_or(usize::MAX);
        let mut z = at;
        let order: Vec<usize> = if up { me.clone() } else { me.iter().rev().copied().collect() };
        for (n, &i) in order.iter().enumerate() {
            if n > 0 { let b = order[n - 1]; if up && pos(i) < pos(b) { z += 1; } else if !up && pos(i) > pos(b) { z -= 1; } }
            self.set_z(&st[i], z);
        }
        msg
    }
}
/// 화면의 z-index는 5~400 안에 눌러 담음 (kan::apply_sty). 서로 다른 앞뒤가 같은 숫자로 눌리는 페이지에서만 차례대로 다시 매김 (v2.6.20)
pub fn z_draw(a: &App) {
    let mut ps: HashSet<usize> = HashSet::new();
    for (k, s) in &a.s.sty { let z = s["z"].as_i64().unwrap_or(0); if !(-5..=390).contains(&z) && a.live(k) { ps.insert(a.page_of(k)); } }
    for p in ps {
        let ks = a.page_keys(p);
        let zs: std::collections::BTreeSet<i64> = ks.iter().map(|k| a.z_of(k)).collect();
        let seen: HashSet<i64> = zs.iter().map(|z| (10 + z).clamp(5, 400)).collect();
        if seen.len() == zs.len() { continue; }
        for k in &ks { if let (Some(e), Some(i)) = (blk(k), zs.iter().position(|z| *z == a.z_of(k))) { css(&e, "z-index", &(5 + i).min(400).to_string()); } }
    }
}

// ───────────────────────── 복사 · 붙여넣기 ─────────────────────────
impl App {
    /// 칸 하나를 옮길 수 있는 꾸러미로 (종류 · 이름 · 글 · 그림 · 보이는 범위 · 꾸밈 · 자료 · 크기 · 원래 칸)
    pub(crate) fn clip_of(&self, k: &str) -> Value {
        let g = self.s.geo[k];
        let lab = if let Some(l) = self.s.lab.get(k) { l.clone() } else if is_orig(k) { sv(&self.ob(k)["label"]) } else { self.s.add.get(k).map(|a| a.label.clone()).unwrap_or_default() };
        let from = if is_orig(k) { Some(k.to_string()) } else { self.s.add.get(k).and_then(|a| a.from.clone()) };
        let img = self.img_of(k);
        let view = img.as_ref().map(|s| self.get_view(k, s));
        json!({"kind": self.kind_of(k), "label": lab, "txt": self.s.txt.get(k), "img": img, "view": view, "sty": self.s.sty.get(k), "dat": self.s.dat.get(k),
               "n": g[1], "m": g[3], "g0": [g[0], g[2]], "from": from, "rt": self.s.rt.get(k),
               // v2.6.16 mm 자리: 격자 자리 왼쪽 위에서 얼마나 떨어졌나 · 너비 · 높이
               "mm": self.s.mm.get(k).map(|m| [m[0] - self.g.x(g[0]), m[1] - self.g.y(g[2]), m[2], m[3]])})
    }
    /// 꾸러미를 p쪽 (c, r)에 새 칸으로 — 늘 그 쪽 맨 앞
    pub(crate) fn place_clip(&mut self, clip: &Value, p: usize, c: i64, r: i64) -> String {
        let (n, m) = (clip["n"].as_i64().unwrap_or(4).clamp(1, self.g.cols), clip["m"].as_i64().unwrap_or(3).clamp(1, self.g.rows));
        let (c, r) = (c.clamp(0, self.g.cols - n), r.clamp(0, self.g.rows - m));
        let kind = { let k = sv(&clip["kind"]); if k.is_empty() { "txt".to_string() } else { k } };
        let nk = self.new_block(p, &kind, &sv(&clip["label"]), [c, n, r, m]);
        if let Some(f) = clip["from"].as_str() { if let Some(a) = self.s.add.get_mut(&nk) { a.from = Some(f.to_string()); } }
        if let Some(s) = clip["img"].as_str().filter(|s| self.imgs.contains_key(*s)) {
            self.s.img.insert(nk.clone(), Some(s.to_string()));
            if let Ok(v) = serde_json::from_value::<View>(clip["view"].clone()) { if v.src == s { self.s.view.insert(nk.clone(), v); } }
        }
        if let Some(t) = clip["txt"].as_str() { self.s.txt.insert(nk.clone(), t.to_string()); }
        if clip["rt"].is_array() { self.s.rt.insert(nk.clone(), clip["rt"].clone()); }
        if clip["sty"].is_object() { self.s.sty.insert(nk.clone(), clip["sty"].clone()); grp::set_name(self, &nk, None); }
        if let Some(m) = pas_core::doc::mm_of(&clip["mm"]) { let r2 = |v: f64| (v * 1000.0).round() / 1000.0; self.s.mm.insert(nk.clone(), [r2(self.g.x(c) + m[0]), r2(self.g.y(r) + m[1]), m[2], m[3]]); }
        if clip["dat"].is_object() { self.s.dat.insert(nk.clone(), clip["dat"].clone()); }
        // 꺾쇠: 가리키는 곳도 칸이 옮겨 간 만큼 (v2.6.20)
        if let (Some(c0), Some(r0)) = (clip["g0"][0].as_i64(), clip["g0"][1].as_i64()) { self.shift_lead(&nk, self.g.x(c) - self.g.x(c0), self.g.y(r) - self.g.y(r0)); }
        let z = self.top_z(p, &nk) + 1;
        self.set_z(&nk, z);
        nk
    }
    fn shift_lead(&mut self, k: &str, dx: f64, dy: f64) {
        if dx == 0.0 && dy == 0.0 { return; }
        let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
        let Some(d) = self.s.dat.get_mut(k).filter(|d| note::is_lead(d)) else { return };
        if !d["끝"].is_array() { return; }
        if let Some(e) = d["끝"].as_array_mut() { for t in e { *t = json!([r3(fv(&t[0]) + dx), r3(fv(&t[1]) + dy)]); } }
    }
    /// 여러 칸 꾸러미 (v2.6.16): 쌓인 차례대로, 서로의 자리 · 그룹을 지킨 채
    pub(crate) fn clip_many(&self, ks: &[String]) -> Value {
        if ks.len() == 1 { return self.clip_of(&ks[0]); }
        let st = self.stack(self.page_of(&ks[0]));
        let mut ks: Vec<&String> = ks.iter().collect();
        ks.sort_by_key(|k| st.iter().position(|x| x == *k).unwrap_or(usize::MAX));
        let gs: Vec<[i64; 4]> = ks.iter().map(|k| self.s.geo[*k]).collect();
        let (c0, r0) = (gs.iter().map(|g| g[0]).min().unwrap_or(0), gs.iter().map(|g| g[2]).min().unwrap_or(0));
        let (c1, r1) = (gs.iter().map(|g| g[0] + g[1]).max().unwrap_or(1), gs.iter().map(|g| g[2] + g[3]).max().unwrap_or(1));
        let parts: Vec<Value> = ks.iter().zip(&gs).map(|(k, g)| { let mut c = self.clip_of(k); c["dc"] = json!(g[0] - c0); c["dr"] = json!(g[2] - r0); c["gp"] = json!(if grp::members(self, k).is_empty() { None } else { grp::name_of(self, k) }); c }).collect();
        json!({"many": parts, "g0": [c0, r0], "n": c1 - c0, "m": r1 - r0, "label": super::words::n_cells(parts.len())})
    }
    /// 꾸러미 놓기 (한 칸 · 여러 칸) — 새 칸들. 그룹은 새 이름의 그룹으로
    pub(crate) fn place_any(&mut self, clip: &Value, p: usize, c: i64, r: i64) -> Vec<String> {
        let Some(parts) = clip["many"].as_array() else { return vec![self.place_clip(clip, p, c, r)] };
        let (n, m) = (clip["n"].as_i64().unwrap_or(1), clip["m"].as_i64().unwrap_or(1));
        let (c, r) = (c.clamp(0, (self.g.cols - n).max(0)), r.clamp(0, (self.g.rows - m).max(0)));
        let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut out = vec![];
        for x in parts {
            let k = self.place_clip(x, p, c + x["dc"].as_i64().unwrap_or(0), r + x["dr"].as_i64().unwrap_or(0));
            if let Some(g) = x["gp"].as_str() { names.entry(g.to_string()).or_default().push(k.clone()); }
            out.push(k);
        }
        for ks in names.into_values().filter(|v| v.len() > 1) { let g = grp::fresh_name(self); for k in &ks { grp::set_name(self, k, Some(&g)); } }
        out
    }
    /// 칸을 다른 쪽으로 옮기기 — 새로 넣은 칸은 쪽만 바꾸고, 배치표 칸은 「원래 칸에서 옮겨 온 새 칸」으로
    pub(crate) fn move_to_page(&mut self, k: &str, p2: usize, c: i64, r: i64) -> String {
        if !is_orig(k) {
            let g = self.s.geo[k];
            grp::set_name(self, k, None); // 다른 쪽으로 가면 그 그룹에서 빠짐
            if let Some(a) = self.s.add.get_mut(k) { a.p = p2; }
            self.s.geo.insert(k.into(), [dragx::bound(c, 0, self.g.cols - g[1]), g[1], dragx::bound(r, 0, self.g.rows - g[3]), g[3]]);
            let z = self.top_z(p2, k) + 1;
            self.set_z(k, z);
            if let (Some(el), Some(sh)) = (blk(k), sheet_of(p2)) { sh.append_child(&el).ok(); }
            return k.to_string();
        }
        let mut clip = self.clip_of(k);
        if let Some(o) = clip.as_object_mut() { o.remove("g0"); } // 꺾쇠 끝점은 부른 쪽(mover)이 옮김 — 두 번 옮기지 않게
        self.remove_block(k);
        self.place_clip(&clip, p2, c, r)
    }
}

/// 고른 칸 복사 — 화면 안 꾸러미 + 윈도우 클립보드에 표시 글자(다른 곳에 붙여 넣으면 그냥 글자)
fn copy_sel(cut: bool) {
    let r = with(|a| {
        // v2.6.16 여러 칸 · 그룹을 한 번에 (같은 쪽 칸들)
        let k = a.sel.clone().filter(|k| a.live(k))?;
        let p = a.page_of(&k);
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|x| a.page_of(x) == p).collect();
        let ks = if ks.contains(&k) { ks } else { vec![k] };
        if cut { if let Some(l) = ks.iter().map(|k| hub::lock_of(&a.s, k, p)).find(|l| *l != "자유") { toast(super::words::lock_move_toast(l)); return Some(None); } }
        let clip = a.clip_many(&ks);
        let name = sv(&clip["label"]);
        a.clip = Some(clip);
        if cut { a.snap(); for k in &ks { a.remove_block(k); } multi::clear(); a.sel = None; a.render_all(); a.save(); kan::draw_prop(a); edit::update_ftb(a); }
        Some(Some(name))
    }).flatten();
    let Some(name) = r else { toast("먼저 칸을 한 번 눌러 고르세요"); return };
    let Some(name) = name else { return };
    if let Ok(nav) = Reflect::get(&win(), &"navigator".into()) {
        if let Ok(cb) = Reflect::get(&nav, &"clipboard".into()) {
            if let Ok(f) = Reflect::get(&cb, &"writeText".into()).and_then(|f| f.dyn_into::<Function>()) { let _ = f.call1(&cb, &format!("PAS-칸 {}", name).into()); }
        }
    }
    toast(&format!("「{}」 {} — Ctrl+V 하고 놓을 자리를 누르세요", if name.is_empty() { "칸" } else { &name }, if cut { "잘라냄" } else { "복사함" }));
}
fn del_sel() {
    with(|a| {
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| hub::lock_of(&a.s, k, a.page_of(k)) == "자유").collect();
        if ks.is_empty() { toast(super::words::lock_move_toast("잠김")); return; }
        a.snap(); for k in &ks { a.remove_block(k); } multi::clear(); a.sel = None; a.render_all(); a.save(); kan::draw_prop(a);
        toast(&if ks.len() > 1 { format!("칸 {}개를 뺐습니다 (Ctrl+Z로 되돌리기)", ks.len()) } else { "칸을 뺐습니다 (Ctrl+Z로 되돌리기)".into() });
    });
}

// ───────────────────────── 놓을 자리 고르기 ─────────────────────────
pub fn start_placing(clip: Value, at: Option<(f64, f64)>) {
    with(|a| {
        if a.mode == Mode::View { a.set_mode(Mode::Blk); }
        a.placing = Some(clip);
        a.place_at = None;
    });
    cls(&doc().body().unwrap(), "placing", true);
    toast("놓을 자리를 누르세요 · 다른 쪽 · 다른 탭에도 됩니다 (Esc = 그만)");
    if let Some((x, y)) = at { place_move(x, y); }
}
pub fn stop_placing() {
    with(|a| { a.placing = None; a.place_at = None; });
    cls(&doc().body().unwrap(), "placing", false);
    for g in qa(".plghost") { g.remove(); }
}
fn ghost_box(cls_: &str, sh: &Element, a: &App, c: i64, r: i64, n: i64, m: i64, text: &str) {
    let g = match q(&format!(".{}", cls_)) { Some(g) => g, None => { let g = create("div", cls_); g } };
    if g.parent_element().map(|p| !p.is_same_node(Some(sh))).unwrap_or(true) { sh.append_child(&g).ok(); }
    for (k, v) in [("left", a.g.x(c)), ("top", a.g.y(r)), ("width", a.g.ww(n)), ("height", a.g.hh(m))] { css(&g, k, &format!("{}mm", v)); }
    g.set_text_content(Some(text));
}
pub fn place_move(x: f64, y: f64) {
    tab_hover(x, y);
    with(|a| {
        let Some(clip) = a.placing.clone() else { return };
        let u = under(x, y);
        let Some(sh) = u.sh else { a.place_at = None; for g in qa(".plghost") { g.remove(); } return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let (n, m) = (clip["n"].as_i64().unwrap_or(4).clamp(1, a.g.cols), clip["m"].as_i64().unwrap_or(3).clamp(1, a.g.rows));
        let (c, r) = a.cell_at(&sh, x, y, n, m);
        a.place_at = Some((p, c, r));
        let name = sv(&clip["label"]);
        ghost_box("plghost", &sh, a, c, r, n, m, &format!("여기에 놓기 · {}", if name.is_empty() { kn(&sv(&clip["kind"])) } else { &name }));
    });
}
/// 놓을 자리에서 누름 → 칸을 넣음 (true면 이 누르기는 여기서 끝)
pub fn place_down(x: f64, y: f64, button: i16) -> bool {
    let Some(placing) = with(|a| a.placing.is_some()) else { return false };
    if !placing { return false; }
    if button != 0 { stop_placing(); toast("붙여넣기를 그만뒀습니다"); return true; }
    if closest(&doc().element_from_point(x as f32, y as f32).map(|e| e.into()), "#side, header.top, #ftb").is_some() { return false; }
    place_move(x, y);
    let done = with(|a| {
        let (Some(clip), Some((p, c, r))) = (a.placing.clone(), a.place_at) else { return None };
        a.snap();
        let nk = a.place_any(&clip, p, c, r);
        a.render_all(); a.save();
        if nk.len() > 1 { let last = nk[nk.len() - 1].clone(); multi::set_in(a, nk, &last); } else { a.select(&nk[0]); }
        Some(sv(&clip["label"]))
    }).flatten();
    stop_placing();
    match done { Some(n) => toast(&format!("「{}」을 놓았습니다 (맨 앞)", if n.is_empty() { "칸".into() } else { n })), None => toast("쪽 위를 눌러 주세요") }
    true
}
/// 그림 하나를 붙여 넣는 꾸러미 — 4칸 너비, 높이는 그림 비율대로
pub fn img_clip(a: &App, id: &str) -> Value {
    let it = &a.imgs[id];
    let n = 4.min(a.g.cols);
    let h = a.g.ww(n) * it.h / it.w;
    let m = ((h + a.g.rgut) / (a.g.rh + a.g.rgut)).round().clamp(1.0, a.g.rows as f64) as i64;
    let mut c = json!({"kind": "img", "label": it.label, "img": id, "n": n, "m": m});
    if it.added && auto_name(&it.label) { c["sty"] = json!({"lb": "숨김"}); } // v2.6.20 「image.png」가 종이에 글로 찍히지 않게 (이름은 남아 있어 다시 켤 수 있음)
    c
}
/// 붙여 넣을 때 컴퓨터가 저절로 붙인 그림 이름인지 (image.png · image (2).png · 붙여넣기.png …)
fn auto_name(n: &str) -> bool {
    let l = n.to_lowercase();
    let Some((b, x)) = l.rsplit_once('.') else { return false };
    let b = b.trim_end_matches(|c: char| c.is_ascii_digit() || " ()_-".contains(c));
    ["png", "jpg", "jpeg", "webp", "bmp", "gif"].contains(&x) && ["image", "붙여넣기", "clipboard", "unnamed"].contains(&b)
}
fn txt_clip(t: &str) -> Value {
    let lines = t.lines().count().max(1) as i64;
    json!({"kind": "txt", "label": "글", "txt": t.trim_end(), "n": 4, "m": (lines / 4 + 1).clamp(1, 6)})
}
/// 메뉴의 「붙여넣기」: 화면 안 꾸러미 → 없으면 윈도우 클립보드(그림 · 글)를 읽어 봄
fn paste_menu(at: Option<(f64, f64)>) {
    if let Some(c) = with(|a| a.clip.clone()).flatten() { start_placing(c, at); return; }
    spawn_local(async move {
        match call("readClip", &[]).await {
            Ok(v) if !v.is_null() && !v.is_undefined() => {
                let files: Vec<web_sys::File> = Reflect::get(&v, &"files".into()).ok().map(|f| Array::from(&f).iter().filter_map(|x| x.dyn_into::<web_sys::File>().ok()).collect()).unwrap_or_default();
                if !files.is_empty() {
                    let ids = add_files(files).await;
                    if let Some(id) = ids.first() { if let Some(c) = with(|a| img_clip(a, id)) { start_placing(c, at); } }
                    return;
                }
                let t = Reflect::get(&v, &"text".into()).ok().and_then(|t| t.as_string()).unwrap_or_default();
                if !t.trim().is_empty() { start_placing(txt_clip(&t), at); } else { toast("붙여 넣을 것이 없습니다 — 칸을 복사하거나, 윈도우에서 그림 · 글을 복사해 주세요"); }
            }
            _ => toast("브라우저가 클립보드를 열지 않았습니다 — Ctrl+V로 붙여 넣어 주세요"),
        }
    });
}

// ───────────────────────── 끌면서 탭 넘기기 ─────────────────────────
/// 끄는 중 둘째 탭줄의 탭 위에 0.45초 머물면 그 탭을 엶
pub fn tab_hover(x: f64, y: f64) {
    let tab = doc().element_from_point(x as f32, y as f32).and_then(|e| e.closest("#tabs .tab[data-tab]").ok().flatten());
    for t in qa("#tabs .tab.hov") { if Some(&t) != tab.as_ref() { cls(&t, "hov", false); } }
    let Some(tab) = tab else { HOVER.with(|h| *h.borrow_mut() = None); return };
    let name = data(&tab, "tab");
    if name == "info" { return; }
    let cur = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    if cur == name { return; }
    cls(&tab, "hov", true);
    let fire = HOVER.with(|h| {
        let mut h = h.borrow_mut();
        match h.as_ref() {
            Some((n, t0)) if *n == name => now_ms() - t0 > 450.0,
            _ => { *h = Some((name.clone(), now_ms())); false }
        }
    });
    if fire { HOVER.with(|h| *h.borrow_mut() = None); cls(&tab, "hov", false); he(&tab).click(); }
}
/// 칸을 다른 쪽 위로 끌 때 보이는 자리 표시
pub fn mv_ghost_clear() { for g in qa(".mvghost") { g.remove(); } }

/// 칸의 지금 글자 크기 (칸 값 · 스타일 → 처음 크기)
pub(crate) fn fs_now(a: &App, k: &str) -> f64 {
    super::v269::sty_opt(a, k).as_ref().and_then(|s| s["fs"].as_f64()).or_else(|| blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).map(|t| data(&t, "fs0")).and_then(|s| s.trim_end_matches("pt").parse().ok())).unwrap_or(7.5)
}
// ───────────────────────── 한 가지 일 (메뉴 · 도구줄 · 단축키가 같이 씀) ─────────────────────────
pub fn act(act: &str) {
    match act {
        "copy" => copy_sel(false),
        "cut" => copy_sel(true),
        "lookc" => fitx::copy_look(),
        "lookp" => fitx::paste_look(),
        "del" => del_sel(),
        "rotl" => turn::turn(-1),
        "rotr" => turn::turn(1),
        "rot180" => turn::turn(2),
        "group" => grp::group(),
        "ungroup" => grp::ungroup(),
        "reg" => grp::register(),
        "gridin" => super::v269::click("snap"),
        "gridout" => super::v269::click("free"),
        "paste" => paste_menu(None),
        "font" => open_dlg("font"),
        "para" => open_dlg("para"),
        "prop" => with(|a| { if a.mode == Mode::View { a.set_mode(Mode::Blk); } side_tab("sel"); }).unwrap_or(()),
        "front" | "up" | "down" | "back" => with(|a| {
            let Some(k) = a.sel.clone() else { return };
            // v2.6.20 여러 칸 · 그룹이면 함께 (잠긴 칸은 빼고, 고른 칸이 있는 페이지에서)
            let p = a.page_of(&k);
            let ks: Vec<String> = multi::targets(a).into_iter().filter(|x| a.page_of(x) == p && matches!(hub::lock_of(&a.s, x, p), "자유" | "꾸밈만")).collect();
            if ks.is_empty() { toast(super::words::lock_move_toast(hub::lock_of(&a.s, &k, p))); return; }
            a.snap();
            let msg = a.z_move(&ks, act);
            if msg.starts_with("이미") || msg.ends_with("없습니다") { a.undo.pop(); }
            a.render_all(); a.save(); kan::draw_prop(a);
            toast(&msg);
        }).unwrap_or(()),
        "fs+" | "fs-" => with(|a| {
            // v2.6.20 여러 칸이면 저마다 제 크기에서 0.5pt씩 (모두 같은 크기로 만들지 않음)
            let up = act == "fs+";
            let n = multi::targets(a).len();
            if n == 0 { return; }
            let mut last = 0.0;
            kan::prop_change(a, |a, k| { last = (fs_now(a, k) + if up { 0.5 } else { -0.5 }).clamp(4.0, 40.0); edfix::set_fs(a, k, last); });
            kan::draw_prop(a);
            toast(&if n > 1 { wdock::fs_many(n, up) } else { wdock::fs_one(last) });
        }).unwrap_or(()),
        x if x.starts_with("dock:") => { dock::act(x); }
        x if x.starts_with("pick:") => { let k = x[5..].to_string(); with(|a| { a.select(&k); side_tab("sel"); }); }
        _ => {}
    }
}
/// 오른쪽 패널 탭 (그림 · 칸 넣기 · 고른 칸 · 판)
pub fn side_tab(t: &str) {
    if let Some(b) = doc().body() { b.set_attribute("data-st", t).ok(); }
    for e in qa("#side .sd-tabs button") { cls(&e, "on", data(&e, "st") == t); }
}

// ───────────────────────── 오른쪽 클릭 메뉴 ─────────────────────────
fn close_ctx() { if let Some(m) = q("#ctx") { cls(&m, "on", false); } }
fn open_ctx(x: f64, y: f64, k: Option<String>, p: Option<usize>) {
    let Some(m) = q("#ctx") else { return };
    let info = with(|a| {
        let has_clip = a.clip.is_some();
        let k = k.filter(|k| a.live(k));
        let txt_ok = k.as_ref().map(|k| !is_pick(&a.kind_of(k)) || blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).is_some()).unwrap_or(false);
        // 누른 자리에 겹친 칸들 (위 → 아래)
        let mut stack: Vec<(String, String)> = vec![];
        if let Some(p) = p {
            let st = a.stack(p);
            for kk in st.iter().rev() {
                if let Some(e) = blk(kk) {
                    let r = e.get_bounding_client_rect();
                    if x >= r.left() && x <= r.right() && y >= r.top() && y <= r.bottom() {
                        let lab = a.s.lab.get(kk).cloned().unwrap_or_else(|| if is_orig(kk) { sv(&a.ob(kk)["label"]) } else { a.s.add.get(kk).map(|x| x.label.clone()).unwrap_or_default() });
                        stack.push((kk.clone(), if lab.is_empty() { kn(&a.kind_of(kk)).to_string() } else { lab }));
                    }
                }
            }
        }
        // v2.6.16 그림 돌리기 · 그룹을 할 수 있는지
        let ts = multi::targets(a);
        let pic = k.as_ref().map(|k| a.img_of(k).is_some() || a.s.dat.get(k).map(|d| d["칸"].as_array().map(|v| v.iter().any(|p| p["src"].is_string())).unwrap_or(false)).unwrap_or(false)).unwrap_or(false);
        let gp = (ts.len() > 1, ts.iter().any(|k| !grp::members(a, k).is_empty()));
        (k, has_clip, txt_ok, stack, pic, gp)
    });
    let Some((k, has_clip, txt_ok, stack, pic, gp)) = info else { return };
    let it = |act: &str, lab: &str, key: &str, on: bool| format!(r#"<div class="ci{}" data-act="{}"><span>{}</span><kbd>{}</kbd></div>"#, if on { "" } else { " off" }, act, lab, key);
    let mut h = String::new();
    if k.is_some() {
        h += &it("prop", "개체 속성…", "", true);
        h += &it("font", "글자 모양…", "Alt+L", txt_ok);
        h += &it("para", "문단 모양…", "Alt+T", txt_ok);
        h += r#"<div class="cs"></div>"#;
        h += &it("cut", "잘라내기", "Ctrl+X", true);
        h += &it("copy", "복사하기", "Ctrl+C", true);
        h += &it("lookc", super::words::LOOK_COPY, "Ctrl+Alt+C", true);
        h += &it("lookp", super::words::LOOK_PASTE, "Ctrl+Alt+V", fitx::has_look());
    }
    h += &it("paste", "붙여넣기 (놓을 자리 고르기)", "Ctrl+V", true);
    if k.is_some() {
        h += &it("del", "지우기", "Delete", true);
        h += r#"<div class="cs"></div>"#;
        h += &it("front", "맨 앞으로", "Ctrl+Shift+]", true);
        h += &it("up", "앞으로", "Ctrl+]", true);
        h += &it("down", "뒤로", "Ctrl+[", true);
        h += &it("back", "맨 뒤로", "Ctrl+Shift+[", true);
        if pic {
            h += r#"<div class="cs"></div>"#;
            h += &it("rotl", super::words::TURN_L, "", true);
            h += &it("rotr", super::words::TURN_R, "", true);
            h += &it("rot180", super::words::TURN_180, "", true);
        }
        h += r#"<div class="cs"></div>"#;
        h += &it("group", super::words::GP_DO, "Ctrl+G", gp.0);
        h += &it("ungroup", super::words::GP_UNDO, "Ctrl+Alt+G", gp.1);
        h += &it("reg", super::words::REG_DO, "Ctrl+Shift+G", true);
    }
    if stack.len() > 1 {
        h += r#"<div class="cs"></div><div class="ch">이 자리에 겹친 칸 (위 → 아래)</div>"#;
        for (kk, lab) in &stack { h += &format!(r#"<div class="ci{}" data-act="pick:{}"><span>{}</span><kbd></kbd></div>"#, if Some(kk) == k.as_ref() { " cur" } else { "" }, esc(kk), esc(lab)); }
    }
    // 페이지 차례 (PAS로 연 화면에서)
    if let (Some(p), true) = (p, pg::server()) {
        h += r#"<div class="cs"></div><div class="ch">이 페이지</div>"#;
        for (op, lab) in [("up", "페이지 앞으로 (위로)"), ("down", "페이지 뒤로 (아래로)"), ("new", "뒤에 새 페이지"), ("dup", "페이지 복제"), ("del", "페이지 빼기…"), ("list", "페이지 차례…")] { h += &it(&format!("pg:{}", op), lab, "", true); }
        m.set_attribute("data-pp", &p.to_string()).ok();
    }
    let _ = has_clip;
    m.set_inner_html(&h);
    m.set_attribute("data-x", &x.to_string()).ok();
    m.set_attribute("data-y", &y.to_string()).ok();
    cls(&m, "on", true);
    let (w, hh) = (win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0), win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0));
    let r = m.get_bounding_client_rect();
    css(&m, "left", &format!("{}px", x.min(w - r.width() - 6.0).max(4.0)));
    css(&m, "top", &format!("{}px", y.min(hh - r.height() - 6.0).max(4.0)));
}

// ───────────────────────── 글자 모양 · 문단 모양 ─────────────────────────
fn close_dlg() { if let Some(d) = q("#dlg") { cls(&d, "on", false); } DLG.with(|x| *x.borrow_mut() = None); }
fn open_dlg(kind: &str) {
    let Some(d) = q("#dlg") else { return };
    let Some((st, lab, fs0, fg0)) = with(|a| {
        let k = a.sel.clone().filter(|k| a.live(k))?;
        let lab = a.s.lab.get(&k).cloned().unwrap_or_else(|| if is_orig(&k) { sv(&a.ob(&k)["label"]) } else { a.s.add.get(&k).map(|x| x.label.clone()).unwrap_or_default() });
        let tx = blk(&k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten());
        let fs0 = tx.as_ref().map(|t| data(t, "fs0")).and_then(|s| s.trim_end_matches("pt").parse::<f64>().ok()).unwrap_or(7.5);
        let fg0 = if a.kind_of(&k) == "role" { "#FFFFFF" } else { "#1B272B" };
        Some((super::v269::sty_opt(a, &k).unwrap_or(json!({})), lab, fs0, fg0.to_string()))
    }).flatten() else { toast("먼저 칸을 한 번 눌러 고르세요"); return };
    let ck = |key: &str| if st[key].as_bool().unwrap_or(false) { " checked" } else { "" };
    let h = if kind == "font" {
        let ff = st["ff"].as_str().unwrap_or("");
        let fo = super::style::font_options(ff); // 자주 쓰는 글꼴 + 글꼴 더 보기 (v2.6.3 E11)
        format!(r#"<div class="dh">글자 모양 <small>{}</small></div>
<div class="dg"><label>크기<span><input type="number" id="dFs" step="0.5" min="4" max="40" value="{}"> pt</span></label>
<label>글꼴<select id="dFf">{}</select></label>
<label>글자 색<input type="color" id="dFg" value="{}"></label>
<label>자간<span><input type="number" id="dLs" step="1" min="-20" max="60" value="{}"> %</span></label></div>
<div class="dc"><label><input type="checkbox" id="dFw"{}> <b>굵게</b></label><label><input type="checkbox" id="dFi"{}> <i>기울임</i></label><label><input type="checkbox" id="dFu"{}> <u>밑줄</u></label></div>
<div class="dp" id="dPrev" style="background:{}">가나다라 ABC 123 — 미리 보기</div>
<div class="db"><button id="dOk" class="pri">설정 (Enter)</button><button id="dNo">취소 (Esc)</button></div>"#,
            esc(&lab), st["fs"].as_f64().unwrap_or(fs0), fo, st["fg"].as_str().unwrap_or(&fg0), st["ls"].as_f64().unwrap_or(0.0), ck("fw"), ck("fi"), ck("fu"), st["bg"].as_str().unwrap_or("#FFFFFF"))
    } else {
        let ta = st["ta"].as_str().unwrap_or("왼쪽");
        let va = st["va"].as_str().unwrap_or("위");
        let rb = |name: &str, cur: &str, opts: &[&str]| opts.iter().map(|o| format!(r#"<label class="rb{}"><input type="radio" name="{}" value="{}"{}>{}</label>"#, if *o == cur { " on" } else { "" }, name, o, if *o == cur { " checked" } else { "" }, o)).collect::<String>();
        format!(r#"<div class="dh">문단 모양 <small>{}</small></div>
<div class="dr"><span>정렬</span>{}</div>
<div class="dr"><span>세로</span>{}</div>
<div class="dg"><label>줄 간격<span><input type="number" id="dLh" step="5" min="80" max="300" value="{}"> %</span></label>
<label>안쪽 여백<span><input type="number" id="dPd" step="0.5" min="0" max="20" value="{}"> mm</span></label>
<label>첫 줄 들여쓰기<span><input type="number" id="dTi" step="0.5" min="-20" max="20" value="{}"> mm</span></label></div>
<div class="db"><button id="dOk" class="pri">설정 (Enter)</button><button id="dNo">취소 (Esc)</button></div>"#,
            esc(&lab), rb("dTa", ta, &["왼쪽", "가운데", "오른쪽", "양쪽"]), rb("dVa", va, &["위", "가운데", "아래"]),
            st["lh"].as_f64().unwrap_or(138.0), st["pd"].as_f64().unwrap_or(1.4), st["ti"].as_f64().unwrap_or(0.0))
    };
    d.set_inner_html(&h);
    cls(&d, "on", true);
    DLG.with(|x| *x.borrow_mut() = Some(kind.to_string()));
    TOUCH.with(|t| t.borrow_mut().clear());
    preview();
}
fn ival(id: &str) -> String { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default() }
fn ichk(id: &str) -> bool { q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false) }
fn radio(name: &str) -> String { q(&format!("input[name=\"{}\"]:checked", name)).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default() }
fn preview() {
    let Some(p) = q("#dPrev") else { return };
    css(&p, "font-size", &format!("{}pt", ival("#dFs").parse::<f64>().unwrap_or(9.0).max(6.0) * 1.4));
    let ff = q("#dFf").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| s.value()).unwrap_or_default();
    css(&p, "font-family", &if ff.is_empty() { "inherit".into() } else { format!("'{}', sans-serif", ff) });
    css(&p, "color", &ival("#dFg"));
    css(&p, "letter-spacing", &format!("{}em", ival("#dLs").parse::<f64>().unwrap_or(0.0) / 100.0));
    css(&p, "font-weight", if ichk("#dFw") { "700" } else { "400" });
    css(&p, "font-style", if ichk("#dFi") { "italic" } else { "normal" });
    css(&p, "text-decoration", if ichk("#dFu") { "underline" } else { "none" });
}
fn apply_dlg() {
    let Some(kind) = DLG.with(|x| x.borrow().clone()) else { return };
    let num = |id: &str| ival(id).parse::<f64>().ok();
    let mut set: Vec<(&str, Value)> = vec![];
    if kind == "font" {
        let ff = q("#dFf").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| s.value()).unwrap_or_default();
        set.push(("fs", num("#dFs").map(|v| json!(v.clamp(4.0, 40.0))).unwrap_or(Value::Null)));
        set.push(("ff", if ff.is_empty() { Value::Null } else { json!(ff) }));
        set.push(("fg", json!(ival("#dFg"))));
        set.push(("ls", num("#dLs").filter(|v| *v != 0.0).map(|v| json!(v)).unwrap_or(Value::Null)));
        set.push(("fw", if ichk("#dFw") { json!(true) } else { Value::Null }));
        set.push(("fi", if ichk("#dFi") { json!(true) } else { Value::Null }));
        set.push(("fu", if ichk("#dFu") { json!(true) } else { Value::Null }));
    } else {
        let ta = radio("dTa");
        let va = radio("dVa");
        set.push(("ta", if ta.is_empty() || ta == "왼쪽" { Value::Null } else { json!(ta) }));
        set.push(("va", if va.is_empty() || va == "위" { Value::Null } else { json!(va) }));
        set.push(("lh", num("#dLh").filter(|v| (*v - 138.0).abs() > 0.01).map(|v| json!(v)).unwrap_or(Value::Null)));
        set.push(("pd", num("#dPd").filter(|v| (*v - 1.4).abs() > 0.01).map(|v| json!(v)).unwrap_or(Value::Null)));
        set.push(("ti", num("#dTi").filter(|v| *v != 0.0).map(|v| json!(v)).unwrap_or(Value::Null)));
    }
    close_dlg();
    // v2.6.20 만지지 않은 값은 그대로 둠 (굵게만 켰는데 크기 · 색까지 덮어쓰지 않게)
    let id = |key: &str| match key { "fs" => "dFs", "ff" => "dFf", "fg" => "dFg", "ls" => "dLs", "fw" => "dFw", "fi" => "dFi", "fu" => "dFu", "ta" => "dTa", "va" => "dVa", "lh" => "dLh", "pd" => "dPd", _ => "dTi" };
    set.retain(|(key, _)| TOUCH.with(|t| t.borrow().contains(id(key))));
    if set.is_empty() { toast(wdock::DLG_NONE); return; }
    with(|a| {
        kan::prop_change(a, |a, k| { for (key, v) in set.iter().cloned() { edfix::set_look(a, k, key, v); } });
        kan::draw_prop(a);
    });
    toast(if kind == "font" { "글자 모양을 바꿨습니다" } else { "문단 모양을 바꿨습니다" });
}

// ───────────────────────── 떠 있는 도구줄 ─────────────────────────
pub fn update_ftb(a: &App) {
    handles::draw(a);
    let Some(f) = q("#ftb") else { return };
    let show = a.mode != Mode::View && a.placing.is_none() && a.drag.is_none() && !cline::pointing(); // 명령이 점을 묻는 동안은 숨김
    let el = a.sel.as_ref().filter(|k| a.live(k)).and_then(|k| blk(k));
    let Some(el) = el.filter(|_| show) else { cls(&f, "on", false); return };
    let r = el.get_bounding_client_rect();
    if r.width() < 1.0 { cls(&f, "on", false); return; }
    // v2.6.21 고른 것의 종류에 맞는 단추만 (fbar.rs)
    let h = fbar::html(a);
    if FTB.with(|x| *x.borrow() != h) || f.child_element_count() == 0 { f.set_inner_html(&h); FTB.with(|x| *x.borrow_mut() = h); }
    cls(&f, "on", true);
    let hh = q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0);
    let fr = f.get_bounding_client_rect();
    let side_w = if dock::is_float() { None } else { q("#side") }.map(|s| s.get_bounding_client_rect().width()).unwrap_or(0.0);
    let vw = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0);
    let mut top = r.top() - fr.height() - if q("#hnd.on").is_some() { 36.0 } else { 6.0 }; // 돌리기 손잡이 위로
    if top < hh + 4.0 { top = (r.bottom() + 6.0).min(win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0) - fr.height() - 4.0); }
    let left = r.left().min(vw - side_w - fr.width() - 8.0).max(4.0);
    // v2.6.21 옮겨 둔 자리가 있으면 거기 (화면 밖으로는 못 나감)
    let (left, top) = fbar::place().map(|(x, y)| (x.min(vw - fr.width() - 4.0).max(4.0), y.min(win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0) - fr.height() - 4.0).max(hh + 4.0))).unwrap_or((left, top));
    css(&f, "left", &format!("{}px", left));
    css(&f, "top", &format!("{}px", top));
}

// ───────────────────────── 이어 붙이기 ─────────────────────────
pub fn wire() {
    let body = doc().body().unwrap();
    for (id, c) in [("ctx", ""), ("dlg", ""), ("ftb", "")] { let e = create("div", c); e.set_id(id); body.append_child(&e).ok(); }
    let d: web_sys::EventTarget = doc().into();
    // 오른쪽 클릭
    listen::<MouseEvent>(&d, "contextmenu", None, |e| {
        let t = e.target();
        if closest(&t, "#side, header.top, #ctx, #dlg, #ftb, #outPop, #savePop, #loadPop, [contenteditable=\"true\"], input, textarea").is_some() { return; }
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        if with(|a| a.placing.is_some()).unwrap_or(false) { e.prevent_default(); stop_placing(); toast("붙여넣기를 그만뒀습니다"); return; }
        let sh = closest(&t, ".sheet[data-p]");
        let Some(sh) = sh else { return };
        e.prevent_default();
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let k = closest(&t, ".blk[data-k]:not(.gone)").map(|b| data(&b, "k"));
        with(|a| {
            if a.mode == Mode::View { a.set_mode(Mode::Blk); }
            match &k { Some(k) => if multi::targets(a).len() < 2 || !multi::targets(a).contains(k) { if a.mode == Mode::Blk { grp::pick(a, k) } else { a.select(k) } }, None => a.set_cur(p) }
        });
        open_ctx(x, y, k, Some(p));
    });
    if let Some(m) = q("#ctx") {
        listen::<MouseEvent>(&m, "click", None, |e| {
            let Some(it) = closest(&e.target(), ".ci[data-act]") else { return };
            if has(&it, "off") { return; }
            let a = data(&it, "act");
            let at = q("#ctx").map(|m| (data(&m, "x").parse::<f64>().unwrap_or(0.0), data(&m, "y").parse::<f64>().unwrap_or(0.0)));
            close_ctx();
            if let Some(op) = a.strip_prefix("pg:") { if op == "list" { pg::open(); } else if let Some(p) = q("#ctx").and_then(|m| data(&m, "pp").parse().ok()) { pg::page_op(p, op); } }
            else if a == "paste" { paste_menu(at); } else { act(&a); }
        });
    }
    listen::<PointerEvent>(&d, "pointerdown", None, |e| {
        if closest(&e.target(), "#ctx").is_none() { close_ctx(); }
    });
    // 떠 있는 도구줄
    if let Some(f) = q("#ftb") {
        listen::<MouseEvent>(&f, "click", None, |e| {
            let t = e.target();
            if let Some(sw) = closest(&t, "[data-swbg]") { let c = data(&sw, "swbg"); with(|a| { kan::set_bg(a, &c); update_ftb(a); }); return; }
            if let Some(b) = closest(&t, "[data-act]") { act(&data(&b, "act")); }
        });
    }
    let re = || { with(|a| update_ftb(a)); };
    listen::<web_sys::Event>(win().as_ref(), "scroll", Some(true), move |_| re());
    listen::<web_sys::Event>(win().as_ref(), "resize", None, move |_| re());
    // 글자 · 문단 창
    if let Some(dl) = q("#dlg") {
        listen::<MouseEvent>(&dl, "click", None, |e| {
            let t = e.target();
            if closest(&t, "#dOk").is_some() { apply_dlg(); } else if closest(&t, "#dNo").is_some() { close_dlg(); }
            if let Some(rb) = closest(&t, "label.rb") { if let Some(r) = rb.parent_element() { for l in qa_in(&r, "label.rb") { cls(&l, "on", l.is_same_node(Some(&rb))); } } }
        });
        let note = |e: &web_sys::Event| if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { TOUCH.with(|x| { let mut x = x.borrow_mut(); x.insert(t.id()); x.insert(t.get_attribute("name").unwrap_or_default()); }); };
        listen::<web_sys::Event>(&dl, "input", None, move |e| { note(&e); preview(); });
        listen::<web_sys::Event>(&dl, "change", None, move |e| { note(&e); preview(); });
    }
    // 붙여넣기 (Ctrl+V · 윈도우에서 복사한 그림 · 글)
    listen::<web_sys::ClipboardEvent>(&d, "paste", None, |e| {
        let t = e.target();
        // 비어 있는 명령어 창은 늘 포커스를 갖고 있으므로 칸 붙여넣기로 받음 (cline이 그때만 기본 일을 막아 둠)
        let cl = e.default_prevented() && closest(&t, "#clIn").is_some();
        if !cl && closest(&t, "input, textarea, select, [contenteditable=\"true\"]").is_some() { return; }
        let Some(dt) = e.clipboard_data() else { return };
        let files: Vec<web_sys::File> = file_list(dt.files()).into_iter().filter(|f| f.type_().starts_with("image/")).collect();
        let text = dt.get_data("text/plain").unwrap_or_default();
        // v2.6.13 엑셀 표 → 고른 칸에 표로 (엑셀은 그림도 함께 실어 보내므로 그림보다 먼저)
        let html = dt.get_data("text/html").unwrap_or_default();
        if !html.is_empty() && super::xlp::try_paste(&html) { e.prevent_default(); return; }
        if html.is_empty() && super::xlp::try_paste_text(&text) { e.prevent_default(); return; } // 03-11 탭으로 나뉜 글
        e.prevent_default();
        if !files.is_empty() {
            spawn_local(async move {
                let ids = add_files(files).await;
                if let Some(id) = ids.first() { if let Some(c) = with(|a| img_clip(a, id)) { start_placing(c, None); } }
            });
            return;
        }
        let mine = with(|a| a.clip.clone()).flatten();
        if text.starts_with("PAS-칸") || (text.trim().is_empty() && mine.is_some()) {
            match mine { Some(c) => start_placing(c, None), None => toast("복사한 칸이 이 화면에 없습니다 (다른 시안 창에서 복사한 칸은 그 창에서 붙여 넣어 주세요)") }
            return;
        }
        if !text.trim().is_empty() { start_placing(txt_clip(&text), None); return; }
        toast("붙여 넣을 것이 없습니다");
    });
}
/// 단축키 — 처리했으면 true
pub fn key(e: &KeyboardEvent) -> bool {
    let k = e.key();
    let ctrl = e.ctrl_key() || e.meta_key();
    if DLG.with(|x| x.borrow().is_some()) {
        if k == "Escape" { close_dlg(); return true; }
        if k == "Enter" { apply_dlg(); return true; }
        return false;
    }
    if k == "Escape" {
        if with(|a| a.placing.is_some()).unwrap_or(false) { stop_placing(); toast("붙여넣기를 그만뒀습니다"); return true; }
        if q("#ctx.on").is_some() { close_ctx(); return true; }
        if grp::leave() { return true; }
        return false;
    }
    if ctrl && !e.alt_key() && e.code() == "KeyH" { find::open(); return true; }
    let editing = with(|a| a.mode != Mode::View).unwrap_or(false);
    let has_sel = with(|a| a.sel.as_ref().map(|k| a.live(k)).unwrap_or(false)).unwrap_or(false);
    // v2.6.16 그룹 · 칸 등록 (보기 방식에서도 브라우저의 「다음 찾기」가 뜨지 않게 여기서 받음)
    if ctrl && e.code() == "KeyG" { if e.repeat() { return true; } act(if e.alt_key() { "ungroup" } else if e.shift_key() { "reg" } else { "group" }); return true; }
    if ctrl && e.alt_key() && has_sel && editing && e.code() == "KeyC" { fitx::copy_look(); return true; }
    if ctrl && e.alt_key() && has_sel && editing && e.code() == "KeyV" { fitx::paste_look(); return true; }
    if ctrl && (k == "c" || k == "C") && has_sel && editing {
        let has_text = win().get_selection().ok().flatten().map(|s| !s.is_collapsed()).unwrap_or(false);
        if has_text { return false; }
        copy_sel(false); return true;
    }
    if ctrl && (k == "x" || k == "X") && has_sel && editing { copy_sel(true); return true; }
    if has_sel && editing && num::lost(e) { return true; } // v2.6.20 패널에서 값을 고치던 글쇠
    if (k == "Delete" || k == "Backspace") && has_sel && editing { del_sel(); return true; }
    if ctrl && has_sel && editing && (k == "]" || k == "}" || e.code() == "BracketRight") { act(if e.shift_key() { "front" } else { "up" }); return true; }
    if ctrl && has_sel && editing && (k == "[" || k == "{" || e.code() == "BracketLeft") { act(if e.shift_key() { "back" } else { "down" }); return true; }
    if e.alt_key() && has_sel && (e.code() == "KeyL") { act("font"); return true; }
    if e.alt_key() && has_sel && (e.code() == "KeyT") { act("para"); return true; }
    // 화살표 = 고른 칸을 한 칸씩 옮기기 (Shift = 크기)
    if has_sel && editing && !ctrl && k.starts_with("Arrow") {
        with(|a| {
            let Some(kk) = a.sel.clone() else { return };
            // v2.6.14 mm 자리 칸 · 여러 칸: 0.5mm씩 (Alt = 0.1mm · Shift = 크기)
            let ts = multi::targets(a);
            if ts.len() > 1 || a.s.mm.contains_key(&kk) {
                let st = if e.alt_key() { 0.1 } else { 0.5 };
                let (dx, dy) = match k.as_str() { "ArrowLeft" => (-st, 0.0), "ArrowRight" => (st, 0.0), "ArrowUp" => (0.0, -st), _ => (0.0, st) };
                a.snap();
                if multi::nudge(a, &ts, dx, dy, e.shift_key()) == 0 { a.undo.pop(); toast(super::words::lock_move_toast("잠김")); return; }
                a.render_all(); a.save(); kan::draw_prop(a);
                return;
            }
            let mut g = a.s.geo[&kk];
            let (dx, dy) = match k.as_str() { "ArrowLeft" => (-1, 0), "ArrowRight" => (1, 0), "ArrowUp" => (0, -1), _ => (0, 1) };
            if e.shift_key() { g[1] = dragx::bound(g[1] + dx, 1, a.g.cols - g[0]); g[3] = dragx::bound(g[3] + dy, 1, a.g.rows - g[2]); }
            else { g[0] = dragx::bound(g[0] + dx, 0, a.g.cols - g[1]); g[2] = dragx::bound(g[2] + dy, 0, a.g.rows - g[3]); }
            if a.s.geo[&kk] == g { return; }
            a.snap(); a.s.geo.insert(kk.clone(), g); a.render_all(); a.save(); kan::draw_prop(a);
        });
        return true;
    }
    false
}
