//! 색 프리셋 (v2.6.13) — 쪽마다 --c1…--c10 깔기 · 색 고르는 칸 옆 열 색 줄 · 통합정보 8번 「색상 프리셋」 판 · 프로젝트 맨 위 고르기
//!
//! 저장: 통합정보.색프리셋 (모양은 core pal.rs). 칸에는 "$n" (n번 색) — 프리셋을 바꾸면 같은 번호의 색을 받음.
use super::*;
use pas_core::pal as cp;

thread_local! { static BUSY: RefCell<bool> = RefCell::new(false); static CUR: RefCell<usize> = RefCell::new(0); }

pub fn info() -> Value { info::set_now() }
pub fn presets() -> Vec<Value> { let l = cp::list(&info()); if l.is_empty() { vec![cp::fresh("프리셋 1")] } else { l } }
/// 쪽 → 묶음 이름 (P01 · 공통 …)
pub fn bundle_of_page(p: usize) -> String { bundle::all().into_iter().find(|b| b.pages.contains(&p)).map(|b| b.key).unwrap_or_default() }
/// 지금 보고 있는 탭의 묶음 (전체 · 통합정보면 지금 쪽의 묶음)
pub fn cur_bundle() -> String {
    let t = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    if let Some(b) = bundle::all().into_iter().find(|b| b.tab == t) { return b.key; }
    let c = with(|a| a.cur).unwrap_or_else(|| CUR.with(|c| *c.borrow()));
    bundle_of_page(c)
}
pub fn preset_for(bundle: &str) -> Value { let l = presets(); let i = cp::idx_of(&info(), bundle).min(l.len() - 1); l[i].clone() }
pub fn css(s: &str) -> String { cp::css(s) }
/// 색 글 → 지금 묶음의 #hex (색 고르는 칸에 보일 값)
pub fn hex_now(s: &str) -> String { if cp::slot(s).is_some() { cp::colors(&preset_for(&cur_bundle()))[cp::slot(s).unwrap() - 1].clone() } else { s.to_string() } }

fn vars(p: &Value) -> String {
    let c = cp::colors(p);
    let r = cp::roles(p);
    let acc = r.iter().position(|x| x == "강조").map(|i| i + 1).unwrap_or(7);
    let mut s: String = c.iter().enumerate().map(|(i, x)| format!("--c{}:{};", i + 1, x)).collect();
    let txt = r.iter().position(|x| x == "글자").map(|i| i + 1).unwrap_or(9);
    s += &format!("--cmk:var(--c{});--cbar:var(--c{});", acc, txt);
    s
}
fn put_vars(el: &Element, p: &Value) {
    let h = he(el);
    let c = cp::colors(p);
    for (i, x) in c.iter().enumerate() { let _ = h.style().set_property(&format!("--c{}", i + 1), x); }
    let acc = cp::roles(p).iter().position(|x| x == "강조").map(|i| i + 1).unwrap_or(7);
    let _ = h.style().set_property("--cmk", &format!("var(--c{})", acc));
    // 칸 제목 막대 기본색 = 첫 「글자」 색 (예전 짙은 막대와 같은 자리)
    let txt = cp::roles(p).iter().position(|x| x == "글자").map(|i| i + 1).unwrap_or(9);
    let _ = h.style().set_property("--cbar", &format!("var(--c{})", txt));
}
/// 그린 뒤 (App을 빌린 안에서)
/// 지금 페이지가 바뀌었나 (화면 색은 지금 묶음 것)
pub fn moved(cur: usize) -> bool { CUR.with(|c| *c.borrow() != cur) }
pub fn apply_at(cur: usize) { CUR.with(|c| *c.borrow_mut() = cur); apply(); }
/// 쪽마다 그 묶음 프리셋의 열 색 깔기 + 화면 전체(패널 · 도구줄)는 지금 묶음 것
pub fn apply() {
    let l = presets();
    let inf = info();
    for b in bundle::all() {
        let p = &l[cp::idx_of(&inf, &b.key).min(l.len() - 1)];
        for pg in &b.pages { if let Some(sh) = sheet_of(*pg) { put_vars(&sh, p); } }
    }
    if let Some(r) = doc().document_element() { put_vars(&r, &preset_for(&cur_bundle())); }
    top_draw();
    deco_all();
}
pub fn sheet_vars(p: usize) -> String { vars(&preset_for(&bundle_of_page(p))) }

