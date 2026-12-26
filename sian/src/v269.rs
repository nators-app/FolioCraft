//! v2.6.9 화면: 칸 스타일 · 밀리미터 자리 · 칸 이름표 (작가공방 검증 「v2.6.9 칸 스타일 · 밀리미터 자리 · 칸 이름표」 승인)
//! - 칸 스타일: 통합정보.칸스타일 {이름: 꾸밈 값}, 칸 꾸밈 ks = 스타일 이름. 실제 모양 = 스타일 위에 칸 값 (pas_core::doc::sty_merge)
//!   스타일을 고치면 그 스타일을 쓰는 칸이 모두 함께 바뀜. 「새 스타일」은 지금 칸 값을 옮겨 적어 만들고 붙임
//! - 밀리미터 자리: St.mm [x, y, 너비, 높이] — 격자 밖 그 숫자 그대로. 격자 자리(geo)는 가장 가까운 칸으로 같이 둠(옛 도구용)
//! - 이름표: St.tag — 명령에서 칸을 부르는 이름 (보이는 이름과 따로, 하나뿐)
//! 화면 글은 words.rs 에만.
use super::*;
use super::words as w;

type Orig = (BTreeMap<String, [f64; 4]>, BTreeMap<String, String>);
thread_local! { static ORIG: RefCell<Orig> = RefCell::new(Default::default()); }

/// 배치표에 굳어 있던 mm 자리 · 이름표 → 처음 값
pub fn init(plan: &Value) {
    let (mut mm, mut tag) = (BTreeMap::new(), BTreeMap::new());
    for (pi, pg) in plan["쪽"].as_array().into_iter().flatten().enumerate() {
        for (bi, b) in pg["블록"].as_array().into_iter().flatten().enumerate() {
            let k = format!("{}_{}", pi, bi);
            if let Some(m) = pas_core::doc::mm_of(&b["mm"]) { mm.insert(k.clone(), m); }
            if let Some(t) = b["이름표"].as_str().filter(|t| !t.is_empty()) { tag.insert(k, t.to_string()); }
        }
    }
    ORIG.with(|o| *o.borrow_mut() = (mm, tag));
}
pub fn orig() -> Orig { ORIG.with(|o| o.borrow().clone()) }
pub fn edited(a: &App, k: &str) -> bool { ORIG.with(|o| { let o = o.borrow(); a.s.mm.get(k) != o.0.get(k) }) }

// ───── 자리 ─────
/// 칸 실제 자리 mm [x, y, 너비, 높이]
pub fn rect(a: &App, k: &str) -> [f64; 4] {
    if let Some(m) = a.s.mm.get(k) { return *m; }
    let g = a.s.geo.get(k).copied().unwrap_or([0, 1, 0, 1]);
    [a.g.x(g[0]), a.g.y(g[2]), a.g.ww(g[1]), a.g.hh(g[3])]
}
/// 쪽 위에 지금 보이는 자리 mm (격자 칸은 머리 높이를 바꾼 쪽에서 위아래가 조금 달라짐)
pub fn seen(a: &App, k: &str) -> [f64; 4] {
    let r = rect(a, k);
    if a.s.mm.contains_key(k) { return r; }
    let (y, h) = hd::yfix(a, a.page_of(k), r[1], r[3]);
    [r[0], y, r[2], h]
}
/// 칸들을 격자에 넣기(on) · 격자에서 빼기(지금 보이는 자리 그대로 mm로) — 바꾼 수, 잠긴 수 (v2.6.16)
pub fn grid_put(a: &mut App, ks: &[String], on: bool) -> (usize, usize) {
    let (mut n, mut lk) = (0, 0);
    for k in ks {
        if a.s.mm.contains_key(k) != on { continue; }
        if hub::lock_of(&a.s, k, a.page_of(k)) != "자유" { lk += 1; continue; }
        let r = seen(a, k);
        if on {
            let p = a.page_of(k);
            let (y0, y1) = (hd::unfix_y(a, p, r[1]), hd::unfix_y(a, p, r[1] + r[3]));
            a.s.mm.remove(k);
            let g = snap(a, [r[0], y0, r[2], y1 - y0]);
            a.s.geo.insert(k.clone(), g);
        } else {
            a.s.mm.insert(k.clone(), r.map(|v| (v * 100.0).round() / 100.0));
        }
        n += 1;
    }
    (n, lk)
}
/// mm → 가장 가까운 격자 자리 (core Grid::snap 과 같은 식)
pub fn snap(a: &App, m: [f64; 4]) -> [i64; 4] {
    let g = &a.g;
    let c = ((m[0] - g.ml) / (g.cw + g.gut)).round().clamp(0.0, (g.cols - 1) as f64) as i64;
    let r = ((m[1] - g.mt) / (g.rh + g.rgut)).round().clamp(0.0, (g.rows - 1) as f64) as i64;
    let n = ((m[2] + g.gut) / (g.cw + g.gut)).round().clamp(1.0, (g.cols - c) as f64) as i64;
    let h = ((m[3] + g.rgut) / (g.rh + g.rgut)).round().clamp(1.0, (g.rows - r) as f64) as i64;
    [c, n, r, h]
}

