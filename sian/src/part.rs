//! 복합 칸 안 조각 (v2.6.5)
//!
//! - 그리기: 조각마다 프리셋 꾸밈(st) 위에 사용자 설정(my)을 얹음
//!   보임 · 이름 글씨 · ■ 띠 · 글 시작(위/가운데/아래) · 가로 정렬 · 줄바꿈 · 줄 간격 · 글자 크기
//! - 고른 칸 패널 「칸 안 조각」: 모든 조각 / 종류별 / 조각 하나를 골라 한 번에 설정
//!   쪽에서 조각을 누르면 그 조각이 바로 골라짐
//! - 그림 놓기: 복합 칸에 그림을 놓으면 그 자리 조각(그림 · 도면), 아니면 첫 빈 그림 조각으로
//! 저장 · CLI 명령은 pas_core::preset::{part_set, part_targets} 같은 것을 씀 (명령 「칸.조각」)
use super::*;
use pas_core::preset as core;

thread_local! { static PSEL: RefCell<(String, String)> = RefCell::new((String::new(), String::new())); }

/// 쪽에서 조각을 눌렀을 때: 그 칸 · 그 조각을 고른 것으로
pub fn pick(k: &str, j: usize) { PSEL.with(|p| *p.borrow_mut() = (k.to_string(), format!("j:{}", j))); }
pub fn cur_sel(k: &str) -> String { PSEL.with(|p| { let p = p.borrow(); if p.0 == k { p.1.clone() } else { "all".into() } }) }
fn set_sel(k: &str, s: &str) { PSEL.with(|p| *p.borrow_mut() = (k.to_string(), s.to_string())); }

/// 고른 것 → 조각 번호들
pub fn targets(d: &Value, sel: &str) -> Vec<usize> {
    let v = if let Some(j) = sel.strip_prefix("j:") { j.parse::<usize>().map(|j| json!(j)).unwrap_or(Value::Null) }
        else if let Some(k) = sel.strip_prefix("k:") { json!(k) } else { Value::Null };
    core::part_targets(d, &v).unwrap_or_default()
}

/// 조각 하나의 실제 설정 (프리셋 st + 사용자 my). 글 조각의 글 시작 기본 = 가운데
pub fn eff(p: &Value) -> Value {
    let mut e = p["st"].as_object().cloned().unwrap_or_default();
    if let Some(my) = p["my"].as_object() { for (k, v) in my { e.insert(k.clone(), v.clone()); } }
    if !e.contains_key("va") && sv(&p["k"]) == "txt" { e.insert("va".into(), json!("가운데")); }
    Value::Object(e)
}