/// 지금 묶음에서 쓰는 색 (번호, 하는 일, 색)
pub fn list() -> Vec<(usize, String, String)> { let p = preset_for(&cur_bundle()); let (c, r) = (cp::colors(&p), cp::roles(&p)); (0..cp::usable(&p).min(c.len())).map(|i| (i + 1, r.get(i).cloned().unwrap_or_default(), c[i].clone())).collect() }
/// 처음 여는 문서: 프리셋이 없으면 쓰인 색으로 첫 프리셋을 만들고 칸 색을 번호로 (작가 승인 12-20)
pub fn ensure() {
    if !cp::list(&info()).is_empty() { return; }
    // 칸이 하나도 없는 새 문서는 설정 창에서 정한 「새 문서 색」으로 시작
    if let Some(p) = setfont::pal().filter(|_| with(|a| a.s.geo.is_empty()).unwrap_or(false)) {
        info::upd_set(|s| { if !s.is_object() { *s = json!({}); } s["색프리셋"] = json!({"목록": [p], "묶음": {}}); });
        return;
    }
    let mut styles = info()["칸스타일"].clone();
    let res = with(|a| {
        let mut sty: Map<String, Value> = a.s.sty.clone().into_iter().collect();
        let mut dat: Map<String, Value> = a.s.dat.clone().into_iter().collect();
        let r = cp::migrate(&mut sty, &mut dat, &mut styles);
        a.s.sty = sty.into_iter().collect();
        a.s.dat = dat.into_iter().collect();
        a.save();
        r
    });
    let Some((p, changed, merged)) = res else { return };
    info::upd_set(|s| {
        if !s.is_object() { *s = json!({}); }
        if styles.is_object() { s["칸스타일"] = styles.clone(); }
        s["색프리셋"] = json!({"목록": [p], "묶음": {}});
    });
    if changed > 0 { toast(&format!("색 프리셋 1을 이 문서에 쓰인 색으로 만들고, 칸 색 {}곳을 프리셋 번호로 바꿨습니다{}", changed, if merged > 0 { format!(" (비슷한 색 {}개는 가까운 색으로 합침)", merged) } else { String::new() })); }
}

