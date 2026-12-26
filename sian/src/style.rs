//! 글꼴 · 글자 스타일 (E11)
//! - 글꼴 고르기는 「자주 쓰는 글꼴」(통합정보.글꼴.자주)만 보이고, 「글꼴 더 보기…」로 이 PC 글꼴 전부(또는 흔한 글꼴 목록 + 이름 직접 쓰기)
//! - 글자 스타일(CAD의 STYLE처럼): 이름 · 글꼴 · pt · 굵게 · 기울임 · 색 · 줄간격 — 통합정보.글자스타일
//!   칸에 스타일을 넣으면 sty.ts, 칸에서 직접 바꾼 것은 「스타일과 다름」으로 보이고 「스타일대로 되돌리기」
use super::*;

const COMMON: [&str; 34] = ["Pretendard", "Noto Sans KR", "Noto Serif KR", "맑은 고딕", "나눔고딕", "나눔명조", "나눔바른고딕", "나눔스퀘어", "나눔스퀘어라운드", "바탕", "돋움", "굴림", "궁서",
    "본고딕", "본명조", "KoPub돋움체", "KoPub바탕체", "함초롬돋움", "함초롬바탕", "에스코어 드림", "Spoqa Han Sans Neo", "IBM Plex Sans KR", "Gmarket Sans",
    "Arial", "Helvetica", "Segoe UI", "Calibri", "Cambria", "Times New Roman", "Georgia", "Verdana", "Tahoma", "Consolas", "Bahnschrift"];
/// 칸 꾸밈 키 ↔ 스타일 항목
pub const MAP: [(&str, &str); 6] = [("ff", "글꼴"), ("fs", "pt"), ("fw", "굵게"), ("fi", "기울임"), ("fg", "색"), ("lh", "줄간격")];
thread_local! { static LOCAL: RefCell<Vec<String>> = RefCell::new(vec![]); static TARGET: RefCell<String> = RefCell::new(String::new()); static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; static RANKS: RefCell<Value> = RefCell::new(Value::Null); }
/// 배치표 「글자위계」 (처음 한 번)
pub fn init(plan: &Value) { RANKS.with(|r| *r.borrow_mut() = plan["글자위계"].clone()); }

