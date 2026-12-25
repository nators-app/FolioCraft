//! 통합정보 「화면」 상자 바로 아래의 「AI · API · MCP · 플러그인」 자리 — AI에 관한 설정은 모두 여기 한 곳.
//! - 어떤 일(채팅 · 시안 잡기 · 다듬기)에 어떤 AI를 쓸지, 회사마다 API 키와 동의, 이 PC의 AI 주소, 한도 (본체 src/chat.rs가 지님)
//! - AI 앱에 잇기(aiconn.rs)와 바깥 프로그램(ext.rs)도 이 안에 그려짐. 메뉴 · 채팅에서 열어도 여기로 옴
//! - 키는 넣는 순간 본체로 보내고 화면에는 있음 · 없음만
use super::*;
use super::chat::{api, btn, node, put, val};

pub const WORKS: [(&str, &str); 3] = [("채팅", "채팅"), ("시안", "시안 잡기"), ("다듬기", "다듬기")];
thread_local! {
    static STATE: RefCell<Value> = const { RefCell::new(Value::Null) };
    /// 이 PC의 AI마다 찾은 모델 (또는 까닭)
    static LOCAL: RefCell<HashMap<String, Result<Value, String>>> = RefCell::new(HashMap::new());
    static SHOWN: RefCell<bool> = const { RefCell::new(false) };
}
const STYLE: &str = "#aiSet{padding-bottom:64px}#aiSet h3{font-size:14px;margin:20px 0 6px}#aiSet h3:first-of-type{margin-top:2px}#aiSet h3 small,#aiSet .q{font-weight:400;color:var(--t2,#4E585C);font-size:12px}#aiSet .q{margin:3px 0}
#aiSet .r{display:flex;gap:8px;align-items:center;flex-wrap:wrap;padding:7px 0;border-bottom:1px solid var(--line,#E3E8E8)}#aiSet .r>b{width:112px;flex:none;font-size:13px}#aiSet .r .q{flex-basis:100%;margin:0 0 0 120px}
#aiSet .aset select,#aiSet .aset input,#aiSet .aset button{font:inherit;font-size:13px;color:inherit;border:1px solid var(--line2,#C7D2D1);border-radius:6px;background:var(--sf,#fff);padding:4px 9px;min-width:0}#aiSet .aset select{width:220px}#aiSet .aset input[type=password]{width:260px}#aiSet .aset input.n{width:80px}#aiSet .aset button{cursor:pointer}#aiSet .aset button.go{background:#2E6E79;border-color:#2E6E79;color:#fff}
#aiSet .yes{color:var(--acc,#2E6E79);font-weight:600}#aiSet .bld.ain{display:block;position:static;background:none;z-index:auto}#aiSet .ain .bwin{width:auto;max-width:none;max-height:none;overflow:visible;padding:0;margin:0;background:none;box-shadow:none;border:0}#aiSet .ain .bh b{display:none}";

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

