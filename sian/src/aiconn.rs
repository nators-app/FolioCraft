//! 「AI 연결」 창 — 이 PC의 AI 프로그램에 PAS 를 연결하고 풂.
//! 설정 파일을 고치는 일은 모두 본체(src/aiapps.rs)가 함. 화면은 프로그램 이름표(id)만 보냄.
//! 자리: 통합정보 「화면」 아래 (aiset.rs). window.__sianAi()는 거기로 데려감
use super::*;

thread_local! {
    static APPS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static SAY: RefCell<String> = const { RefCell::new(String::new()) };
    static SNIP: RefCell<String> = const { RefCell::new(String::new()) };
    static BUSY: RefCell<bool> = const { RefCell::new(false) };
}

const HEAD: &str = "이 PC의 AI 앱에 PAS 잇기 (MCP · 플러그인)";
const TITLE: &str = "AI 연결";
const NOTE: &str = "이 PC에서 찾은 AI 프로그램에 PAS를 연결합니다. 다른 연결은 건드리지 않습니다.";
/// 연결한 뒤에 쓰는 것들 (메뉴 「AI」에도 같은 줄이 있음)
const MORE: &str = r#"<div class="mut" style="margin:6px 0;line-height:2"><button type="button" class="sm" data-go="aibar">AI에게 화면 맡기기</button> <button type="button" class="sm" data-go="chat">AI와 대화</button>
<br>연결한 AI는 처음에는 화면을 보기만 합니다. 직접 움직이려 하면 그때 화면에서 허락을 묻습니다.</div>"#;
const STYLE: &str = "<style>#aiDlg .bwin{width:min(720px,calc(94vw/var(--uiz,1)))}#aiDlg .air{display:flex;gap:8px;align-items:center;padding:7px 2px;border-bottom:1px solid var(--line)}\
#aiDlg .air .an{flex:1;min-width:0}#aiDlg .air .an b{font-size:13px}#aiDlg .air small{display:block;color:var(--ink3);font-size:11px;overflow-wrap:anywhere}\
#aiDlg .ast{font-size:11.5px;border-radius:12px;padding:2px 9px;background:var(--sf2);color:var(--t2);white-space:nowrap}\
#aiDlg .ast.connected{background:#DDF0E4;color:#17603A}#aiDlg .ast.old,#aiDlg .ast.partial,#aiDlg .ast.double,#aiDlg .ast.disabled{background:#FBF0D9;color:#7A5410}\
#aiDlg .ast.broken,#aiDlg .ast.unreadable,#aiDlg .ast.foreign{background:#FBE3E1;color:#9B2C24}\
#aiDlg .say{margin:6px 0;padding:6px 9px;background:var(--sf2);color:var(--t1);border-radius:6px;white-space:pre-line}#aiDlg textarea{width:100%;box-sizing:border-box;height:130px;font:12px monospace}\
#aiDlg summary{cursor:pointer;margin:8px 0 2px;color:var(--ink3)}#aiDlg button:disabled{opacity:.5;cursor:default}</style>";

