//! v2.6.25 편집용지 설정 창 — 크기 · 방향 · 여백 · 칸 간격. 작가 12-25 「가장중요한 편집용지 설정 같은게 없네」
//! 「적용」을 누르기 전에는 문서가 바뀌지 않고, 적용은 되돌리기 한 번으로 돌아옴
use super::*;
use pas_core::paper as core;
use kan::r2;
use std::cell::Cell;

const F: [(&str, &str); 8] = [("w", "너비"), ("h", "높이"), ("hdrTop", "위"), ("mb", "아래"), ("ml", "왼쪽"), ("mr", "오른쪽"), ("gut", "가로"), ("rgut", "세로")];
thread_local! { static FROM: Cell<(f64, f64)> = const { Cell::new((297.0, 210.0)) }; }

fn inp(id: &str) -> Option<HtmlInputElement> { q(id).and_then(|e| e.dyn_into().ok()) }
fn sel() -> Option<web_sys::HtmlSelectElement> { q("#ppSize").and_then(|e| e.dyn_into().ok()) }
fn get(k: &str) -> Option<f64> { inp(&format!("#pp_{}", k)).and_then(|i| i.value().trim().parse::<f64>().ok()).filter(|x| x.is_finite() && *x >= 0.0) }
fn set(k: &str, v: f64) { if let Some(i) = inp(&format!("#pp_{}", k)) { i.set_value(&kan::fmt_mm(v)); } }
fn on(id: &str) -> bool { inp(id).map(|i| i.checked()).unwrap_or(false) }
fn hide() { if let Some(d) = q("#paperDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } cline::focus(); }
/// 적은 값대로 한 새 판 (판 설정 값, 셈한 판)
fn want(a: &mut App) -> Result<(Value, Value), String> {
    let old = a.pan_eff();
    let mut w = json!({});
    for (k, n) in F { w[k] = json!(get(k).ok_or(format!("「{}」에 숫자를 적어 주세요", n))?); }
    let p = core::patch(&base(&old), &w);
    let mut pan = a.s.pan.clone();
    if !pan.is_object() { pan = json!({}); }
    for (k, v) in p.as_object().into_iter().flatten() { pan[k.as_str()] = v.clone(); }
    // 바뀐 판으로 셈하려고 잠깐 끼웠다 되돌림
    let keep = std::mem::replace(&mut a.s.pan, pan.clone());
    let eff = a.pan_eff();
    a.s.pan = keep;
    core::check(&eff)?;
    Ok((if p.as_object().map(|o| o.is_empty()).unwrap_or(true) { Value::Null } else { pan }, eff))
}
/// 쪽번호를 칸 안에 둔 문서는 셈한 아래 여백에 번호 띠가 더해져 있음 → 적은 여백으로
fn base(eff: &Value) -> Value { let mut p = eff.clone(); if let Some(b) = eff["쪽번호띠"].as_f64() { p["mb"] = json!(r2(fv(&eff["mb"]) - b)); } p }
fn loose(a: &App) -> usize { a.s.mm.len() }
/// 미리보기: 지금 페이지가 새 용지에서 어떻게 놓이는지
fn preview() {
    let Some(b) = q("#ppPrev") else { return };
    let mv = on("#ppFit");
    let r = with(|a| {
        let (pan, eff) = match want(a) { Ok(x) => x, Err(e) => return Err(e) };
        let old = a.pan_eff();
        let g = G::new(&eff);
        let (w, h) = (fv(&eff["w"]), fv(&eff["h"]));
        let (l, t, r, bt) = (fv(&eff["ml"]), fv(&eff["hdrTop"]), w - fv(&eff["mr"]), h - fv(&eff["mb"]));
        let mut s = format!(r##"<svg viewBox="-2 -2 {} {}" aria-hidden="true"><rect width="{w}" height="{h}" fill="#fff" stroke="#9AA5A8" stroke-width=".8"/>"##, w + 4.0, h + 4.0);
        if a.cur != usize::MAX {
            for k in a.page_keys(a.cur) {
                let m = match a.s.mm.get(&k) { Some(m) => if mv { core::fit(*m, &old, &eff) } else { *m }, None => { let c = a.s.geo.get(&k).copied().unwrap_or([0, 1, 0, 1]); [g.x(c[0]), g.y(c[2]), g.ww(c[1]), g.hh(c[3])] } };
                s += &format!(r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="#2E6E79" fill-opacity=".16" stroke="#2E6E79" stroke-width=".6"/>"##, m[0], m[1], m[2].max(0.1), m[3].max(0.1));
            }
        }
        s += &format!(r##"<path d="M{l} {t}H{r}V{bt}H{l}Z" fill="none" stroke="#C23B33" stroke-width=".7" stroke-dasharray="3 2"/></svg>"##);
        let pages = qa("#pages .sheet[data-p]").len();
        let was = (fv(&old["w"]), fv(&old["h"]));
        let mut t = if pan.is_null() { "지금 설정과 같습니다.".to_string() } else if (was.0 - w).abs() + (was.1 - h).abs() > 0.01 { format!("{} × {} → <b>{} × {}mm</b> · {}페이지 모두", kan::fmt_mm(was.0), kan::fmt_mm(was.1), kan::fmt_mm(w), kan::fmt_mm(h), pages) } else { format!("{}페이지의 여백과 간격이 바뀝니다", pages) };
        if !pan.is_null() { let n = loose(a); t += " · 그리드 칸은 저절로 맞음"; if n > 0 { t += &format!(" · 낱개 칸 {}개는 {}", n, if mv { "함께 옮김" } else { "제자리에 둠" }); } }
        Ok((s, t, pan.is_null()))
    });
    let (go, msg) = (q("#ppGo"), q("#ppMsg"));
    let off = |x: bool| if let Some(g) = &go { if x { g.set_attribute("disabled", "").ok(); } else { g.remove_attribute("disabled").ok(); } };
    match r {
        Some(Ok((s, t, same))) => { b.set_inner_html(&s); if let Some(m) = msg { m.set_inner_html(&t); cls(&m, "bad", false); } off(same); }
        Some(Err(e)) => { if let Some(m) = msg { m.set_text_content(Some(&e)); cls(&m, "bad", true); } off(true); }
        None => {}
    }
}
/// 크기 이름과 가로 · 세로 단추를 적힌 숫자에 맞춤
fn label() {
    let (w, h) = (get("w").unwrap_or(0.0), get("h").unwrap_or(0.0));
    if let Some(s) = sel() { s.set_value(core::name_of(w, h).unwrap_or("")); }
    for b in qa("#paperDlg [data-pp]") { let v = data(&b, "pp"); if v == "wide" || v == "tall" { cls(&b, "on", (v == "wide") == (w >= h)); b.set_attribute("aria-pressed", if (v == "wide") == (w >= h) { "true" } else { "false" }).ok(); } }
}
fn size_to(w: f64, h: f64) {
    if on("#ppScale") {
        let f = FROM.with(|x| x.get());
        for k in ["hdrTop", "mb", "ml", "mr", "gut", "rgut"] { if let Some(v) = get(k) { set(k, core::scaled(v, f, (w, h))); } }
    }
    FROM.with(|x| x.set((w, h)));
    set("w", w); set("h", h);
}
fn apply() {
    let mv = on("#ppFit");
    let r = with(|a| {
        let (pan, eff) = want(a)?;
        if pan.is_null() { return Ok(None); }
        let old = a.pan_eff();
        a.snap();
        a.s.pan = pan;
        if mv { for m in a.s.mm.values_mut() { *m = core::fit(*m, &old, &eff); } }
        a.regeom(); a.save(); kan::draw_pan(a); kan::draw_prop(a);
        Ok::<_, String>(Some((fv(&eff["w"]), fv(&eff["h"]))))
    });
    match r {
        Some(Ok(Some((w, h)))) => { hide(); view::relayout(); view::fit_page(); toast(&format!("편집용지 {}{} × {}mm — 되돌리기(Ctrl+Z)로 돌아갈 수 있습니다", core::name_of(w, h).map(|n| format!("{} · ", n)).unwrap_or_default(), kan::fmt_mm(w), kan::fmt_mm(h))); }
        Some(Ok(None)) => hide(),
        Some(Err(e)) => toast(&e),
        None => {}
    }
}
fn dlg() -> Option<Element> {
    if let Some(d) = q("#paperDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("paperDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".bclose").is_some() { hide(); return; }
        if closest(&t, "#ppGo").is_some() { apply(); return; }
        let Some(b) = closest(&t, "[data-pp]") else { return };
        let (w, h) = (get("w").unwrap_or(297.0), get("h").unwrap_or(210.0));
        match data(&b, "pp").as_str() {
            "wide" if w < h => { set("w", h); set("h", w); FROM.with(|x| x.set((h, w))); }
            "tall" if w > h => { set("w", h); set("h", w); FROM.with(|x| x.set((h, w))); }
            "rule" => { hide(); acts::run("info.rule"); return; }
            _ => {}
        }
        label(); preview();
    });
    listen::<web_sys::Event>(&d, "change", None, |e| {
        if closest(&e.target(), "#ppSize").is_some() {
            let v = sel().map(|s| s.value()).unwrap_or_default();
            if let Some(s) = core::SIZES.iter().find(|s| s.0 == v) {
                let wide = get("w").unwrap_or(1.0) >= get("h").unwrap_or(0.0);
                if wide { size_to(s.2, s.1) } else { size_to(s.1, s.2) }
            }
        } else if closest(&e.target(), "#pp_w,#pp_h").is_some() { if let (Some(w), Some(h)) = (get("w"), get("h")) { if w >= 50.0 && h >= 50.0 { size_to(w, h); } } }
        label(); preview();
    });
    listen::<web_sys::Event>(&d, "input", None, |e| { if closest(&e.target(), "#ppSize").is_none() { label(); preview(); } }); // 크기 고르기는 change에서
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if q("#paperDlg.on").is_none() { return; }
        if e.key() == "Escape" { e.prevent_default(); e.stop_immediate_propagation(); hide(); }
        else if e.key() == "Enter" && closest(&e.target(), "#paperDlg input").is_some() { e.prevent_default(); e.stop_immediate_propagation(); if q("#ppGo[disabled]").is_none() { apply(); } }
    });
    Some(d)
}
/// 「A4 가로 · 297 × 210mm」
pub fn now(a: &App) -> String {
    let p = a.pan_eff(); let (w, h) = (fv(&p["w"]), fv(&p["h"]));
    format!("{} {} · {} × {}mm", core::name_of(w, h).unwrap_or("직접 정한 크기"), if (w - h).abs() < 0.01 { "" } else if w > h { "가로" } else { "세로" }, kan::fmt_mm(w), kan::fmt_mm(h)).replace("  ", " ")
}
pub fn open() {
    let Some(d) = dlg() else { return };
    let Some((p, n)) = with(|a| (base(&a.pan_eff()), loose(a))) else { return };
    let num = |k: &str, lab: &str| format!(r#"<label class="pf2">{}<input type="number" id="pp_{}" min="0" step="0.5" value="{}"><i>mm</i></label>"#, lab, k, kan::fmt_mm(fv(&p[k])));
    let mut so = r#"<option value="">직접 정한 크기</option>"#.to_string();
    for s in core::SIZES { so += &format!(r#"<option value="{0}">{0} ({1} × {2})</option>"#, s.0, kan::fmt_mm(s.1), kan::fmt_mm(s.2)); }
    FROM.with(|x| x.set((fv(&p["w"]), fv(&p["h"]))));
    d.set_inner_html(&format!(r#"<div class="bwin howw ppw" role="dialog" aria-label="편집용지 설정"><div class="bh"><b>편집용지 설정</b><span class="sp"></span><button class="bclose" type="button">닫기</button></div>
<div class="ppb"><div class="ppf">
<h4>용지</h4><div class="pprow"><select id="ppSize" class="sdsel" aria-label="용지 크기">{so}</select><button type="button" class="sm" data-pp="wide">가로</button><button type="button" class="sm" data-pp="tall">세로</button></div>
<div class="pg2">{}{}</div>
<h4>여백</h4><div class="pg2">{}{}{}{}</div>
<h4>칸 간격</h4><div class="pg2">{}{}</div>
<label class="ck"><input type="checkbox" id="ppScale"> 용지 크기를 바꾸면 여백과 간격도 같은 비율로</label>
<label class="ck"{}><input type="checkbox" id="ppFit" checked> 낱개로 놓은 칸 {n}개도 새 용지에 맞춰 옮기기</label>
<div class="mut">문서의 모든 페이지에 함께 적용됩니다. 글자 크기는 그대로입니다. 그리드 줄 수와 머리 높이는 <button type="button" class="sm" data-pp="rule">판 규칙 열기</button></div>
</div><div class="ppv"><div id="ppPrev"></div><div class="mut">빨간 점선 = 여백 · 초록 = 지금 페이지의 칸</div></div></div>
<div class="bbtn"><span id="ppMsg" role="status"></span><button type="button" class="go" id="ppGo">적용</button></div></div>"#,
        num("w", "너비"), num("h", "높이"), num("hdrTop", "위"), num("mb", "아래"), num("ml", "왼쪽"), num("mr", "오른쪽"), num("gut", "가로"), num("rgut", "세로"), if n == 0 { r#" style="display:none""# } else { "" }));
    cls(&d, "on", true);
    label(); preview();
    if let Some(s) = sel() { let _ = he(&s).focus(); }
}