// ───── 칸 스타일 ─────
pub fn styles() -> Value { let s = info::set_now()["칸스타일"].clone(); if s.is_object() { s } else { json!({}) } }
fn put_styles(v: Value) { info::set_put("칸스타일", v); }
/// 실제 꾸밈 (스타일 위에 칸 값)
pub fn sty(a: &App, k: &str) -> Value { pas_core::doc::sty_merge(&a.s.sty.get(k).cloned().unwrap_or(Value::Null), &styles()) }
/// 칸 꾸밈이 있을 때만 (없으면 None — 옛 a.s.sty.get 자리에)
pub fn sty_opt(a: &App, k: &str) -> Option<Value> { if a.s.sty.contains_key(k) { Some(sty(a, k)) } else { None } }
/// 스타일에 옮겨 적을 값 (앞뒤 순서 · 스타일 이름은 빼고)
fn snapshot(a: &App, k: &str) -> Value {
    let mut st = sty(a, k);
    if let Some(o) = st.as_object_mut() { for x in pas_core::doc::STY_NOT_STYLE { o.remove(x); } o.retain(|_, v| !v.is_null()); }
    st
}
fn users(a: &App, name: &str) -> Vec<String> { a.s.sty.iter().filter(|(k, s)| s["ks"].as_str() == Some(name) && a.live(k)).map(|(k, _)| k.clone()).collect() }
/// 칸 값 가운데 스타일이 정한 열쇠 (= 칸만 다른 꾸밈)
fn own_over(a: &App, k: &str) -> Vec<String> {
    let st = a.s.sty.get(k).cloned().unwrap_or(Value::Null);
    let Some(def) = st["ks"].as_str().and_then(|n| styles().get(n).cloned()) else { return vec![] };
    st.as_object().map(|o| o.keys().filter(|x| x.as_str() != "ks" && x.as_str() != "z" && x.as_str() != "gp" && x.as_str() != "cn" && def.get(x.as_str()).is_some()).cloned().collect()).unwrap_or_default()
}
fn strip_own(a: &mut App, k: &str, def: &Value) {
    let mut st = a.s.sty.get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
    if let (Some(o), Some(d)) = (st.as_object_mut(), def.as_object()) { for x in d.keys() { o.remove(x); } }
    a.s.sty.insert(k.into(), st);
}
fn auto_name(cur: &Value) -> String { (1..).map(|i| format!("스타일 {}", i)).find(|n| cur.get(n).is_none()).unwrap() }

// ───── 이름표 ─────
/// 칸 이름에서 저절로 짓는 이름표 (겹칠 때 붙는 번호는 빼고)
pub fn auto_tag(a: &App, k: &str) -> String {
    let lab = a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() });
    let base = lab.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| *c != '▌').take(30).collect::<String>().trim().to_string();
    if base.is_empty() || pas_core::doc::tag_ok(&base).is_err() { kn(&a.kind_of(k)).to_string() } else { base }
}
/// 이름표 없는 살아 있는 칸에 보이는 이름으로 (겹치면 번호)
pub fn fill_tags(a: &mut App) {
    let keys: Vec<String> = a.s.geo.keys().filter(|k| a.live(k)).cloned().collect();
    let mut used: HashSet<String> = a.s.tag.iter().filter(|(k, _)| a.live(k)).map(|(_, t)| t.clone()).collect();
    let mut fresh = vec![];
    for k in keys {
        if a.s.tag.get(&k).map(|t| !t.is_empty()).unwrap_or(false) { continue; }
        let base = auto_tag(a, &k);
        let t = if used.contains(&base) { (2..).map(|i| format!("{} {}", base, i)).find(|t| !used.contains(t)).unwrap() } else { base };
        used.insert(t.clone());
        fresh.push((k.clone(), t.clone()));
        a.s.tag.insert(k, t);
    }
    log::forget(&fresh);
}
/// 배치표로 굳힐 때 칸에 이름표
pub fn put_tag(a: &App, k: &str, b: &mut Value) {
    match a.s.tag.get(k) { Some(t) => { b["이름표"] = json!(t); } None => { if let Some(o) = b.as_object_mut() { o.remove("이름표"); } } }
}

