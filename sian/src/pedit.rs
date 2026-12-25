//! v2.6.22 페이지 편집 화면 둘 — 오른쪽 「편집」 탭(작은 그림) · 통합정보 「쪽 구성」(표)
//! 차례를 바꾸는 일은 모두 pg::apply → pgl 한 길 (되돌리기 한 번 · 새로고침 없음 · 문서 형식 그대로)
//! 묶음 통째로 옮기기는 통합정보 묶음 차례(bundle::reorder_rows) 그대로 씀
use super::*;

const TAB: &str = "편집";
const TITLE: &str = "페이지 구성";
const ONE: &str = "낱장";
const GRP: &str = "프로젝트 단위";
const HELP_ONE: &str = "끌어서 옮깁니다. 다른 묶음에 놓으면 그 묶음으로 들어갑니다. ＋ 는 뒤에 새 페이지";
const HELP_GRP: &str = "묶음 이름 줄을 끌어 다른 묶음 자리에 놓으면 통째로 옮깁니다";
const ALL_TITLE: &str = "고른 페이지의 머리 제목을 한 번에";
const PICK: &str = "먼저 페이지를 눌러 고르세요 (Ctrl · Shift로 여러 장)";

#[derive(Default)]
struct Ui { open: bool, unit: bool, pick: Vec<usize>, last: Option<usize>, drag: Option<Drag>, pending: bool }
/// 끄는 중: 페이지(화면 번호) 또는 묶음 이름
#[derive(Clone)]
enum Drag { Page(Vec<usize>), Group(String) }
thread_local! { static UI: RefCell<Ui> = RefCell::new(Ui::default()); }