/// 본체에 물음 (GET · POST). 화면 표를 함께 보냄
async fn ask(method: &str, path: &str) -> Result<Value, String> {
    let token = Reflect::get(&win(), &"__pasToken".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let h = js_sys::Object::new();
    let o = js_sys::Object::new();
    let _ = Reflect::set(&h, &"x-pas-token".into(), &token.into());
    let _ = Reflect::set(&o, &"method".into(), &method.into());
    let _ = Reflect::set(&o, &"headers".into(), &h);
    let lost = || "PAS 프로그램이 대답하지 않습니다. 검은 창이 켜져 있는지 보고 화면을 새로고침해 주세요".to_string();
    let f: Function = Reflect::get(&win(), &"fetch".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = f.call2(&win(), &format!("/api/ai/{path}").into(), &o).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let r = JsFuture::from(p).await.map_err(|_| lost())?;
    let text: Function = Reflect::get(&r, &"text".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = text.call0(&r).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let t = JsFuture::from(p).await.map_err(|_| lost())?.as_string().unwrap_or_default();
    serde_json::from_str(&t).map_err(|_| lost())
}
fn say(s: String) { SAY.with(|x| *x.borrow_mut() = s); }
fn busy() -> bool { BUSY.with(|b| *b.borrow()) }
fn set_busy(on: bool) { BUSY.with(|b| *b.borrow_mut() = on); }
fn app_name(id: &str) -> String { APPS.with(|a| a.borrow().iter().find(|x| x["id"] == id).map(|x| sv(&x["name"])).unwrap_or_default()) }

async fn reload() {
    match ask("GET", "list").await {
        Ok(v) => APPS.with(|a| *a.borrow_mut() = v["apps"].as_array().cloned().unwrap_or_default()),
        Err(m) => say(m),
    }
    set_busy(false);
    draw();
}
/// 하나 하기 → 결과 글 → 다시 찾기
async fn act(what: &'static str, id: String) {
    let method = if what == "snippet" { "GET" } else { "POST" };
    let r = ask(method, &format!("{what}?id={id}")).await;
    let name = app_name(&id);
    match r {
        Ok(v) if what == "snippet" && v["ok"] == true => {
            let text = sv(&v["msg"]);
            copy(&text);
            SNIP.with(|s| *s.borrow_mut() = text);
            say(format!("{name}에 넣을 글을 복사했습니다. 아래 글을 그 프로그램 설정에 붙여 넣으세요."));
        }
        Ok(v) => say(format!("{name}: {}", sv(&v["msg"]))),
        Err(m) => say(m),
    }
    reload().await;
}
fn copy(text: &str) {
    let Ok(cb) = Reflect::get(&win().navigator(), &"clipboard".into()) else { return };
    let Some(f) = Reflect::get(&cb, &"writeText".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) else { return };
    let _ = f.call1(&cb, &text.into());
}
fn can(a: &Value, what: &str) -> bool { a["can"].as_array().map(|c| c.iter().any(|x| x == what)).unwrap_or(false) }
/// 「모두 연결」이 손댈 것
fn waiting() -> Vec<Value> { APPS.with(|a| a.borrow().iter().filter(|x| can(x, "connect") || can(x, "fix")).cloned().collect()) }
async fn all(list: Vec<Value>) {
    let mut out = vec![];
    for a in list {
        let id = sv(&a["id"]);
        match ask("POST", &format!("connect?id={id}")).await {
            Ok(v) => out.push(format!("{}: {}", sv(&a["name"]), sv(&v["msg"]))),
            Err(m) => { out.push(m); break; }
        }
    }
    say(out.join("\n"));
    reload().await;
}

fn row(a: &Value) -> String {
    let dis = if busy() { " disabled" } else { "" };
    let btns: String = [("connect", "연결", " pri"), ("fix", "고치기", " pri"), ("file", "설정 파일로 연결", ""), ("disconnect", "풀기", ""), ("test", "연결 확인", ""), ("copy", "넣을 글 복사", "")]
        .iter().filter(|(k, _, _)| can(a, k))
        .map(|(k, label, c)| format!(r#"<button type="button" class="sm{c}" data-ai="{k}"{dis}>{label}</button>"#)).collect();
    let small: String = ["note", "detail", "file"].iter().map(|k| sv(&a[*k])).filter(|s| !s.is_empty()).map(|s| format!("<small>{}</small>", esc(&s))).collect();
    format!(r#"<div class="air" data-id="{}"><div class="an"><b>{}</b>{}</div><span class="ast {}">{}</span>{}</div>"#, esc(&sv(&a["id"])), esc(&sv(&a["name"])), small, esc(&sv(&a["state"])), esc(&sv(&a["label"])), btns)
}
fn draw() {
    let Some(d) = q("#aiDlg") else { return };
    let top = d.query_selector(".bwin").ok().flatten().map(|w| w.scroll_top()).unwrap_or(0);
    let open = d.query_selector("details[open]").ok().flatten().is_some();
    let (mut here, mut away) = (String::new(), String::new());
    APPS.with(|a| for x in a.borrow().iter() {
        let gone = x["state"] == "none" || (x["state"] == "manual" && sv(&x["label"]).contains("없음"));
        if gone { away += &row(x) } else { here += &row(x) }
    });
    if here.is_empty() { here = format!(r#"<div class="mut">{}</div>"#, if busy() { "찾는 중…" } else { "이 PC에서 AI 프로그램을 찾지 못했습니다." }); }
    let said = SAY.with(|s| s.borrow().clone());
    let snip = SNIP.with(|s| s.borrow().clone());
    let dis = if busy() || waiting().is_empty() { " disabled" } else { "" };
    let away = if away.is_empty() { away } else { format!(r#"<details{}><summary>이 PC에 없는 프로그램</summary>{}</details>"#, if open { " open" } else { "" }, away) };
    d.set_inner_html(&format!(
        r#"{STYLE}<div class="bwin" role="group" aria-label="{TITLE}"><div class="bh"><b>{TITLE}</b><span class="sp"></span><button type="button" class="sm pri" data-ai="all"{dis}>모두 연결</button><button type="button" class="sm" data-ai="again">다시 찾기</button></div><div class="mut">{NOTE}</div>{MORE}{}{}{here}{away}</div>"#,
        if said.is_empty() { String::new() } else { format!(r#"<div class="say" role="status">{}</div>"#, esc(&said)) },
        if snip.is_empty() { String::new() } else { format!("<textarea readonly>{}</textarea>", esc(&snip)) },
    ));
    if let Some(w) = d.query_selector(".bwin").ok().flatten() { w.set_scroll_top(top); }
}

fn click(e: MouseEvent) {
    let t = e.target();
    
    if let Some(b) = closest(&t, "[data-go]") { acts::ai_open(&data(&b, "go")); return; }
    let Some(b) = closest(&t, "[data-ai]") else { return };
    let what = data(&b, "ai");
    if busy() { return; }
    let id = closest(&t, ".air").map(|r| data(&r, "id")).unwrap_or_default();
    SNIP.with(|s| s.borrow_mut().clear());
    let what = match what.as_str() {
        "connect" | "fix" => "connect",
        "file" => "file",
        "disconnect" => "disconnect",
        "test" => "test",
        "copy" => "snippet",
        "all" => {
            let list = waiting();
            if list.is_empty() { return; }
            let files: String = list.iter().map(|a| format!("\n· {}  {}", sv(&a["name"]), sv(&a["file"]))).collect();
            if !win().confirm_with_message(&format!("다음 설정 파일에 PAS 연결을 넣습니다. 고치기 전 사본을 남깁니다.\n{files}\n\n계속할까요?")).unwrap_or(false) { return; }
            set_busy(true); say("연결하는 중…".into()); draw();
            spawn_local(all(list));
            return;
        }
        "again" => { set_busy(true); say(String::new()); draw(); spawn_local(reload()); return; }
        _ => return,
    };
    set_busy(true);
    say(if what == "test" { "확인하는 중… (10초까지)".into() } else { "하는 중…".into() });
    draw();
    spawn_local(act(what, id));
}

/// 통합정보의 AI 자리(aiset.rs) 안에 그림
pub fn open() {
    let Some(host) = q("#aiApps") else { return };
    let d = q("#aiDlg").unwrap_or_else(|| {
        let h = create("h3", ""); h.set_text_content(Some(HEAD)); let _ = host.append_child(&h);
        let d = create("div", "bld ain"); d.set_id("aiDlg");
        let _ = host.append_child(&d);
        listen::<MouseEvent>(&d, "click", None, click);
        // 글을 쓰는 동안 화면의 단축키가 듣지 않게
        listen::<KeyboardEvent>(&d, "keydown", None, |e| e.stop_propagation());
        d
    });
    say(String::new());
    SNIP.with(|s| s.borrow_mut().clear());
    set_busy(true);
    draw();
    spawn_local(reload());
}
pub fn wire() {
    let f = Closure::<dyn FnMut()>::new(|| aiset::go("aiApps"));
    let _ = Reflect::set(&win(), &"__sianAi".into(), f.as_ref());
    f.forget();
}
