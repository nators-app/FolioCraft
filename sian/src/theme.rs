//! 나만의 테마 — 작가 12-26: 「각 패널을 디자인해서 나만의 테마를 입혀놓는다던지 하는 커스텀」
//! - 패널(메뉴바 · 아이콘줄 · 도구상자 · 도구창 · 명령어 창 · 작업 바탕)마다 색 · 진하기 · 밝기 · 무늬, 강조색은 하나
//! - 어두운 화면: core/dark.rs가 내보낸 색이 --thH · --thS · --thL · --thA 를 읽음. 밝은 화면: 색 변수를 패널 자리에서 바꿈
//! - 페이지(.sheet) 안과 인쇄 · PDF는 바뀌지 않음. 기억하는 곳은 이 PC의 화면 설정(pas-look)뿐, 문서에는 넣지 않음
use super::*;
use super::words as t;

const KEY: &str = "pas-look";
const PLAIN: &str = "기본";
/// 색 이름, 강조색, [전체, 메뉴바, 아이콘줄, 도구상자, 도구창, 명령어, 바탕] = (색, 진하기, 밝기, 무늬). None = 전체를 따름 (메뉴바는 아이콘줄을 따름)
type P = Option<(f64, f64, f64, &'static str)>;
const SETS: &[(&str, f64, [P; 7])] = &[
    ("청사진", 200.0, [Some((214.0, 34.0, 3.0, "")), Some((218.0, 48.0, -4.0, "")), Some((214.0, 42.0, 5.0, "")), Some((200.0, 42.0, 1.0, "")), Some((226.0, 26.0, 4.0, "")), Some((214.0, 40.0, -5.0, "")), Some((214.0, 46.0, 5.0, "grid"))]),
    ("흑연과 구리", 24.0, [Some((28.0, 5.0, 2.0, "")), Some((20.0, 34.0, 1.0, "")), Some((24.0, 16.0, 3.0, "")), Some((22.0, 24.0, -2.0, "")), Some((28.0, 3.0, 4.0, "")), Some((24.0, 12.0, -5.0, "")), Some((28.0, 4.0, 5.0, "line"))]),
    ("솔숲", 96.0, [Some((150.0, 16.0, 2.0, "")), Some((164.0, 34.0, -4.0, "")), Some((152.0, 24.0, 3.0, "")), Some((118.0, 20.0, 0.0, "")), Some((172.0, 14.0, 4.0, "")), Some((156.0, 24.0, -5.0, "")), Some((140.0, 14.0, 5.0, "dot"))]),
    ("포도주", 340.0, [Some((340.0, 15.0, 2.0, "")), Some((326.0, 36.0, -4.0, "")), Some((340.0, 26.0, 4.0, "")), Some((352.0, 30.0, 0.0, "")), Some((316.0, 12.0, 4.0, "")), Some((336.0, 22.0, -5.0, "")), Some((342.0, 12.0, 4.0, ""))]),
    ("모래", 38.0, [Some((40.0, 14.0, 4.0, "")), Some((26.0, 28.0, 0.0, "")), Some((38.0, 18.0, 6.0, "")), Some((30.0, 22.0, -1.0, "")), Some((48.0, 10.0, 6.0, "")), Some((36.0, 12.0, -2.0, "")), Some((42.0, 14.0, 8.0, "dot"))]),
];
const SEL: [(&str, &str); 6] = [("top", "header.top"), ("menu", "#mbar"), ("ltb", ".ltb"), ("side", "#side"), ("cl", "#cl"), ("board", "#board")];
thread_local! { static AT: RefCell<&'static str> = const { RefCell::new("base") }; }

fn preset(n: &str) -> Option<Value> {
    let s = SETS.iter().find(|s| s.0 == n)?;
    let mut o = serde_json::Map::new();
    for (i, (k, _)) in t::TH_PARTS.iter().enumerate() { if let Some((h, s, l, p)) = s.2[i] { o.insert(k.to_string(), json!({"h": h, "s": s, "l": l, "p": p})); } }
    Some(json!({"a": s.1, "part": o}))
}
/// 꼴이 맞는 값만 (글자가 안 보이게 되는 값은 받지 않음)
fn clean(v: &Value) -> Option<Value> {
    let n = |x: &Value, a: f64, b: f64| x.as_f64().filter(|x| x.is_finite()).map(|x| x.clamp(a, b));
    let mut o = serde_json::Map::new();
    for (k, _) in &t::TH_PARTS {
        let p = &v["part"][k];
        if let (Some(h), Some(s), Some(l)) = (n(&p["h"], 0.0, 360.0), n(&p["s"], 0.0, 50.0), n(&p["l"], -8.0, 10.0)) {
            let q = p["p"].as_str().filter(|q| t::TH_PATS.iter().any(|x| x.0 == *q)).unwrap_or("");
            let l = l.min((10.0 - s * 0.1).round()); // 진할수록 덜 밝게 (글자가 읽히도록)
            let mut r = json!({"h": h, "s": s, "l": l, "p": q});
            if *k != "base" { if let Some(m) = skin::clean(&p["img"]) { r["img"] = m; } }
            o.insert(k.to_string(), r);
        }
    }
    let a = n(&v["a"], 0.0, 360.0);
    if o.is_empty() && a.is_none() { return None; }
    Some(json!({"a": a, "part": o}))
}
/// {"on": 이름, "now": 지금 값, "mine": {이름: 값}}
fn read() -> Value {
    let v: Value = serde_json::from_str(&view::get(KEY, "{}")).unwrap_or(Value::Null);
    let mut mine = serde_json::Map::new();
    if let Some(m) = v["mine"].as_object() { for (k, x) in m { if let Some(x) = clean(x) { mine.insert(k.clone(), x); } } }
    let now = clean(&v["now"]);
    json!({"on": if now.is_some() { v["on"].as_str().unwrap_or("") } else { PLAIN }, "now": now, "mine": mine, "still": v["still"] == json!(true)})
}
fn write(v: &Value) { view::put(KEY, &v.to_string()); }

fn pattern(p: &str, ink: &str) -> Option<String> {
    Some(match p {
        "grid" => format!("background-image:linear-gradient({0} 1px,transparent 1px),linear-gradient(90deg,{0} 1px,transparent 1px)!important;background-size:24px 24px!important;", ink),
        "line" => format!("background-image:repeating-linear-gradient(135deg,{} 0 1px,transparent 1px 9px)!important;", ink),
        "dot" => format!("background-image:radial-gradient({} 1px,transparent 1.5px)!important;background-size:16px 16px!important;", ink),
        _ => return None,
    })
}
/// 테마 → CSS (화면에서만)
fn css_of(v: &Value) -> String {
    let Some(v) = clean(v) else { return String::new() };
    let mut o = String::from("@media screen{\n");
    let acc = v["a"].as_f64();
    if let Some(a) = acc { o += &format!("body.dark{{--thA:{a}}}\nbody:not(.dark) :is(header.top,.ltb,#side,#cl,.intro,#thWin,#setDlg){{--acc:hsl({a} 48% 31%);--acc-t:hsl({a} 48% 26%);--acc-s:hsl({a} 48% 31% / .1);--teal:hsl({a} 48% 31%)}}\n"); }
    let base = &v["part"]["base"];
    let dark = |p: &Value| format!("--thH:{};--thS:{}%;--thL:{}%;", fv(&p["h"]), fv(&p["s"]), fv(&p["l"]));
    if base.is_object() { o += &format!("body.dark{{{}}}\nhtml.dark,body.dark{{background:hsl({} {}% {}%)!important}}\n", dark(base), fv(&base["h"]), fv(&base["s"]), 9.0 + fv(&base["l"]).max(0.0) * 0.5); }
    for (k, sel) in SEL {
        let own = v["part"][k].is_object();
        let p = if own { &v["part"][k] } else { base };
        if !p.is_object() || (k == "menu" && !own) { continue; } // 메뉴바는 아이콘줄 안에 있어 그 색을 물려받음
        if k == "menu" { o += "#mbar{background-color:var(--sf)}\n"; }
        let (h, s, l) = (fv(&p["h"]), fv(&p["s"]), fv(&p["l"]));
        if own { o += &format!("body.dark {}{{{}}}\n", sel, dark(p)); }
        if k == "board" { let c = format!("hsl({h} {s}% {:.1}%)", 10.0 + l.max(-4.0)); o += &format!("body.dark #board{{--skb:{c};background-color:{c}!important}}\n"); }
        let (sf, ls) = (97.0 + l * 0.25, (s * 1.1).min(50.0));
        // 밝은 화면의 페이지는 색 변수를 그대로 물려받으므로, 페이지가 든 작업 바탕은 바탕색만 바꿈
        if k == "board" { let c = format!("hsl({h} {ls}% {:.1}%)", sf - 7.0); o += &format!("body:not(.dark) #board{{--skb:{c}}}\nbody:not(.dark) #board,body:not(.dark) .intro{{background-color:{c}!important}}\n"); }
        else {
            // 「전체」는 통합정보와 테마 창에도
            let more = if k == "top" && base.is_object() { light_vars(base, "body:not(.dark) .intro,body:not(.dark) #thWin,body:not(.dark) #setDlg") } else { String::new() };
            o += &more;
            o += &light_vars(p, &format!("body:not(.dark) {sel}"));
            o += &format!("body:not(.dark) {sel}{{background-color:var(--sf)!important}}\n");
        }
        if let Some(c) = skin::css(k, sel, &p["img"]) { o += &c; }
        else if let Some(c) = pattern(&sv(&p["p"]), "var(--thP)") { o += &format!("{sel}{{{c}}}\nbody.dark {sel}{{--thP:hsl({h} {s}% 70% / .1)}}\nbody:not(.dark) {sel}{{--thP:hsl({h} {s}% 25% / .1)}}\n"); }
    }
    // 쪽 안은 테마를 받지 않음
    o + "}\n"
}
/// 밝은 화면의 바탕 · 선 변수
fn light_vars(p: &Value, sel: &str) -> String {
    let (h, s, l) = (fv(&p["h"]), (fv(&p["s"]) * 1.1).min(50.0), 97.0 + fv(&p["l"]) * 0.25);
    format!("{sel}{{--sf:hsl({h} {s}% {:.1}%);--sf2:hsl({h} {s}% {:.1}%);--bg0:hsl({h} {s}% {:.1}%);--paper:hsl({h} {s}% {:.1}%);--line:hsl({h} {s}% 30% / .16);--line2:hsl({h} {s}% 30% / .26);--rule:hsl({h} {s}% 80%)}}\n", l, l - 3.5, l - 6.0, l - 6.0)
}
fn put_css(v: &Value) {
    let c = css_of(v);
    let s = q("#thcss").or_else(|| { let s = create("style", ""); s.set_id("thcss"); doc().body()?.append_child(&s).ok()?; Some(s) });
    if let Some(s) = s { if s.text_content().unwrap_or_default() != c { s.set_text_content(Some(&c)); } }
}
pub fn apply() { let v = read(); put_css(&v["now"]); skin::need(&v["now"]); if let Some(b) = doc().body() { cls(&b, "skstill", v["still"] == json!(true)); } }

// ───── 고르는 줄 · 꾸미는 창 ─────
fn chip(v: &Value, name: &str, on: bool) -> String {
    let part = |k: &str| { let p = &v["part"][k]; if p.is_object() { p.clone() } else { v["part"]["base"].clone() } };
    let c = |k: &str, l0: f64| { let p = part(k); if p.is_object() { format!("hsl({} {}% {}%)", fv(&p["h"]), fv(&p["s"]), l0 + fv(&p["l"])) } else { format!("hsl(195 6% {}%)", l0) } };
    let a = v["a"].as_f64().unwrap_or(189.0);
    format!(r#"<button type="button" class="thc{}" data-th="{}" aria-pressed="{}"><i style="background:{}"><u style="background:{}"></u><u style="background:{}"></u><u style="background:{}"></u><u style="background:{}"></u><u style="background:hsl({} 55% 58%)"></u></i><span>{}</span></button>"#,
        if on { " on" } else { "" }, esc(name), on, c("board", 12.0), c(if v["part"]["menu"].is_object() { "menu" } else { "top" }, 20.0), c("top", 20.0), c("ltb", 17.0), c("side", 17.0), a, esc(name))
}
fn chips(v: &Value) -> String {
    let on = sv(&v["on"]);
    let mut h = chip(&Value::Null, PLAIN, on == PLAIN);
    for s in SETS { h += &chip(&preset(s.0).unwrap_or(Value::Null), s.0, on == s.0); }
    if let Some(m) = v["mine"].as_object() { for (k, x) in m { h += &chip(x, k, on == *k); } }
    format!(r#"<div class="thcs">{}</div>"#, h)
}
/// 「화면」 설정에 넣을 줄
pub fn row() -> String {
    format!(r#"<div class="vset thset"><span>{}</span>{}<button type="button" class="sm" data-thopen="1">{}</button></div>"#, t::TH_NAME, chips(&read()), t::TH_OPEN)
}
fn pick(name: &str) {
    let mut v = read();
    let now = if name == PLAIN { Value::Null } else { preset(name).unwrap_or_else(|| v["mine"][name].clone()) };
    v["now"] = now; v["on"] = json!(name);
    write(&v); apply(); view::draw(); paint();
}
pub fn slider(id: &str, name: &str, lo: f64, hi: f64, v: f64) -> String {
    format!(r#"<label class="thr th-{id}"><span>{name}</span><input type="range" data-ths="{id}" min="{lo}" max="{hi}" step="1" value="{v}"><b>{v}</b></label>"#)
}
/// 따로 정하지 않은 자리가 따르는 곳
fn follows(now: &Value, at: &str) -> &'static str { if at == "menu" && now["part"]["top"].is_object() { "top" } else { "base" } }
fn paint() {
    let Some(d) = q("#thWin") else { return };
    let v = read();
    let at = AT.with(|a| *a.borrow());
    let own = v["now"]["part"][at].is_object();
    let up = follows(&v["now"], at);
    let base = &v["now"]["part"][up];
    let p = if own { &v["now"]["part"][at] } else { base };
    let (h, s, l) = if p.is_object() { (fv(&p["h"]), fv(&p["s"]), fv(&p["l"])) } else { (195.0, 0.0, 0.0) };
    let tabs: String = t::TH_PARTS.iter().map(|(k, n)| format!(r#"<button type="button" data-thp="{}" aria-pressed="{}" class="{}">{}</button>"#, k, *k == at, if *k == at { "on" } else { "" }, n)).collect();
    let cur = p["p"].as_str().unwrap_or("");
    let pats: String = t::TH_PATS.iter().map(|(k, n)| format!(r#"<button type="button" data-thk="{}" aria-pressed="{}" class="{}">{}</button>"#, k, *k == cur, if *k == cur { "on" } else { "" }, n)).collect();
    let on = sv(&v["on"]);
    let mine = v["mine"].get(&on).is_some();
    let top = d.query_selector(".thb").ok().flatten().map(|b| b.scroll_top()).unwrap_or(0);
    d.set_inner_html(&format!(r#"<div class="thh"><b>{}</b><small>{}</small><button type="button" class="thx" aria-label="닫기">✕</button></div><div class="thb">{}
<div class="thps">{}</div>{}{}{}{}
{}
{}
<div class="thn"><input type="text" maxlength="20" placeholder="{}" aria-label="{}" value="{}"><button type="button" class="sm" data-thsave="1">{}</button>{}</div>{}<p>{}</p></div>"#,
        t::TH_TITLE, if on.is_empty() { t::TH_EDITED.to_string() } else { esc(&on) }, chips(&v), tabs,
        if at != "base" { if own { format!(r#"<button type="button" class="sm" data-thsame="1">{}</button>"#, if up == "top" { t::TH_SAME_TOP } else { t::TH_SAME }) } else { format!("<p>{}</p>", if up == "top" { t::TH_FOLLOW_TOP } else { t::TH_FOLLOW }) } } else { String::new() },
        slider("h", t::TH_HUE, 0.0, 360.0, h), slider("s", t::TH_SAT, 0.0, 50.0, s), slider("l", t::TH_LIT, -8.0, 10.0, l),
        if at == "base" { String::new() } else { format!(r#"<div class="thr"><span>{}</span><div class="gdsw">{}</div></div>{}"#, t::TH_PAT, pats, skin::rows(if own { &p["img"] } else { &Value::Null })) },
        slider("a", t::TH_ACC, 0.0, 360.0, v["now"]["a"].as_f64().unwrap_or(189.0)),
        t::TH_NAME_PH, t::TH_NAME_PH, if mine { esc(&on) } else { String::new() }, t::TH_SAVE,
        if mine { format!(r#"<button type="button" class="sm" data-thdel="1">{}</button>"#, t::TH_DEL) } else { String::new() }, skin::foot(v["still"] == json!(true)), t::TH_NOTE));
    if let Some(b) = d.query_selector(".thb").ok().flatten() { b.set_scroll_top(top); }
}
/// 지금 고른 자리에 그림 (null = 뺌)
pub fn put_img(at: &'static str, m: Value) {
    let was = AT.with(|a| a.replace(at));
    change("img", m, true);
    AT.with(|a| a.replace(was)); paint(); skin::sweep(&read());
}
pub fn at() -> &'static str { AT.with(|a| *a.borrow()) }
pub fn now() -> (String, Value) { let v = read(); (sv(&v["on"]), v["now"].clone()) }
pub fn toggle_still() { let mut v = read(); v["still"] = json!(v["still"] != json!(true)); write(&v); apply(); paint(); }
/// 불러온 스킨을 내 테마로 (처음부터 있는 이름이면 뒤에 2)
pub fn take(name: &str, x: &Value) -> Option<String> {
    let x = clean(x)?;
    let mut v = read();
    let mut n: String = name.chars().filter(|c| !c.is_control()).take(20).collect::<String>().trim().to_string();
    if n.is_empty() { n = "스킨".into(); }
    if n == PLAIN || preset(&n).is_some() { n += " 2"; }
    v["mine"][&n] = x.clone(); v["now"] = x; v["on"] = json!(n);
    write(&v); apply(); view::draw(); paint(); skin::sweep(&v);
    Some(n)
}
/// 지금 테마의 값 하나를 바꿈. keep=false면 화면에만 (막대를 끄는 동안)
fn change(k: &str, x: Value, keep: bool) {
    let mut v = read();
    let at = AT.with(|a| *a.borrow());
    if !v["now"].is_object() { v["now"] = json!({"a": null, "part": {}}); }
    if k == "a" { v["now"]["a"] = x; } else {
        if !v["now"]["part"][at].is_object() {
            let mut b = v["now"]["part"][follows(&v["now"], at)].clone();
            if !b.is_object() { b = json!({"h": 195, "s": 0, "l": 0, "p": ""}); }
            b["p"] = json!(""); if let Some(o) = b.as_object_mut() { o.remove("img"); }
            v["now"]["part"][at] = b;
        }
        match k.strip_prefix("img.") { Some(f) => v["now"]["part"][at]["img"][f] = x, None => v["now"]["part"][at][k] = x }
    }
    put_css(&v["now"]);
    if keep { v["on"] = json!(""); write(&v); apply(); view::draw(); paint(); }
}
fn save() {
    let n = q("#thWin .thn input").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_string()).unwrap_or_default();
    if n.is_empty() { toast(t::TH_NEED); return; }
    if n == PLAIN || preset(&n).is_some() { toast(t::TH_TAKEN); return; }
    let mut v = read();
    if !v["now"].is_object() { v["now"] = json!({"a": 189, "part": {}}); }
    v["mine"][&n] = v["now"].clone(); v["on"] = json!(n);
    write(&v); view::draw(); paint(); toast(&t::th_saved(&n));
}
pub fn close() { if let Some(d) = q("#thWin") { d.remove(); } }
pub fn open() {
    if let Some(d) = q("#setDlg") { cls(&d, "on", false); } // 바뀌는 모습이 보이게 설정 창은 접음
    if q("#thWin").is_none() {
        let d = create("div", ""); d.set_id("thWin");
        d.set_attribute("role", "dialog").ok(); d.set_attribute("aria-label", t::TH_TITLE).ok();
        if let Some(b) = doc().body() { b.append_child(&d).ok(); }
        listen::<MouseEvent>(&d, "click", None, |e| {
            let at = |s: &str, k: &str| closest(&e.target(), s).map(|b| data(&b, k));
            if closest(&e.target(), ".thx").is_some() { close(); }
            else if let Some(p) = at("[data-thp]", "thp") { if let Some(x) = t::TH_PARTS.iter().find(|x| x.0 == p) { AT.with(|a| *a.borrow_mut() = x.0); } paint(); }
            else if let Some(k) = at("[data-thk]", "thk") { change("p", json!(k), true); }
            else if closest(&e.target(), "[data-thsame]").is_some() {
                let mut v = read(); let at = AT.with(|a| *a.borrow());
                if let Some(o) = v["now"]["part"].as_object_mut() { o.remove(at); }
                v["on"] = json!(""); write(&v); apply(); view::draw(); paint();
            }
            else if let Some(k) = at("[data-skf]", "skf") { change("img.fit", json!(k), true); }
            else if let Some(k) = at("[data-skm]", "skm") { change("img.mv", json!(k), true); }
            else if closest(&e.target(), "[data-skoff]").is_some() { put_img(self::at(), Value::Null); }
            else if closest(&e.target(), "[data-skstill]").is_some() { toggle_still(); }
            else if closest(&e.target(), "[data-skout]").is_some() { skin::export(); }
            else if closest(&e.target(), "[data-thsave]").is_some() { save(); }
            else if closest(&e.target(), "[data-thdel]").is_some() {
                let mut v = read(); let on = sv(&v["on"]);
                if let Some(m) = v["mine"].as_object_mut() { m.remove(&on); }
                v["on"] = json!(""); write(&v); view::draw(); paint(); skin::sweep(&v);
            }
        });
        let go = |e: &web_sys::Event, keep: bool| {
            let Some(i) = e.target().and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) else { return };
            if i.type_() == "file" { if keep { skin::picked(&i); } return; }
            let k = data(&i, "ths");
            if k.is_empty() { return; }
            let x = i.value_as_number();
            if let Some(b) = i.next_element_sibling() { b.set_text_content(Some(&x.to_string())); }
            change(&k, json!(x), keep);
        };
        listen::<web_sys::Event>(&d, "input", None, move |e| go(&e, false));
        listen::<web_sys::Event>(&d, "change", None, move |e| go(&e, true));
        listen::<KeyboardEvent>(&d, "keydown", None, |e| match e.key().as_str() {
            "Escape" => { e.stop_propagation(); close(); }
            "Enter" if closest(&e.target(), ".thn input").is_some() => { e.prevent_default(); save(); }
            _ => {}
        });
    }
    paint();
}
pub fn wire() {
    if let Some(b) = doc().body() { let s = create("style", ""); s.set_id("thwcss"); s.set_text_content(Some(include_str!("theme.css"))); b.append_child(&s).ok(); }
    listen::<MouseEvent>(&doc().into(), "click", None, |e| {
        if let Some(b) = closest(&e.target(), "[data-th]") { pick(&data(&b, "th")); }
        else if closest(&e.target(), "[data-thopen]").is_some() { open(); }
    });
    apply();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sets_and_bad_values() {
        for s in SETS { let v = preset(s.0).unwrap(); assert_eq!(clean(&v).unwrap(), v, "{} 값이 한도를 넘음", s.0); assert!(!css_of(&v).contains(".sheet")); }
        assert!(css_of(&Value::Null).is_empty());
        let v = clean(&json!({"a": 999, "part": {"top": {"h": "x", "s": 1, "l": 1}, "side": {"h": 10, "s": 90, "l": 80, "p": "url(x)"}}})).unwrap();
        assert_eq!(v, json!({"a": 360.0, "part": {"side": {"h": 10.0, "s": 50.0, "l": 5.0, "p": ""}}}));
    }
}