// ───────────────────────── 고치기 ─────────────────────────
fn upd(f: impl FnOnce(&mut Value)) {
    info::snap_all();
    info::upd_set(|s| {
        if !s.is_object() { *s = json!({}); }
        if !s["색프리셋"].is_object() { s["색프리셋"] = json!({"목록": [cp::fresh("프리셋 1")], "묶음": {}}); }
        if !s["색프리셋"]["목록"].is_array() || s["색프리셋"]["목록"].as_array().map(|a| a.is_empty()).unwrap_or(true) { s["색프리셋"]["목록"] = json!([cp::fresh("프리셋 1")]); }
        f(&mut s["색프리셋"]);
    });
    with(|a| { a.render_all(); a.save(); kan::draw_prop(a); });
    apply();
    draw_editor();
}
pub fn set_color(pi: usize, i: usize, c: &str) { if !cp::is_hex(c) || i >= cp::N || pi >= presets().len() { return; } upd(|s| { s["목록"][pi]["색"] = json!(cp::colors(&s["목록"][pi])); s["목록"][pi]["색"][i] = json!(c.to_uppercase()); }); }
pub fn set_role(pi: usize, i: usize, r: &str) { if !cp::ROLE_NAMES.contains(&r) || i >= cp::N || pi >= presets().len() { return; } upd(|s| { s["목록"][pi]["역할"] = json!(cp::roles(&s["목록"][pi])); s["목록"][pi]["역할"][i] = json!(r); }); }
pub fn set_field(pi: usize, f: &str, v: Value) { if pi >= presets().len() { return; } upd(|s| { s["목록"][pi][f] = v; }); }
pub fn add(copy_of: Option<usize>) {
    upd(|s| {
        let n = s["목록"].as_array().map(|a| a.len()).unwrap_or(0);
        let mut p = copy_of.and_then(|i| s["목록"].get(i).cloned()).unwrap_or_else(|| cp::fresh(""));
        p["이름"] = json!(format!("프리셋 {}", n + 1));
        s["목록"].as_array_mut().unwrap().push(p);
    });
    SEL.with(|x| *x.borrow_mut() = presets().len() - 1);
    draw_editor();
}
/// 만들어진 프리셋 하나를 목록 끝에 더함 (칸 색은 그대로) → 이름. 같은 이름이 있으면 번호를 붙임
pub fn add_one(mut p: Value) -> String {
    let had: Vec<String> = presets().iter().map(|x| sv(&x["이름"])).collect();
    let n = sv(&p["이름"]);
    let n = std::iter::once(n.clone()).chain((2..).map(|i| format!("{} {}", n, i))).find(|x| !had.contains(x)).unwrap_or(n);
    p["이름"] = json!(n);
    upd(|s| { if let Some(a) = s["목록"].as_array_mut() { a.push(p); } });
    SEL.with(|x| *x.borrow_mut() = presets().len() - 1);
    draw_editor();
    n
}
pub fn remove(pi: usize) {
    if presets().len() <= 1 { toast("프리셋은 하나 이상 있어야 합니다"); return; }
    upd(|s| {
        if let Some(a) = s["목록"].as_array_mut() { if pi < a.len() { a.remove(pi); } }
        if let Some(m) = s["묶음"].as_object_mut() { for (_, v) in m.iter_mut() { let i = v.as_u64().unwrap_or(0) as usize; if i == pi { *v = json!(0); } else if i > pi { *v = json!(i - 1); } } }
    });
    SEL.with(|x| *x.borrow_mut() = 0);
    draw_editor();
}
pub fn use_for(bundle: &str, pi: usize) {
    if bundle.is_empty() || pi >= presets().len() { return; }
    upd(|s| { s["묶음"][bundle] = json!(pi); });
    log::push(json!({"명령": "색.프리셋고르기", "묶음": bundle, "프리셋": pi + 1}));
    let lab = bundle::all().into_iter().find(|b| b.key == bundle).map(|b| b.label).unwrap_or(bundle.to_string());
    toast(&format!("{}에 「{}」을 썼습니다 — 같은 번호의 색으로 바뀝니다", lab, sv(&presets()[pi]["이름"])));
}