/// 「화면」 판에 붙일 조각
pub fn nodes() -> Vec<web_sys::Node> {
    let h = create("h2", ""); h.set_id("aiSetH");
    h.set_inner_html("AI · API · MCP · 플러그인 <small>어떤 일에 어떤 AI를 쓸지, 무엇을 이어 쓸지 (이 PC에만 적히고 문서에는 들어가지 않음)</small>");
    let c = create("div", "card0"); c.set_id("aiSet");
    put(&c, &node("style", "", STYLE));
    for (id, k) in [("aiOwn", "aset"), ("aiApps", ""), ("aiExts", "")] { let e = create("div", k); e.set_id(id); put(&c, &e); }
    vec![h.into(), c.into()]
}
/// 여기로 데려옴 (메뉴 · 채팅)
pub fn go(at: &str) {
    info::show_tab("info"); ui::show_sec("i-view", true);
    SHOWN.with(|s| *s.borrow_mut() = false); shown();
    let at = if at == "aiSet" { "#aiSetH".to_string() } else { format!("#{}", at) };
    let c = Closure::once_into_js(move || if let Some(e) = q(&at) {
        let hh = q(".intro .itabs").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0);
        let y = win().scroll_y().unwrap_or(0.0) + e.get_bounding_client_rect().top() - hh - 10.0;
        win().scroll_to_with_x_and_y(0.0, y.max(0.0));
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 350);
}
/// 「화면」 판이 보이게 되면 한 번 채움
pub fn shown() {
    if doc().body().and_then(|b| b.get_attribute("data-tab")).as_deref() != Some("info") || q(".ipane.on #aiSet").is_none() || SHOWN.with(|s| s.replace(true)) { return; }
    if !pg::server() { if let Some(o) = q("#aiOwn") { o.set_text_content(Some("PAS 실행 파일로 연 화면에서만 정할 수 있습니다.")); } return; }
    spawn_local(load());
    aiconn::open(); ext::open();
}
pub async fn load() {
    match api("state", None).await {
        Ok(v) => { STATE.with(|s| *s.borrow_mut() = v); }
        Err(e) => toast(&e.1),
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
fn draw() {
    let Some(h) = q("#aiOwn") else { return };
    // 적던 키는 다시 그려도 남김
    let kept: Vec<(String, String)> = qa("#aiOwn input[type=password]").iter().filter_map(|e| { let i = e.dyn_ref::<web_sys::HtmlInputElement>()?; Some((i.id(), i.value())) }).filter(|x| !x.1.is_empty()).collect();
    let (s, ps) = (state(), provs());
    if ps.is_empty() { return; }
    let at = doc().active_element().map(|e| e.id()).unwrap_or_default();
    h.set_text_content(None);
    put(&h, &node("h3", "", "어떤 일에 어떤 AI를 쓸까요"));
    let names: Vec<(String, String)> = ps.iter().map(|p| (sv(&p["id"]), sv(&p["이름"]))).collect();
    for (i, (w, t)) in WORKS.iter().enumerate() {
        let r = create("div", "r"); put(&r, &node("b", "", t));
        let (p, same) = (who(w), i > 0 && !s["일들"][*w].is_object());
        let mut l = names.clone(); if i > 0 { l.insert(0, (String::new(), "채팅과 같은 AI".into())); }
        put(&r, &pick(&format!("aiCo{}", i), &format!("{} — 회사", t), &l, &if same { String::new() } else { sv(&p["id"]) }));
        if !same { put(&r, &pick(&format!("aiMo{}", i), &format!("{} — 모델", t), &model_opts(&p), &sv(&p["모델"]))); }
        if !ready(&p) { put(&r, &node("span", "q", if p["키"] != true { "아래에서 API 키를 넣어 주세요" } else if sv(&p["모델"]).is_empty() { "아래에서 모델을 찾아 주세요" } else { "아래에서 「알겠습니다」를 눌러 주세요" })); }
        put(&h, &r);
    }
    put(&h, &node("p", "q", "값은 100만 토큰마다 보낼 때 / 받을 때의 어림입니다. 한글은 한 글자가 1~2토큰쯤 됩니다. 이 PC의 AI는 돈이 들지 않지만, 읽고 쓰는 도구만 주고 짧게 시키므로 한 페이지씩 맡기는 것이 좋습니다."));
    let r = create("div", "r"); put(&r, &node("b", "", "생각 깊이"));
    put(&r, &pick("aiDeep", "생각 깊이", &[("low", "얕게 (빠르고 쌈)"), ("medium", "보통"), ("high", "깊게 (느리고 비쌈)")].map(|x| (x.0.to_string(), x.1.to_string())), &sv(&s["깊이"])));
    for (id, n, k) in [("aiJob", "부탁 하나", "부탁상한"), ("aiMon", "한 달", "달상한")] {
        let i = create("input", "n"); i.set_id(id); i.set_attribute("inputmode", "decimal").ok(); i.set_attribute("aria-label", &format!("{} 한도", n)).ok(); i.set_attribute("value", &fv(&s[k]).to_string()).ok();
        put(&r, &node("span", "", n)); put(&r, &i); put(&r, &node("span", "", "달러까지"));
    }
    put(&h, &r);
    put(&h, &node("h3", "", "회사와 API 키"));
    put(&h, &node("p", "q", "키는 이 PC의 윈도우 자격 증명 관리자에만 두고 화면에 다시 보이지 않습니다. 쓸 회사 것만 넣으면 됩니다. 여럿이 쓰는 PC에서는 넣지 마세요."));
    for p in &ps {
        let id = sv(&p["id"]);
        let r = create("div", "r"); r.set_attribute("data-prov", &id).ok(); put(&r, &node("b", "", &sv(&p["이름"])));
        let b = |k: &str, t: &str, c: &str| { let b = btn("", t, ""); b.set_attribute("data-do", k).ok(); if !c.is_empty() { b.set_class_name(c); } b };
        if p["내PC"] == true {
            put(&r, &node("span", "", "주소 127.0.0.1 :"));
            let i = create("input", "n"); i.set_id(&format!("aiPort_{}", id)); i.set_attribute("inputmode", "numeric").ok(); i.set_attribute("aria-label", &format!("{} 문 번호", sv(&p["이름"]))).ok(); i.set_attribute("value", &(fv(&p["문번호"]) as u32).to_string()).ok(); put(&r, &i);
            put(&r, &b("find", "모델 찾기", ""));
            match local_models(&id) { Some(Ok(v)) => put(&r, &node("span", "yes", &format!("모델 {}개", v.as_array().map(|a| a.len()).unwrap_or(0)))), Some(Err(e)) => put(&r, &node("span", "", &e)), None => {} }
        } else if p["키"] == true { put(&r, &node("span", "yes", "API 키: 있음")); put(&r, &b("keydel", "키 지우기", "")); }
        else {
            put(&r, &node("span", "", "API 키: 없음"));
            let i = create("input", ""); i.set_id(&format!("aiKey_{}", id)); for (k, v) in [("type", "password"), ("autocomplete", "off"), ("spellcheck", "false"), ("placeholder", "그 회사 홈페이지에서 만든 키"), ("aria-label", &format!("{} API 키", sv(&p["이름"])))] { i.set_attribute(k, v).ok(); } put(&r, &i);
            put(&r, &b("key", "키 넣기", "go"));
        }
        if p["키"] == true {
            if p["동의"] != true { put(&r, &b("ok", "읽었고 쓰겠습니다", "go")); }
            put(&r, &node("div", "q", &sv(&p["동의글"])));
        }
        put(&h, &r);
    }
    for (id, v) in kept { if let Some(i) = q(&format!("#{}", id)).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(&v); } }
    if !at.is_empty() { if let Some(e) = q(&format!("#aiOwn #{}", at)) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); he(&e).focus_with_options(&o).ok(); } }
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
    if k.trim().is_empty() { toast("API 키를 붙여 넣어 주세요"); return; }
    save(json!({"제공자": id, "키": k}), "key");
}
pub fn wire() {
    let Some(h) = q("#aiOwn") else { return };
    listen::<MouseEvent>(&h, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-do]") else { return };
        let id = closest(&e.target(), "[data-prov]").map(|r| data(&r, "prov")).unwrap_or_default();
        match data(&b, "do").as_str() {
            "key" => key_put(id),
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
        e.stop_propagation();
        if e.key() == "Enter" { if let Some(p) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|e| e.id().strip_prefix("aiKey_").map(String::from)) { e.prevent_default(); key_put(p); } }
    });
    shown();
}
async fn nap(ms: i32) { let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); }); let _ = JsFuture::from(p).await; }
