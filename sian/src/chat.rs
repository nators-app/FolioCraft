//! 「AI와 대화」 칸 (17번). 여는 곳은 window.__sianChat() 하나.
//! 회사와의 통신 · 열쇠 · 한도는 본체(src/chat.rs)가, 문서를 읽고 제안을 만드는 도구는 여기서 지금 문서로 함.
//! AI의 말과 문서 글은 글자로만 넣음(textContent) — 글 속의 꾸밈 · 주소가 살아나지 않게.
//! 문서를 바꾸는 길은 「AI 제안」 파일뿐. 내기 전에 코어로 미리 돌려 보고 하나라도 틀리면 까닭을 AI에게 돌려줌.
use super::*;
use std::collections::BTreeSet;
use pas_core::{check, cmd, find as cfind, rules};

#[derive(Default)]
struct Ui { talk: String, job: u64, doc: String, who: String, past: bool, /** 지난 부탁에 쓴 달러 */ last: Option<f64>, /** 이번에 화면을 연 뒤 이 대화에서 읽은 페이지 */ seen: BTreeSet<usize>, /** 도형만 따로 읽은 칸 */ cells: BTreeSet<String>,
    /** 차례표: 차마다의 도장 번호 · 지금 몇 차(0부터). 차마다 새 대화라 작은 AI도 앞 차의 글 없이 함 */ turns: Vec<Vec<u64>>, turn: usize }
thread_local! { static UI: RefCell<Ui> = RefCell::new(Ui::default()); }
fn ui<R>(f: impl FnOnce(&mut Ui) -> R) -> R { UI.with(|u| f(&mut u.borrow_mut())) }

const STYLE: &str = "#chatPane{display:none;position:fixed;right:14px;top:calc(var(--hh,86px) + 6px);bottom:14px;width:380px;max-width:calc(calc(100vw/var(--uiz,1)) - 28px);z-index:120;flex-direction:column;background:var(--sf,#fff);color:var(--t1,#171D1F);border:1px solid var(--line2,#C7D2D1);border-radius:10px;box-shadow:0 8px 26px rgba(0,0,0,.2);font-size:13px;line-height:1.55}
#chatPane.on{display:flex}#chatPane button,#chatPane select,#chatPane input,#chatPane textarea{font:inherit;color:inherit}
#chatPane button,#chatPane select,#chatPane input{border:1px solid var(--line2,#C7D2D1);border-radius:6px;background:var(--sf,#fff);padding:3px 9px}#chatPane button{cursor:pointer}#chatPane button:disabled{opacity:.45;cursor:default}
#chatPane button.go{background:#2E6E79;border-color:#2E6E79;color:#fff}#chatPane :focus-visible{outline:2px solid var(--acc,#2E6E79);outline-offset:1px}
#chatPane .chh{display:flex;gap:5px;align-items:center;padding:8px 10px;border-bottom:1px solid var(--line,#ddd)}#chatPane .chh b{flex:1;font-size:14px;white-space:nowrap}#chatPane .chh button{border-color:transparent;font-size:12px;padding:3px 6px;white-space:nowrap}#chatPane .chh button.on{background:var(--acc-s,#E3EEF0);color:var(--acc-t,#245A63)}
#chLog{flex:1;min-height:60px;overflow:auto;padding:10px 12px;user-select:text}#chLog>div{margin:0 0 9px;white-space:pre-wrap;overflow-wrap:anywhere}
#chLog .me{margin-left:34px;padding:6px 10px;border-radius:9px;background:var(--acc-s,#E3EEF0)}#chLog .do{color:var(--t3,#7A8488);font-size:12px;margin-bottom:4px}#chLog .no{color:#B3261E}#chLog .end{color:var(--t2,#4E585C);font-size:12px}
#chPast{overflow:auto;padding:6px 12px;border-bottom:1px solid var(--line,#ddd);max-height:45%}#chPast .row{display:flex;gap:6px;margin:3px 0}#chPast .row button:first-child{flex:1;text-align:left;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#chatPane .chf{border-top:1px solid var(--line,#ddd);padding:8px 10px}#chatPane .chf .row{display:flex;gap:6px;margin-bottom:6px;flex-wrap:wrap}#chIn{width:100%;box-sizing:border-box;height:62px;resize:vertical;border:1px solid var(--line2,#C7D2D1);border-radius:7px;padding:6px 8px;background:var(--sf,#fff)}
#chatPane .mut2{color:var(--t2,#4E585C);font-size:11.5px;margin:0 0 5px}#chatPane [hidden]{display:none!important}@media print{#chatPane{display:none!important}}";

// ───────────── 본체와 말하기 ─────────────
/// 된 답 또는 (번호, 쉬운 까닭)
pub async fn api(path: &str, body: Option<Value>) -> Result<Value, (u16, String)> {
    let gone = || (0, "PAS와 연결이 끊겼습니다. PAS 창이 켜져 있는지 확인해 주세요.".to_string());
    let b: JsValue = body.map(|b| b.to_string().into()).unwrap_or(JsValue::NULL);
    let t = if memweb::ai() { memweb::ask("chat", &[path.into(), b]).await } else { call("chat", &[path.into(), b]).await };
    let t = t.ok().and_then(|v| v.as_string()).ok_or_else(gone)?;
    let v: Value = serde_json::from_str(&t).map_err(|_| gone())?;
    let s = sv(&v["글"]);
    if v["됨"] == true { serde_json::from_str(&s).map_err(|_| gone()) } else { Err((v["번호"].as_u64().unwrap_or(0) as u16, if s.is_empty() { gone().1 } else { s })) }
}
fn enc(s: &str) -> String { js_sys::encode_uri_component(s).into() }
async fn nap(ms: i32) { let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); }); let _ = JsFuture::from(p).await; }
fn ss() -> Option<web_sys::Storage> { win().session_storage().ok().flatten() }

