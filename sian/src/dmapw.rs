//! v2.6.28 데이터 지도 창 — 어느 그림이 어느 페이지 칸에 쓰였나 · 안 쓴 자료 · 낱말 찾기 (읽기만)
//! 계산은 이 PC의 본체(/api/map)가 함. 줄을 누르면 그 페이지의 칸으로 감
use super::*;

thread_local! { static MAP: RefCell<Value> = const { RefCell::new(Value::Null) }; static PROJ: RefCell<String> = const { RefCell::new(String::new()) }; }

/// 지금 화면의 문서를 실어 본체에 물음 (`what` = map | mem)
pub async fn ask(what: &str, mut body: Value) -> Result<Value, String> {
    if what == "mem" && !pg::server() { return memweb::run(body).await; }
    body["doc"] = with(|a| save::pack_doc(a, false).0).ok_or("문서를 읽지 못했습니다")?;
    let e = |x: JsValue| Reflect::get(&x, &"message".into()).ok().and_then(|m| m.as_string()).unwrap_or_else(|| "본체에 묻지 못했습니다 — PAS를 다시 켜 주세요".into());
    let t = call("dmap", &[what.into(), body.to_string().into()]).await.map_err(e)?.as_string().ok_or("답이 비어 있습니다")?;
    serde_json::from_str(&t).map_err(|_| "답을 읽지 못했습니다".into())
}
/// 「02」 → 「02 · 견본 …」
pub fn project_name(id: &str) -> String {
    let n = sv(&info::pinfo(if id == "공통" { "" } else { id })["짧은이름"]);
    if n.is_empty() { id.to_string() } else { format!("{} · {}", id, n) }
}
/// 그 페이지의 칸으로 (이름표가 있으면 골라 둠)
pub fn go(page: usize, tag: &str) {
    if page == 0 { return; }
    if let Some(t) = q(".tab[data-tab=\"all\"]") { he(&t).click(); }
    let all = qa("#pages .sheet[data-p]");
    let Some(sh) = all.get(page - 1) else { toast("그 페이지가 없습니다"); return };
    pics::go_to(sh);
    let p: usize = data(sh, "p").parse().unwrap_or(0);
    let tag = tag.to_string();
    with(|a| {
        a.set_cur(p);
        let k = a.s.tag.iter().find(|(k, t)| **t == tag && a.live(k) && a.page_of(k) == p).map(|(k, _)| k.clone());
        if let Some(k) = k { if a.mode == Mode::View { a.set_mode(Mode::Blk); } a.select(&k); }
    });
}
fn dlg() -> Option<Element> {
    if let Some(d) = q("#dmapDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("dmapDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
        if closest(&t, "#dmFind").is_some() { find(); return; }
        if let Some(b) = closest(&t, "[data-proj]") { PROJ.with(|p| *p.borrow_mut() = data(&b, "proj")); draw(); return; }
        if let Some(b) = closest(&t, "[data-go]") { let (p, tag) = (data(&b, "go").parse().unwrap_or(0), data(&b, "tag")); hide(); go(p, &tag); }
    });
    listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.key() == "Enter" && closest(&e.target(), "#dmQ").is_some() { e.prevent_default(); find(); } });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#dmapDlg.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); hide(); } });
    Some(d)
}
fn hide() { if let Some(d) = q("#dmapDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } cline::focus(); }
fn put(sel: &str, html: &str) { if let Some(e) = q(sel) { e.set_inner_html(html); } }

pub fn open() {
    if !pg::server() { toast("데이터 지도는 PAS 프로그램으로 켰을 때 쓸 수 있습니다"); return; }
    let Some(d) = dlg() else { return };
    d.set_inner_html(r#"<div class="bwin dmw" role="dialog" aria-label="데이터 지도"><div class="bh"><b>데이터 지도</b><input id="dmQ" type="search" placeholder="찾을 말 (예: 트러스)" autocomplete="off" aria-label="칸 글 · 그림 이름 · 도장 · 기억에서 찾기"><button class="sm" type="button" id="dmFind">찾기</button><span class="sp"></span><button class="bclose" type="button">닫기</button></div><div id="dmHits"></div><div id="dmBody"><p class="mut">그림과 자료를 살펴보는 중입니다…</p></div></div>"#);
    cls(&d, "on", true);
    if let Some(i) = q("#dmQ") { let _ = he(&i).focus(); }
    spawn_local(async {
        match ask("map", json!({})).await {
            Ok(m) => { MAP.with(|x| *x.borrow_mut() = m); draw(); }
            Err(e) => put("#dmBody", &format!(r#"<p class="mut">{}</p>"#, esc(&e))),
        }
    });
}
fn find() {
    let Some(t) = q("#dmQ").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_string()) else { return };
    if t.is_empty() { put("#dmHits", ""); return; }
    put("#dmHits", r#"<p class="mut">찾는 중…</p>"#);
    spawn_local(async move {
        match ask("map", json!({"q": t})).await {
            Ok(v) => {
                let l = v["hits"].as_array().cloned().unwrap_or_default();
                let rows: String = l.iter().map(|h| {
                    let p = h["page"].as_u64().unwrap_or(0);
                    let at = if p == 0 { format!("{} · {}", sv(&h["kind"]), sv(&h["tag"])) } else { format!("{}페이지 · {} {}", p, sv(&h["kind"]), sv(&h["tag"])) };
                    row(p, &sv(&h["tag"]), &at, &sv(&h["text"]))
                }).collect();
                let by = if v["by"] == "cartea-find" { " · cartea-find 순서" } else { "" };
                put("#dmHits", &format!(r#"<div class="sk">찾은 곳 {}개 <small>{}</small></div><div class="dml">{}</div>"#, l.len(), by, rows));
            }
            Err(e) => put("#dmHits", &format!(r#"<p class="mut">{}</p>"#, esc(&e))),
        }
    });
}
fn row(page: u64, tag: &str, at: &str, text: &str) -> String {
    let go = if page > 0 { format!(r#" data-go="{}" data-tag="{}" tabindex="0""#, page, esc(tag)) } else { String::new() };
    format!(r#"<div class="dmr"{}><b>{}</b> <span>{}</span></div>"#, go, esc(at), esc(text))
}
fn file_name(f: &str) -> &str { f.rsplit('/').next().unwrap_or(f) }
fn sec(title: &str, rows: Vec<String>, open: bool) -> String {
    let n = rows.len();
    let more = if n > 300 { format!(r#"<p class="mut">그 밖에 {}개</p>"#, n - 300) } else { String::new() };
    format!(r#"<details{}><summary>{} <small>{}개</small></summary><div class="dml">{}{}</div></details>"#, if open { " open" } else { "" }, title, n, rows.into_iter().take(300).collect::<String>(), more)
}
/// 쓰인 자리 목록 → 「3페이지 사진2 · …」 단추
fn places(v: &Value) -> String {
    let l: Vec<String> = v.as_array().into_iter().flatten().map(|a| format!(r#"<button type="button" class="chip" data-go="{}" data-tag="{}">{}페이지 {}</button>"#, a["page"], esc(&sv(&a["tag"])), a["page"], esc(&sv(&a["tag"])))).collect();
    if l.is_empty() { "<span class=\"mut\">안 씀</span>".into() } else { l.join(" ") }
}
fn draw() {
    let m = MAP.with(|m| m.borrow().clone());
    let pj = PROJ.with(|p| p.borrow().clone());
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mine = |v: &Value| pj.is_empty() || sv(&v["project"]) == pj;
    let at_mine = |v: &Value| pj.is_empty() || arr(v).iter().any(|a| sv(&a["project"]) == pj);
    let chips: String = std::iter::once(json!({"id": ""})).chain(arr(&m["projects"])).map(|p| {
        let id = sv(&p["id"]);
        format!(r#"<button type="button" class="chip{}" data-proj="{}">{}</button>"#, if id == pj { " cur" } else { "" }, esc(&id), if id.is_empty() { "전체".to_string() } else { esc(&project_name(&id)) })
    }).collect();
    let uses: Vec<Value> = arr(&m["uses"]).into_iter().filter(|v| mine(v)).collect();
    let pages: Vec<String> = arr(&m["pages"]).iter().filter(|p| mine(p)).map(|p| {
        let no = p["no"].as_u64().unwrap_or(0);
        let pics: String = uses.iter().filter(|u| u["page"].as_u64() == Some(no)).map(|u| format!(r#"<button type="button" class="chip" data-go="{}" data-tag="{}">{} · {}</button>"#, no, esc(&sv(&u["tag"])), esc(&sv(&u["tag"])), esc(file_name(&sv(&u["file"]))))).collect();
        format!(r#"<div class="dmr"><b data-go="{}" data-tag="" tabindex="0">{}페이지 · {}</b> <span>{}</span><div class="chips">{}</div></div>"#, no, no, esc(&sv(&p["name"])), esc(&sv(&p["title"])), pics)
    }).collect();
    let unused: Vec<String> = arr(&m["unused"]).iter().filter(|v| pj.is_empty() || mine(v)).map(|u| format!(r#"<div class="dmr"><b>{}</b> <span>{}</span></div>"#, if u["origin"] == true { "원본" } else { "문서 폴더" }, esc(&sv(&u["file"])))).collect();
    let missing: Vec<String> = arr(&m["missing"]).iter().filter(|v| mine(v)).map(|u| row(u["page"].as_u64().unwrap_or(0), &sv(&u["tag"]), &format!("{}페이지 {}", u["page"], sv(&u["tag"])), &sv(&u["file"]))).collect();
    let repeat: Vec<String> = arr(&m["repeat"]).iter().filter(|r| at_mine(&r["at"])).map(|r| format!(r#"<div class="dmr"><b>{}</b><div class="chips">{}</div></div>"#, esc(&arr(&r["files"]).iter().map(|f| file_name(&sv(f)).to_string()).collect::<Vec<_>>().join(" · ")), places(&r["at"]))).collect();
    let near: Vec<String> = arr(&m["similar"]).iter().filter(|r| pj.is_empty() || at_mine(&r["a_at"]) || at_mine(&r["b_at"])).map(|r| format!(r#"<div class="dmr"><b>{}</b> <span>{}×{}</span> <span class="chips">{}</span><br><b>{}</b> <span>{}×{}</span> <span class="chips">{}</span></div>"#,
        esc(&sv(&r["a"])), r["a_px"][0], r["a_px"][1], places(&r["a_at"]), esc(&sv(&r["b"])), r["b_px"][0], r["b_px"][1], places(&r["b_at"]))).collect();
    let low: Vec<String> = arr(&m["low"]).iter().filter(|v| mine(v)).map(|u| row(u["page"].as_u64().unwrap_or(0), &sv(&u["tag"]), &format!("{}페이지 {}", u["page"], sv(&u["tag"])), &format!("{} dpi · {}", u["dpi"], file_name(&sv(&u["file"]))))).collect();
    let note = if m["origins"].as_u64() == Some(0) { "자료소스 폴더에 원본 그림이 없어 원본과는 견주지 못했습니다.".to_string() }
        else { format!("원본 그림 {}개와 견줌 · 원본을 모름 {}개", m["origins"], m["unknown_origin"]) };
    let others = match m["other_files"].as_u64() { Some(n) if n > 0 => format!(" 그림이 아닌 자료 {}개는 살펴보지 않았습니다.", n), _ => String::new() };
    put("#dmBody", &format!(r#"<p class="dmsum">{}페이지 · 그림 자리 {}곳 · 그림 파일 {}개</p><p class="mut">{}{} 아직 저장하지 않은 새 그림은 저장한 뒤에 보입니다.</p><div class="chips">{}</div>{}{}{}{}{}{}"#,
        arr(&m["pages"]).len(), arr(&m["uses"]).len(), m["files"], esc(&note), others, chips,
        sec("페이지별 쓴 그림", pages, true), sec("안 쓴 자료", unused, false), sec("빠진 그림", missing, false),
        sec("같은 그림을 두 곳 이상에 씀", repeat, false), sec("비슷한 그림 — 확인해 주세요", near, false), sec("인쇄하면 흐릴 수 있는 그림 (150 dpi 아래)", low, false)));
}
