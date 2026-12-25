//! 「바깥 프로그램」 창 — AI가 빌려 쓸 다른 프로그램(ArtCraft 등)을 넣고 · 켜고 · 기능을 고름.
//! 하는 일은 모두 본체(src/ext). 켜고 끄는 것은 이 창에서만 됨 (AI 연결에는 그 길이 없음).
//! 자리: 통합정보 「화면」 아래 (aiset.rs). window.__sianExt()는 거기로 데려감
use super::*;

#[derive(Default)]
struct St { apps: Vec<Value>, found: Option<Vec<Value>>, tools: Vec<Value>, open: String, say: String, busy: bool, form: bool, exe: String, args: String }
thread_local! { static ST: RefCell<St> = RefCell::new(St::default()); }
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R { ST.with(|s| f(&mut s.borrow_mut())) }

const HEAD: &str = "바깥 프로그램 이어 쓰기 (MCP)";
const TITLE: &str = "바깥 프로그램";
const NOTE: &str = "이 PC에 깔린 다른 프로그램의 기능을 AI가 빌려 쓰게 합니다. 처음에는 모두 꺼져 있습니다. 프로그램에는 파일의 사본만 건네고, 만든 것은 「AI 제안」으로만 문서에 들어옵니다.";
const STYLE: &str = "<style>#extDlg .bwin{width:min(760px,calc(94vw/var(--uiz,1)))}#extDlg .xr{display:flex;gap:8px;align-items:center;flex-wrap:wrap;padding:8px 2px;border-bottom:1px solid #F0F2F2}\
#extDlg .xn{flex:1;min-width:180px}#extDlg small{display:block;color:var(--ink3);font-size:11px;overflow-wrap:anywhere}\
#extDlg .xs{font-size:11.5px;border-radius:12px;padding:2px 9px;background:#EEF1F1;white-space:nowrap}#extDlg .xs.on{background:#DDF0E4;color:#17603A}#extDlg .xs.no{background:#FBE3E1;color:#9B2C24}\
#extDlg .say{margin:6px 0;padding:6px 9px;background:#F3F6F6;border-radius:6px;white-space:pre-line;overflow-wrap:anywhere}\
#extDlg .xt{margin:0 0 8px 12px;padding:6px 10px;border-left:3px solid #DDE5E5}#extDlg .xt label{display:flex;gap:8px;align-items:flex-start;padding:4px 0}#extDlg .xt label.off{opacity:.55}\
#extDlg .xd{background:#F5F6F6;border-radius:4px;padding:2px 6px;margin-top:2px;max-height:52px;overflow:auto}#extDlg .xh{margin:8px 0 2px;font-weight:600}\
#extDlg .xf input,#extDlg .xf textarea{width:100%;box-sizing:border-box;margin:2px 0 8px}#extDlg .xf textarea{height:84px;font:12px monospace}#extDlg button:disabled{opacity:.5;cursor:default}</style>";

