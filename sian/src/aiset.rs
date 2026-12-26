//! 설정 창 「AI와 API 키」 — 어떤 일(채팅 · 시안 잡기 · 다듬기)에 어떤 AI를 쓸지, 회사마다 API 키와 동의, 이 PC의 AI 주소, 한도 (본체 src/chat.rs가 지님)
//! - AI 앱에 잇기(aiconn.rs)와 바깥 프로그램(ext.rs)은 옆 갈래 「앱과 플러그인」. 메뉴 · 채팅에서 열어도 그 자리로 감
//! - 키는 넣는 순간 본체로 보내고 화면에는 있음 · 없음만
use super::*;
use super::chat::{api, btn, node, put, val};

pub const WORKS: [(&str, &str); 3] = [("채팅", "채팅"), ("시안", "시안 잡기"), ("다듬기", "다듬기")];
thread_local! {
    static STATE: RefCell<Value> = const { RefCell::new(Value::Null) };
    /// 이 PC의 AI마다 찾은 모델 (또는 까닭)
    static LOCAL: RefCell<HashMap<String, Result<Value, String>>> = RefCell::new(HashMap::new());
    /// 키를 바꾸려고 다시 연 회사 · 키를 넣지 못한 까닭
    static EDIT: RefCell<String> = const { RefCell::new(String::new()) };
    static BAD: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    /// 「다른 PC로 옮기기」: 연 것(out · in) · 결과 (됨, 말) · 일하는 중
    static MOVE: RefCell<(&'static str, Option<(bool, String)>, bool)> = const { RefCell::new(("", None, false)) };
}
/// 갈래에 넣어 두는 자리 (창을 만들 때 한 번)
pub const OWN: &str = r#"<div id="aiSet"><div id="aiOwn"></div></div>"#;

pub fn state() -> Value { STATE.with(|s| s.borrow().clone()) }
pub fn spent(m: &Value) { STATE.with(|s| s.borrow_mut()["달쓴"] = m.clone()); }
fn provs() -> Vec<Value> { state()["제공자들"].as_array().cloned().unwrap_or_default() }
fn prov(id: &str) -> Value { provs().into_iter().find(|p| p["id"] == id).unwrap_or(Value::Null) }
/// 이 일에 쓰는 AI (「모델」은 이 일에 고른 것)
pub fn who(work: &str) -> Value {
    let s = state();
    let j = &s["일들"][work];
    if !j.is_object() { return prov(&sv(&s["제공자"])); }
    let mut p = prov(&sv(&j["제공자"]));
    if p.is_object() { p["모델"] = j["모델"].clone(); }
    p
}
pub fn ready(p: &Value) -> bool { p["키"] == true && p["동의"] == true && !sv(&p["모델"]).is_empty() }
pub fn model_name(p: &Value) -> String { p["모델들"].as_array().into_iter().flatten().find(|m| m["id"] == p["모델"]).map(|m| sv(&m["이름"])).unwrap_or(sv(&p["모델"])) }

/// 여기로 데려옴 (메뉴 · 채팅). at: aiSet = 이 갈래, aiApps · aiExts = 「앱과 플러그인」의 그 자리
pub fn go(at: &'static str) {
    if at == "aiSet" { setwin::open("ai"); return; }
    setwin::open("apps");
    if at == "aiExts" { let c = Closure::once_into_js(|| if let Some(e) = q("#aiExts") { e.scroll_into_view(); }); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 350); }
}
/// 갈래가 보이게 되면 물어서 채움
pub fn shown() {
    EDIT.with(|e| e.borrow_mut().clear()); BAD.with(|b| b.borrow_mut().clear()); MOVE.with(|m| *m.borrow_mut() = ("", None, false));
    let Some(o) = q("#aiOwn") else { return };
    if !(pg::server() || memweb::ai()) { o.set_inner_html(setwin::NEED); return; }
    if provs().is_empty() { o.set_inner_html(&format!(r#"{}<p class="nt" role="status">AI 설정을 불러오는 중입니다.</p>"#, setwin::SKEL)); }
    spawn_local(load());
}
pub async fn load() {
    match api("state", None).await {
        Ok(v) => { STATE.with(|s| *s.borrow_mut() = v); }
        Err(e) => { if provs().is_empty() { if let Some(o) = q("#aiOwn") { o.set_inner_html(&format!(r#"<p class="er" role="alert">AI 설정을 불러오지 못했습니다. {}</p>"#, esc(&e.1))); } } else { toast(&e.1); } }
    }
    draw(); chat::foot();
}
fn save(v: Value, path: &'static str) {
    spawn_local(async move {
        match api(path, Some(v)).await { Ok(s) => { if s["제공자들"].is_array() { STATE.with(|x| *x.borrow_mut() = s); draw(); chat::foot(); } else { load().await; } } Err(e) => { toast(&e.1); draw(); } }
    });
}

fn pick(id: &str, name: &str, opts: &[(String, String)], now: &str) -> Element {
    let s = create("select", ""); s.set_id(id); s.set_attribute("aria-label", name).ok();
    for (v, t) in opts { let o = node("option", "", t); o.set_attribute("value", v).ok(); if v == now { o.set_attribute("selected", "").ok(); } put(&s, &o); }
    s
}
fn local_models(id: &str) -> Option<Result<Value, String>> { LOCAL.with(|l| l.borrow().get(id).cloned()) }
fn model_opts(p: &Value) -> Vec<(String, String)> {
    let (local, now, id) = (p["내PC"] == true, sv(&p["모델"]), sv(&p["id"]));
    let l = if local { local_models(&id).and_then(|r| r.ok()).unwrap_or_default() } else { p["모델들"].clone() };
    let mut o: Vec<(String, String)> = l.as_array().into_iter().flatten().map(|m| (sv(&m["id"]), if local { sv(&m["이름"]) } else { format!("{} · {} / {}달러", sv(&m["이름"]), fv(&m["넣기"]), fv(&m["내기"])) })).collect();
    if !o.iter().any(|m| m.0 == now) { o.insert(0, (now.clone(), if now.is_empty() { "모델을 골라 주세요".into() } else { now })); }
    o
}
/// 줄 하나 → (줄, 조절 칸, 그 안의 한 줄)
fn row(name: &str) -> (Element, Element, Element) {
    let (r, c, l) = (create("div", "sr"), create("div", "ct"), create("div", "line"));
    put(&c, &l); put(&r, &node("div", "nm", name)); put(&r, &c);
    (r, c, l)
}
fn draw() {
    let Some(h) = q("#aiOwn") else { return };
    // 적던 키는 다시 그려도 남김
    let kept: Vec<(String, String)> = qa("#aiOwn input[type=password]").iter().filter_map(|e| { let i = e.dyn_ref::<web_sys::HtmlInputElement>()?; Some((i.id(), i.value())) }).filter(|x| !x.1.is_empty()).collect();
    let (s, ps) = (state(), provs());
    if ps.is_empty() { return; }
    let at = doc().active_element().map(|e| e.id()).unwrap_or_default();
    let keys = q("#aiFcKeys"); // 적던 키 · 비밀번호가 다시 그려도 남게 그대로 다시 끼움
    h.set_text_content(None);
    put(&h, &node("h4", "", "어떤 일에 어떤 AI를 쓸까요"));
    let names: Vec<(String, String)> = ps.iter().map(|p| (sv(&p["id"]), sv(&p["이름"]))).collect();
    for (i, (w, t)) in WORKS.iter().enumerate() {
        let (r, c, l) = row(t);
        let (p, same) = (who(w), i > 0 && !s["일들"][*w].is_object());
        let mut o = names.clone(); if i > 0 { o.insert(0, (String::new(), "채팅과 같은 AI".into())); }
        put(&l, &pick(&format!("aiCo{}", i), &format!("{} — 회사", t), &o, &if same { String::new() } else { sv(&p["id"]) }));
        if !same { put(&l, &pick(&format!("aiMo{}", i), &format!("{} — 모델", t), &model_opts(&p), &sv(&p["모델"]))); }
        if !ready(&p) && !same { put(&c, &node("p", "nt", if p["키"] != true { "아래에서 API 키를 넣어 주세요." } else if sv(&p["모델"]).is_empty() { "아래에서 모델을 찾아 주세요." } else { "아래에서 「읽었고 쓰겠습니다」를 눌러 주세요." })); }
        if i == 0 { put(&c, &node("p", "nt", "값은 100만 토큰마다 보낼 때 / 받을 때의 어림입니다. 한글은 한 글자가 1~2토큰쯤 됩니다.")); }
        put(&h, &r);
    }
    let (r, _, l) = row("생각 깊이");
    put(&l, &pick("aiDeep", "생각 깊이", &[("low", "얕게 (빠르고 쌈)"), ("medium", "보통"), ("high", "깊게 (느리고 비쌈)")].map(|x| (x.0.to_string(), x.1.to_string())), &sv(&s["깊이"])));
    put(&h, &r);
    let (r, _, l) = row("쓰는 돈 한도");
    for (id, n, k) in [("aiJob", "부탁 하나", "부탁상한"), ("aiMon", "한 달", "달상한")] {
        let g = create("label", "tgl");
        let i = create("input", "num"); i.set_id(id); i.set_attribute("inputmode", "decimal").ok(); i.set_attribute("aria-label", &format!("{} 한도", n)).ok(); i.set_attribute("value", &fv(&s[k]).to_string()).ok();
        put(&g, &node("span", "", n)); put(&g, &i); put(&g, &node("span", "", "달러")); css(&g, "margin-right", "12px");
        put(&l, &g);
    }
    put(&h, &r);
    put(&h, &node("h4", "", "API 키"));
    let web = memweb::ai();
    if web { put(&h, &keys.unwrap_or_else(|| { let d = create("div", ""); d.set_id("aiFcKeys"); d })); put(&h, &node("h4", "", "보내는 것과 요금")); }
    if web && !ps.iter().any(|p| p["키"] == true) { put(&h, &node("p", "nt", "키를 넣으면 무엇이 그 회사로 나가는지 여기에 보입니다. 읽고 눌러야 보낼 수 있습니다.")); }
    if !web { put(&h, &node("p", "nt", "키는 이 PC의 윈도우 자격 증명 관리자에만 보관하고, 넣은 뒤에는 다시 보이지 않습니다. 쓸 회사 것만 넣으면 됩니다. 여럿이 쓰는 PC에서는 넣지 마세요."));
    { let n = node("p", "nt", "FolioCraft는 키를 모으지 않습니다. 고른 AI 회사를 부를 때만 그 회사로 보냅니다. 키의 보관과 사용 요금은 사용자 본인에게 책임이 있습니다."); n.set_id("aiDuty"); put(&h, &n); } }
    let edit = EDIT.with(|e| e.borrow().clone());
    for p in &ps {
        let (id, name, has) = (sv(&p["id"]), sv(&p["이름"]), p["키"] == true);
        if web && !has { continue; } // 웹의 키 칸은 demo/보관.js 가 그림 (키 값이 이쪽으로 오지 않음)
        let (r, c, l) = row(&name); r.set_attribute("data-prov", &id).ok();
        let b = |k: &str, t: &str, c: &str| { let b = btn("", t, ""); b.set_attribute("data-do", k).ok(); b.set_class_name(&format!("sm{}", c)); b };
        if p["내PC"] == true {
            let g = create("span", "tgl"); put(&g, &node("span", "", "127.0.0.1 :"));
            let i = create("input", "num"); i.set_id(&format!("aiPort_{}", id)); i.set_attribute("inputmode", "numeric").ok(); i.set_attribute("aria-label", &format!("{} 문 번호", name)).ok(); i.set_attribute("value", &(fv(&p["문번호"]) as u32).to_string()).ok(); put(&g, &i);
            put(&l, &g); put(&l, &b("find", "모델 찾기", ""));
            put(&c, &node("p", "nt", "이 PC에서 도는 AI는 돈이 들지 않습니다. 한 페이지씩 맡기는 것이 좋습니다."));
            match local_models(&id) { Some(Ok(v)) => put(&c, &node("p", "nt ok", &format!("모델 {}개를 찾았습니다.", v.as_array().map(|a| a.len()).unwrap_or(0)))), Some(Err(e)) => put(&c, &node("p", "er", &e)), None => {} }
        } else if web { put(&l, &node("span", "", if p["동의"] == true { "쓰기로 했습니다" } else { "아직 보내지 않습니다" }));
        } else if has && edit != id { put(&l, &node("span", "", "키가 있습니다")); put(&l, &b("keyre", "바꾸기", "")); put(&l, &b("keydel", "지우기", "")); }
        else {
            let i = create("input", ""); i.set_id(&format!("aiKey_{}", id)); for (k, v) in [("type", "password"), ("autocomplete", "off"), ("spellcheck", "false"), ("placeholder", "회사 홈페이지에서 만든 키"), ("aria-label", &format!("{} API 키", name))] { i.set_attribute(k, v).ok(); } put(&l, &i);
            put(&l, &b("key", "키 넣기", " pri"));
            if has { put(&l, &b("keyno", "그만두기", "")); }
        }
        if let Some(e) = BAD.with(|b| b.borrow().get(&id).cloned()) { let e = node("p", "er", &e); e.set_attribute("role", "alert").ok(); put(&c, &e); }
        if has {
            put(&c, &node("p", "nt", &sv(&p["동의글"])));
            if p["동의"] != true { let g = create("div", "line mt"); put(&g, &b("ok", "읽었고 쓰겠습니다", " pri")); put(&c, &g); }
        }
        put(&h, &r);
    }
    if !web { draw_move(&h, ps.iter().any(|p| p["내PC"] != true && p["키"] == true)); } // 웹의 꺼내기 · 넣기는 demo/보관.js
    for (id, v) in kept { if let Some(i) = q(&format!("#{}", id)).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(&v); } }
    if web && q("#aiFcKeys [data-fc]").is_none() { memweb::draw("drawKeys", "#aiFcKeys"); }
    if !at.is_empty() { if let Some(e) = q(&format!("#aiOwn #{}", at)) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); he(&e).focus_with_options(&o).ok(); } }
}
/// 다른 PC로 옮기기: 비밀번호로 잠근 파일. 키 값은 본체 안에서만 오가고 화면에는 회사 이름만
fn draw_move(h: &Element, any: bool) {
    let (on, said, busy) = MOVE.with(|m| m.borrow().clone());
    let b = |k: &str, t: &str, c: &str| { let b = btn("", t, ""); b.set_attribute("data-do", k).ok(); b.set_class_name(&format!("sm{}", c)); if busy { b.set_attribute("disabled", "").ok(); } b };
    let pw = |id: &str, t: &str| { let i = create("input", ""); i.set_id(id); for (k, v) in [("type", "password"), ("autocomplete", "new-password"), ("spellcheck", "false"), ("placeholder", t), ("aria-label", t)] { i.set_attribute(k, v).ok(); } i };
    let (r, c, l) = row("다른 PC로 옮기기"); r.set_id("aiMove");
    match on {
        "out" => {
            put(&l, &pw("mvPw", "잠글 비밀번호 (8자 이상)")); put(&l, &pw("mvPw2", "한 번 더"));
            let g = create("div", "line mt"); put(&g, &b("mvout", if busy { "꺼내는 중" } else { "폴더를 골라 꺼내기" }, " pri")); put(&g, &b("mvno", "그만두기", "")); put(&c, &g);
            put(&c, &node("p", "nt", "비밀번호를 잊으면 파일을 열 수 없습니다. 옮긴 뒤에는 파일을 지워 주세요."));
        }
        "in" => {
            put(&l, &pw("mvPw", "꺼낼 때 정한 비밀번호"));
            let g = create("label", "tgl mt"); let i = create("input", ""); i.set_id("mvOver"); i.set_attribute("type", "checkbox").ok(); put(&g, &i); put(&g, &node("span", "", "이미 넣은 키도 파일의 것으로 바꾸기")); put(&c, &g);
            let g = create("div", "line mt"); put(&g, &b("mvin", if busy { "여는 중" } else { "키 파일 고르기" }, " pri")); put(&g, &b("mvno", "그만두기", "")); put(&c, &g);
        }
        _ => {
            put(&l, &node("span", "", "비밀번호로 잠근 파일로 옮깁니다"));
            let o = b("mvo", "꺼내기", ""); if !any { o.set_attribute("disabled", "").ok(); } put(&l, &o); put(&l, &b("mvi", "넣기", ""));
            if !any { put(&c, &node("p", "nt", "이 PC에는 아직 꺼낼 키가 없습니다.")); }
        }
    }
    if let Some((ok, t)) = said { let e = node("p", if ok { "nt ok" } else { "er" }, &t); e.set_attribute("role", if ok { "status" } else { "alert" }).ok(); put(&c, &e); }
    put(h, &r);
}
fn moved(on: Option<&'static str>, said: Option<(bool, String)>, busy: bool) { MOVE.with(|m| { let mut m = m.borrow_mut(); if let Some(o) = on { m.0 = o; } m.1 = said; m.2 = busy; }); draw(); }
fn wipe() { for s in ["#mvPw", "#mvPw2"] { if let Some(i) = q(s).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(""); } } }
fn key_out() {
    let (a, b) = (val("#mvPw"), val("#mvPw2"));
    if a.chars().count() < 8 { moved(None, Some((false, "비밀번호는 8자 이상으로 적어 주세요.".into())), false); return; }
    if a != b { moved(None, Some((false, "두 비밀번호가 다릅니다.".into())), false); return; }
    moved(None, None, true);
    spawn_local(async move {
        match api("key/out", Some(json!({"비번": a}))).await {
            Ok(v) if v["취소"] == true => moved(None, None, false),
            Ok(v) => { wipe(); moved(Some(""), Some((true, format!("{}의 키를 잠가 꺼냈습니다. {}", names(&v["회사들"]), sv(&v["길"])))), false); }
            Err(e) => moved(None, Some((false, e.1)), false),
        }
    });
}
fn names(v: &Value) -> String { v.as_array().into_iter().flatten().map(sv).collect::<Vec<_>>().join(", ") }
fn key_in() {
    if val("#mvPw").is_empty() { moved(None, Some((false, "비밀번호를 먼저 적어 주세요.".into())), false); return; }
    let Some(i) = create("input", "").dyn_into::<web_sys::HtmlInputElement>().ok() else { return };
    i.set_type("file"); i.set_accept(".json"); i.set_id("mvFile"); i.set_attribute("hidden", "").ok();
    if let Some(o) = q("#mvFile") { o.remove(); }
    if let Some(p) = q("#aiSet") { put(&p, &i); }
    let me = i.clone();
    listen::<web_sys::Event>(&i, "change", None, move |_| {
        let Some(f) = me.files().and_then(|l| l.get(0)) else { return };
        me.remove();
        let (pw, over) = (val("#mvPw"), q("#mvOver").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()).map(|e| e.checked()).unwrap_or(false));
        moved(None, None, true);
        spawn_local(async move {
            let t = if f.size() > 65536.0 { String::new() } else { JsFuture::from(f.text()).await.ok().and_then(|t| t.as_string()).unwrap_or_default() };
            match api("key/in", Some(json!({"비번": pw, "글": t, "바꿈": over}))).await {
                Ok(v) => {
                    wipe(); let (a, b) = (names(&v["넣음"]), names(&v["그대로"]));
                    let mut m = if a.is_empty() { String::new() } else { format!("{}의 키를 넣었습니다. ", a) };
                    if !b.is_empty() { m += &format!("{}은(는) 이미 키가 있어 그대로 두었습니다.", b); }
                    MOVE.with(|x| *x.borrow_mut() = ("", Some((true, m.trim().into())), false)); load().await;
                }
                Err(e) => moved(None, Some((false, e.1)), false),
            }
        });
    });
    i.click();
}
/// 이 PC의 AI에 어떤 모델이 있는지 물음. 고른 일에 모델이 아직 없으면 첫 것으로
async fn find(id: String) {
    let r = api(&format!("models?제공자={}", id), None).await.map(|v| v["모델들"].clone()).map_err(|e| e.1);
    let r = match r { Ok(v) if v.as_array().map(|a| a.is_empty()).unwrap_or(true) => Err("모델이 없습니다. 그 프로그램에서 모델을 먼저 받아 주세요.".into()), x => x };
    let first = r.as_ref().ok().map(|v| v[0]["id"].clone());
    LOCAL.with(|l| l.borrow_mut().insert(id.clone(), r));
    let Some(first) = first else { draw(); return };
    for (i, (w, _)) in WORKS.iter().enumerate() {
        let p = who(w);
        if p["id"] == json!(id) && sv(&p["모델"]).is_empty() && (i == 0 || state()["일들"][*w].is_object()) { save(json!({"일": w, "제공자": id, "모델": first}), "set"); return; }
    }
    draw();
}
fn key_put(id: String) {
    let sel = format!("#aiKey_{}", id);
    let k = val(&sel);
    if let Some(i) = q(&sel).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(""); }
    if k.trim().is_empty() { bad(&id, "API 키를 붙여 넣어 주세요."); return; }
    // 키 값은 여기서 본체로만 가고 어디에도 남기지 않음. 넣지 못하면 까닭만 그 줄 밑에
    spawn_local(async move {
        match api("key", Some(json!({"제공자": id, "키": k}))).await {
            Ok(_) => { EDIT.with(|e| e.borrow_mut().clear()); BAD.with(|b| b.borrow_mut().remove(&id)); load().await; }
            Err(e) => bad(&id, &e.1),
        }
    });
}
fn bad(id: &str, why: &str) { BAD.with(|b| b.borrow_mut().insert(id.into(), why.into())); draw(); if let Some(i) = q(&format!("#aiKey_{}", id)) { he(&i).focus().ok(); } }
pub fn wire() {
    let Some(h) = q("#aiOwn") else { return };
    if memweb::ai() { listen::<web_sys::Event>(&win().into(), "fc-keys", None, |_| spawn_local(load())); }
    listen::<MouseEvent>(&h, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-do]") else { return };
        let id = closest(&e.target(), "[data-prov]").map(|r| data(&r, "prov")).unwrap_or_default();
        match data(&b, "do").as_str() {
            "key" => key_put(id),
            "keyre" => { EDIT.with(|e| *e.borrow_mut() = id.clone()); draw(); if let Some(i) = q(&format!("#aiKey_{}", id)) { he(&i).focus().ok(); } }
            "keyno" => { EDIT.with(|e| e.borrow_mut().clear()); BAD.with(|b| b.borrow_mut().remove(&id)); if let Some(i) = q(&format!("#aiKey_{}", id)).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(""); } draw(); }
            "mvo" | "mvi" => { moved(Some(if data(&b, "do") == "mvo" { "out" } else { "in" }), None, false); if let Some(i) = q("#mvPw") { he(&i).focus().ok(); } }
            "mvno" => { wipe(); moved(Some(""), None, false); }
            "mvout" => key_out(),
            "mvin" => key_in(),
            "keydel" => save(json!({"제공자": id}), "key/del"),
            "ok" => save(json!({"회사": id, "동의": true}), "set"),
            "find" => { toast("모델을 찾는 중입니다"); spawn_local(find(id)); }
            _ => {}
        }
    });
    listen::<web_sys::Event>(&h, "change", None, |e| {
        let Some(id) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|e| e.id()) else { return };
        let v = val(&format!("#{}", id));
        let work = |p: &str| id.strip_prefix(p).and_then(|n| n.parse::<usize>().ok()).and_then(|i| WORKS.get(i)).map(|w| w.0);
        if let Some(w) = work("aiCo") {
            save(json!({"일": w, "제공자": v}), "set");
            if prov(&v)["내PC"] == true { spawn_local(async move { nap(300).await; find(v).await; }); }
        }
        else if let Some(w) = work("aiMo") { save(json!({"일": w, "제공자": who(w)["id"], "모델": v}), "set"); }
        else if id == "aiDeep" { save(json!({"깊이": v}), "set"); }
        else if id == "aiJob" || id == "aiMon" { match v.trim().parse::<f64>() { Ok(x) => save(json!({ if id == "aiJob" { "부탁상한" } else { "달상한" }: x }), "set"), Err(_) => { toast("한도는 숫자로 적어 주세요"); draw(); } } }
        else if let Some(p) = id.strip_prefix("aiPort_") { match v.trim().parse::<u32>() { Ok(n) => { LOCAL.with(|l| l.borrow_mut().remove(p)); save(json!({"회사": p, "문번호": n}), "set") } Err(_) => { toast("문 번호는 숫자로 적어 주세요"); draw(); } } }
    });
    // 글을 쓰는 동안 화면의 단축키가 듣지 않게
    listen::<KeyboardEvent>(&h, "keydown", None, |e| {
        if e.key() != "Escape" { e.stop_propagation(); }
        if e.key() == "Enter" && e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|e| e.id().starts_with("mvPw")).unwrap_or(false) { e.prevent_default(); if MOVE.with(|m| m.borrow().0 == "out") { key_out() } else { key_in() } return; }
        if e.key() == "Enter" { if let Some(p) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|e| e.id().strip_prefix("aiKey_").map(String::from)) { e.prevent_default(); key_put(p); } }
    });
}
async fn nap(ms: i32) { let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); }); let _ = JsFuture::from(p).await; }