// ───────────── 화면 조각 (모두 글자로만) ─────────────
pub fn node(tag: &str, class: &str, text: &str) -> Element { let e = create(tag, class); if !text.is_empty() { e.set_text_content(Some(text)); } e }
pub fn btn(id: &str, text: &str, title: &str) -> Element { let b = node("button", "", text); b.set_attribute("type", "button").ok(); if !id.is_empty() { b.set_id(id); } if !title.is_empty() { b.set_attribute("title", title).ok(); } b }
pub fn put(p: &Element, c: &Element) { p.append_child(c).ok(); }
fn show(sel: &str, on: bool) { if let Some(e) = q(sel) { if on { e.remove_attribute("hidden").ok(); } else { e.set_attribute("hidden", "").ok(); } } }
fn text(sel: &str, t: &str) { if let Some(e) = q(sel) { e.set_text_content(Some(t)); } }
pub fn val(sel: &str) -> String { q(sel).map(|e| if let Some(i) = e.dyn_ref::<web_sys::HtmlInputElement>() { i.value() } else if let Some(s) = e.dyn_ref::<web_sys::HtmlSelectElement>() { s.value() } else if let Some(t) = e.dyn_ref::<web_sys::HtmlTextAreaElement>() { t.value() } else { String::new() }).unwrap_or_default() }
/// 대화에 한 줄. 맨 아래를 보고 있었으면 따라 내려감
fn say(class: &str, t: &str) -> Option<Element> {
    let l = q("#chLog")?;
    if let Some(h) = q("#chHello") { h.remove(); }
    let e = node("div", class, t); follow(&l, || put(&l, &e)); Some(e)
}
fn follow(l: &Element, f: impl FnOnce()) { let low = l.scroll_height() - l.scroll_top() - l.client_height() < 40; f(); if low { l.set_scroll_top(l.scroll_height()); } }
fn grow(e: &Element, t: &str) { if let Some(l) = q("#chLog") { follow(&l, || { e.append_child(&doc().create_text_node(t)).ok(); }); } }
fn hello() {
    let Some(l) = q("#chLog") else { return };
    l.set_text_content(None);
    let h = node("div", "end", "도장을 찍어 두셨다면 아래 「도장 확인해서 작업 시작」을 눌러 보세요. AI가 고친 것은 바로 바뀌지 않고 「AI 제안」으로 들어오며, 받은 뒤에도 되돌리기 한 번으로 취소됩니다.");
    h.set_id("chHello"); put(&l, &h);
}

fn build() {
    if q("#chatPane").is_some() { return; }
    let Some(body) = doc().body() else { return };
    body.append_child(&node("style", "", STYLE)).ok();
    let p = create("section", ""); p.set_id("chatPane"); p.set_attribute("aria-label", "AI와 대화").ok();
    let h = create("div", "chh");
    for e in [node("b", "", "AI와 대화"), btn("chNew", "새 대화", "지금 대화를 닫고 새로 시작"), btn("chOld", "지난 대화", "이 문서의 지난 대화"), btn("chCfg", "AI 설정", "설정 창에서 쓸 AI · API 키 · 한도를 정함"), btn("chX", "닫기", "")] { put(&h, &e); }
    put(&p, &h);
    { let e = create("div", ""); e.set_id("chPast"); e.set_attribute("hidden", "").ok(); put(&p, &e); }
    let l = create("div", ""); l.set_id("chLog"); l.set_attribute("aria-live", "polite").ok(); put(&p, &l);
    let f = create("div", "chf");
    let r = create("div", "row"); put(&r, &node("span", "mut2", "시킬 일")); let s = create("select", ""); s.set_id("chWork"); s.set_attribute("aria-label", "시킬 일").ok();
    for (v, t) in aiset::WORKS { let o = node("option", "", t); o.set_attribute("value", v).ok(); put(&s, &o); }
    put(&r, &s); let c = node("span", "mut2", ""); c.set_id("chWho"); put(&r, &c); put(&f, &r);
    let r = create("div", "row"); put(&r, &btn("chStamp", "도장 확인해서 작업 시작", "찍어 둔 검수 도장을 AI가 읽고 제안을 만듦")); put(&r, &btn("chPage", "이 페이지 봐 줘", "지금 페이지를 AI가 보고 고칠 점을 말함")); put(&f, &r);
    let i = create("textarea", ""); i.set_id("chIn"); i.set_attribute("placeholder", "부탁할 일을 적어 주세요 (Enter 보내기 · Shift+Enter 줄 바꾸기)").ok(); i.set_attribute("aria-label", "부탁할 일").ok(); put(&f, &i);
    let o = node("div", "mut2", ""); o.set_id("chTurn"); o.set_attribute("hidden", "").ok(); put(&f, &o);
    let o = node("div", "mut2", ""); o.set_id("chOut"); put(&f, &o);
    let r = create("div", "row"); let c = node("span", "mut2", ""); c.set_id("chCost"); css(&c, "flex", "1"); put(&r, &c);
    let s = btn("chStop", "멈춤", ""); s.set_attribute("hidden", "").ok(); put(&r, &s); let g = btn("chGo", "보내기", ""); g.set_class_name("go"); put(&r, &g); put(&f, &r);
    put(&p, &f);
    body.append_child(&p).ok();
    hello();
    listen::<MouseEvent>(&p, "click", None, |e| {
        let Some(b) = closest(&e.target(), "button") else { return };
        match b.id().as_str() {
            "chX" => open(false),
            "chNew" => { ui(|u| if u.job == 0 { u.turns.clear(); }); step(); if ui(|u| u.job) != 0 { toast("일하는 중입니다. 멈춘 뒤에 새로 시작해 주세요."); } else { ui(|u| { u.talk.clear(); u.last = None; u.seen.clear(); u.cells.clear(); }); hello(); past(false); cost(); } }
            "chOld" => past(!ui(|u| u.past)),
            "chCfg" => aiset::go("aiSet"),
            "chStamp" => spawn_local(stamps()),
            "chPage" => send("지금 페이지를 보고 고치면 좋을 점을 알려 줘. 아직 제안은 만들지 말고.".into(), "채팅"),
            "chGo" => chat(),
            "chStop" => { b.set_attribute("disabled", "").ok(); let j = ui(|u| u.job); spawn_local(async move { let _ = api("stop", Some(json!({"일": j}))).await; }); }
            "chProp" => { if q("#propPop.on").is_none() { if let Some(x) = q("#bProp") { he(&x).click(); } } }
            _ => {
                let (t, d) = (data(&b, "talk"), data(&b, "del"));
                if !t.is_empty() { read(t); }
                if !d.is_empty() { ui::confirm(words::CHAT_DEL_T, if memweb::ai() { words::CHAT_DEL_B_WEB } else { words::CHAT_DEL_B }, words::CHAT_DEL_OK, true, move || spawn_local(async move { if let Err(e) = api("del", Some(json!({"대화": d}))).await { toast(&e.1); } if ui(|u| u.talk == d) { ui(|u| u.talk.clear()); hello(); } past(true); })); }
            }
        }
    });
    listen::<web_sys::Event>(&p, "change", None, |_| foot());
    // 글을 쓰는 동안 화면의 단축키가 듣지 않게
    listen::<KeyboardEvent>(&p, "keydown", None, |e| {
        e.stop_propagation();
        if e.key() == "Escape" { open(false); return; }
        let id = e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|e| e.id()).unwrap_or_default();
        if e.key() == "Enter" && !e.is_composing() && !e.shift_key() { if id == "chIn" { e.prevent_default(); chat(); } }
    });
}
fn open(on: bool) {
    build();
    let Some(p) = q("#chatPane") else { return };
    cls(&p, "on", on);
    if !on { return; }
    if !(pg::server() || memweb::ai()) { say("no", "AI와 대화는 PAS 실행 파일로 연 화면에서만 됩니다."); return; }
    spawn_local(async { aiset::load().await; if let Some(i) = q("#chIn") { he(&i).focus().ok(); } });
}