// ───────────────────────── 맨 위 고르기 (프로젝트 탭) ─────────────────────────
pub fn top_draw() {
    let Some(tabs) = q("#tabs") else { return };
    let sel = q("#palTop").unwrap_or_else(|| {
        let w = create("label", "paltop"); w.set_id("palTop");
        w.set_attribute("data-tip", "색 프리셋 — 이 묶음(프로젝트)이 쓸 색 묶음. 바꾸면 같은 번호의 색으로 바로 바뀝니다. 고치기는 통합정보 8번").ok();
        tabs.append_child(&w).ok();
        listen::<web_sys::Event>(&w, "change", None, |e| {
            let Some(s) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) else { return };
            let v = s.value();
            if v == "edit" { info::show_tab("info"); ui::show_sec("i-pal", true); top_draw(); return; }
            if let Ok(i) = v.parse::<usize>() { use_for(&cur_bundle(), i); }
        });
        w
    });
    let t = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    let on = bundle::all().iter().any(|b| b.tab == t);
    cls(&sel, "off", !on);
    let b = cur_bundle();
    let cur = cp::idx_of(&info(), &b);
    let l = presets();
    let dots = |p: &Value| cp::colors(p).iter().take(cp::usable(p)).map(|c| format!(r#"<i style="background:{}"></i>"#, c)).collect::<String>();
    let opts: String = l.iter().enumerate().map(|(i, p)| format!(r#"<option value="{}"{}>{}</option>"#, i, if i == cur { " selected" } else { "" }, esc(&sv(&p["이름"])))).collect();
    sel.set_inner_html(&format!(r#"<span class="pt-l">색</span><span class="pt-d">{}</span><select>{}<option value="edit">프리셋 고치기…</option></select>"#, dots(&l[cur.min(l.len() - 1)]), opts));
}

// ───────────────────────── 색 고르는 칸 옆 열 색 줄 ─────────────────────────
/// 패널의 모든 <input type=color> 옆에 지금 프리셋의 열 색 줄을 붙임. 누르면 그 칸에 "$n" 이 들어감.
fn color_inputs() -> Vec<Element> { let l = doc().get_elements_by_tag_name("input"); (0..l.length()).filter_map(|i| l.item(i)).filter(|e| e.get_attribute("type").as_deref() == Some("color")).collect() }
pub fn deco_all() {
    if BUSY.with(|b| *b.borrow()) { return; }
    BUSY.with(|b| *b.borrow_mut() = true);
    let p = preset_for(&cur_bundle());
    let cols = cp::colors(&p);
    let u = cp::usable(&p);
    for inp in color_inputs() {
        if inp.closest(".palx, #palEd").ok().flatten().is_some() { continue; }
        let raw = inp.get_attribute("value").unwrap_or_default();
        let slot = cp::slot(&raw);
        if let Some(n) = slot { if let Ok(i) = inp.clone().dyn_into::<web_sys::HtmlInputElement>() { i.set_value(&cols[n - 1]); } }
        let strip = match inp.next_element_sibling().filter(|s| has(s, "pstrip")) {
            Some(s) => s,
            None => { let s = create("span", "pstrip"); if let Some(pn) = inp.parent_node() { pn.insert_before(&s, inp.next_sibling().as_ref()).ok(); } s }
        };
        let h: String = (0..cp::N).map(|i| {
            let off = i >= u;
            format!(r#"<b class="pd{}{}" data-pn="{}" style="background:{}" title="{}"></b>"#, if slot == Some(i + 1) { " on" } else { "" }, if off { " off" } else { "" }, i + 1, cols[i],
                if off { format!("{}번 색 — 색 제한 밖", i + 1) } else { format!("{}번 색 ({}) — 프리셋을 바꾸면 같은 번호 색으로 바뀜", i + 1, cp::roles(&p)[i]) })
        }).collect();
        if strip.inner_html() != h { strip.set_inner_html(&h); }
        cls(&inp, "pdirect", slot.is_none() && !raw.is_empty());
    }
    BUSY.with(|b| *b.borrow_mut() = false);
}
/// 열 색 줄 누르기 → 그 색 칸에 "$n" 을 넣고 그 칸의 바뀜 처리(change)를 부름
fn pick(dot: &Element) {
    if has(dot, "off") { toast("이 프리셋의 색 제한 밖 색입니다 (통합정보 8번에서 제한 수를 바꿀 수 있음)"); return; }
    let Some(inp) = dot.parent_element().and_then(|s| s.previous_element_sibling()).and_then(|i| i.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
    let n = data(dot, "pn");
    inp.set_type("text");
    inp.set_value(&format!("${}", n));
    for ev in ["input", "change"] { if let Ok(e) = { let i = web_sys::EventInit::new(); i.set_bubbles(true); web_sys::Event::new_with_event_init_dict(ev, &i) } { let _ = inp.dispatch_event(&e); } }
    inp.set_type("color");
    let _ = inp.set_attribute("value", &format!("${}", n));
    deco_all();
}

// ───────────────────────── 통합정보 8번 「색상 프리셋」 ─────────────────────────
thread_local! { static SEL: RefCell<usize> = RefCell::new(0); }
pub fn sec_html() -> String { r#"<h3>색상 프리셋</h3><div id="palEd"></div>"#.to_string() }
pub fn draw_editor() {
    let Some(ed) = q("#palEd") else { return };
    let l = presets();
    if l.is_empty() { return; }
    // 되돌리기로 목록이 줄었으면 고른 번호도 함께 (v2.6.20)
    let pi = SEL.with(|x| { let mut x = x.borrow_mut(); *x = (*x).min(l.len() - 1); *x });
    let p = &l[pi];
    let cols = cp::colors(p);
    let roles = cp::roles(p);
    let u = cp::usable(p);
    let inf = info();
    let used: Vec<String> = bundle::all().iter().filter(|b| cp::idx_of(&inf, &b.key) == pi).map(|b| b.label.clone()).collect();
    let list: String = l.iter().enumerate().map(|(i, x)| format!(r#"<button class="pl-i{}" data-pe="sel:{}"><span class="pt-d">{}</span>{}</button>"#, if i == pi { " on" } else { "" }, i,
        cp::colors(x).iter().take(cp::usable(x)).map(|c| format!(r#"<i style="background:{}"></i>"#, c)).collect::<String>(), esc(&sv(&x["이름"])))).collect();
    let slots: String = (0..cp::N).map(|i| {
        let ro: String = cp::ROLE_NAMES.iter().map(|r| format!(r#"<option{}>{}</option>"#, if roles[i] == *r { " selected" } else { "" }, r)).collect();
        format!(r#"<div class="pl-s{}"><b>{}</b><input type="color" data-pc="{}" value="{}"><select data-pr="{}">{}</select>{}</div>"#, if i >= u { " off" } else { "" }, i + 1, i, cols[i], i, ro, if i >= u { "<em>제한 밖</em>" } else { "" })
    }).collect();
    let bundles: String = bundle::all().iter().map(|b| {
        let cur = cp::idx_of(&inf, &b.key);
        let o: String = l.iter().enumerate().map(|(i, x)| format!(r#"<option value="{}"{}>{}</option>"#, i, if i == cur { " selected" } else { "" }, esc(&sv(&x["이름"])))).collect();
        format!(r#"<label class="pl-b">{}<select data-pb="{}">{}</select></label>"#, esc(&b.label), esc(&b.key), o)
    }).collect();
    ed.set_inner_html(&format!(r#"<div class="palx">
<p class="mut">칸 색은 「몇 번 색」으로 저장됩니다. 프로젝트 맨 위에서 프리셋을 바꾸면 같은 번호의 색으로 바로 바뀌어 테마를 견줘 볼 수 있습니다. 사진은 색 프리셋과 상관없습니다. 색 고르는 칸에서 직접 고른 색은 「직접 지정」이라 프리셋을 바꿔도 그대로입니다.</p>
<div class="pl-list">{list}<button class="pl-add" data-pe="add">＋ 새 프리셋</button><button class="pl-add" data-pe="copy">이 프리셋 복사</button><button class="pl-add" data-pe="bring" title="설정 창에 정해 둔 「새 문서 색」을 이 문서의 목록에 하나 더합니다">새 문서 색 가져오기</button><button class="pl-add" data-pe="keep" title="앞으로 새로 만드는 문서가 이 프리셋의 색으로 시작합니다">새 문서 기본으로</button></div>
<div class="pl-ed">
 <div class="pl-row"><label>이름 <input type="text" data-pf="이름" value="{name}"></label><label>색 제한 수 <input type="number" min="0" max="10" data-pf="제한" value="{lim}" title="0 = 제한 없음 (10색). 공모전처럼 쓸 색 수가 정해지면 그 수를 적으세요 — 나머지 칸은 연하게 X로 표시되고 프로그램과 AI가 쓰지 않습니다"></label><button class="pl-del" data-pe="del">이 프리셋 지우기</button></div>
 <div class="pl-slots">{slots}</div>
 <label class="pl-crit">색 기준 (공모전 규정 · AI에게 줄 배색 기준)<textarea data-pf="기준" rows="3" placeholder="예: 공모전 규정 — 주조색 1 · 보조색 2 · 강조색 1, 형광색 금지">{crit}</textarea></label>
 <div class="pl-used">이 프리셋을 쓰는 묶음: {used}</div>
 <div class="pl-ai"><b>AI 테마 시안</b> — AI 앱에서 「대표 사진으로 색 프리셋 시안을 만들어 줘」라고 하면, AI가 만든 프리셋이 「AI 제안」으로 들어옵니다. 받기를 누른 시안만 여기 목록에 더해집니다.</div>
</div>
<h4>묶음(프로젝트)마다 쓸 프리셋</h4><div class="pl-bs">{bundles}</div></div>"#,
        list = list, name = esc(&sv(&p["이름"])), lim = p["제한"].as_u64().unwrap_or(0), slots = slots, crit = esc(&sv(&p["기준"])),
        used = if used.is_empty() { "없음".to_string() } else { esc(&used.join(" · ")) }, bundles = bundles));
}

pub fn wire() {
    let d: web_sys::EventTarget = doc().into();
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if let Some(dot) = closest(&t, ".pstrip b[data-pn]") { e.prevent_default(); e.stop_propagation(); pick(&dot); return; }
        if let Some(b) = closest(&t, "#palEd [data-pe]") {
            let v = data(&b, "pe");
            let pi = SEL.with(|x| *x.borrow());
            match v.as_str() {
                "add" => add(None),
                "copy" => add(Some(pi)),
                "bring" => setfont::bring(),
                "keep" => if let Some(p) = presets().get(pi) { setfont::pal_keep(p); },
                "del" => remove(pi),
                s if s.starts_with("sel:") => { SEL.with(|x| *x.borrow_mut() = s[4..].parse().unwrap_or(0)); draw_editor(); }
                _ => {}
            }
        }
    });
    listen::<web_sys::Event>(&d, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.closest("#palEd").ok().flatten().is_none() { return; }
        let pi = SEL.with(|x| *x.borrow());
        let val = t.clone().dyn_into::<web_sys::HtmlInputElement>().map(|i| i.value()).or_else(|t| t.dyn_into::<web_sys::HtmlSelectElement>().map(|s| s.value())).or_else(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().map(|s| s.value())).unwrap_or_default();
        if let Some(i) = t.get_attribute("data-pc") { set_color(pi, i.parse().unwrap_or(99), &val); }
        else if let Some(i) = t.get_attribute("data-pr") { set_role(pi, i.parse().unwrap_or(99), &val); }
        else if let Some(b) = t.get_attribute("data-pb") { use_for(b.as_str(), val.parse::<usize>().unwrap_or(0)); }
        else if let Some(f) = t.get_attribute("data-pf") {
            match f.as_str() {
                "제한" => set_field(pi, "제한", json!(val.parse::<u64>().unwrap_or(0).min(10))),
                "이름" => { let v = val.trim(); if !v.is_empty() { set_field(pi, "이름", json!(v)); } }
                _ => set_field(pi, &f, json!(val)),
            }
        }
    });
    // 패널이 새로 그려질 때마다 열 색 줄 붙이기
    let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::MutationObserver)>::new(|_m: js_sys::Array, _o: web_sys::MutationObserver| {
        if BUSY.with(|b| *b.borrow()) { return; }
        let c = Closure::once_into_js(|| deco_all());
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    });
    if let Ok(ob) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
        for sel in ["#side", ".side", "#sd", "#ftb", ".intro"] {
            if let Some(el) = q(sel) { let mut o = web_sys::MutationObserverInit::new(); o.child_list(true); o.subtree(true); let _ = ob.observe_with_options(&el, &o); }
        }
    }
    cb.forget();
}