// ───── 고른 칸 패널 ─────
pub fn panel_html(a: &App, k: &str) -> String {
    let tag = a.s.tag.get(k).cloned().unwrap_or_default();
    let r = seen(a, k);
    let fixed = a.s.mm.contains_key(k);
    let mut h = format!(r#"<div class="pg2 v9tag"><label class="pf2 wide" title="{}">{}<input data-v9i="tag" value="{}"></label></div>"#, w::TAG_TIP, w::TAG_TITLE, esc(&tag));
    h += &format!(r#"<details class="kdat v9mm"{}><summary>{}{}</summary><div class="v9note">{}</div><div class="pg2 mmr">"#, " open", w::MM_TITLE, if fixed { " · 고정" } else { "" }, if fixed { w::MM_NOTE_FIX } else { w::MM_NOTE_GRID });
    let ts = multi::targets(a);
    let (all_in, all_out) = (ts.iter().all(|k| !a.s.mm.contains_key(k)), ts.iter().all(|k| a.s.mm.contains_key(k)));
    h = h.replacen(r#"<div class="pg2 mmr">"#, &format!(r#"<div class="gdsw" role="group"><button class="{}" data-v9="snap" aria-pressed="{}" title="{}">{}</button><button class="{}" data-v9="free" aria-pressed="{}" title="{}">{}</button></div><div class="pg2 mmr">"#,
        if all_in { "on" } else { "" }, all_in, w::MM_SNAP_TIP, w::MM_SNAP, if all_out { "on" } else { "" }, all_out, w::MM_FREE_TIP, w::MM_FREE), 1);
    for (i, (f, t)) in w::MM_FIELDS.iter().enumerate() { h += &format!(r#"<label class="pf2">{}<input type="number" step="0.5" data-v9i="{}" value="{}"><i>mm</i></label>"#, t, f, kan::fmt_mm(r[i])); }
    h += "</div>";
    h += &inner::mode_html();
    h += "</details>";
    // 칸 스타일
    let all = styles();
    let cur = a.s.sty.get(k).and_then(|s| s["ks"].as_str().map(|x| x.to_string())).unwrap_or_default();
    let mut o = format!(r#"<option value=""{}>{}</option>"#, if cur.is_empty() { " selected" } else { "" }, w::KS_NONE);
    if let Some(m) = all.as_object() { for n in m.keys() { o += &format!(r#"<option value="{}"{}>{}</option>"#, esc(n), if *n == cur { " selected" } else { "" }, esc(n)); } }
    h += &format!(r#"<div class="kp-sec">{}</div><div class="pg2 v9ks"><label class="pf2 wide"><select data-v9i="ks">{}</select></label></div>
<div class="pg2 v9ks"><input id="v9Nm" class="v9nm" placeholder="{}"><button class="sdbtn pri" data-v9="new" title="{}">{}</button></div>"#,
        w::KS_TITLE, o, esc(&auto_name(&all)), w::KS_NEW_TIP, w::KS_NEW);
    if !cur.is_empty() {
        let own = own_over(a, k).len();
        h += &format!(r#"<div class="pg2 v9ks"><button class="sdbtn" data-v9="push" title="{}">{}</button>{}<button class="sdbtn warn" data-v9="del" title="{}">{}</button></div><div class="v9note">{}</div>"#,
            w::KS_PUSH_TIP, w::KS_PUSH, if own > 0 { format!(r#"<button class="sdbtn" data-v9="reset" title="{}">{}</button>"#, w::KS_RESET_TIP, w::KS_RESET) } else { String::new() }, w::KS_DEL_TIP, w::KS_DEL, w::ks_users(users(a, &cur).len(), own));
    }
    h
}

/// 패널 단추
pub fn click(act: &str) {
    let nm = q("#v9Nm").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_string()).unwrap_or_default();
    with(|a| {
        let Some(k) = a.sel.clone() else { return };
        match act {
            "snap" | "free" => {
                let on = act == "snap";
                let ks = multi::targets(a);
                a.snap();
                let (n, lk) = grid_put(a, &ks, on);
                if n == 0 { a.undo.pop(); if lk > 0 { toast(w::lock_move_toast("잠김")); } return; }
                a.render_all(); a.save(); kan::draw_prop(a); edit::update_ftb(a);
                toast(&w::mm_toast(on, n, lk));
            }
            "new" => {
                let mut all = styles();
                let name: String = if nm.is_empty() { auto_name(&all) } else { nm.chars().take(30).collect() };
                if all.get(&name).is_some() { toast(&format!("「{}」은(는) 이미 있는 이름입니다 — 다른 이름을 적어 주세요", name)); return; }
                let def = snapshot(a, &k); // 값만 옮겨 적음 (앞 스타일과 이어지지 않음)
                all[&name] = def.clone();
                rec::log(json!({"명령": "칸스타일.정의", "이름": name, "값": def, "바꿈": true}));
                info::rec_snap(a);
                put_styles(all);
                let z = a.s.sty.get(&k).and_then(|s| s.get("z").cloned());
                let mut st = json!({"ks": name});
                if let Some(z) = z { st["z"] = z; }
                a.s.sty.insert(k.clone(), st);
                a.render_all(); a.save(); toast(&w::ks_new_toast(&name));
            }
            "push" => {
                let Some(name) = a.s.sty.get(&k).and_then(|s| s["ks"].as_str().map(|x| x.to_string())) else { return };
                let mut all = styles();
                let def = snapshot(a, &k);
                all[&name] = def.clone();
                rec::log(json!({"명령": "칸스타일.정의", "이름": name, "값": def.clone(), "바꿈": true}));
                info::rec_snap(a);
                put_styles(all);
                strip_own(a, &k, &def);
                let us = users(a, &name);
                let locked = us.iter().filter(|u| hub::lock_of(&a.s, u, a.page_of(u)) != "자유").count();
                a.render_all(); a.save(); toast(&w::ks_push_toast(&name, us.len(), locked));
            }
            "reset" => {
                let Some(def) = a.s.sty.get(&k).and_then(|s| s["ks"].as_str().and_then(|n| styles().get(n).cloned())) else { return };
                a.snap(); strip_own(a, &k, &def); a.render_all(); a.save(); toast(w::KS_RESET_TOAST);
            }
            "del" => {
                let Some(name) = a.s.sty.get(&k).and_then(|s| s["ks"].as_str().map(|x| x.to_string())) else { return };
                info::rec_snap(a);
                let us = users(a, &name);
                for u in &us { let mut st = sty(a, u); if let Some(o) = st.as_object_mut() { o.remove("ks"); } a.s.sty.insert(u.clone(), st); }
                // 잠긴 칸도 모양은 그대로이므로 잠금 검사가 옛 이름으로 되돌리지 않게
                let locked: Vec<String> = us.into_iter().filter(|u| hub::lock_of(&a.s, u, a.page_of(u)) != "자유").collect();
                rec::accept_sty(a, &locked);
                let mut all = styles();
                if let Some(o) = all.as_object_mut() { o.remove(&name); }
                rec::log(json!({"명령": "칸스타일.지움", "이름": name}));
                put_styles(all);
                a.render_all(); a.save(); toast(w::KS_DEL_TOAST);
            }
            _ => {}
        }
        kan::draw_prop(a);
    });
}
/// 패널 칸 바꿈
pub fn change(f: &str, val: &str) {
    with(|a| {
        let Some(k) = a.sel.clone() else { return };
        match f {
            "tag" => {
                let t = val.trim().to_string();
                if pas_core::doc::tag_ok(&t).is_err() || a.live(&t) || is_orig(&t) { toast(w::TAG_BAD); kan::draw_prop(a); return; }
                if a.s.tag.iter().any(|(kk, tt)| *tt == t && *kk != k && a.live(kk)) { toast(w::TAG_SAME); kan::draw_prop(a); return; }
                a.snap(); a.s.tag.insert(k.clone(), t); a.save(); toast(w::TAG_OK);
            }
            "x" | "y" | "w" | "h" => {
                let Ok(v) = val.parse::<f64>() else { kan::draw_prop(a); return };
                let lv = hub::lock_of(&a.s, &k, a.page_of(&k));
                if lv != "자유" { toast(w::lock_move_toast(lv)); kan::draw_prop(a); return; }
                let mut m = seen(a, &k);
                let i = ["x", "y", "w", "h"].iter().position(|x| *x == f).unwrap();
                m[i] = (v * 100.0).round() / 100.0;
                if m[2] < 1.0 || m[3] < 1.0 { kan::draw_prop(a); return; }
                a.snap();
                let was = inner::hold(a, &[k.clone()]);
                a.s.mm.insert(k.clone(), m);
                let g = snap(a, m);
                a.s.geo.insert(k.clone(), g);
                if i > 1 { inner::all(a, &was); }
                a.render_all(); a.save(); toast(w::MM_SET_TOAST); if i > 1 { inner::tell(a, &was); }
            }
            "ks" => {
                kan::prop_change(a, |a, kk| {
                    if val.is_empty() {
                        let mut st = sty(a, kk);
                        if let Some(o) = st.as_object_mut() { o.remove("ks"); }
                        if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(kk); } else { a.s.sty.insert(kk.into(), st); }
                    } else if let Some(def) = styles().get(val).cloned() {
                        strip_own(a, kk, &def);
                        let mut st = a.s.sty.get(kk).cloned().unwrap_or(json!({}));
                        st["ks"] = json!(val);
                        a.s.sty.insert(kk.into(), st);
                    }
                });
                toast(if val.is_empty() { w::KS_OFF_TOAST } else { w::KS_SET_TOAST });
            }
            _ => {}
        }
        kan::draw_prop(a);
    });
}