/// 보내기 전에 보이는 두 줄: 무엇이 어디로 나가는지 · 쓴 양과 한도
pub fn foot() {
    if q("#chatPane").is_none() { return; }
    let p = aiset::who(&val("#chWork"));
    text("#chWho", &if p.is_null() { String::new() } else { aiset::model_name(&p) });
    let t = if p.is_null() { String::new() } else if p["내PC"] == true { format!("내 PC의 {}이(가) 읽습니다. 밖으로 나가는 것은 없습니다.", aiset::model_name(&p)) }
        else if !aiset::ready(&p) { "아직 아무것도 보내지 않습니다. 「AI 설정」에서 쓸 AI를 정하면 보낼 수 있습니다.".into() }
        else { format!("보내면 이 말과 고른 칸 이름, AI가 읽는 페이지의 글 · 그림이 {} 회사로 나갑니다.", sv(&p["이름"])) };
    text("#chOut", &t); cost();
    let busy = ui(|u| u.job) != 0;
    for id in ["#chGo", "#chStamp", "#chPage"] { if let Some(b) = q(id) { if aiset::ready(&p) && !busy { b.remove_attribute("disabled").ok(); } else { b.set_attribute("disabled", "").ok(); } } }
    show("#chGo", !busy); show("#chStop", busy); if let Some(b) = q("#chStop") { b.remove_attribute("disabled").ok(); }
}
fn cost() {
    if aiset::who(&val("#chWork"))["내PC"] == true { text("#chCost", ""); return; }
    let (m, l, job) = { let s = aiset::state(); (fv(&s["달쓴"]), fv(&s["달상한"]), ui(|u| u.last)) };
    text("#chCost", &format!("{}이번 달 {:.2} / {}달러 (어림)", job.map(|j| format!("이번 부탁 {:.2}달러 · ", j)).unwrap_or_default(), m, l));
}

// ───────────── 지난 대화 ─────────────
fn past(on: bool) {
    ui(|u| u.past = on); show("#chPast", on);
    if let Some(b) = q("#chOld") { cls(&b, "on", on); }
    if !on { return; }
    spawn_local(async {
        let r = api(&format!("list?문서={}", enc(&doc_file())), None).await;
        let Some(h) = q("#chPast") else { return };
        h.set_text_content(None);
        match r {
            Ok(v) => {
                let l = v.as_array().cloned().unwrap_or_default();
                if l.is_empty() { put(&h, &node("div", "mut2", "이 문서의 지난 대화가 없습니다.")); }
                for t in l { let r = create("div", "row"); let d = js_sys::Date::new(&fv(&t["때"]).into()); let b = btn("", &format!("{}월 {}일 {:02}:{:02} · {}", d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), sv(&t["제목"])), "이어서 대화하기"); b.set_attribute("data-talk", &sv(&t["대화"])).ok(); put(&r, &b); let x = btn("", "지우기", if memweb::ai() { "이 대화를 이 브라우저에서 지움" } else { "이 대화를 이 PC에서 지움" }); x.set_attribute("data-del", &sv(&t["대화"])).ok(); put(&r, &x); put(&h, &r); }
            }
            Err(e) => put(&h, &node("div", "mut2", &e.1)),
        }
    });
}
fn read(id: String) {
    if ui(|u| u.job) != 0 { toast("일하는 중입니다. 멈춘 뒤에 열어 주세요."); return; }
    spawn_local(async move {
        match api(&format!("read?대화={}", enc(&id)), None).await {
            Ok(v) => { ui(|u| { u.talk = id; u.seen.clear(); u.cells.clear(); }); hello(); for m in v["말"].as_array().into_iter().flatten() { say(if m["누가"] == "나" { "me" } else { "ai" }, &sv(&m["글"])); } past(false); }
            Err(e) => toast(&e.1),
        }
    });
}