/// 고르기에 먼저 보일 글꼴: 이 PC의 자주 쓰는 글꼴(설정 창) + 이 문서에만 적힌 것 (예전 문서는 문서마다 적었음)
pub fn fav() -> Vec<String> { let mut v = setfont::often(); for f in doc_fav() { if !v.contains(&f) { v.push(f); } } v }
/// 이 문서에 적힌 자주 쓰는 글꼴
pub fn doc_fav() -> Vec<String> { info::set_now()["글꼴"]["자주"].as_array().map(|a| a.iter().map(sv).filter(|x| !x.is_empty()).collect()).unwrap_or_default() }
fn put_fav(v: Vec<String>) { rec::log(json!({"명령": "글꼴.자주", "목록": v})); info::set_put("글꼴", json!({"자주": v})); }
/// 글자 스타일 목록 — 없으면 배치표 「글자위계」에서 만듦
pub fn list() -> Vec<Value> {
    let s = info::set_now();
    if let Some(a) = s["글자스타일"].as_array() { return a.clone(); }
    let plan = RANKS.with(|r| r.borrow().clone());
    let mut v = vec![];
    for g in plan.as_array().cloned().unwrap_or_default() {
        let name = sv(&g["name"]).replace('▌', "");
        if name.is_empty() { continue; }
        v.push(json!({"이름": name, "글꼴": "Pretendard", "pt": g["p"].as_f64().unwrap_or(7.5), "굵게": g["b"].as_bool().unwrap_or(false), "기울임": false, "색": "#1B272B", "줄간격": if sv(&g["id"]) == "body" { 1.5 } else { 1.3 }}));
    }
    if v.is_empty() { v.push(json!({"이름": "본문", "글꼴": "Pretendard", "pt": 7.5, "굵게": false, "기울임": false, "색": "#1B272B", "줄간격": 1.5})); }
    v
}
fn put_list(v: Vec<Value>) {
    // 기록: 새로 · 바뀐 스타일은 「정의」, 없어진 것은 「지움」
    let old = list();
    for s in &v { let n = sv(&s["이름"]); if old.iter().find(|o| sv(&o["이름"]) == n) != Some(s) { rec::log(json!({"명령": "글자스타일.정의", "이름": n, "값": s})); } }
    for o in &old { let n = sv(&o["이름"]); if !v.iter().any(|s| sv(&s["이름"]) == n) { rec::log(json!({"명령": "글자스타일.지움", "이름": n})); } }
    info::set_put("글자스타일", Value::Array(v));
}
/// 글자 스타일을 지우기 직전: 쓰던 칸 · 칸 스타일에 값을 옮겨 적어 모양을 그대로 둠 → 손댄 칸 수
pub fn detach(a: &mut App, name: &str) -> usize {
    let Some(style) = find(name) else { return 0 };
    let keys: Vec<String> = a.s.sty.keys().cloned().collect();
    let mut done = vec![];
    for k in keys {
        let merged = super::v269::sty(a, &k);
        if let Some(own) = a.s.sty.get_mut(&k) { if pas_core::doc::ts_drop(own, &merged, name, &style) { done.push(k); } }
    }
    let mut defs = super::v269::styles();
    let mut changed = false;
    if let Some(o) = defs.as_object_mut() { for (_, d) in o.iter_mut() { let mut m = d.clone(); if let Some(m) = m.as_object_mut() { m.remove("ts"); } changed |= pas_core::doc::ts_drop(d, &m, name, &style); } }
    if changed { info::set_put("칸스타일", defs); }
    rec::accept_sty(a, &done);
    done.len()
}
pub fn find(name: &str) -> Option<Value> { list().into_iter().find(|s| sv(&s["이름"]) == name) }
/// 칸 꾸밈 + 글자 스타일 (칸에서 직접 정한 것이 이김)
pub fn effective(a: &App, k: &str) -> Value {
    let mut st = super::v269::sty(a, k); // v2.6.9 칸 스타일을 밑에 깔고
    if let Some(s) = st["ts"].as_str().and_then(find) {
        for (key, f) in MAP {
            if st.get(key).map(|v| !v.is_null()).unwrap_or(false) { continue; }
            let v = &s[f];
            let v2 = match key { "lh" => v.as_f64().map(|x| json!((x * 100.0).round())), "fi" => v.as_bool().filter(|b| *b).map(|_| json!(true)), "ff" | "fg" => v.as_str().filter(|x| !x.is_empty()).map(|x| json!(x)), _ => if v.is_null() { None } else { Some(v.clone()) } };
            if let Some(v2) = v2 { st[key] = v2; }
        }
    }
    st
}
/// 스타일과 다르게 칸에서 바꾼 것 (이름들)
pub fn overrides(a: &App, k: &str) -> Vec<&'static str> {
    let Some(st) = a.s.sty.get(k) else { return vec![] };
    if st["ts"].as_str().and_then(find).is_none() { return vec![]; }
    MAP.iter().filter(|(key, _)| st.get(*key).map(|v| !v.is_null()).unwrap_or(false)).map(|(key, _)| match *key { "ff" => "글꼴", "fs" => "크기", "fw" => "굵게", "fi" => "기울임", "fg" => "색", _ => "줄간격" }).collect()
}
/// 글꼴 고르기 목록 (자주 쓰는 글꼴 + 지금 글꼴 + 더 보기)
pub fn font_options(cur: &str) -> String {
    let fv = fav();
    let mut h = format!(r#"<option value=""{}>기본</option>"#, if cur.is_empty() { " selected" } else { "" });
    for f in &fv { h += &format!(r#"<option value="{}"{}>{}</option>"#, esc(f), if f == cur { " selected" } else { "" }, esc(f)); }
    if !cur.is_empty() && !fv.iter().any(|f| f == cur) { h += &format!(r#"<option value="{}" selected>{}</option>"#, esc(cur), esc(cur)); }
    h + r#"<option value="__more">글꼴 더 보기…</option>"#
}
/// 고른 칸 패널 「글자 스타일」 줄
pub fn panel_html(a: &App, k: &str) -> String {
    let st = a.s.sty.get(k).cloned().unwrap_or(Value::Null);
    let cur = st["ts"].as_str().unwrap_or("");
    let mut o = format!(r#"<option value=""{}>(없음 — 칸에서 직접)</option>"#, if cur.is_empty() { " selected" } else { "" });
    for s in list() { let n = sv(&s["이름"]); o += &format!(r#"<option value="{}"{}>{} · {}pt{}</option>"#, esc(&n), if n == cur { " selected" } else { "" }, esc(&n), sv(&s["pt"]), if s["굵게"].as_bool().unwrap_or(false) { " 굵게" } else { "" }); }
    let mut ov: Vec<String> = overrides(a, k).into_iter().map(|x| x.to_string()).collect();
    let runs = if find(cur).is_some() { a.s.rt.get(k).map(pas_core::tfit::differs).unwrap_or(0) } else { 0 };
    if runs > 0 { ov.push(format!("따로 꾸민 글 {}곳", runs)); }
    let ovh = if ov.is_empty() { String::new() } else { format!(r#"<div class="tsov">스타일과 다름: <b>{}</b> <button class="sdbtn" data-act="tsreset">스타일대로 되돌리기</button></div>"#, ov.join(" · ")) };
    format!(r#"<div class="pg2"><label class="pf2 wide">글자 스타일<select id="kpTs">{}</select></label></div>{}<div class="pg2"><label class="pf2 wide">글꼴<select id="kpFf">{}</select></label></div><div class="pg2"><button class="sdbtn" data-act="tsman">글자 스타일 관리…</button></div>"#,
        o, ovh, font_options(st["ff"].as_str().unwrap_or("")))
}

// ───────────────────────── 창 (글꼴 더 보기 · 스타일 관리) ─────────────────────────
fn dlg() -> Element { q("#bdlg").unwrap_or_else(|| { let e = create("div", "bld"); e.set_id("bdlg"); doc().body().unwrap().append_child(&e).ok(); wire_dlg(&e); e }) }
fn close() { if let Some(d) = q("#bdlg") { cls(&d, "on", false); } }
/// 글꼴 더 보기 — target: rt(고르던 글) · dFf(글자 모양 창) · kp(고른 칸) · st:<i>(스타일 줄)
pub fn font_browser(target: &str) {
    TARGET.with(|t| *t.borrow_mut() = target.to_string());
    let d = dlg();
    cls(&d, "on", true);
    draw_fonts();
    if LOCAL.with(|l| !l.borrow().is_empty()) || BUSY.with(|b| b.get()) { return; }
    // 이 PC 글꼴: 본체가 있으면 본체가 글꼴 폴더를 읽음 (브라우저에 묻지 않아도 됨)
    if pg::server() {
        BUSY.with(|b| b.set(true)); draw_fonts();
        spawn_local(async {
            let r = winlink::ask("fonts", "", None).await;
            BUSY.with(|b| b.set(false));
            let n: Vec<String> = r.ok().and_then(|v| v.as_array().map(|a| a.iter().map(|x| sv(&x["이름"])).filter(|x| !x.is_empty()).collect())).unwrap_or_default();
            LOCAL.with(|l| *l.borrow_mut() = n);
            if q("#bdlg.on .fdl").is_some() { draw_fonts(); }
        });
        return;
    }
    // 브라우저가 허락하면
    {
        if let Ok(f) = Reflect::get(&win(), &"queryLocalFonts".into()).and_then(|f| f.dyn_into::<Function>()) {
            spawn_local(async move {
                let Ok(p) = f.call0(&win()).and_then(|p| p.dyn_into::<Promise>()) else { return };
                if let Ok(arr) = JsFuture::from(p).await {
                    let mut names: Vec<String> = Array::from(&arr).iter().filter_map(|x| Reflect::get(&x, &"family".into()).ok().and_then(|v| v.as_string())).collect();
                    names.sort(); names.dedup();
                    if !names.is_empty() { LOCAL.with(|l| *l.borrow_mut() = names); if q("#bdlg.on .fdl").is_some() { draw_fonts(); } }
                }
            });
        }
    }
}
fn draw_fonts() {
    let d = dlg();
    let fv = fav();
    let local = LOCAL.with(|l| l.borrow().clone());
    let (names, note): (Vec<String>, &str) = if local.is_empty() { (COMMON.iter().map(|s| s.to_string()).collect(), if BUSY.with(|b| b.get()) { "이 PC의 글꼴을 읽는 중입니다. 먼저 흔한 글꼴을 보입니다." } else { "이 PC 글꼴 목록을 브라우저가 주지 않아 흔한 글꼴만 보입니다 — 없는 글꼴은 위 칸에 이름을 직접 쓰세요." }) } else { (local, "이 PC에 깔린 글꼴입니다.") };
    let q0 = q("#fdQ").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
    let mut rows = String::new();
    for n in &names {
        let on = fv.contains(n);
        rows += &format!(r#"<div class="fdi" data-f="{}"><span class="fn" style="font-family:'{}',sans-serif">{} <small>가나다 ABC 123</small></span><button class="sm{}" data-fav="{}">{}</button><button class="sm pri" data-use="{}">쓰기</button></div>"#,
            esc(n), esc(n).replace('\'', ""), esc(n), if on { " on" } else { "" }, esc(n), if on { "★ 자주 씀" } else { "☆ 자주 쓰는 글꼴에" }, esc(n));
    }
    let chips: String = fv.iter().map(|f| format!(r#"<span class="chip">{}<b data-unfav="{}" title="빼기">×</b></span>"#, esc(f), esc(f))).collect();
    d.set_inner_html(&format!(r#"<div class="bwin fdw"><div class="bh"><b>글꼴 더 보기</b><span class="sp"></span><button class="bclose" data-x="1">닫기</button></div>
<div class="brow"><input id="fdQ" placeholder="찾기 · 또는 글꼴 이름을 직접 쓰기" value="{}"><button class="sdbtn" id="fdUse">이 이름 쓰기</button><button class="sdbtn" id="fdFav">이 이름을 자주 쓰는 글꼴에</button></div>
<div class="mut">{}</div>
<div class="sk">자주 쓰는 글꼴 <small>글꼴 고르기에 이것만 보입니다. 이 PC의 모든 문서에서 같습니다</small></div><div class="chips">{}</div>
<div class="fdl">{}</div></div>"#, esc(&q0), note, if chips.is_empty() { "(없음)".into() } else { chips }, rows));
    filter_fonts();
}
fn filter_fonts() {
    let qv = q("#fdQ").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().to_lowercase()).unwrap_or_default();
    for r in qa("#bdlg .fdi") { let n = data(&r, "f").to_lowercase(); css(&r, "display", if qv.is_empty() || n.contains(&qv) { "" } else { "none" }); }
}
fn use_font(name: &str) {
    let t = TARGET.with(|t| t.borrow().clone());
    close();
    if name.trim().is_empty() { return; }
    let name = name.trim().to_string();
    match t.as_str() {
        "rt" => rt::font_picked(&name),
        "rep" => setfont::set_rep(&name),
        "fav" => setfont::often_add(&name),
        "dFf" => {
            if let Some(s) = q("#dFf").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                let ex = qa_in(s.as_ref(), "option").iter().any(|o| o.get_attribute("value").as_deref() == Some(name.as_str()));
                if !ex { let o = create("option", ""); o.set_attribute("value", &name).ok(); o.set_text_content(Some(&name)); let _ = s.insert_before(&o, s.last_child().as_ref()); }
                s.set_value(&name);
                let _ = s.dispatch_event(&web_sys::Event::new("change").unwrap());
            }
        }
        x if x.starts_with("st:") => { let i: usize = x[3..].parse().unwrap_or(0); let mut v = list(); if let Some(s) = v.get_mut(i) { s["글꼴"] = json!(name); } info::snap_all(); put_list(v); styles_changed(); style_manager(); }
        _ => { with(|a| { kan::prop_change(a, |a, k| edfix::set_look(a, k, "ff", json!(name.clone()))); kan::draw_prop(a); }); }
    }
}
fn toggle_fav(name: &str) {
    // 더하기는 이 PC에, 빼기는 이 PC와 문서 둘 다에서
    if !fav().iter().any(|x| x == name) { setfont::often_add(name); return; }
    setfont::often_drop(name);
    let mut v = doc_fav();
    if let Some(i) = v.iter().position(|x| x == name) {
        info::snap_all(); // 통합정보를 고치는 것은 모두 되돌리기 한 자리
        v.remove(i); put_fav(v);
        with(|a| { a.save(); kan::draw_prop(a); });
    }
}
fn styles_changed() { with(|a| { a.render_all(); kan::draw_prop(a); }); }
/// 글자 스타일 관리 창
pub fn style_manager() {
    let d = dlg();
    TARGET.with(|t| *t.borrow_mut() = String::new());
    cls(&d, "on", true);
    let v = list();
    let used = with(|a| { let mut m: BTreeMap<String, usize> = BTreeMap::new(); for s in a.s.sty.values() { if let Some(n) = s["ts"].as_str() { *m.entry(n.to_string()).or_default() += 1; } } m }).unwrap_or_default();
    let mut rows = String::new();
    for (i, s) in v.iter().enumerate() {
        let n = sv(&s["이름"]);
        rows += &format!(r#"<tr><td><input data-ti="{i}" data-tf="이름" value="{}"></td><td><select data-ti="{i}" data-tf="글꼴">{}</select></td><td><input type="number" step="0.5" min="4" max="60" data-ti="{i}" data-tf="pt" value="{}"></td>
<td><input type="checkbox" data-ti="{i}" data-tf="굵게"{}></td><td><input type="checkbox" data-ti="{i}" data-tf="기울임"{}></td><td><input type="color" data-ti="{i}" data-tf="색" value="{}"></td><td><input type="number" step="0.05" min="0.8" max="3" data-ti="{i}" data-tf="줄간격" value="{}"></td>
<td class="u">{}</td><td><button class="sm" data-tdel="{i}">지우기</button></td></tr>"#,
            esc(&n), font_options(s["글꼴"].as_str().unwrap_or("")), sv(&s["pt"]), if s["굵게"].as_bool().unwrap_or(false) { " checked" } else { "" }, if s["기울임"].as_bool().unwrap_or(false) { " checked" } else { "" },
            esc(s["색"].as_str().unwrap_or("#1B272B")), s["줄간격"].as_f64().unwrap_or(1.4), used.get(&n).map(|c| format!("{}칸", c)).unwrap_or_default());
    }
    d.set_inner_html(&format!(r#"<div class="bwin tsw"><div class="bh"><b>글자 스타일</b><small class="mut">CAD의 STYLE처럼 이름을 붙여 두고 칸에 넣습니다 · 고치면 그 스타일을 쓰는 칸이 모두 바뀜</small><span class="sp"></span><button class="bclose" data-x="1">닫기</button></div>
<table class="tsT"><tr><th>이름</th><th>글꼴</th><th>pt</th><th>굵게</th><th>기울임</th><th>색</th><th>줄간격</th><th>쓰는 칸</th><th></th></tr>{}</table>
<div class="brow"><button class="sdbtn" id="tsAdd">스타일 더하기</button><button class="sdbtn" id="tsUse">고른 칸에 넣기 ↓</button><select id="tsPick">{}</select></div></div>"#,
        rows, v.iter().map(|s| format!("<option>{}</option>", esc(&sv(&s["이름"])))).collect::<String>()));
}
fn wire_dlg(d: &Element) {
    listen::<MouseEvent>(d, "click", None, |e| {
        let t = e.target();
        if closest(&t, "[data-x]").is_some() { close(); return; }
        if let Some(b) = closest(&t, "[data-use]") { use_font(&data(&b, "use")); return; }
        if let Some(b) = closest(&t, "[data-fav]") { toggle_fav(&data(&b, "fav")); draw_fonts(); return; }
        if let Some(b) = closest(&t, "[data-unfav]") { toggle_fav(&data(&b, "unfav")); draw_fonts(); return; }
        if let Some(b) = closest(&t, "[data-tdel]") {
            let i: usize = data(&b, "tdel").parse().unwrap_or(0);
            let mut v = list(); if i >= v.len() { return; }
            let name = sv(&v.remove(i)["이름"]);
            let said = with(|a| {
                info::rec_snap(a);
                let n = detach(a, &name);
                put_list(v);
                let heads = a.s.hd.values().filter(|h| h["ts"].as_str() == Some(name.as_str())).count();
                a.render_all(); a.save(); kan::draw_prop(a);
                format!("「{}」 스타일을 지웠습니다 — 쓰던 칸 {}개는 모양 그대로{} (되돌리기 가능)", name, n, if heads > 0 { format!(" · 대제목 {}곳은 기본 글자로", heads) } else { String::new() })
            });
            if let Some(m) = said { toast(&m); }
            style_manager(); return;
        }
        let Some(tel) = t.as_ref().and_then(|t| t.dyn_ref::<Element>()).cloned() else { return };
        match tel.id().as_str() {
            "fdUse" => { let n = q("#fdQ").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default(); use_font(&n); }
            "fdFav" => { let n = q("#fdQ").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default(); if !n.trim().is_empty() && !fav().contains(&n.trim().to_string()) { toggle_fav(n.trim()); } draw_fonts(); }
            "tsAdd" => { let mut v = list(); let n = (v.len() + 1..).map(|i| format!("새 스타일 {}", i)).find(|n| !v.iter().any(|s| sv(&s["이름"]) == *n)).unwrap_or_default(); v.push(json!({"이름": n, "글꼴": "Pretendard", "pt": 7.5, "굵게": false, "기울임": false, "색": "#1B272B", "줄간격": 1.5})); info::snap_all(); put_list(v); style_manager(); }
            "tsUse" => {
                let n = q("#tsPick").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()).map(|s| s.value()).unwrap_or_default();
                with(|a| { if a.sel.is_none() { toast("먼저 칸을 고르세요"); return; } apply_ts(a, &n); });
                close();
            }
            _ => {}
        }
    });
    listen::<web_sys::Event>(d, "input", None, |e| { if e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.id() == "fdQ").unwrap_or(false) { filter_fonts(); } });
    listen::<web_sys::Event>(d, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(f) = t.get_attribute("data-tf") else { return };
        let i: usize = data(&t, "ti").parse().unwrap_or(0);
        let inp = t.clone().dyn_into::<HtmlInputElement>().ok();
        let val = inp.as_ref().map(|x| x.value()).or_else(|| t.clone().dyn_into::<web_sys::HtmlSelectElement>().ok().map(|s| s.value())).unwrap_or_default();
        if f == "글꼴" && val == "__more" { font_browser(&format!("st:{}", i)); return; }
        let mut v = list();
        let val = if f == "이름" { val.trim().to_string() } else { val };
        if f == "이름" { if let Some(m) = bad_name(&v, i, &val) { if let Some(x) = &inp { x.set_value(&v.get(i).map(|s| sv(&s["이름"])).unwrap_or_default()); } toast(&m); return; } }
        let Some(s) = v.get_mut(i) else { return };
        let old = sv(&s["이름"]);
        s[f.as_str()] = match f.as_str() {
            "pt" | "줄간격" => val.parse::<f64>().map(|x| json!(x)).unwrap_or(Value::Null),
            "굵게" | "기울임" => json!(inp.map(|x| x.checked()).unwrap_or(false)),
            _ => json!(val),
        };
        let new = sv(&s["이름"]);
        info::snap_all();
        put_list(v);
        // 이름을 바꾸면 그 스타일을 쓰던 칸 · 머리도 새 이름으로
        if f == "이름" && old != new && !new.is_empty() {
            with(|a| {
                let locked: Vec<String> = a.s.sty.iter().filter(|(k, st)| st["ts"].as_str() == Some(old.as_str()) && hub::lock_of(&a.s, k, a.page_of(k)) != "자유").map(|(k, _)| k.clone()).collect();
                for st in a.s.sty.values_mut() { if st["ts"].as_str() == Some(old.as_str()) { st["ts"] = json!(new); } }
                rec::accept_sty(a, &locked);
                for h in a.s.hd.values_mut() { if h["ts"].as_str() == Some(old.as_str()) { h["ts"] = json!(new); } }
                a.save();
            });
        }
        styles_changed();
    });
}
/// 고른 칸(여러 칸이면 모두)에 글자 스타일 넣기
pub fn apply_ts(a: &mut App, name: &str) {
    kan::prop_change(a, |a, k| fit_in(a, k, name, false));
    kan::draw_prop(a);
}
/// v2.6.27 한 칸에 스타일을 입힘 — 서식이 든 글도 (12-08). all = 따로 꾸민 글까지 스타일대로
fn fit_in(a: &mut App, k: &str, name: &str, all: bool) {
    let mut st = a.s.sty.get(k).cloned().unwrap_or(json!({}));
    let mut rt = a.s.rt.get(k).cloned();
    pas_core::tfit::apply(&mut st, rt.as_mut(), name, all);
    if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(k); } else { a.s.sty.insert(k.into(), st); }
    if let Some(v) = rt { a.s.rt.insert(k.into(), v); }
}
/// 이름 짓기: 비었거나 이미 있으면 까닭 (12-12)
fn bad_name(v: &[Value], i: usize, name: &str) -> Option<String> {
    if name.trim().is_empty() { return Some("스타일 이름이 비어 있습니다".into()); }
    if v.iter().enumerate().any(|(j, s)| j != i && sv(&s["이름"]).trim() == name.trim()) { return Some(format!("「{}」은(는) 이미 있는 이름입니다 — 다른 이름을 적어 주세요", name.trim())); }
    None
}
pub fn wire() {
    // 글꼴 고르기에서 「글꼴 더 보기…」 (먼저 받아서 칸에 「__more」가 들어가지 않게)
    hub::cap::<web_sys::Event>("change", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) else { return };
        let id = t.id();
        if t.value() == "__more" && (id == "kpFf" || id == "dFf") {
            e.stop_propagation();
            let cur = if id == "kpFf" { with(|a| a.sel.as_ref().and_then(|k| a.s.sty.get(k)).and_then(|s| s["ff"].as_str().map(|x| x.to_string()))).flatten().unwrap_or_default() } else { String::new() };
            t.set_value(&cur);
            font_browser(if id == "kpFf" { "kp" } else { "dFf" });
            return;
        }
        if id == "kpFf" { e.stop_propagation(); let v = t.value(); with(|a| { kan::prop_change(a, |a, k| edfix::set_look(a, k, "ff", if v.is_empty() { Value::Null } else { json!(v.clone()) })); kan::draw_prop(a); }); return; }
        if id == "kpTs" { e.stop_propagation(); let v = t.value(); with(|a| apply_ts(a, &v)); }
    });
    hub::cap::<MouseEvent>("click", |e| {
        let Some(b) = closest(&e.target(), "[data-act=\"tsman\"], [data-act=\"tsreset\"]") else { return };
        e.stop_propagation();
        if data(&b, "act") == "tsman" { style_manager(); return; }
        with(|a| { kan::prop_change(a, |a, k| { let ts = a.s.sty.get(k).map(|s| sv(&s["ts"])).unwrap_or_default(); if ts.is_empty() { for (key, _) in MAP { kan::sty_set(a, k, key, Value::Null); } } else { fit_in(a, k, &ts, true); } }); kan::draw_prop(a); toast("스타일대로 되돌렸습니다"); });
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#bdlg.on").is_some() { e.stop_propagation(); close(); } });
}
#[wasm_bindgen]
pub fn debug_font_pick(target: String, name: String) { TARGET.with(|t| *t.borrow_mut() = target); use_font(&name); }