/// 복합 칸 안 그리기 — w · h = 안 자리 크기(mm). v2.6.8: 줄 · 열 크기(mm 고정 · 비율 · 남은 자리)를 이 크기로 풀어 자리를 정함
pub fn mix_html(a: &App, d: &Value, wmm: f64, hmm: f64) -> String {
    let gap = d["간격"].as_f64().unwrap_or(1.5);
    let rs = core::resolve_parts(d, wmm.max(1.0), hmm.max(1.0));
    let mut h = String::new();
    for (j, p) in d["칸"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let k = sv(&p["k"]);
        let e = eff(p);
        let [x, y, w, hh] = rs.get(j).copied().unwrap_or([fv(&p["x"]), fv(&p["y"]), fv(&p["w"]), fv(&p["h"])]);
        let off = e["보임"].as_bool() == Some(false);
        let mut inner = String::new();
        let lab = sv(&p["label"]);
        if let Some(src) = p["src"].as_str().and_then(|s| a.imgs.get(s)) {
            // v2.6.13 그림 맞춤 · 위치 · 크기를 정했으면 그 자리 그대로, 아니면 예전처럼(그림 = 채움 · 도면 = 다 보이기)
            let set = ["fit", "px", "py", "zm", "rot"].iter().any(|x| !e[*x].is_null());
            if set {
                let (bw, bh) = ((w * wmm - gap - 0.5).max(1.0), (hh * hmm - gap - 0.5).max(1.0));
                let fit = fit_of(p, &e);
                let r = e["rot"].as_i64().unwrap_or(0) / 90;
                let ar = if r % 2 == 1 { src.h / src.w.max(1.0) } else { src.w / src.h.max(1.0) };
                let mut b = core::part_img_box(&fit, ar, bw, bh, e["px"].as_f64().unwrap_or(50.0), e["py"].as_f64().unwrap_or(50.0), e["zm"].as_f64().unwrap_or(100.0));
                // 돌린 그림: 돌리기 전 크기의 요소를 같은 가운데에 놓고 돌림
                if r % 2 == 1 { let (ew, eh) = (b[3] * bh / bw, b[2] * bw / bh); b = [b[0] + (b[2] - ew) / 2.0, b[1] + (b[3] - eh) / 2.0, ew, eh]; }
                let tr = if r == 0 { String::new() } else { format!(";transform:rotate({}deg)", r * 90) };
                inner += &format!(r#"<img {} draggable="false" data-r="{}" class="pfit" style="object-fit:fill;inset:auto;left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%;max-width:none;max-height:none{}">"#, imgq::attr(&src.url), r, b[0] * 100.0, b[1] * 100.0, b[2] * 100.0, b[3] * 100.0, tr);
            } else {
                inner += &format!(r#"<img {} draggable="false" style="object-fit:{}">"#, imgq::attr(&src.url), if k == "dwg" { "contain" } else { "cover" });
            }
        }
        let deco = matches!(k.as_str(), "bar" | "cap" | "num" | "arr" | "kpi");
        let (show_name, show_bar) = (e["이름"].as_bool() != Some(false), e["띠"].as_bool() != Some(false));
        if !deco && (show_name || show_bar) {
            inner += &format!(r#"<div class="plab">{}{}</div>"#,
                // v2.6.7: 이름이 비면 ■ 띠도 안 그림 (글 조각 위에 외톨이 「▌」가 남던 것)
                if show_bar && !lab.trim().is_empty() { r#"<span class="bar"></span>"# } else { "" },
                if show_name { format!(r#"<span class="plt">{}</span>"#, esc(&lab)) } else { String::new() });
        }
        let text = sv(&p["text"]);
        let text = if deco && text.is_empty() { lab.clone() } else { text };
        if k == "tbl" && text.contains('\t') {
            inner += r#"<table class="ptbl">"#;
            for line in text.lines() { inner += "<tr>"; for c in line.split('\t') { inner += &format!("<td>{}</td>", esc(c)); } inner += "</tr>"; }
            inner += "</table>";
            inner += r#"<div class="ptx hide"></div>"#;
        } else if !(is_pick(&k) && p["src"].is_string()) {
            let va = match e["va"].as_str() { Some("가운데") => " va-m", Some("아래") => " va-b", _ => "" };
            let wr = match e["wr"].as_str() { Some("낱말") => " wr-w", Some("글자") => " wr-c", Some("안함") => " wr-n", _ => "" };
            let body = format!(r#"<div class="ptx{}">{}</div>"#, wr, esc(&text));
            inner += &if deco { body } else { format!(r#"<div class="pbody{}">{}</div>"#, va, body) };
        }
        h += &format!(r#"<div class="part pk-{}{}{}" data-j="{}" style="left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%;padding:{}mm"><div class="pin" style="{}">{}</div></div>"#,
            esc(&k), if p["src"].is_string() { " pimg" } else { "" }, if off { " poff" } else { "" }, j, x * 100.0, y * 100.0, w * 100.0, hh * 100.0, gap / 2.0, style(&e), inner);
    }
    h
}
/// 그림 조각의 맞춤 (정하지 않았으면 그림 = 채움 · 도면 = 다보임)
pub fn fit_of(p: &Value, e: &Value) -> String { e["fit"].as_str().map(|x| x.to_string()).unwrap_or_else(|| if sv(&p["k"]) == "dwg" { "다보임".into() } else { "채움".into() }) }
/// 맞춤 이름 (화면)
pub fn fit_name(f: &str) -> &'static str { match f { "좌우" => "좌우 맞춤", "상하" => "상하 맞춤", "다보임" => "다 보이기", "직접" => "직접 지정", _ => "꽉 채움" } }
/// 맞춤 풀이 (설명 풍선)
pub fn fit_tip(f: &str) -> &'static str {
    match f {
        "좌우" => "좌우 맞춤: 그림 너비를 칸 너비에 맞추고, 남는 위아래는 「세로 위치」로 고릅니다",
        "상하" => "상하 맞춤: 그림 높이를 칸 높이에 맞추고, 남는 좌우는 「가로 위치」로 고릅니다",
        "다보임" => "다 보이기: 그림 전체가 잘리지 않게 칸 안에 넣습니다",
        "직접" => "직접 지정: 크기와 가로 · 세로 위치를 마음대로 정합니다 (빈 곳이 생길 수 있음)",
        _ => "꽉 채움: 빈 곳 없이 칸을 채우고 넘치는 쪽을 잘라 냅니다",
    }
}
/// 그 맞춤에서 움직일 수 있는 쪽 (가로, 세로)
pub fn fit_axes(f: &str) -> (bool, bool) { match f { "좌우" => (false, true), "상하" => (true, false), _ => (true, true) } }
/// 조각 꾸밈 → style 글 (bg · fg · fs · al · b · rad · bd · lh)
fn style(st: &Value) -> String {
    let Some(o) = st.as_object() else { return String::new() };
    let mut s = String::new();
    let col = |v: &Value| v.as_str().filter(|c| pas_core::pal::ok(c)).map(pas_core::pal::css);
    if let Some(c) = o.get("bg").and_then(col) { s += &format!("background:{};border-color:{};", c, c); }
    if let Some(c) = o.get("fg").and_then(col) { s += &format!("color:{};", c); }
    if let Some(c) = o.get("bd").and_then(col) { s += &format!("border-color:{};", c); }
    if let Some(f) = o.get("fs").and_then(|v| v.as_f64()) { s += &format!("--tfs:{:.1}pt;", f.clamp(3.0, 40.0)); }
    if let Some(f) = o.get("lh").and_then(|v| v.as_f64()) { s += &format!("--tlh:{:.2};", f.clamp(0.8, 3.0)); }
    match o.get("al").and_then(|v| v.as_str()) { Some("왼쪽") => s += "--pal:left;--pjc:flex-start;", Some("오른쪽") => s += "--pal:right;--pjc:flex-end;", Some("가운데") => s += "--pal:center;--pjc:center;", _ => {} }
    if o.get("b").and_then(|v| v.as_bool()).unwrap_or(false) { s += "font-weight:700;"; }
    if let Some(r) = o.get("rad").and_then(|v| v.as_f64()) { s += &format!("border-radius:{:.1}mm;", r.clamp(0.0, 20.0)); }
    s
}

// ───────── 고른 칸 패널 ─────────
pub fn panel_html(k: &str, d: &Value) -> String {
    let ps = d["칸"].as_array().cloned().unwrap_or_default();
    if ps.is_empty() { return String::new(); }
    let sel = cur_sel(k);
    let ts = targets(d, &sel);
    let first = ts.first().and_then(|&j| ps.get(j)).map(eff).unwrap_or(json!({}));
    // 쪽 위에서 고른 조각 표시 (모든 조각이면 표시 없음)
    for el in qa(".part.psel") { cls(&el, "psel", false); }
    if sel != "all" { if let Some(b) = blk(k) { for &j in &ts { if let Some(pe) = b.query_selector(&format!(".part[data-j=\"{}\"]", j)).ok().flatten() { cls(&pe, "psel", true); } } } }
    // 고르기: 모두 · 종류별 · 하나씩
    let mut opt = format!(r#"<option value="all"{}>모든 조각 ({})</option>"#, if sel == "all" { " selected" } else { "" }, ps.len());
    let mut kinds: Vec<String> = vec![];
    for p in &ps { let kk = sv(&p["k"]); if !kinds.contains(&kk) { kinds.push(kk); } }
    if kinds.len() > 1 {
        opt += r#"<optgroup label="종류마다">"#;
        for kk in &kinds {
            let n = ps.iter().filter(|p| sv(&p["k"]) == *kk).count();
            let v = format!("k:{}", kk);
            opt += &format!(r#"<option value="{}"{}>모든 {} 조각 ({})</option>"#, v, if sel == v { " selected" } else { "" }, core::kind_name(kk), n);
        }
        opt += "</optgroup>";
    }
    opt += r#"<optgroup label="조각 하나">"#;
    for (j, p) in ps.iter().enumerate() {
        let v = format!("j:{}", j);
        let name = { let l = sv(&p["label"]); let t = sv(&p["text"]); if !l.is_empty() { l } else { t.chars().take(12).collect() } };
        let off = p["my"]["보임"].as_bool() == Some(false);
        opt += &format!(r#"<option value="{}"{}>{}. {} · {}{}</option>"#, v, if sel == v { " selected" } else { "" }, j + 1, core::kind_name(&sv(&p["k"])), esc(&name), if off { " (숨김)" } else { "" });
    }
    opt += "</optgroup>";
    let chk = |key: &str| if first[key].as_bool() != Some(false) { " checked" } else { "" };
    let seg = |key: &str, opts: &[&str], dflt: &str| -> String {
        let cur = first[key].as_str().unwrap_or(dflt).to_string();
        opts.iter().map(|o| format!(r#"<button class="pmb{}" data-pmb="{}:{}">{}</button>"#, if cur == *o { " on" } else { "" }, key, o, o)).collect()
    };
    // v2.6.13 그림 조각 맞춤 · 위치 · 크기 (고른 조각이 모두 그림 · 도면일 때)
    let pics = !ts.is_empty() && ts.iter().all(|&j| ps.get(j).map(|p| core::takes_image(&sv(&p["k"]))).unwrap_or(false));
    let fit_box = if pics {
        let p0 = ps.get(ts[0]).cloned().unwrap_or(Value::Null);
        let f = fit_of(&p0, &first);
        let (ax, ay) = fit_axes(&f);
        let btns: String = core::PART_FITS.iter().map(|o| format!(r#"<button class="pmb{}" data-pmb="fit:{}" title="{}">{}</button>"#, if f == *o { " on" } else { "" }, o, fit_tip(o), fit_name(o))).collect();
        let slider = |key: &str, name: &str, lo: f64, hi: f64, dflt: f64, unit: &str| {
            let v = first[key].as_f64().unwrap_or(dflt);
            format!(r#"<div class="pmrow pfr"><span>{}</span><input type="range" data-pm="{}" min="{}" max="{}" step="1" value="{}"><input type="number" data-pm="{}" min="{}" max="{}" step="1" value="{}"><em>{}</em></div>"#, name, key, lo, hi, v, key, lo, hi, v, unit)
        };
        let mut h = format!(r#"<div class="pfit">{}<div class="pmrow"><span>그림 맞춤</span></div><div class="pmrow pfits">{}</div>"#, turn::btns(first["rot"].as_i64().unwrap_or(0) / 90), btns);
        if ax { h += &slider("px", "가로 위치", 0.0, 100.0, 50.0, "%"); }
        if ay { h += &slider("py", "세로 위치", 0.0, 100.0, 50.0, "%"); }
        h += &slider("zm", "그림 크기", if f == "채움" { 100.0 } else { 20.0 }, 400.0, 100.0, "%");
        h += &format!(r#"<div class="sd-note">{} · 위의 「그림」 단추를 켠 뒤 쪽에서 조각 그림을 끌면 위치, 마우스 휠로 크기가 바뀝니다.</div><div class="pg2"><button class="sdbtn" id="kpFitReset" title="이 조각 그림의 맞춤 · 위치 · 크기만 처음대로">그림 맞춤 처음대로</button></div></div>"#, fit_tip(&f));
        h
    } else { String::new() };
    let wr = first["wr"].as_str().unwrap_or("자동").to_string();
    let wsel = |o: &str| if wr == o { " selected" } else { "" };
    format!(r#"<details class="kdat kpart" open><summary>칸 안 조각 · {n}개</summary>
<label class="pf2 pwide">고를 조각<select id="kpPart">{opt}</select></label>
<div class="sd-note">쪽에서 조각을 누르면 그 조각이 골라집니다 · 지금 {m}개에 적용</div>
<div class="pg2 chk"><label><input type="checkbox" data-pm="보임"{c1}> 보이기</label><label><input type="checkbox" data-pm="이름"{c2}> 이름 글씨</label><label><input type="checkbox" data-pm="띠"{c3}> ■ 띠</label></div>
<div class="pmrow"><span>글 시작</span>{va}</div>
<div class="pmrow"><span>가로</span>{al}</div>
<div class="pmrow"><span>줄바꿈</span><select data-pm="wr"><option value="자동"{w0}>자동</option><option value="낱말"{w1}>낱말 단위</option><option value="글자"{w2}>글자 단위</option><option value="안함"{w3}>줄바꿈 안 함</option></select></div>
<div class="pmrow"><span>글자</span><input type="number" data-pm="fs" min="3" max="40" step="0.5" value="{fs}" placeholder="기본"><em>pt</em></div>
<div class="pmrow"><span>줄 간격</span><input type="number" data-pm="lh" min="0.8" max="3" step="0.05" value="{lh}" placeholder="1.38"><em>배</em></div>
{fit_box}<div class="pg2"><button class="sdbtn" id="kpPmReset" title="고른 조각의 내 설정만 지움 (프리셋 꾸밈은 그대로)">조각 설정 처음대로</button></div>
</details>"#,
        fit_box = fit_box, n = ps.len(), opt = opt, m = ts.len(), c1 = chk("보임"), c2 = chk("이름"), c3 = chk("띠"),
        va = seg("va", &["위", "가운데", "아래"], "위"), al = seg("al", &["왼쪽", "가운데", "오른쪽"], "왼쪽"),
        w0 = wsel("자동"), w1 = wsel("낱말"), w2 = wsel("글자"), w3 = wsel("안함"),
        fs = first["fs"].as_f64().map(|v| v.to_string()).unwrap_or_default(), lh = first["lh"].as_f64().map(|v| v.to_string()).unwrap_or_default())
}

/// 고른 칸(들)의 고른 조각에 설정 하나
pub fn set(a: &mut App, key: &str, v: Value) {
    let Some(k0) = a.sel.clone() else { return };
    let sel = cur_sel(&k0);
    kan::prop_change(a, |a, k| {
        let Some(d) = a.s.dat.get_mut(k) else { return };
        if d["종류"] != "복합" { return; }
        let ts = targets(d, if k == k0 { &sel } else { "all" });
        let _ = core::part_set(d, &ts, &json!({ key: v.clone() }));
    });
}
/// 여러 설정을 한 번에 (되돌리기 한 번)
pub fn set_vals(a: &mut App, vals: Value) {
    let Some(k0) = a.sel.clone() else { return };
    let sel = cur_sel(&k0);
    kan::prop_change(a, |a, k| {
        let Some(d) = a.s.dat.get_mut(k) else { return };
        if d["종류"] != "복합" { return; }
        let ts = targets(d, if k == k0 { &sel } else { "all" });
        let _ = core::part_set(d, &ts, &vals);
    });
}
pub fn reset(a: &mut App) {
    let Some(k0) = a.sel.clone() else { return };
    let sel = cur_sel(&k0);
    kan::prop_change(a, |a, k| {
        let Some(d) = a.s.dat.get_mut(k) else { return };
        let ts = targets(d, if k == k0 { &sel } else { "all" });
        let vals: Map<String, Value> = core::PART_KEYS.iter().map(|x| (x.to_string(), Value::Null)).collect();
        let _ = core::part_set(d, &ts, &Value::Object(vals));
    });
}
pub fn choose(a: &App, v: &str) { if let Some(k) = a.sel.clone() { set_sel(&k, v); } }

/// 복합 칸에 그림 놓기 — 화면 좌표(x,y) 아래 조각, 아니면 첫 빈 그림 조각. 넣었으면 true
pub fn put_image(a: &mut App, k: &str, x: f64, y: f64, src: &str) -> bool {
    if a.s.dat.get(k).map(|d| d["종류"] != "복합").unwrap_or(true) { return false; }
    let under = doc().element_from_point(x as f32, y as f32).and_then(|t| t.closest(".part[data-j]").ok().flatten())
        .filter(|p| p.closest(".blk[data-k]").ok().flatten().map(|b| data(&b, "k") == k).unwrap_or(false))
        .and_then(|p| data(&p, "j").parse::<usize>().ok());
    let Some(d) = a.s.dat.get(k) else { return false };
    // 그 자리 조각이 그림을 받는 종류일 때만 그 조각으로 (글 조각 위에 놓으면 첫 빈 그림 조각으로)
    let j = under.filter(|&j| d["칸"].get(j).map(|p| core::takes_image(&sv(&p["k"])) || p["src"].is_string()).unwrap_or(false));
    a.snap();
    let Some(d) = a.s.dat.get_mut(k) else { return false };
    match core::part_put_image(d, j, src) {
        Some(j) => { pick(k, j); a.render_all(); a.save(); if a.s.dat.get(k).map(|d| d["칸"][j]["src"] == src).unwrap_or(false) { toast(&format!("복합 칸 안 {}번 조각에 그림을 넣었습니다", j + 1)); } true }
        None => { toast("이 복합 칸에는 그림 · 도면 조각이 없습니다 — 「칸 안 나누기 편집」에서 그림 조각을 만들어 주세요"); true }
    }
}