// ───────────── 보내기 · 듣기 ─────────────
/// 대화와 제안에 적는 문서 이름 (저장할 때마다 붙는 시각은 뺌)
fn doc_file() -> String { format!("{}.pas.json", cfind::doc_stem(&save::cur_doc_name())) }
/// 화면이 처음 읽은 배치표의 이름. 문서를 다시 열면 칸 번호가 새로 매겨지므로 하던 일을 이을 수 있는지 이것으로 봄
fn base_key() -> String { with(|a| a.key.clone()).unwrap_or_default() }
/// 지금 화면: 어느 페이지 · 고른 칸 · 도장 수
fn here() -> String {
    with(|a| {
        v269::fill_tags(a);
        let d = take::doc_now(a, &[]);
        let mut t = format!("문서: {} (전체 {}페이지)\n지금 페이지: {}페이지 「{}」 (번호 {})\n", cfind::doc_stem(&save::cur_doc_name()), d.page_count(), a.cur + 1, sv(&a.plan["쪽"][a.cur]["이름"]), a.cur);
        let ks = multi::targets(a);
        if ks.is_empty() { t += "고른 칸: 없음\n"; }
        for k in ks.iter().take(12) { t += &format!("고른 칸: {} (이름표 「{}」, {}페이지, {})\n", k, d.tag(k), a.page_of(k).saturating_add(1), kn(&d.kind(k))); }
        t + &format!("찍힌 도장: {}개", a.s.stamp.len())
    }).unwrap_or_default()
}
/// 「그림에서 칸 나누기」에서: 나눈 칸을 이 페이지에 채워 제안으로. AI는 「시안 잡기」에 고른 것 (답 검사 · 다시 묻기는 본체가 함)
pub fn fill(cells: Value, page: usize, topic: String) {
    if ui(|u| u.job) != 0 { toast("AI가 일하는 중입니다. 끝나거나 멈춘 뒤에 눌러 주세요."); return; }
    let Some(d) = with(|a| { v269::fill_tags(a); take::doc_now(a, &[]) }) else { return };
    let n = cells["칸"].as_array().map(|a| a.len()).unwrap_or(0);
    let t = format!("레이아웃 그림에서 나눈 칸 {}개를 {}페이지에 채워 줘.{}", n, page + 1, if topic.trim().is_empty() { String::new() } else { format!(" 내용: {}", topic.trim()) });
    build(); if let Some(p) = q("#chatPane") { cls(&p, "on", true); }
    ui(|u| { u.talk.clear(); u.last = None; u.seen.clear(); u.cells.clear(); }); hello(); past(false);
    if let Some(s) = q("#chWork").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { s.set_value("시안"); }
    go(t, "시안", Some(json!({"칸목록": cells, "쪽": page, "내용": topic, "문서값": d.v})));
}
fn send(t: String, work: &str) { if ui(|u| u.job) == 0 { ui(|u| u.turns.clear()); step(); } go(t, work, None) }
fn chat() { send(val("#chIn"), &val("#chWork")) }
// ───────────── 도장을 차례대로 (작가 12-26 「6000자씩 나눠서 … N차 작업을 실시하는걸로」) ─────────────
/// 전체 양을 재고 차례를 짜서 1차부터. 이미 제안한 도장은 빼므로 끊겨도 남은 것부터
async fn stamps() {
    if ui(|u| u.job) != 0 { return; }
    if with(|a| a.s.stamp.is_empty()).unwrap_or(true) { toast("찍어 둔 도장이 없습니다. 먼저 고칠 곳에 검수 도장을 찍고 부탁을 적어 주세요."); return; }
    let props = propose::waiting().await;
    let Some(mut d) = with(|a| { v269::fill_tags(a); take::doc_now(a, &[]) }) else { return };
    let done = pas_core::turns::proposed(&d, &props);
    let l: Vec<Value> = pas_core::stamp::listing(&d).into_iter().filter(|s| !done.contains(&s["번호"].as_u64().unwrap_or(0))).collect();
    if l.is_empty() { toast("도장마다 이미 제안이 와 있습니다. 「AI 제안」에서 받거나 버린 뒤에 다시 눌러 주세요."); return; }
    let ks = pas_core::refer::kans(&d, |_| true);
    if !ks.is_empty() { with(|x| trace::fill(x, &mut d, &ks)); }
    let t = pas_core::turns::plan(&d, &l);
    if t.len() > 1 { say("end", &format!("도장 {}개를 {}차로 나눠서 합니다. 서로 이어진 도장은 같은 차에 묶었습니다.{}", l.len(), t.len(), if done.is_empty() { String::new() } else { format!(" 이미 제안이 온 {}개는 건너뜁니다.", done.len()) })); }
    ui(|u| { u.turns = t.into_iter().map(|t| t.stamps).collect(); u.turn = 0; });
    start();
}
/// 지금 차를 새 대화로 시작
fn start() {
    let Some((i, n, l)) = ui(|u| u.turns.get(u.turn).map(|l| (u.turn, u.turns.len(), l.clone()))) else { return };
    step();
    if n < 2 { ui(|u| u.turns.clear()); go("도장 확인해서 작업 시작해 줘".into(), "다듬기", None); return; }
    ui(|u| { u.talk.clear(); u.seen.clear(); u.cells.clear(); });
    go(format!("도장 확인해서 작업 시작해 줘. ({}차 가운데 {}차: 도장 {}번만)", n, i + 1, l.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")), "다듬기", None);
}
/// 한 차가 끝남: 잘 끝났으면 다음 차로, 멈췄으면 거기서 멈춤
fn next(ok: bool, made: usize) {
    let (i, n) = ui(|u| (u.turn, u.turns.len()));
    if n < 2 { return; }
    if !ok { say("end", &format!("{}차 가운데 {}차에서 멈췄습니다. 「도장 확인해서 작업 시작」을 다시 누르면 남은 도장부터 이어 합니다.", n, i + 1)); ui(|u| u.turns.clear()); step(); return; }
    say("end", &format!("{}차 가운데 {}차 끝{}", n, i + 1, if made == 0 { " (이번 차에는 낸 제안이 없습니다)" } else { "" }));
    if i + 1 < n { ui(|u| u.turn = i + 1); start(); } else { ui(|u| u.turns.clear()); step(); }
}
/// 몇 차 가운데 몇 차인지 한 줄
fn step() { let (i, n) = ui(|u| (u.turn, u.turns.len())); show("#chTurn", n > 1); text("#chTurn", &format!("도장 {}차 가운데 {}차 하는 중{}", n, i + 1, if i > 0 { format!(" · {}차까지 끝", i) } else { String::new() })); }
fn go(t: String, work: &str, fill: Option<Value>) {
    let t = t.trim().to_string();
    if t.is_empty() || ui(|u| u.job) != 0 { return; }
    let (work, p) = (work.to_string(), aiset::who(work));
    if !aiset::ready(&p) { aiset::go("aiSet"); toast("이 일에 쓸 AI를 먼저 정해 주세요"); return; }
    ui(|u| u.job = u64::MAX); foot(); // 두 번 눌러 두 번 나가지 않게
    spawn_local(async move {
        let (d, talk) = (doc_file(), ui(|u| u.talk.clone()));
        match api("send", Some(json!({"글": t, "대화": talk, "문서": d, "화면": here(), "창": ai::win_name(), "일": work, "채우기": fill}))).await {
            Ok(v) => {
                let (j, id) = (v["일"].as_u64().unwrap_or(0), sv(&v["대화"]));
                say("me", &t);
                if val("#chIn").trim() == t { if let Some(i) = q("#chIn").and_then(|e| e.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) { i.set_value(""); } }
                if let Some(s) = ss() { let _ = s.set_item("pas-chat", &json!({"일": j, "대화": id, "문서": base_key(), "차례": ui(|u| u.turns.clone()), "차": ui(|u| u.turn)}).to_string()); }
                let who = sv(&p["이름"]);
                ui(|u| { u.job = j; u.talk = id; u.doc = base_key(); u.who = who.split(' ').next().unwrap_or("AI").into(); }); foot();
                let (ok, made) = hear(j).await; next(ok, made);
            }
            Err(e) => { ui(|u| u.job = 0); next(false, 0); say("no", &e.1); if e.0 == 423 { acts::ai_open("aibar"); } aiset::load().await; }
        }
    });
}
/// 끝날 때까지 이어 듣고 도구에 답함
/// 돌려줌: 잘 끝났나 · 낸 제안 수
async fn hear(job: u64) -> (bool, usize) {
    let (mut from, mut miss, mut made, mut good) = (0u64, 0, 0usize, false);
    let mut ai: Option<Element> = None;
    'all: loop {
        let v = match api(&format!("events?일={}&부터={}", job, from), None).await {
            Ok(v) => { miss = 0; v }
            Err((0, m)) => { miss += 1; if miss > 5 { say("no", &m); break; } nap(1000).await; continue; }
            Err((_, m)) => { say("no", &m); break; }
        };
        from = v["다음"].as_u64().unwrap_or(from);
        for e in v["일들"].as_array().into_iter().flatten() {
            let x = &e["값"];
            match e["꼴"].as_str().unwrap_or("") {
                "글" => { let t = sv(x); match &ai { Some(b) => grow(b, &t), None => ai = say("ai", t.trim_start()) } }
                "도구" => {
                    ai = None;
                    let (n, a) = (sv(&x["이름"]), &x["값"]);
                    say("do", &doing(&n, a));
                    if x["지남"] == true { continue; }
                    let id = x["번호"].as_u64().unwrap_or(0);
                    let r = if base_key() != ui(|u| u.doc.clone()) { Err("작가가 다른 문서를 열었습니다. 여기서 멈추세요".to_string()) } else { tool(&n, a, job, id).await };
                    let r = r.unwrap_or_else(|e| json!({"오류": e}));
                    for _ in 0..5 { match api("tool", Some(json!({"일": job, "번호": id, "결과": r}))).await { Err((0, _)) => nap(500).await, _ => break } }
                }
                "채움" => { let l: Vec<String> = x["틀림"].as_array().into_iter().flatten().map(|n| format!("{}번", n)).collect(); say("do", &if l.is_empty() { format!("칸 {}개의 답이 모두 맞습니다.", x["맞음"]) } else { format!("{}개는 맞고, 틀린 칸({})이 있습니다.", x["맞음"], l.join(" · ")) }); }
                "본체" => { ai = None; say("do", &doing(&sv(&x["이름"]), &x["값"])); }
                "도구끝" if x["이름"] == "propose" => if x["됨"] == true { made += 1; } else { say("do", "그 제안은 규칙에 맞지 않아 내지 않았습니다."); },
                "비용" => { aiset::spent(&x["달"]); ui(|u| u.last = Some(fv(&x["부탁"]))); cost(); }
                "다시" => { ai = None; say("end", &format!("{} 다시 해 봅니다.", sv(&x["까닭"]).split(". ").next().unwrap_or("").trim_end_matches('.').to_string() + ".")); }
                "끝" => {
                    good = x["됨"] == true;
                    if x["됨"] != true { say("no", &sv(&x["말"])); let m = sv(&x["자세히"]); if !m.is_empty() { say("end", &format!("자세히: {}", m.chars().take(300).collect::<String>())); } }
                    if x["못보냄"] == true && val("#chIn").trim().is_empty() { say("end", "보낸 말은 대화에 남지 않았습니다. 다시 보내 주세요."); }
                    if made > 0 { if let Some(l) = say("end", &format!("「AI 제안」에 {}건을 넣었습니다. ", made)) { put(&l, &btn("chProp", "제안 보기", "")); } }
                    break 'all;
                }
                _ => {}
            }
        }
        if v["끝"] == true && v["일들"].as_array().map(|a| a.is_empty()).unwrap_or(true) { break; }
    }
    if let Some(s) = ss() { let _ = s.remove_item("pas-chat"); }
    ui(|u| u.job = 0);
    foot();
    (good, made)
}
/// 지금 하는 일 한 줄 (페이지는 1부터)
fn doing(n: &str, a: &Value) -> String {
    let p = a["page"].as_u64().map(|p| format!("{}페이지", p + 1));
    match n {
        "outline" => "문서를 훑어보는 중".into(), "recall" => "기억을 읽는 중".into(), "list_stamps" => "도장을 읽는 중".into(), "read_edits" => "작가가 고친 과정을 읽는 중".into(), "stamp_picture" => format!("도장 {}번에 붙인 그림을 보는 중", a["stamp"]), "get_page" => format!("{}를 읽는 중", p.unwrap_or_default()), "preview_page" => format!("{} 그림을 보는 중", p.unwrap_or_default()),
        "find" => format!("「{}」 찾는 중", sv(&a["text"]).chars().take(30).collect::<String>()), "list_commands" => "고치는 방법을 찾아보는 중".into(), "propose" => format!("제안을 만드는 중: {}", sv(&a["title"]).chars().take(80).collect::<String>()), "check" => "문서를 검사하는 중".into(),
        "screen_look" | "screen_find" => "화면을 살펴보는 중".into(), "screen_say" => "화면에 말을 붙이는 중".into(), "screen_apply" if a["undo"] == true => "AI가 화면에서 한 것을 되돌리는 중".into(), "screen_apply" => format!("화면에서 바로 고치는 중: {}", sv(&a["note"]).chars().take(80).collect::<String>()),
        "ext_list" => "켜 둔 바깥 프로그램을 보는 중".into(), "ext_call" => format!("바깥 프로그램 「{}」에 맡긴 일을 기다리는 중", sv(&a["app"])),
        n if n.starts_with("screen_") => format!("화면을 직접 움직이는 중{}", p.map(|p| format!(": {}", p)).unwrap_or_default()), n if n.starts_with("calc_") => "도형을 재어 보는 중".into(), _ => "일하는 중".into(),
    }
}

// ───────────── 도구 (지금 화면의 문서로) ─────────────
async fn tool(n: &str, a: &Value, job: u64, id: u64) -> Result<Value, String> {
    let none = || "화면이 준비되지 않았습니다".to_string();
    let page = a["page"].as_u64().map(|p| p as usize);
    let mut d = with(|a| { v269::fill_tags(a); take::doc_now(a, &[]) }).ok_or_else(none)?;
    // 도형 알맹이는 이번에 읽거나 고칠 칸 것만 (긴 문서에서 모두 받지 않게)
    let ks: Vec<String> = match n { "propose" => a["commands"].as_array().into_iter().flatten().filter_map(|c| c["칸"].as_str()).filter_map(|k| d.resolve(k).ok()).collect(), _ => vec![] };
    if !ks.is_empty() { with(|x| take::fill_shapes(x, &mut d, ks)); }
    let last = d.page_count();
    if let Some(p) = page { if p >= last { return Err(format!("그런 페이지가 없습니다 (0~{})", last.saturating_sub(1))); } }
    let out = |v: Value| Ok(json!({"글": v}));
    match n {
        "outline" => {
            let st = pas_core::stamp::listing(&d);
            out(json!({"문서": cfind::doc_stem(&save::cur_doc_name()), "페이지": (0..last).map(|p| { let pg = &d.plan()["쪽"][p]; json!({"쪽": p, "이름": pg["이름"], "묶음": pg["묶음"], "칸수": d.page_keys(p).len(), "도장": st.iter().filter(|s| s["쪽"] == json!(p)).count()}) }).collect::<Vec<_>>()}))
        }
        "list_stamps" => {
            let l: Vec<Value> = pas_core::stamp::listing(&d).into_iter().filter(|s| page.map(|p| s["쪽"] == json!(p)).unwrap_or(true)).collect();
            let mut want: Vec<u64> = a["stamps"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).collect();
            // 차례대로 하는 중이면 이번 차의 도장만
            let now = ui(|u| u.turns.get(u.turn).cloned()).unwrap_or_default();
            if !now.is_empty() { want.retain(|n| now.contains(n)); if want.is_empty() { want = now.clone(); } }
            let done = pas_core::turns::proposed(&d, &propose::waiting().await);
            let ks = pas_core::refer::kans(&d, |_| true);
            if !ks.is_empty() { with(|x| trace::fill(x, &mut d, &ks)); }
            let g = pas_core::turns::give(&d, &l, &want, &done);
            let here = g.here;
            let read: serde_json::Map<String, Value> = pas_core::stamp::seen(&d).into_iter().filter(|(n, _)| here.iter().any(|s| sv(&s["번호"]) == *n)).collect();
            let no: Vec<Value> = here.iter().map(|s| s["번호"].clone()).collect();
            let mut say = g.note.unwrap_or_else(|| json!({"모두": l.len(), "여기": here}));
            if !now.is_empty() { if let Some(o) = say.as_object_mut() { for k in ["차례", "지금", "다음차", "이미제안", "모두"] { o.shift_remove(k); } o.insert("하는법".into(), json!(format!("이번에는 도장 {}개만 합니다. {}이 도장들을 고친 제안 하나를 내고 끝내세요. 나머지 도장은 다음 차에 따로 부탁합니다", now.len(), if o.contains_key("이어읽기") { "「이어읽기」의 번호까지 마저 읽은 뒤 " } else { "" }))); } }
            Ok(json!({"읽은도장": read, "도장번호": no, "글": say}))
        }
        "read_edits" => {
            let k = pas_core::refer::target(&d, &a["kan"], &a["stamp"])?;
            with(|x| trace::fill(x, &mut d, std::slice::from_ref(&k)));
            out(json!(pas_core::trace::report(&d, &k, pas_core::trace::FULL)))
        }
        "stamp_picture" => {
            let st = pas_core::stamp::listing(&d).into_iter().find(|s| s["번호"] == a["stamp"]).ok_or("그런 도장이 없습니다")?;
            let (l, i) = (st["붙인그림"].as_array().cloned().unwrap_or_default(), a["n"].as_u64().unwrap_or(0) as usize);
            let f = l.get(i).map(sv).ok_or(if l.is_empty() { "이 도장에는 붙인 그림이 없습니다".to_string() } else { format!("붙인 그림은 {}장입니다 (0부터)", l.len()) })?;
            let b64 = small(&f).await.ok_or("붙인 그림을 열지 못했습니다. 작가에게 알리세요")?;
            Ok(json!({"글": format!("도장 {}번에 붙인 그림 {}/{}", a["stamp"], i + 1, l.len()), "그림": b64, "꼴": "image/jpeg"}))
        }
        "get_page" => {
            // 칸 하나의 도형: 그 칸만 읽은 것으로 침 (같은 페이지의 다른 칸을 고치려면 페이지를 읽어야 함)
            if !sv(&a["kan"]).trim().is_empty() { let k = pas_core::refer::target(&d, &a["kan"], &Value::Null)?; with(|x| trace::fill_pics(x, &mut d, std::slice::from_ref(&k))); let v = pas_core::pic::read(&d, page, &json!(k), &a["part"])?; ui(|u| u.cells.insert(k)); return out(v); }
            let p = page.unwrap_or(0); let ks = d.page_keys(p); with(|x| trace::fill_pics(x, &mut d, &ks));
            let v = pas_core::pic::read(&d, Some(p), &Value::Null, &Value::Null)?; ui(|u| u.seen.insert(p)); out(v)
        }
        "check" => out(json!({"검사": check::check(&d, page.as_ref().map(std::slice::from_ref))})),
        "find" => {
            let w = sv(&a["text"]).to_lowercase(); if w.trim().is_empty() { return Err("찾을 말이 비었습니다".into()); }
            let mut hits = vec![];
            for p in 0..last { for k in d.page_keys(p) {
                let t: Vec<char> = d.text(&k).chars().collect(); let low: String = t.iter().flat_map(|c| c.to_lowercase().next()).collect();
                if let Some(i) = low.find(&w) { let i = low[..i].chars().count(); let b: String = t[i.saturating_sub(40)..(i + 80).min(t.len())].iter().collect(); hits.push(json!({"쪽": p, "칸": k, "이름표": d.tag(&k), "글": b})); }
            } }
            let n = hits.len(); hits.truncate(60); out(json!({"모두": n, "찾은곳": hits}))
        }
        "list_commands" => {
            let names: Vec<String> = a["names"].as_array().into_iter().flatten().map(sv).collect();
            let l: Vec<Value> = cmd::schema().as_array().into_iter().flatten().filter(|c| !["잠금", "되돌리기", "묶음.삭제", "도장.찍기"].contains(&sv(&c["명령"]).as_str())).filter(|c| names.is_empty() || names.contains(&sv(&c["명령"])))
                .map(|c| if names.is_empty() { json!([c["명령"], sv(&c["설명"]).chars().take(50).collect::<String>()]) } else { c.clone() }).collect();
            if l.is_empty() { return Err("그런 명령이 없습니다. names 없이 불러 이름을 확인하세요".into()); }
            out(json!({"명령": l}))
        }
        "preview_page" => {
            let f = Reflect::get(&win(), &"__sianSnap".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()).ok_or("지금은 페이지 그림을 볼 수 없습니다. get_page로 읽으세요")?;
            let bad = |e: JsValue| e.as_string().unwrap_or("페이지 그림을 만들지 못했습니다".into());
            let r = f.call2(&win(), &(page.unwrap_or(0) as f64).into(), &1568.0.into()).map_err(bad)?;
            let r = JsFuture::from(Promise::resolve(&r)).await.map_err(bad)?;
            let v: Value = serde_json::from_str(&r.as_string().unwrap_or_default()).map_err(|_| "페이지 그림을 읽지 못했습니다".to_string())?;
            let miss = v["못읽은그림"].as_array().map(|a| a.len() as u64).or(v["못읽은그림"].as_u64()).unwrap_or(0);
            Ok(json!({"글": format!("{}페이지 그림 (번호 {}){}", page.unwrap_or(0) + 1, page.unwrap_or(0), if miss > 0 { format!(". 그림 {}개는 읽지 못해 빈자리로 보입니다", miss) } else { String::new() }), "그림": v["그림"], "꼴": v["꼴"]}))
        }
        "recall" => out(dmapw::ask("mem", json!({"op": "recall", "project": a["project"], "query": a["query"]})).await?),
        "propose" => propose(d, a, job, id).await,
        _ => Err("없는 도구입니다".into()),
    }
}
/// 문서 폴더의 그림을 긴 변 1,568점까지 줄여 base64로 (보내는 양을 줄임)
async fn small(path: &str) -> Option<String> {
    let f = call("readFile", &[path.into(), false.into(), false.into()]).await.ok()?;
    let u = web_sys::Url::create_object_url_with_blob(&f.dyn_into().ok()?).ok()?;
    let im = web_sys::HtmlImageElement::new().ok()?;
    im.set_src(&u);
    let ok = JsFuture::from(im.decode()).await.is_ok();
    let _ = web_sys::Url::revoke_object_url(&u);
    let (w, h) = (im.natural_width() as f64, im.natural_height() as f64);
    if !ok || w < 1.0 || h < 1.0 { return None; }
    let z = (1568.0 / w.max(h)).min(1.0);
    let c = create("canvas", "").dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
    c.set_width((w * z).round().max(1.0) as u32); c.set_height((h * z).round().max(1.0) as u32);
    let x = c.get_context("2d").ok()??.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()?;
    x.set_fill_style_str("#fff"); x.fill_rect(0.0, 0.0, c.width() as f64, c.height() as f64); // 비치는 그림은 흰 바탕에
    x.draw_image_with_html_image_element_and_dw_and_dh(&im, 0.0, 0.0, c.width() as f64, c.height() as f64).ok()?;
    let d = c.to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.85)).ok()?;
    d.split_once("base64,").map(|x| x.1.to_string())
}
/// 명령 묶음 → 「AI 제안」 파일. 지금 문서의 사본에 모두 해 보고, 하나라도 틀리면 내지 않음
async fn propose(d: pas_core::PasDoc, a: &Value, job: u64, id: u64) -> Result<Value, String> {
    let (who, mut seen, cells) = ui(|u| (rules::outside(&u.who), u.seen.clone(), u.cells.clone()));
    // 페이지는 안 읽었어도 고칠 칸을 모두 하나씩 읽었으면 됨
    let mut by: BTreeMap<usize, bool> = BTreeMap::new();
    for k in a["commands"].as_array().into_iter().flatten().filter_map(|c| c["칸"].as_str()).filter_map(|k| d.resolve(k).ok()) { if let Some(p) = d.page_of(&k) { *by.entry(p).or_insert(true) &= cells.contains(&k); } }
    seen.extend(by.into_iter().filter(|x| x.1).map(|x| x.0));
    let far: Vec<String> = a["commands"].as_array().into_iter().flatten().filter_map(say::far).collect();
    let (prop, said, new) = make(&d, a, &who, &seen)?;
    let b = out::blob(serde_json::to_string_pretty(&prop).unwrap_or_default().as_bytes(), "application/json").map_err(|_| "제안을 만들지 못했습니다")?;
    let kept = || { let mut o = json!({"알림": "제안을 냈습니다. 문서는 아직 그대로이고 작가가 받거나 버립니다.", "결과": said, "새로생긴검사거리": new}); if !far.is_empty() { o["많이달라진그림"] = json!(far); } Ok(json!({"글": o})) };
    if memweb::ai() { propose::keep(&format!("{}_{:02}", job, id), &prop).await?; return kept(); }
    let name = format!("제안/제안_대화_{}_{:02}.json", job, id);
    if !call("quietPut", &[name.into(), b.into()]).await.map(|v| v.is_truthy()).unwrap_or(false) { return Err("제안 파일을 저장하지 못했습니다. 작가에게 알리세요".into()); }
    kept()
}
/// 명령 묶음 → 제안 한 장 (제안, 명령마다 결과, 새로 생긴 검사거리). 「AI 조언」 칸(tip.rs)도 씀. seen = 이번에 읽은 페이지
pub fn make(d: &pas_core::PasDoc, a: &Value, who: &str, seen: &BTreeSet<usize>) -> Result<(Value, Vec<Value>, Vec<Value>), String> {
    let mut cmds = a["commands"].as_array().cloned().unwrap_or_default();
    pas_core::stamp::fill(&mut cmds, &pas_core::stamp::seen(d));
    let mut prop = json!({"제안": 1, "문서": doc_file(), "만든때": log::stamp(), "누가": who, "설명": sv(&a["title"]).chars().take(200).collect::<String>(), "명령": cmds});
    // 읽지 않은 페이지의 칸은 받지 않음 — 지난 대화에서 본 칸 번호는 문서를 다시 열면 다른 칸일 수 있음
    let blind: BTreeSet<usize> = cmds.iter().filter_map(|c| c["칸"].as_str()).filter_map(|k| d.resolve(k).ok()).filter_map(|k| d.page_of(&k)).filter(|p| !seen.contains(p)).map(|p| p + 1).collect();
    if !blind.is_empty() { return Err(format!("{:?}페이지(1부터)를 이번에 아직 읽지 않았습니다. get_page로 먼저 읽고 칸을 확인한 뒤 다시 내세요", blind.iter().collect::<Vec<_>>())); }
    let marks = cfind::marks(d, &cmds)?;
    for (k, v) in marks.as_object().into_iter().flatten() { prop[k] = v.clone(); }
    // 받을 때와 같은 문: 칸 다시 찾기 → 모두 해 보기 (여기서는 사본에만)
    let (fit, _) = with(|x| take::fit(x, d, &prop, &cmds)).ok_or("화면이 준비되지 않았습니다")??;
    let mut try_ = fit;
    for c in try_.iter_mut() { if c["명령"] == "칸.프리셋" && !c["정의"].is_object() { if let Some(p) = c["id"].as_str().and_then(preset::find) { c["정의"] = p; } } }
    let mut work = d.clone();
    let done = cmd::apply_all(&mut work, &Value::Array(try_), who, &log::stamp())?;
    let said: Vec<Value> = done.iter().map(|x| json!({"말": x.said, "값": x.result})).collect();
    let was: Vec<String> = check::check(d, None).iter().map(|v| v.to_string()).collect();
    let new: Vec<Value> = check::check(&work, None).into_iter().filter(|v| !was.contains(&v.to_string())).take(30).collect();
    prop["결과"] = json!(said); prop["검사"] = json!(new);
    Ok((prop, said, new))
}