const CSS: &str = r#"
#peTog{position:fixed;z-index:71;top:calc(var(--hh,86px) + 60px);right:0;width:22px;height:44px;padding:0;border:1px solid #1B272B;border-right:none;border-radius:8px 0 0 8px;background:#38515A;color:#fff;font-size:11px;cursor:pointer;writing-mode:vertical-rl;letter-spacing:2px}
body.m-img:not(.sidehide) #peTog,body.m-blk:not(.sidehide) #peTog{right:calc(var(--pw,288px)*var(--uiz,1))}
body.m-img.sidehide #peTog,body.m-blk.sidehide #peTog{top:calc(var(--hh,86px) + 80px)}
body.peon #peTog{right:262px!important}
#pePane{display:none;position:fixed;z-index:70;right:0;top:var(--hh,86px);bottom:0;width:262px;box-sizing:border-box;background:var(--sf);color:var(--t1);border-left:1px solid var(--line2);box-shadow:-6px 0 18px rgba(0,0,0,.18);font-size:12px;flex-direction:column}
body.peon #pePane{display:flex}
body.prt #peTog,body.prt #pePane{display:none!important}
@media print{#peTog,#pePane{display:none!important}}
#pePane .peh{padding:8px 10px;border-bottom:1px solid var(--line2);display:flex;gap:6px;flex-wrap:wrap;align-items:center}
#pePane .peh small{display:block;width:100%;color:var(--t3)}
.peseg button{padding:3px 9px;border:1px solid var(--line2);background:var(--sf);color:var(--t1);cursor:pointer}
.peseg button.on{background:#2E6E79;border-color:#2E6E79;color:#fff}
#pePane .pel{flex:1;overflow:auto;overscroll-behavior:contain;padding:6px 8px 40px;scrollbar-width:thin}
.pegh{margin:10px 0 4px;padding:4px 6px;border-radius:6px;background:var(--sf2);color:var(--t1);font-weight:700;cursor:default}
.pegh.g{cursor:grab}
.pec{display:flex;gap:8px;align-items:center;padding:4px;border:2px solid transparent;border-radius:8px;cursor:grab;user-select:none}
.pec.on{border-color:#2E6E79;background:var(--acc-s)}
.pec .pgm{height:auto;width:104px;flex:none;content-visibility:auto}
.pec b{min-width:20px;text-align:right}
.pec span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pec.over,.pegh.over,#peEd tr.over{outline:2px dashed #C98A12;outline-offset:-2px}
.peadd{display:block;margin:0 auto;border:1px dashed #9aaaad;background:none;color:inherit;border-radius:10px;padding:0 14px;font-size:11px;cursor:pointer;opacity:.55}
.peadd:hover{opacity:1}
#peEd .pebar{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:0 0 8px}
#peEd table{width:100%;border-collapse:collapse}
#peEd td,#peEd th{padding:3px 5px;border-bottom:1px solid var(--line2);text-align:left}
#peEd tr[data-at]{cursor:grab;user-select:none}
#peEd tr.on td{background:rgba(46,110,121,.22)}
#peEd input{width:100%;box-sizing:border-box}
#peEd .pePj{width:240px;margin-left:12px;font-weight:400;cursor:text}
#peEd .pePc{width:34px;height:22px;padding:1px;vertical-align:middle;cursor:pointer}
#peEd .peops,#peEd th{white-space:nowrap}
#peEd .peG{max-width:190px}#peEd .peN{min-width:130px}#peEd th:nth-child(4){width:45%}

#peEd input,#peEd select,#peEd button,#pePane .peadd{background:var(--sf);color:var(--t1);border:1px solid var(--line2);border-radius:var(--rad)}
#peEd button,#pePane .peadd{cursor:pointer}
#peEd .peseg button{border-radius:0}
#peEd .peseg button.on{background:#2E6E79;border-color:#2E6E79;color:#fff}
"#;

/// 통합정보 「쪽 구성」 판 (빈 틀 — 내용은 draw_table이)
pub fn info_nodes() -> Vec<web_sys::Node> {
    let h = create("h2", ""); h.set_id("i-pages");
    h.set_inner_html(&format!("{} <small>페이지 이름 · 머리 제목 · 묶음 · 차례를 한곳에서. 눌러 고르고(Ctrl · Shift) 끌어서 옮깁니다</small>", TITLE));
    let c = create("div", "card0"); c.set_inner_html(r#"<div id="peEd"></div>"#);
    vec![h.into(), c.into()]
}

/// 지금 차례 (묶음 · 화면 번호 · 이름)
struct Item { at: usize, no: usize, name: String, grp: String, tab: String }
fn items() -> Vec<Item> {
    pg::first().into_iter().map(|r| {
        let tab = sheet_of(r.at).and_then(|s| s.closest(".pwrap").ok().flatten()).map(|w| data(&w, "b")).unwrap_or_default();
        Item { at: r.at, no: r.src + 1, name: r.name, grp: r.grp, tab }
    }).collect()
}
fn gname(i: &Item) -> String { if !i.grp.is_empty() { return i.grp.clone(); } q(&format!("#tabs .tab[data-tab=\"{}\"]", i.tab)).and_then(|t| t.first_child()).and_then(|n| n.text_content()).unwrap_or_default() }
fn page_on(at: usize) -> bool { UI.with(|u| u.borrow().pick.contains(&at)) }

pub fn picked() -> Vec<usize> { UI.with(|u| u.borrow().pick.clone()) }
pub fn set_pick(v: Vec<usize>) {
    UI.with(|u| u.borrow_mut().pick = v);
    for el in qa("#pePane .pec, #peEd tr[data-at]") { cls(&el, "on", data(&el, "at").parse().map(page_on).unwrap_or(false)); }
}
fn draw_pane() {
    let Some(pane) = q("#pePane") else { return };
    if !UI.with(|u| u.borrow().open) { return; }
    let unit = UI.with(|u| u.borrow().unit);
    let scope = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    let top = pane.query_selector(".pel").ok().flatten().map(|l| l.scroll_top()).unwrap_or(0);
    let ratio = with(|a| { let p = a.pan_eff(); format!("{}/{}", fv(&p["w"]).max(1.0), fv(&p["h"]).max(1.0)) }).unwrap_or_else(|| "297/210".into());
    let mut h = String::new();
    let mut last: Option<String> = None;
    for i in items().iter().filter(|i| !scope.starts_with('b') || i.tab == scope) {
        let g = gname(i);
        if last.as_deref() != Some(g.as_str()) { h += &format!(r#"<div class="pegh{}" data-g="{}" draggable="{}">{}{}</div>"#, if unit { " g" } else { "" }, esc(&i.tab), unit, if unit { "⠿ " } else { "" }, esc(&g)); last = Some(g); }
        h += &format!(r#"<div class="pec{}" draggable="{}" data-at="{}"><b>{}</b><i class="pgm" data-mini="{}" style="aspect-ratio:{}"></i><span title="{}">{}</span></div>"#, if page_on(i.at) { " on" } else { "" }, !unit, i.at, i.no, i.at, ratio, esc(&i.name), esc(&i.name));
        if !unit { h += &format!(r#"<button type="button" class="peadd" data-add="{}" title="이 뒤에 새 페이지">＋</button>"#, i.at); }
    }
    pane.set_inner_html(&format!(r#"<div class="peh"><span class="peseg"><button type="button" data-unit="0" class="{}">{}</button><button type="button" data-unit="1" class="{}">{}</button></span><small>{}</small></div><div class="pel">{}</div>"#,
        if unit { "" } else { "on" }, ONE, if unit { "on" } else { "" }, GRP, if unit { HELP_GRP } else { HELP_ONE }, h));
    if let Some(l) = pane.query_selector(".pel").ok().flatten() {
        l.set_scroll_top(top);
        listen::<web_sys::Event>(&l, "scroll", Some(true), |_| fill());
    }
    fill();
}
/// 작은 그림은 보이는 것만 (페이지가 많아도 가볍게)
fn fill() {
    let Some(l) = q("#pePane .pel") else { return };
    let view = l.get_bounding_client_rect();
    for m in qa("#pePane .pgm[data-mini]") {
        let r = m.get_bounding_client_rect();
        if r.bottom() < view.top() - 200.0 { continue; }
        if r.top() > view.bottom() + 200.0 { break; }
        let Ok(p) = data(&m, "mini").parse::<usize>() else { continue };
        let _ = m.remove_attribute("data-mini");
        let inner = pg::mini(p);
        let (a, b) = (inner.find('>').map(|i| i + 1).unwrap_or(0), inner.rfind("</i>").unwrap_or(inner.len()));
        if a <= b { m.set_inner_html(&inner[a..b]); }
    }
}

/// 머리에 보이는 대제목 (이 페이지에서 고친 것 → 배치표). 머리 없는 페이지는 None
fn title_of(a: &App, p: usize) -> Option<String> {
    let pg = &a.plan["쪽"][p];
    if !pg["헤더"].as_bool().unwrap_or(true) { return None; }
    Some(a.s.hd.get(&p.to_string()).and_then(|h| h["글"].as_str()).map(|s| s.to_string()).unwrap_or_else(|| sv(&pg["대제목"])))
}
/// 여러 페이지의 머리 제목을 한 번에 — 되돌리기 한 번
fn set_titles(pages: &[usize], text: &str) {
    let changed = with(|a| {
        let todo: Vec<usize> = pages.iter().copied().filter(|p| title_of(a, *p).map(|t| t != text).unwrap_or(false)).collect();
        if todo.is_empty() { return 0; }
        a.snap();
        for p in &todo {
            let key = p.to_string();
            let mut o = a.s.hd.get(&key).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
            let base = sv(&a.plan["쪽"][*p]["대제목"]);
            if let Some(m) = o.as_object_mut() { if text == base { m.shift_remove("글"); } else { m.insert("글".into(), json!(text)); } }
            if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { a.s.hd.remove(&key); } else { a.s.hd.insert(key.clone(), o); }
            log::push(json!({"명령": "쪽.머리", "쪽": *p, "값": {"글": text}}));
        }
        a.render_some(HashSet::new());
        a.save();
        todo.len()
    }).unwrap_or(0);
    if changed > 0 { toast(&format!("머리 제목 {}장을 바꿨습니다", changed)); }
}

fn draw_table() {
    let Some(host) = q("#peEd") else { return };
    if host.closest(".ipane.on").ok().flatten().is_none() { return; }
    // 글을 쓰는 중에는 다시 그리지 않음
    if doc().active_element().map(|e| e.tag_name() == "INPUT" && e.closest("#peEd").ok().flatten().is_some()).unwrap_or(false) { return; }
    let list = items();
    let mut grps: Vec<String> = vec![];
    for i in &list { if !grps.contains(&i.grp) { grps.push(i.grp.clone()); } }
    let titles: Vec<Option<String>> = with(|a| list.iter().map(|i| title_of(a, i.at)).collect()).unwrap_or_default();
    let unit = UI.with(|u| u.borrow().unit);
    let mut h = String::new();
    let mut last: Option<String> = None;
    for (i, t) in list.iter().zip(titles.iter()) {
        let g = gname(i);
        if last.as_deref() != Some(g.as_str()) {
            let n = list.iter().filter(|x| x.tab == i.tab).count();
            h += &format!(r#"<tr><td colspan="6"><div class="pegh{}" data-g="{}" draggable="{}">{}{} <small>{}장</small>{}</div></td></tr>"#, if unit { " g" } else { "" }, esc(&i.tab), unit, if unit { "⠿ " } else { "" }, esc(&g), n, project_inputs(i.at));
            last = Some(g);
        }
        let sel: String = grps.iter().map(|g| format!(r#"<option{}>{}</option>"#, if *g == i.grp { " selected" } else { "" }, esc(g))).collect();
        let title = match t { Some(t) => format!(r#"<input class="peT" value="{}">"#, esc(t)), None => "<small>머리 없음</small>".into() };
        h += &format!(r#"<tr class="{}" data-at="{}" draggable="{}"><td>{}</td><td><select class="peG">{}</select></td><td><input class="peN" value="{}"></td><td>{}</td><td class="peops"><button type="button" data-peop="new" title="뒤에 새 페이지">＋</button> <button type="button" data-peop="dup" title="복제">복제</button> <button type="button" data-peop="del" title="이 페이지 빼기">－</button></td></tr>"#,
            if page_on(i.at) { "on" } else { "" }, i.at, !unit, i.no, sel, esc(&i.name), title);
    }
    host.set_inner_html(&format!(r#"<div class="pebar"><span class="peseg"><button type="button" data-unit="0" class="{}">{}</button><button type="button" data-unit="1" class="{}">{}</button></span><b>전체 {}장</b><input id="peAll" placeholder="{}" style="width:260px"><button type="button" id="peAllGo">고른 페이지에 넣기</button><button type="button" data-newproj="1" title="{}">{}</button></div><table><tr><th>페이지</th><th>묶음</th><th>페이지 이름</th><th>머리 제목</th><th></th></tr>{}</table>"#,
        if unit { "" } else { "on" }, ONE, if unit { "on" } else { "" }, GRP, list.len(), ALL_TITLE, NP_TIP, NP, h));
}

pub fn refresh() {
    if UI.with(|u| std::mem::replace(&mut u.borrow_mut().pending, true)) { return; }
    let c = Closure::once_into_js(|| { UI.with(|u| u.borrow_mut().pending = false); draw_pane(); draw_table(); keypg::drawn(); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 60);
}

fn pick(at: usize, e: &MouseEvent) {
    let order: Vec<usize> = items().iter().map(|i| i.at).collect();
    UI.with(|u| {
        let mut u = u.borrow_mut();
        if e.shift_key() {
            let from = u.last.and_then(|l| order.iter().position(|x| *x == l));
            if let (Some(a), Some(b)) = (from, order.iter().position(|x| *x == at)) { u.pick = order[a.min(b)..=a.max(b)].to_vec(); return; }
        }
        if e.ctrl_key() || e.meta_key() { if let Some(i) = u.pick.iter().position(|x| *x == at) { u.pick.remove(i); } else { u.pick.push(at); } } else { u.pick = vec![at]; }
        u.last = Some(at);
    });
    for el in qa("#pePane .pec, #peEd tr[data-at]") { cls(&el, "on", data(&el, "at").parse().map(page_on).unwrap_or(false)); }
}
/// 고른 페이지들을 to 페이지 자리로 (아래로 옮기면 뒤에, 위로 옮기면 앞에) — 놓은 곳의 묶음을 따름
pub fn move_pages(from: &[usize], to: usize) {
    if from.contains(&to) { return; }
    let v = pg::first();
    let (Some(ti), Some(fi)) = (v.iter().position(|r| r.at == to), v.iter().position(|r| from.contains(&r.at))) else { return };
    let grp = v[ti].grp.clone();
    let mut moved: Vec<pg::Row> = v.iter().filter(|r| from.contains(&r.at)).cloned().collect();
    for r in &mut moved { r.grp = grp.clone(); }
    let mut rest: Vec<pg::Row> = v.iter().filter(|r| !from.contains(&r.at)).cloned().collect();
    let Some(mut at) = rest.iter().position(|r| r.at == to) else { return };
    if fi < ti { at += 1; }
    for (k, r) in moved.into_iter().enumerate() { rest.insert(at + k, r); }
    UI.with(|u| { let mut u = u.borrow_mut(); u.pick.clear(); u.last = None; });
    pg::apply(rest, at);
}
/// 묶음 통째로: 화면 묶음 탭 from을 to 자리로 (통합정보 묶음 차례를 바꿈)
pub fn move_group(from: &str, to: &str) {
    if from == to { return; }
    let set = info::set_now();
    let pbs = bundle::all();
    let rows: Vec<Option<String>> = bundle::matched(&set).0.into_iter().map(|j| j.and_then(|j| pbs.get(j)).map(|p| p.tab.clone())).collect();
    let find = |t: &str| rows.iter().position(|x| x.as_deref() == Some(t));
    let (Some(f), Some(t)) = (find(from), find(to)) else { toast("이 묶음은 「페이지 배분」 표에 없어 옮길 수 없습니다"); return };
    let mut perm: Vec<usize> = (0..rows.len()).collect();
    let x = perm.remove(f);
    perm.insert(t, x);
    bundle::reorder_rows(perm);
}
/// 한 장에 새 페이지 · 복제 · 빼기 (단추를 누른 페이지)
pub fn one(at: usize, op: &str) {
    UI.with(|u| { let mut u = u.borrow_mut(); u.pick.clear(); u.last = None; });
    pg::page_op(at, op);
}

pub const NP: &str = "새 프로젝트 추가";
pub const NP_TIP: &str = "마지막 프로젝트 뒤에 새 프로젝트와 새 페이지 한 장 (되돌리기 가능)";
/// 새 프로젝트: 마지막 프로젝트 뒤에 새 페이지 한 장 + 둘째 탭줄의 탭 + 쪽배분 한 줄(장수 1). 되돌리기 한 번
pub fn new_project() {
    if !pg::server() { toast(words::PG_NOSRV); return; }
    let v = pg::first();
    let Some((secs, mut nos)) = with(|a| {
        let p = a.build_plan().0;
        let secs: Vec<String> = p["쪽"].as_array().map(|x| x.iter().map(|q| sv(&q["구역"])).collect()).unwrap_or_default();
        let nos: Vec<u32> = p["프로젝트"].as_object().map(|o| o.keys().filter_map(|k| k.strip_prefix('P')?.parse().ok()).collect()).unwrap_or_default();
        (secs, nos)
    }) else { return };
    if v.is_empty() { return; }
    let set = info::set_now();
    let rows = set["묶음"].as_array().cloned().unwrap_or_default();
    nos.extend(rows.iter().filter_map(|r| sv(&r["연번"]).parse::<u32>().ok()));
    nos.extend(set["프로젝트정보"].as_object().into_iter().flatten().filter_map(|(k, _)| k.parse::<u32>().ok()));
    nos.extend(set["지운묶음"].as_array().into_iter().flatten().filter_map(|x| sv(x).strip_prefix('P')?.parse::<u32>().ok()));
    let no = format!("{:02}", nos.iter().max().map(|x| x + 1).unwrap_or(1));
    let taken: Vec<String> = v.iter().map(|r| r.grp.split(" · ").next().unwrap_or("").to_string()).collect();
    let mut k = rows.iter().filter(|r| sv(&r["종류"]) == "프로젝트").count() + 1;
    while taken.contains(&format!("프로젝트{}", k)) { k += 1; }
    let name = format!("프로젝트{} · 새 프로젝트", k);
    let colors = ["#7A4E3A", "#3A6B6B", "#6B5B2E", "#5A4A7A", "#7A3A55", "#2F5E4E", "#4A5568"];
    let color = colors[no.parse::<usize>().unwrap_or(0) % colors.len()];
    let sec = |i: usize| secs.get(v[i].src).map(String::as_str).unwrap_or("");
    let at = (0..v.len()).rev().find(|&i| sec(i).starts_with('P')).map(|i| i + 1).unwrap_or_else(|| (0..v.len()).find(|&i| sec(i) == "E").unwrap_or(v.len()));
    let mut list: Vec<Value> = v.iter().map(|r| json!({"쪽": r.src})).collect();
    list.insert(at, json!({"빈": v[at.saturating_sub(1).min(v.len() - 1)].src, "이름": words::PG_NEWNAME, "묶음": name, "구역": format!("P{}", no),
        "프로젝트": {"연번": no, "이름": "새 프로젝트", "짧은이름": "새 프로젝트", "색": color, "연도": "", "결과": "", "역할": "", "선정이유": ""}}));
    if let Err(e) = pgl::arrange(&list, at) { toast(if e == pgl::REOPEN { words::PG_BUSY } else { &e }); return; }
    // 쪽배분 한 줄 (「묶음 추가」가 만드는 줄과 같은 값). 되돌리기 자리는 페이지를 넣을 때 이미 잡음
    info::upd_set(|s| {
        if let Some(a) = s["묶음"].as_array_mut() {
            let i = a.iter().rposition(|r| sv(&r["종류"]) == "프로젝트").map(|i| i + 1).unwrap_or_else(|| a.len().saturating_sub(1));
            a.insert(i, json!({"종류": "프로젝트", "연번": no, "장수": 1, "이름": name, "상태": "쓰기"}));
        }
        if !s["프로젝트정보"].is_object() { s["프로젝트정보"] = json!({}); }
        s["프로젝트정보"][&no] = json!({"연번": no, "이름": "새 프로젝트", "짧은이름": "새 프로젝트", "연도": "", "결과": "", "선정이유": ""});
    });
    log::push(json!({"명령": "묶음.추가", "종류": "프로젝트", "연번": no}));
    let c = Closure::once_into_js(move || { bundle::apply(); info::redraw(); refresh(); toast("새 프로젝트를 더했습니다 — 페이지 1장. 머리 글은 페이지 머리를 눌러, 그림 설명 값은 통합정보의 프로젝트 정보에서 고칩니다"); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 30);
}
pub const PJ_TIP: &str = "프로젝트 이름 — 탭 · 페이지 머리 · 페이지 배분에 같이 들어갑니다 (되돌리기 가능)";
pub const PJ_COLOR: &str = "프로젝트 색";
/// 묶음 줄의 이름 · 색 칸 (프로젝트 묶음만)
fn project_inputs(at: usize) -> String {
    with(|a| {
        let sec = sv(&a.plan["쪽"][at]["구역"]);
        let pj = &a.plan["프로젝트"][&sec];
        if !sec.starts_with('P') || !pj.is_object() { return String::new(); }
        let name = Some(sv(&pj["짧은이름"])).filter(|s| !s.is_empty()).unwrap_or_else(|| sv(&pj["이름"]));
        let c = sv(&pj["색"]);
        // 「$3」(색 프리셋 번호)은 그대로 — 색 고르는 칸이 지금 색으로 보여 줌
        let c = if pas_core::pal::ok(&c) { c } else { "#333333".into() };
        format!(r#" <input class="pePj" data-at="{}" value="{}" title="{}"> <input type="color" class="pePc" data-at="{}" value="{}" title="{}">"#, at, esc(&name), PJ_TIP, at, c, PJ_COLOR)
    }).unwrap_or_default()
}
/// 프로젝트 이름 · 색 한 번에: 배치표의 프로젝트 값 · 페이지의 묶음 이름 · 통합정보(쪽배분 줄 · 프로젝트 정보). 되돌리기 한 번
fn set_project(at: usize, name: Option<String>, color: Option<String>) {
    if !pg::server() { toast(words::PG_NOSRV); return; }
    let v = pg::first();
    let Some(go) = v.iter().position(|r| r.at == at) else { return };
    let Some((sec, mut pj, secs)) = with(|a| {
        let p = a.build_plan().0;
        let secs: Vec<String> = p["쪽"].as_array().map(|x| x.iter().map(|q| sv(&q["구역"])).collect()).unwrap_or_default();
        let sec = sv(&a.plan["쪽"][at]["구역"]);
        (sec.clone(), a.plan["프로젝트"][&sec].clone(), secs)
    }) else { return };
    if !pj.is_object() { return; }
    let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty() && *n != sv(&pj["짧은이름"]));
    let color = color.filter(|c| !c.eq_ignore_ascii_case(&sv(&pj["색"])));
    if name.is_none() && color.is_none() { return; }
    if let Some(n) = &name { pj["이름"] = json!(n); pj["짧은이름"] = json!(n); }
    if let Some(c) = &color { pj["색"] = json!(c); }
    let list: Vec<Value> = v.iter().map(|r| {
        let mut o = json!({"쪽": r.src});
        if secs.get(r.src) == Some(&sec) {
            if let Some(n) = &name { if !r.grp.is_empty() { o["묶음"] = json!(format!("{} · {}", r.grp.split(" · ").next().unwrap_or(&r.grp), n)); } }
            if !r.grp.is_empty() && o.get("묶음").is_none() { o["묶음"] = json!(r.grp); }
            o["구역"] = json!(sec);
            o["프로젝트"] = pj.clone();
        }
        o
    }).collect();
    if let Err(e) = pgl::arrange(&list, go) { toast(if e == pgl::REOPEN { words::PG_BUSY } else { &e }); return; }
    let no = sec.trim_start_matches('P').to_string();
    if let Some(n) = &name {
        info::upd_set(|s| {
            for r in s["묶음"].as_array_mut().into_iter().flatten() {
                if sv(&r["종류"]) != "프로젝트" || sv(&r["연번"]) != no { continue; }
                let old = sv(&r["이름"]);
                if !old.is_empty() { r["이름"] = json!(format!("{} · {}", old.split(" · ").next().unwrap_or(&old), n)); }
            }
            if !s["프로젝트정보"].is_object() { s["프로젝트정보"] = json!({}); }
            if !s["프로젝트정보"][&no].is_object() { s["프로젝트정보"][&no] = json!({"연번": no}); }
            s["프로젝트정보"][&no]["이름"] = json!(n);
            s["프로젝트정보"][&no]["짧은이름"] = json!(n);
        });
    }
    log::push(json!({"명령": "프로젝트.고침", "번호": no, "이름": name, "색": color}));
    let c = Closure::once_into_js(move || { with(|a| a.render_all()); bundle::apply(); info::redraw(); refresh(); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 30);
}
fn wire_on(root: &Element) {
    listen::<MouseEvent>(root, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-unit]") { let unit = data(&b, "unit") == "1"; UI.with(|u| u.borrow_mut().unit = unit); refresh(); return; }
        if let Some(b) = closest(&t, "[data-add]") { if let Ok(p) = data(&b, "add").parse() { one(p, "new"); } return; }
        if let Some(b) = closest(&t, "[data-peop]") { if let Some(p) = closest(&t, "[data-at]").and_then(|r| data(&r, "at").parse().ok()) { one(p, &data(&b, "peop")); } return; }
        if closest(&t, "[data-newproj]").is_some() { new_project(); return; }
        if closest(&t, "#peAllGo").is_some() {
            let text = q("#peAll").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            let pages = UI.with(|u| u.borrow().pick.clone());
            if pages.is_empty() { toast(PICK); return; }
            set_titles(&pages, &text); refresh(); return;
        }
        if closest(&t, "input, select, button").is_some() { return; }
        let Some(at) = closest(&t, "[data-at]").and_then(|r| data(&r, "at").parse::<usize>().ok()) else { return };
        pick(at, &e);
        // 작은 그림을 누르면 그 페이지를 보여 줌
        if closest(&t, ".pgm").is_some() { if let Some(s) = sheet_of(at) { s.scroll_into_view(); } }
    });
    listen::<web_sys::Event>(root, "change", None, |e| {
        let t = e.target();
        if let Some(x) = t.as_ref().and_then(|x| x.dyn_ref::<HtmlInputElement>()) {
            let cl = x.class_list();
            if cl.contains("pePj") || cl.contains("pePc") {
                let named = cl.contains("pePj");
                let (at, val) = (x.get_attribute("data-at").and_then(|a| a.parse::<usize>().ok()), x.value());
                let _ = x.blur();
                // 지금 바뀜 일이 끝난 뒤에 (화면을 다시 그리므로)
                if let Some(at) = at {
                    let c = Closure::once_into_js(move || { if named { set_project(at, Some(val), None) } else { set_project(at, None, Some(val)) } refresh(); });
                    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
                }
                return;
            }
        }
        let Some(at) = closest(&t, "tr[data-at]").and_then(|r| data(&r, "at").parse::<usize>().ok()) else { return };
        let Some(el) = t else { return };
        if let Some(s) = el.dyn_ref::<web_sys::HtmlSelectElement>() {
            let grp = s.value();
            let v = pg::first();
            let Some(i) = v.iter().position(|r| r.at == at) else { return };
            // 고른 묶음의 마지막 페이지 뒤로
            let Some(last) = v.iter().rposition(|r| r.grp == grp && r.at != at) else { return };
            let mut v = v;
            let mut r = v.remove(i);
            r.grp = grp;
            let to = if i < last { last } else { last + 1 };
            v.insert(to, r);
            let _ = s.blur();
            pg::apply(v, to);
        } else if let Some(x) = el.dyn_ref::<HtmlInputElement>() {
            let val = x.value();
            if x.class_name() == "peT" { set_titles(&[at], &val); }
            else if x.class_name() == "peN" {
                let mut v = pg::first();
                let Some(i) = v.iter().position(|r| r.at == at) else { return };
                if val.trim().is_empty() || v[i].name == val { return; }
                v[i].name = val;
                let _ = x.blur();
                pg::apply(v, i);
            }
        }
    });
    listen::<web_sys::DragEvent>(root, "dragstart", None, |e| {
        let t = e.target();
        let d = if let Some(g) = closest(&t, ".pegh[draggable=\"true\"]") { Some(Drag::Group(data(&g, "g"))) } else {
            closest(&t, "[data-at][draggable=\"true\"]").and_then(|r| data(&r, "at").parse::<usize>().ok()).map(|at| Drag::Page(if page_on(at) { UI.with(|u| u.borrow().pick.clone()) } else { vec![at] }))
        };
        // 파이어폭스는 값이 있어야 끌림
        if let Some(dt) = e.data_transfer() { let _ = dt.set_data("text/plain", "page"); }
        UI.with(|u| u.borrow_mut().drag = d);
    });
    listen::<web_sys::DragEvent>(root, "dragover", None, |e| {
        let Some(d) = UI.with(|u| u.borrow().drag.clone()) else { return };
        let t = e.target();
        let hit = match d { Drag::Group(_) => closest(&t, ".pegh"), Drag::Page(_) => closest(&t, "[data-at]") };
        for x in qa(".pec.over, .pegh.over, #peEd tr.over") { cls(&x, "over", false); }
        if let Some(h) = hit { e.prevent_default(); cls(&h, "over", true); }
    });
    listen::<web_sys::DragEvent>(root, "drop", None, |e| {
        let Some(d) = UI.with(|u| u.borrow_mut().drag.take()) else { return };
        e.prevent_default(); e.stop_propagation();
        for x in qa(".pec.over, .pegh.over, #peEd tr.over") { cls(&x, "over", false); }
        let t = e.target();
        match d {
            Drag::Group(from) => { if let Some(g) = closest(&t, ".pegh") { move_group(&from, &data(&g, "g")); } }
            Drag::Page(from) => { if let Some(to) = closest(&t, "[data-at]").and_then(|r| data(&r, "at").parse().ok()) { move_pages(&from, to); } }
        }
        refresh();
    });
    listen::<web_sys::DragEvent>(root, "dragend", None, |_| { UI.with(|u| u.borrow_mut().drag = None); for x in qa(".pec.over, .pegh.over, #peEd tr.over") { cls(&x, "over", false); } });
}

fn toggle() {
    let open = UI.with(|u| { let mut u = u.borrow_mut(); u.open = !u.open; u.open });
    if let Some(b) = doc().body() { cls(&b, "peon", open); }
    if open { draw_pane(); keypg::drawn(); }
}

pub fn wire() {
    if super::vq::print_win() || !pg::server() { return; }
    let Some(body) = doc().body() else { return };
    let st = create("style", ""); st.set_text_content(Some(CSS)); body.append_child(&st).ok();
    let tog = create("button", ""); tog.set_id("peTog"); tog.set_attribute("type", "button").ok(); tog.set_attribute("title", "페이지 편집 — 작은 그림으로 차례 바꾸기").ok(); tog.set_text_content(Some(TAB));
    body.append_child(&tog).ok();
    listen::<MouseEvent>(&tog, "click", None, |e| { e.stop_propagation(); toggle(); });
    let pane = create("div", ""); pane.set_id("pePane"); body.append_child(&pane).ok();
    wire_on(&pane);
    if let Some(ed) = q("#peEd") { wire_on(&ed); }
    // 페이지가 옮겨지거나 늘고 줄면(어느 길이든 · 되돌리기 포함) 다시 그림
    if let Some(pages) = q("#pages") {
        let f = Closure::<dyn FnMut()>::new(refresh);
        if let Ok(o) = web_sys::MutationObserver::new(f.as_ref().unchecked_ref()) {
            let init = web_sys::MutationObserverInit::new(); init.set_child_list(true);
            let _ = o.observe_with_options(&pages, &init);
        }
        f.forget();
    }
    // 탭을 바꾸면 보이는 범위도
    listen::<MouseEvent>(&doc().into(), "click", None, |e| { if closest(&e.target(), "#tabs .tab, .intro .itabs button, #bUndo, #bRedo").is_some() { refresh(); } });
    listen::<KeyboardEvent>(&doc().into(), "keyup", None, |e| { if (e.ctrl_key() || e.meta_key()) && matches!(e.code().as_str(), "KeyZ" | "KeyY") { refresh(); } });
}