async fn ask(what: &str, body: Value) -> Result<Value, String> {
    let lost = || "PAS 프로그램이 대답하지 않습니다. 검은 창이 켜져 있는지 보고 화면을 새로고침해 주세요".to_string();
    let token = Reflect::get(&win(), &"__pasToken".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let (h, o) = (js_sys::Object::new(), js_sys::Object::new());
    let _ = Reflect::set(&h, &"x-pas-token".into(), &token.into());
    let get = what == "list";
    let _ = Reflect::set(&o, &"method".into(), &(if get { "GET" } else { "POST" }).into());
    let _ = Reflect::set(&o, &"headers".into(), &h);
    if !get { let _ = Reflect::set(&o, &"body".into(), &body.to_string().into()); }
    let f: Function = Reflect::get(&win(), &"fetch".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = f.call2(&win(), &format!("/api/ext/{what}").into(), &o).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let r = JsFuture::from(p).await.map_err(|_| lost())?;
    let text: Function = Reflect::get(&r, &"text".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = text.call0(&r).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let t = JsFuture::from(p).await.map_err(|_| lost())?.as_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&t).map_err(|_| lost())?;
    if v["ok"] == true { Ok(v) } else { Err(sv(&v["msg"])) }
}
/// 부탁 → 목록 갱신 → 알림. 되지 않았으면 까닭을 보임
fn go(what: &'static str, body: Value, wait: &str, done: impl FnOnce(&mut St, &Value) + 'static) {
    st(|s| { s.busy = true; s.say = wait.into(); });
    draw();
    spawn_local(async move {
        let r = ask(what, body).await;
        st(|s| {
            s.busy = false;
            s.say.clear();
            match &r { Ok(v) => { if let Some(l) = v["apps"].as_array() { s.apps = l.clone(); } done(s, v) } Err(m) => s.say = m.clone() }
        });
        draw();
    });
}

fn app_row(s: &St, a: &Value) -> String {
    let id = sv(&a["id"]);
    let dis = if s.busy { " disabled" } else { "" };
    let on = a["on"] == true;
    let (c, l) = if a["missing"] == true { ("no", "파일이 없음") } else if on { ("on", "켜짐") } else { ("", "꺼짐") };
    let n = a["allowed"].as_u64().unwrap_or(0);
    let pick = if on { format!(r#"<button type="button" class="sm" data-x="tools"{dis}>{}</button>"#, if s.open == id { "접기" } else { "기능 고르기" }) } else { String::new() };
    let mut h = format!(r#"<div class="xr" data-id="{}"><div class="xn"><b>{}</b><small>{}</small><small>{}</small></div><span class="xs {c}">{l}</span>{pick}<button type="button" class="sm{}" data-x="{}"{dis}>{}</button><button type="button" class="sm" data-x="remove"{dis}>목록에서 빼기</button></div>"#,
        esc(&id), esc(&sv(&a["name"])), esc(&sv(&a["exe"])), if n == 0 { "켠 기능 없음".to_string() } else { format!("켠 기능 {}개{}", n, if on { "" } else { " (프로그램이 꺼져 있어 쓰지 않음)" }) },
        if on { "" } else { " pri" }, if on { "off" } else { "on" }, if on { "끄기" } else { "켜기" });
    if s.open == id && on && !s.tools.is_empty() {
        h += &format!(r#"<div class="xt" data-id="{}"><div class="mut">AI가 쓸 기능만 켜세요. 회색 글은 그 프로그램이 보낸 설명입니다.</div>"#, esc(&id));
        let mut part = "";
        for (i, t) in s.tools.iter().enumerate() {
            let now = if t["never"] == true { "켤 수 없음 (안전을 위해 막아 둔 기능)" } else if t["care"].is_string() { "조심" } else { "기능" };
            if now != part { part = now; h += &format!(r#"<div class="xh">{now}</div>"#); }
            h += &format!(r#"<label class="{}"><input type="checkbox" data-t="{i}"{}{}><span><b>{}</b>{}{}<small class="xd">{}</small></span></label>"#,
                if t["never"] == true { "off" } else { "" }, if t["on"] == true { " checked" } else { "" }, if t["never"] == true || s.busy { " disabled" } else { "" }, esc(&sv(&t["name"])),
                if t["changed"] == true { "<small>프로그램이 바뀌어 다시 꺼 두었습니다. 설명을 보고 켜 주세요.</small>" } else { "" },
                t["care"].as_str().map(|c| format!("<small>{}</small>", esc(c))).unwrap_or_default(), esc(&sv(&t["desc"])));
        }
        h += "</div>";
    }
    h
}
fn draw() {
    let Some(d) = q("#extDlg") else { return };
    let top = d.query_selector(".bwin").ok().flatten().map(|w| w.scroll_top()).unwrap_or(0);
    let h = st(|s| {
        let dis = if s.busy { " disabled" } else { "" };
        let mut h = format!(r#"{STYLE}<div class="bwin" role="group" aria-label="{TITLE}"><div class="bh"><b>{TITLE}</b><span class="sp"></span><button type="button" class="sm pri" data-x="find"{dis}>ArtCraft 찾기</button><button type="button" class="sm" data-x="form"{dis}>직접 넣기</button></div><div class="mut">{NOTE}</div>"#);
        if !s.say.is_empty() { h += &format!(r#"<div class="say" role="status">{}</div>"#, esc(&s.say)); }
        if s.form {
            h += &format!(r#"<div class="xf xt"><label for="xExe">실행 파일의 전체 경로</label><input id="xExe" type="text" value="{}" placeholder="C:\…\이름.exe"><label for="xArgs">함께 줄 글 (한 줄에 하나, 없으면 비움). {{읽는폴더}} · {{쓰는폴더}}는 PAS가 만든 폴더로 바뀝니다</label><textarea id="xArgs">{}</textarea><button type="button" class="sm pri" data-x="add"{dis}>목록에 넣기</button></div>"#, esc(&s.exe), esc(&s.args));
        }
        for (i, f) in s.found.iter().flatten().enumerate() {
            h += &format!(r#"<div class="xr"><div class="xn"><b>{}</b><small>{}</small></div><span class="xs">찾음</span><button type="button" class="sm pri" data-x="take" data-i="{i}"{dis}>목록에 넣기</button></div>"#, esc(&sv(&f["name"])), esc(&sv(&f["exe"])));
        }
        for a in &s.apps { h += &app_row(s, a); }
        if s.apps.is_empty() && s.found.as_ref().map(|f| f.is_empty()).unwrap_or(true) && !s.busy { h += r#"<div class="mut">아직 넣은 프로그램이 없습니다.</div>"#; }
        h + "</div>"
    });
    d.set_inner_html(&h);
    if let Some(w) = d.query_selector(".bwin").ok().flatten() { w.set_scroll_top(top); }
}
fn sure(m: &str) -> bool { win().confirm_with_message(m).unwrap_or(false) }
fn val(id: &str) -> String { q(id).and_then(|e| Reflect::get(&e, &"value".into()).ok()).and_then(|v| v.as_string()).unwrap_or_default() }
fn keep_form() { if q("#extDlg #xExe").is_some() { let (e, a) = (val("#xExe"), val("#xArgs")); st(|s| { s.exe = e; s.args = a; }); } }

fn toggle(t: &Element, i: usize) {
    let Some((id, app, x)) = st(|s| s.tools.get(i).cloned().map(|x| (s.open.clone(), s.apps.iter().find(|a| a["id"] == s.open.as_str()).map(|a| sv(&a["name"])).unwrap_or_default(), x))) else { return };
    let on = Reflect::get(t, &"checked".into()).ok().map(|v| v.is_truthy()).unwrap_or(false);
    let name = sv(&x["name"]);
    if on { if let Some(c) = x["care"].as_str() { if !sure(&format!("「{}」의 「{}」 기능을 AI가 쓰게 할까요?\n\n{}.\nPAS는 파일의 사본만 건네지만, 프로그램이 실제로 하는 일은 PAS가 막지 못합니다. 믿는 프로그램만 켜세요.", app, name, c)) { draw(); return; } } }
    go("allow", json!({"id": id, "tool": name, "mark": x["mark"], "on": on}), "저장하는 중…", move |s, _| { if let Some(t) = s.tools.get_mut(i) { t["on"] = json!(on); t["changed"] = json!(false); } });
}
fn click(e: MouseEvent) {
    let t = e.target();
    
    if st(|s| s.busy) { return; }
    if let Some(c) = closest(&t, "input[data-t]") { if let Ok(i) = data(&c, "t").parse() { toggle(&c, i); } return; }
    let Some(b) = closest(&t, "[data-x]") else { return };
    keep_form();
    let id = closest(&t, ".xr").map(|r| data(&r, "id")).unwrap_or_default();
    let name = st(|s| s.apps.iter().find(|a| a["id"] == id.as_str()).map(|a| sv(&a["name"])).unwrap_or_default());
    match data(&b, "x").as_str() {
        "find" => go("find", json!({}), "찾는 중…", |s, v| {
            let l = v["found"].as_array().cloned().unwrap_or_default();
            if l.is_empty() { s.say = "새로 넣을 ArtCraft 프로그램을 찾지 못했습니다. 이미 넣었거나, 다른 곳에 깔려 있으면 「직접 넣기」로 넣어 주세요.".into(); }
            s.found = Some(l);
        }),
        "form" => { st(|s| s.form = !s.form); draw(); }
        "take" => {
            let Some(f) = data(&b, "i").parse::<usize>().ok().and_then(|i| st(|s| s.found.as_ref().and_then(|l| l.get(i).cloned()))) else { return };
            let exe = f["exe"].clone();
            go("add", f, "넣는 중…", move |s, _| { if let Some(l) = s.found.as_mut() { l.retain(|x| x["exe"] != exe); } s.say = "목록에 넣었습니다. 아직 꺼져 있습니다. 「켜기」를 누르고 기능을 골라 주세요.".into(); });
        }
        "add" => {
            let (exe, args) = st(|s| (s.exe.trim().to_string(), s.args.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>()));
            go("add", json!({"exe": exe, "args": args}), "넣는 중…", |s, _| { s.form = false; s.exe.clear(); s.args.clear(); s.say = "목록에 넣었습니다. 아직 꺼져 있습니다. 「켜기」를 누르고 기능을 골라 주세요.".into(); });
        }
        "on" => {
            let a = st(|s| s.apps.iter().find(|a| a["id"] == id.as_str()).cloned()).unwrap_or_default();
            let line = std::iter::once(sv(&a["exe"])).chain(a["args"].as_array().into_iter().flatten().map(sv)).collect::<Vec<_>>().join("\n   ");
            if !sure(&format!("「{}」을(를) 켤까요?\n\nPAS가 이 PC에서 다음 프로그램을 실행합니다.\n   {}\n\n믿는 프로그램인지 확인해 주세요.", name, line)) { return; }
            go("on", json!({"id": id, "on": true}), "켜는 중…", |s, _| s.say = "켰습니다. 「기능 고르기」에서 AI가 쓸 기능을 골라 주세요.".into());
        }
        "off" => go("on", json!({"id": id, "on": false}), "끄는 중…", |s, _| { s.open.clear(); s.tools.clear(); }),
        "tools" => {
            if st(|s| s.open == id) { st(|s| { s.open.clear(); s.tools.clear(); }); draw(); return; }
            st(|s| { s.open.clear(); s.tools.clear(); });
            go("tools", json!({"id": id}), &format!("「{}」에게 기능을 묻는 중… (20초까지)", name), |s, v| {
                s.open = sv(&v["id"]); s.tools = v["tools"].as_array().cloned().unwrap_or_default();
                let n = s.tools.iter().filter(|t| t["changed"] == true).count();
                if s.tools.is_empty() { s.say = "이 프로그램이 내놓은 기능이 없습니다.".into(); } else if n > 0 { s.say = format!("프로그램이 바뀌어 기능 {}개를 다시 꺼 두었습니다. 확인하고 켜 주세요.", n); }
            });
        }
        "remove" => {
            if !sure(&format!("「{}」을(를) 목록에서 뺄까요? 켜 둔 기능 선택도 함께 사라집니다.\n프로그램 자체는 지우지 않습니다.", name)) { return; }
            go("remove", json!({"id": id}), "빼는 중…", |s, _| { s.open.clear(); s.tools.clear(); s.found = None; });
        }
        _ => {}
    }
}

/// 통합정보의 AI 자리(aiset.rs) 안에 그림
pub fn open() {
    let Some(host) = q("#aiExts") else { return };
    let d = q("#extDlg").unwrap_or_else(|| {
        let h = create("h3", ""); h.set_text_content(Some(HEAD)); let _ = host.append_child(&h);
        let d = create("div", "bld ain"); d.set_id("extDlg");
        let _ = host.append_child(&d);
        listen::<MouseEvent>(&d, "click", None, click);
        // 글을 쓰는 동안 화면의 단축키가 듣지 않게
        listen::<KeyboardEvent>(&d, "keydown", None, |e| e.stop_propagation());
        d
    });
    st(|s| *s = St::default());
    go("list", Value::Null, "여는 중…", |s, v| s.say = sv(&v["note"]));
}
pub fn wire() {
    let f = Closure::<dyn FnMut()>::new(|| aiset::go("aiExts"));
    let _ = Reflect::set(&win(), &"__sianExt".into(), f.as_ref());
    f.forget();
}