pub fn wire() {
    if vq::print_win() { return; }
    let c = Closure::<dyn FnMut()>::new(|| { let on = q("#chatPane.on").is_none(); open(on); });
    let _ = Reflect::set(&win(), &"__sianChat".into(), c.as_ref()); c.forget();
    // 새로고침 앞에 하던 일을 이어 들음. 다른 문서를 열었으면 멈춤
    let Some(v) = ss().and_then(|s| s.get_item("pas-chat").ok().flatten()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    let job = v["일"].as_u64().unwrap_or(0);
    if !(pg::server() || memweb::ai()) || job == 0 { return; }
    if sv(&v["문서"]) != base_key() { if let Some(s) = ss() { let _ = s.remove_item("pas-chat"); } spawn_local(async move { let _ = api("stop", Some(json!({"일": job}))).await; }); return; }
    ui(|u| { u.job = job; u.talk = sv(&v["대화"]); u.doc = sv(&v["문서"]); u.turn = v["차"].as_u64().unwrap_or(0) as usize; u.turns = serde_json::from_value(v["차례"].clone()).unwrap_or_default(); });
    open(true); step();
    spawn_local(async move {
        aiset::load().await;
        let who = sv(&aiset::who("채팅")["이름"]); ui(|u| u.who = who.split(' ').next().unwrap_or("AI").into());
        if let Ok(t) = api(&format!("read?대화={}", enc(&ui(|u| u.talk.clone()))), None).await { for m in t["말"].as_array().into_iter().flatten() { say(if m["누가"] == "나" { "me" } else { "ai" }, &sv(&m["글"])); } }
        let (ok, made) = hear(job).await; next(ok, made);
    });
}
