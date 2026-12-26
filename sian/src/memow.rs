//! v2.6.28 기억 창 — 프로젝트별 작가 결정 · 도장 답 · 사실 값과 출처를 보고 고치고 지움
//! AI가 남기자고 한 것은 「기억하기」를 눌러야 기억이 됨. 파일: 문서 폴더 「기억\」, 「공통」은 내 문서\Nators-app\FolioCraft\Cartea\ (모든 문서에 두루 씀)
use super::*;
use pas_core::memo::KINDS;

thread_local! { static DATA: RefCell<Value> = const { RefCell::new(Value::Null) }; static PROJ: RefCell<String> = const { RefCell::new(String::new()) }; static EDIT: RefCell<String> = const { RefCell::new(String::new()) }; }

fn arr(v: &Value) -> Vec<Value> { v.as_array().cloned().unwrap_or_default() }
fn dlg() -> Option<Element> {
    if let Some(d) = q("#memoDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("memoDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        // 적던 글을 잃지 않게 바깥을 눌러도 닫지 않음
        if closest(&t, ".bclose").is_some() { hide(); return; }
        if let Some(b) = closest(&t, "[data-proj]") { PROJ.with(|p| *p.borrow_mut() = data(&b, "proj")); draw(); return; }
        if closest(&t, "#meSave").is_some() { save_form(); return; }
        if closest(&t, "#meCancel").is_some() { EDIT.with(|e| e.borrow_mut().clear()); fill(&Value::Null); return; }
        if let Some(b) = closest(&t, "[data-m]") {
            let (op, id) = (data(&b, "m"), data(&b, "id"));
            match op.as_str() {
                "edit" => { let it = DATA.with(|d| arr(&d.borrow()["items"]).into_iter().find(|x| sv(&x["id"]) == id)); if let Some(it) = it { EDIT.with(|e| *e.borrow_mut() = id); fill(&it); } }
                "delete" => ui::confirm("기억 지우기", "이 기억을 파일에서 지웁니다. 되돌릴 수 없습니다.", "지우기", true, move || send(json!({"op": "delete", "id": id}), "지웠습니다", false)),
                "accept" => send(json!({"op": "accept", "id": id}), "기억했습니다", false),
                "reject" => send(json!({"op": "reject", "id": id}), "버렸습니다", false),
                "store" => { hide(); setwin::open("save"); }
                "stamp" => {
                    let i: usize = id.parse().unwrap_or(usize::MAX);
                    let Some(s) = DATA.with(|d| d.borrow()["stamps"].get(i).cloned()) else { return };
                    let text: String = format!("부탁: {}\n답: {}", sv(&s["memo"]), sv(&s["answer"])).chars().take(pas_core::memo::TEXT_MAX).collect();
                    send(json!({"op": "add", "kind": "도장 답", "project": s["project"], "title": sv(&s["memo"]).chars().take(30).collect::<String>(), "text": text, "source": format!("{}페이지 도장 {}", s["page"], sv(&s["when"]))}), "기억했습니다", false);
                }
                _ => {}
            }
        }
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#memoDlg.on").is_some() && q("#cfm.on").is_none() { e.prevent_default(); e.stop_immediate_propagation(); hide(); } });
    Some(d)
}
fn hide() { if let Some(d) = q("#memoDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } cline::focus(); }
fn put(sel: &str, html: &str) { if let Some(e) = q(sel) { e.set_inner_html(html); } }
fn val(id: &str) -> String {
    let Some(e) = q(id) else { return String::new() };
    Reflect::get(&e, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}
fn set_val(id: &str, v: &str) { if let Some(e) = q(id) { let _ = Reflect::set(&e, &"value".into(), &v.into()); } }
/// 고치는 칸을 채움 (Null이면 비움)
fn fill(it: &Value) {
    let kind = sv(&it["kind"]); let proj = sv(&it["project"]);
    set_val("#meKind", if kind.is_empty() { KINDS[0] } else { &kind });
    set_val("#meProj", if proj.is_empty() { "공통" } else { &proj });
    set_val("#meTitle", &sv(&it["title"])); set_val("#meText", &sv(&it["text"])); set_val("#meSrc", &sv(&it["source"]));
    if let Some(h) = q("#meHead") { h.set_text_content(Some(if it.is_null() { "새 기억" } else { "기억 고치기" })); }
    if !it.is_null() { if let Some(f) = q("#meForm") { f.set_attribute("open", "").ok(); f.scroll_into_view(); } if let Some(t) = q("#meText") { let _ = he(&t).focus(); } }
}
fn save_form() {
    let id = EDIT.with(|e| e.borrow().clone());
    let v = json!({"op": if id.is_empty() { "add" } else { "edit" }, "id": id, "kind": val("#meKind"), "project": val("#meProj"), "title": val("#meTitle"), "text": val("#meText"), "source": val("#meSrc")});
    if sv(&v["text"]).trim().is_empty() { toast("기억할 내용을 적어 주세요"); return; }
    send(v, "저장했습니다", true);
}
/// 본체에 한 가지 일을 시키고 다시 그림. 안 되면 적던 글은 그대로
fn send(body: Value, done: &'static str, form: bool) {
    spawn_local(async move {
        match dmapw::ask("mem", body).await {
            Ok(m) => { DATA.with(|d| *d.borrow_mut() = m); if form { EDIT.with(|e| e.borrow_mut().clear()); fill(&Value::Null); } toast(done); draw(); }
            Err(e) => toast(&e),
        }
    });
}
pub fn open() {
    if !pg::server() && !memweb::on() { toast("기억은 PAS 프로그램으로 켰을 때 쓸 수 있습니다"); return; }
    let Some(d) = dlg() else { return };
    let kinds: String = KINDS.iter().map(|k| format!("<option>{}</option>", k)).collect();
    let mut ids: Vec<String> = info::set_now()["프로젝트정보"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    ids.sort();
    let projs: String = std::iter::once("공통".to_string()).chain(ids).map(|i| format!(r#"<option value="{}">{}</option>"#, esc(&i), esc(&dmapw::project_name(&i)))).collect();
    EDIT.with(|e| e.borrow_mut().clear());
    d.set_inner_html(&format!(r#"<div class="bwin dmw" role="dialog" aria-label="기억"><div class="bh"><b>기억</b><span class="sp"></span><button class="bclose" type="button">닫기</button></div>
<p class="mut">앞으로도 계속 지킬 것을 적어 두면, 대화를 새로 시작해도 AI가 고치기 전에 읽어 봅니다. 이번 한 번만 고칠 것은 도장으로 부탁하세요.</p>
<div id="mePend"></div><details id="meForm"><summary id="meHead">새 기억</summary><div class="brow"><select id="meKind" aria-label="갈래">{}</select><select id="meProj" aria-label="프로젝트">{}</select></div>
<div class="brow"><input id="meTitle" placeholder="제목 (비우면 내용 앞부분)" aria-label="제목" maxlength="60"></div><div class="brow"><textarea id="meText" rows="3" maxlength="500" placeholder="내용" aria-label="내용"></textarea></div>
<div class="brow"><input id="meSrc" placeholder="출처 (예: 준공도서 3페이지 · 감리일지 2024-05)" aria-label="출처" maxlength="200"></div><div class="brow"><button class="sm pri" type="button" id="meSave">저장</button><button class="sm" type="button" id="meCancel">비우기</button></div></details>
<div id="meBody"><p class="mut">읽는 중…</p></div></div>"#, kinds, projs));
    cls(&d, "on", true);
    spawn_local(async {
        match dmapw::ask("mem", json!({})).await {
            Ok(m) => { DATA.with(|d| *d.borrow_mut() = m); draw(); }
            Err(e) => put("#meBody", &format!(r#"<p class="mut">{}</p>"#, esc(&e))),
        }
    });
}
fn card(x: &Value, buttons: &str) -> String {
    let src = sv(&x["source"]);
    format!(r#"<div class="dmr mei"><div><b>{}</b> <span class="chip">{}</span> <span class="chip">{}</span></div><div class="met">{}</div><div class="mut">{}{}{}</div><div class="brow">{}</div></div>"#,
        esc(&sv(&x["title"])), esc(&sv(&x["kind"])), esc(&{ let p = dmapw::project_name(&sv(&x["project"])); if x["far"] == true { format!("{} (모든 문서)", p) } else { p } }), esc(&sv(&x["text"])),
        if src.is_empty() { if x["kind"] == "사실" { "출처 없음 — 확인이 필요한 기억 · ".to_string() } else { String::new() } } else { format!("출처: {} · ", esc(&src)) }, esc(&sv(&x["when"])),
        { let w = sv(&x["who"]); if w.is_empty() { String::new() } else { format!(" · {}", esc(&w)) } }, buttons)
}
fn btn(op: &str, id: &str, label: &str) -> String { format!(r#"<button type="button" class="sm" data-m="{}" data-id="{}">{}</button>"#, op, esc(id), label) }
fn draw() {
    let m = DATA.with(|m| m.borrow().clone());
    let pj = PROJ.with(|p| p.borrow().clone());
    let mine = |v: &Value| pj.is_empty() || sv(&v["project"]) == pj;
    let pend = arr(&m["pending"]);
    let p: String = pend.iter().map(|x| { let id = sv(&x["id"]); card(x, &(btn("accept", &id, "기억하기") + &btn("reject", &id, "버리기"))) }).collect();
    put("#mePend", &if pend.is_empty() { String::new() } else { format!(r#"<div class="sk">AI가 남기려는 기억 {}건</div><div class="dml">{}</div>"#, pend.len(), p) });
    let items = arr(&m["items"]);
    let stamps = arr(&m["stamps"]);
    let mut ids: Vec<String> = items.iter().chain(stamps.iter()).map(|x| sv(&x["project"])).collect();
    ids.sort(); ids.dedup();
    let chips: String = std::iter::once(String::new()).chain(ids).map(|i| format!(r#"<button type="button" class="chip{}" data-proj="{}">{}</button>"#, if i == pj { " cur" } else { "" }, esc(&i), if i.is_empty() { "전체".to_string() } else { esc(&dmapw::project_name(&i)) })).collect();
    let list: String = items.iter().filter(|x| mine(x)).map(|x| { let id = sv(&x["id"]); card(x, &(btn("edit", &id, "고치기") + &btn("delete", &id, "지우기"))) }).collect();
    let st: String = stamps.iter().enumerate().filter(|(_, x)| mine(x)).map(|(i, x)| format!(r#"<div class="dmr"><b>{}페이지 {}</b> <span>{}</span><div class="met">AI 답: {}</div><div class="brow">{}</div></div>"#,
        x["page"], esc(&sv(&x["tag"])), esc(&sv(&x["memo"])), esc(&sv(&x["answer"])), btn("stamp", &i.to_string(), "기억하기"))).collect();
    put("#meBody", &(format!(r#"<div class="chips">{}</div><div class="sk">기억 {}건</div><div class="dml">{}</div><details><summary>지난 도장의 답 <small>{}건</small></summary><div class="dml">{}</div></details><p class="mut">파일: {}</p>"#,
        chips, items.iter().filter(|x| mine(x)).count(), if list.is_empty() { r#"<p class="mut">아직 없습니다. 위 「새 기억」에 내용만 적고 저장하면 됩니다.<br>예) 작가 결정: 표지는 흰 바탕으로 통일<br>예) 사실: 연면적은 준공도서 값을 씀 (출처: 준공도서 3페이지)<br>AI가 도장에 단 답은 아래 「지난 도장의 답」에 저절로 모입니다. 「기억하기」를 눌러야 기억이 됩니다.</p>"#.to_string() } else { list }, stamps.iter().filter(|x| mine(x)).count(), st, { let f = esc(&sv(&m["folder"])); match m["far"].as_str() { Some(a) => format!("{}<br>새로 적는 「공통」은 모든 문서가 함께 봅니다: {}", f, esc(a)), None => f } }) + &if memweb::on() { format!(r#"<div class="brow">{}</div>"#, btn("store", "", "저장 자리 바꾸기")) } else { String::new() }));
}
