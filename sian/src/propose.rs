//! 「AI 제안」 받기 — 문서 폴더의 `제안\*.json`을 읽어 페이지별로 무엇을 바꾸는지 보여 주고 받기 · 버리기
//! 제안 파일: `{"만든때","누가":"Claude","설명","명령":[...], "전후그림"?:[...]}`
//! 받기 = 명령을 화면에 적용(되돌리기 한 번으로 모두 취소) 후 `제안\받음\`으로 옮김 · 버리기 = `제안\버림\`으로 옮김
use super::*;

const DIR: &str = "제안";
/// 웹 화면의 「AI와 대화」 · 「AI 조언」이 낸 제안의 이름 앞머리. 폴더가 아니라 이 브라우저 안(보관.js 의 box)에 있음
pub const WEB: &str = "제안_웹_";
thread_local! {
    static LIST: RefCell<Vec<(String, Value)>> = RefCell::new(vec![]);
    static TIMER: RefCell<Option<i32>> = RefCell::new(None);
    /// 지난번에 읽은 파일 (이름, 고친 때) — 그대로면 다시 읽지 않음
    static SEEN: RefCell<Vec<(String, f64)>> = RefCell::new(vec![]);
    /// 전후 그림 주소 (다시 그릴 때 놓아 줌)
    static URLS: RefCell<Vec<String>> = RefCell::new(vec![]);
    /// 받기 · 버리기를 하는 중 (두 번 눌러 두 번 적용되지 않게)
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 받으려다 못 받은 까닭 (파일 이름 → 까닭)
    static TRIED: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

/// 폴더의 제안 파일 읽기 (ask = 폴더 허락을 물어도 됨 — 누르기로 연 때만)
async fn fetch(ask: bool) -> Option<Vec<(String, Value)>> {
    let r = call("listFiles", &[DIR.into(), ".json".into(), ask.into()]).await.ok()?;
    let web = memweb::has_box();
    if !Array::is_array(&r) && !web { return None; }
    let l = if Array::is_array(&r) { Array::from(&r) } else { Array::new() };
    let mut names: Vec<(String, f64)> = l.iter().map(|x| (Reflect::get(&x, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_default(), Reflect::get(&x, &"t".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0))).collect();
    if web {
        names.retain(|n| !n.0.starts_with(WEB)); // 폴더에 같은 앞머리의 파일이 있어도 이 브라우저의 것과 섞이지 않게
        let t = memweb::boxed("list", &[]).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
        names.extend(serde_json::from_str::<Value>(&t).unwrap_or_default().as_array().into_iter().flatten().map(|x| (sv(&x["name"]), fv(&x["t"]))));
    }
    names.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    if SEEN.with(|s| *s.borrow() == names) && LIST.with(|l| l.borrow().len() == names.len()) { return Some(LIST.with(|l| l.borrow().clone())); }
    let keep = names.clone();
    let mut out = vec![];
    for (n, _) in names {
        let t = if web && n.starts_with(WEB) { memweb::boxed("read", &[n.as_str().into()]).await } else { call("readFile", &[format!("{}/{}", DIR, n).into(), true.into(), ask.into()]).await };
        let t = t.ok().and_then(|v| v.as_string());
        let v = t.and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(json!({"설명": "읽을 수 없는 제안 파일입니다", "명령": []}));
        out.push((n, v));
    }
    SEEN.with(|s| *s.borrow_mut() = keep);
    Some(out)
}
/// 이 문서에 낸 제안 가운데 받기를 기다리는 것 (AI가 어느 도장까지 했나 셀 때)
pub async fn waiting() -> Vec<Value> {
    let l = fetch(false).await.unwrap_or_default();
    let Some(d) = with(|a| take::doc_now(a, &[])) else { return vec![] };
    let me = save::cur_doc_name();
    l.into_iter().map(|x| x.1).filter(|v| !pas_core::find::other_doc(&d, &me, v)).collect()
}
/// 이 브라우저 안에 제안 한 장을 둠 (문서 폴더가 없어도 받을 수 있게)
pub async fn keep(id: &str, prop: &Value) -> Result<(), String> {
    let t = serde_json::to_string_pretty(prop).unwrap_or_default();
    if !memweb::boxed("put", &[format!("{}{}.json", WEB, id).into(), t.into()]).await.map(|v| v.is_truthy()).unwrap_or(false) { return Err("제안을 저장하지 못했습니다. 브라우저의 저장 공간을 확인해 주세요".into()); }
    poke(); Ok(())
}
/// 새 제안이 왔다고 본체가 알려 줄 때 바로 다시 읽음
pub fn poke() { spawn_local(refresh(false)); }
fn badge(n: usize) {
    if let Some(b) = q("#bProp .pbdg") { b.set_text_content(Some(&n.to_string())); cls(&b, "zero", n == 0); }
}
/// 받거나 버린 제안 치우기: 폴더의 것은 받음 · 버림 폴더로, 이 브라우저의 것은 지움
async fn away(name: &str, to: &str) -> bool {
    let r = if memweb::has_box() && name.starts_with(WEB) { memweb::boxed("del", &[name.into()]).await } else { call("moveFile", &[format!("{}/{}", DIR, name).into(), to.into()]).await };
    r.map(|v| v.is_truthy()).unwrap_or(false)
}
async fn refresh(ask: bool) {
    if BUSY.with(|b| b.get()) { return; }
    let got = fetch(ask).await;
    if BUSY.with(|b| b.get()) { return; }
    let Some(list) = got else {
        if let Some(l) = q("#propList") { if ask || l.child_element_count() == 0 { l.set_inner_html(r#"<div class="mut">문서 폴더를 아직 고르지 않았거나 열어 볼 허락이 없습니다. 「저장하기 ▾ → 폴더 바꾸기」로 PAS 문서가 있는 폴더를 고른 뒤 다시 눌러 주세요. AI는 그 폴더 안 <b>제안</b> 폴더에 제안 파일을 둡니다.</div>"#); } }
        return;
    };
    let same = LIST.with(|l| { let l = l.borrow(); l.len() == list.len() && l.iter().zip(list.iter()).all(|(a, b)| a.0 == b.0) });
    badge(list.len());
    LIST.with(|l| *l.borrow_mut() = list);
    if ask || !same || q("#propList").map(|l| l.child_element_count() == 0).unwrap_or(false) { draw().await; }
}
async fn pic_url(p: &str) -> Option<String> {
    if p.starts_with("data:") { return Some(p.to_string()); }
    let f = call("readFile", &[format!("{}/{}", DIR, p.trim_start_matches("제안/")).into(), false.into(), false.into()]).await.ok()?;
    if f.is_null() || f.is_undefined() { return None; }
    let u = web_sys::Url::create_object_url_with_blob(&f.dyn_into().ok()?).ok()?;
    URLS.with(|x| x.borrow_mut().push(u.clone()));
    Some(u)
}
async fn draw() {
    let Some(host) = q("#propList") else { return };
    let list = LIST.with(|l| l.borrow().clone());
    let old: Vec<String> = URLS.with(|x| std::mem::take(&mut *x.borrow_mut()));
    let mut h = String::new();
    let n_ok = look(&list).iter().filter(|x| x.1.ok() && !x.0.is_empty()).count();
    if n_ok > 1 { h += &format!(r#"<div class="prall"><span>{}</span><button class="prAll" title="{}">{}</button></div>"#, words::PROP_ALL_NOTE, words::PROP_ALL_TIP, words::prop_all_btn(n_ok)); }
    if list.is_empty() { h += r#"<div class="mut">새 제안이 없습니다. (5초마다 다시 봅니다)</div>"#; }
    let looked = look(&list);
    let mut others = String::new();
    for (i, (name, v)) in list.iter().enumerate() {
        let (cmds, state) = &looked[i];
        // 페이지별로 묶음
        let mut by: BTreeMap<Option<usize>, Vec<String>> = BTreeMap::new();
        for c in cmds { by.entry(say::page_of(c)).or_default().push(say::line(c)); }
        let mut body = String::new();
        for (p, ds) in by.iter().filter(|x| x.0.is_some()).chain(by.iter().filter(|x| x.0.is_none())) {
            let head = match p { Some(p) => say::page_head(*p), None if cmds.iter().any(|c| sv(&c["명령"]) == pas_core::pgcmd::NAME) => words::PG_PROP.into(), None => "문서 전체 (통합정보 · 묶음 · 도장)".into() };
            body += &format!(r#"<div class="prpg"><b data-p="{}">{}</b><ul>{}</ul></div>"#, p.map(|x| x.to_string()).unwrap_or_default(), esc(&head), ds.iter().map(|d| format!("<li>{}</li>", esc(d))).collect::<String>());
        }
        let far = if matches!(state, State::Other(_)) { String::new() } else { cmds.iter().filter_map(say::far).map(|t| format!(r#"<p class="prwarn far">{}. {}</p>"#, esc(&t), words::PROP_FAR)).collect() };
        let mut pics = String::new();
        let mut list_p = v["전후그림"].as_array().cloned().unwrap_or_default();
        for x in v["전후"].as_array().into_iter().flatten() { // AI 연결이 만드는 이름
            for t in ["전", "후"] { if !sv(&x[t]).is_empty() { list_p.push(json!({"그림": x[t], "쪽": format!("{}페이지", x["쪽"].as_u64().unwrap_or(0) + 1), "때": t})); } }
        }
        if !matches!(state, State::Other(_)) { for p in list_p {
            let (src, cap) = if p.is_object() { (sv(&p["그림"]), format!("{} {}", sv(&p["쪽"]), sv(&p["때"]))) } else { (sv(&p), String::new()) };
            if let Some(u) = pic_url(&src).await { pics += &format!(r#"<figure><img src="{}"><figcaption>{}</figcaption></figure>"#, u, esc(if cap.trim().is_empty() { "" } else { &cap })); }
        } }
        let note = match state {
            State::Ok(m) if m.is_empty() => String::new(),
            State::Ok(m) => format!(r#"<p class="prwarn">{} — 나머지는 그대로 받을 수 있습니다</p>"#, esc(m)),
            State::Unsure => format!(r#"<p class="prwarn">{}</p>"#, UNSURE),
            State::Bad(e) => format!(r#"<p class="prwarn bad">받을 수 없습니다 — {}</p>"#, esc(e)),
            State::Other(d) => format!(r#"<p class="prwarn bad">「{}」 문서의 제안이라 이 문서에서는 받을 수 없습니다. 그 문서를 열면 받을 수 있습니다.</p>"#, esc(d)),
        };
        let tried = TRIED.with(|t| t.borrow().get(name).cloned()).filter(|_| !matches!(state, State::Bad(_) | State::Other(_))).map(|e| format!(r#"<p class="prwarn bad">받지 못했습니다 (문서는 그대로) — {}</p>"#, esc(&e))).unwrap_or_default();
        let one = format!(r#"<div class="prop" data-i="{i}"><div class="prh"><b>{desc}</b><small title="{file}">{who} · {when} · 바꿀 것 {n}개</small></div>{note}{tried}{far}{pics}{body}<div class="prb">{ok}<button class="prNo" data-i="{i}">버리기</button></div></div>"#,
            i = i, desc = esc(&{ let d = sv(&v["설명"]); if d.is_empty() { "(설명 없음)".into() } else { d } }), who = esc(&who_of(v)), when = esc(&say::when(&sv(&v["만든때"]))), n = cmds.len(), file = esc(name), note = note, tried = tried, far = far,
            pics = if pics.is_empty() { String::new() } else { format!(r#"<div class="prpics">{}</div>"#, pics) }, body = body,
            ok = if state.ok() && !cmds.is_empty() { format!(r#"<button class="prOk" data-i="{}">받기</button>"#, i) } else { String::new() });
        if matches!(state, State::Other(_)) { others += &one; } else { h += &one; }
    }
    if !others.is_empty() { h += &format!(r#"<details class="prother"><summary>다른 문서의 제안 {}건</summary>{}</details>"#, looked.iter().filter(|x| matches!(x.1, State::Other(_))).count(), others); }
    host.set_inner_html(&h);
    for u in old { let _ = web_sys::Url::revoke_object_url(&u); }
}
/// 제안의 형편: 받을 수 있음 · 예전에 만들어 칸을 확인할 수 없음 · 받을 수 없음(까닭) · 다른 문서의 것(그 이름)
enum State { /** 도장 가운데 건드리지 않을 것이 있으면 그 말 */ Ok(String), Unsure, Bad(String), Other(String) }
impl State { fn ok(&self) -> bool { matches!(self, State::Ok(_) | State::Unsure) } }
const UNSURE: &str = "예전 방식으로 만든 제안이라 AI가 고른 칸이 맞는지 확인하지 못했습니다. 아래 칸 이름을 살펴보고 받아 주세요.";
/// 제안마다 지금 문서에 맞춘 명령과 형편 (칸 이름이 지금 문서의 것으로 보이게)
fn look(list: &[(String, Value)]) -> Vec<(Vec<Value>, State)> {
    if list.is_empty() { return vec![]; }
    with(|a| {
        v269::fill_tags(a);
        let d = take::doc_now(a, &list.iter().map(|x| &x.1).collect::<Vec<_>>());
        list.iter().map(|(_, v)| {
            let cmds = take::cmds_of(v);
            if cmds.is_empty() { return (cmds, State::Bad("바꿀 것이 없거나 읽을 수 없는 제안 파일입니다".into())); }
            if pas_core::find::other_doc(&d, &save::cur_doc_name(), v) { return (cmds, State::Other(pas_core::find::doc_stem(&sv(&v["문서"])))); }
            match pas_core::pgcmd::only(&cmds) {
                Err(e) => return (cmds, State::Bad(e)),
                Ok(true) => return match pg::fit(a, &d, v, &cmds) {
                    Ok(p) => (cmds.into_iter().zip(p.said).map(|(mut c, m)| { c["말"] = json!(m); c }).collect(), State::Ok(String::new())),
                    Err(e) => (cmds, State::Bad(e)),
                },
                Ok(false) => {}
            }
            match take::fit(a, &d, v, &cmds) {
                Ok((c, notes)) => { let s = if pas_core::find::unsure(v, &cmds) { State::Unsure } else { State::Ok(notes.into_iter().filter(|m| m.contains("도장")).collect::<Vec<_>>().join(" · ")) }; (if c.is_empty() { cmds } else { c }, s) }
                Err(e) => (cmds, State::Bad(e)),
            }
        }).collect()
    }).unwrap_or_else(|| list.iter().map(|(_, v)| (take::cmds_of(v), State::Bad("화면이 준비되지 않았습니다".into()))).collect())
}
fn who_of(v: &Value) -> String { pas_core::rules::outside(&sv(&v["누가"])) }
fn act(i: usize, take: bool) {
    let Some(x) = LIST.with(|l| l.borrow().get(i).cloned()) else { return };
    run(vec![x], take);
}
/// 지금 목록의 제안을 위에서부터 모두 받기 (v2.6.18 작가 12-25 「AI 제안 일괄받기 기능도 추가해줘」). 다른 문서의 것 · 받을 수 없는 것은 뺌
fn take_all() {
    let l = LIST.with(|l| l.borrow().clone());
    let v: Vec<(String, Value)> = look(&l).into_iter().zip(l).filter(|(x, _)| x.1.ok()).map(|x| x.1).collect();
    if !v.is_empty() { run(v, true); }
}
/// 받기 · 버리기. 제안 하나는 모두 되거나 하나도 안 되고, 안 된 제안은 파일을 옮기지 않고 까닭을 카드에 (v2.6.22)
fn run(items: Vec<(String, Value)>, take: bool) {
    if BUSY.with(|b| b.replace(true)) { return; }
    // 페이지 차례는 칸 번호가 바뀌므로 다른 제안을 다 받은 뒤에
    let (turns, items): (Vec<_>, Vec<_>) = items.into_iter().partition(|x| take && pas_core::pgcmd::only(&take::cmds_of(&x.1)) == Ok(true));
    let one = items.len() == 1;
    for b in qa("#propList button") { b.set_attribute("disabled", "").ok(); }
    spawn_local(async move {
        if items.is_empty() { return turn(turns).await; }
        let mut done: Vec<String> = items.iter().map(|x| x.0.clone()).collect();
        let mut msg = if take { String::new() } else { "제안을 버렸습니다".to_string() };
        if take {
            let mut its = vec![];
            for (n, v) in &items {
                let title = { let d = sv(&v["설명"]); if d.is_empty() { n.clone() } else { d.chars().take(200).collect() } };
                let mut it = take::Item { title, who: who_of(v), prop: v.clone(), cmds: take::cmds_of(v), pics: vec![] };
                its.push(take::pics(&mut it).await.map(|_| it));
            }
            let res = take::run(its);
            let (mut n, mut notes) = (0, vec![]);
            done.clear();
            TRIED.with(|t| { let mut t = t.borrow_mut(); for ((name, _), r) in items.iter().zip(&res) { match r {
                Ok(d) => { n += d.said.len(); notes.extend(d.notes.clone()); done.push(name.clone()); t.remove(name); }
                Err(e) => { t.insert(name.clone(), e.clone()); }
            } } });
            let why = res.iter().find_map(|r| r.as_ref().err().cloned()).unwrap_or_default();
            notes.dedup(); notes.truncate(3);
            let extra = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(" / ")) };
            msg = match (done.len(), items.len() - done.len()) {
                (0, _) if one => format!("제안을 받지 못했습니다. 문서는 그대로입니다 — {}", why),
                (0, k) => format!("제안 {}건을 모두 받지 못했습니다. 문서는 그대로입니다 — {}", k, why),
                (_, 0) if one => format!("제안을 받았습니다: {}개 바꿈{} — 되돌리기(Ctrl+Z) 한 번으로 모두 취소", n, extra),
                (d, 0) => format!("제안 {}건을 모두 받았습니다: {}개 바꿈{} — 되돌리기(Ctrl+Z) 한 번으로 모두 취소", d, n, extra),
                (d, k) => format!("제안 {}건을 받았고 {}건은 받지 못했습니다 (까닭은 목록에) — 되돌리기(Ctrl+Z) 한 번으로 받은 것 모두 취소", d, k),
            };
        }
        let to = format!("{}/{}", DIR, if take { "받음" } else { "버림" });
        let mut left = 0;
        for name in &done {
            if !away(name, &to).await { left += 1; }
        }
        let file = if done.is_empty() || (left == 0 && memweb::has_box() && done.iter().all(|n| n.starts_with(WEB))) { String::new() } else if left == 0 { format!(" · 파일은 「{}」로 옮김", to.replace('/', "\\")) } else { format!(" · 파일{} 옮기지 못함 (폴더 허락을 확인해 주세요)", if one { "을".to_string() } else { format!(" {}개를", left) }) };
        toast(&format!("{}{}", msg, file));
        LIST.with(|l| l.borrow_mut().retain(|x| !done.contains(&x.0)));
        SEEN.with(|s| s.borrow_mut().clear());
        badge(LIST.with(|l| l.borrow().len()));
        draw().await;
        if turns.is_empty() { BUSY.with(|b| b.set(false)); } else { turn(turns).await; }
    });
}
/// 페이지 차례 제안 받기 (v2.6.21): 화면에서 바로 바꿈 (되돌리기 한 번) → 제안 파일을 옮김. 여럿이면 첫 하나만 (뒤의 것은 옛 차례로 만든 것)
async fn turn(l: Vec<(String, Value)>) {
    let Some((name, v)) = l.first().cloned() else { BUSY.with(|b| b.set(false)); return };
    let plan = with(|a| pg::fit(a, &take::doc_now(a, &[&v]), &v, &take::cmds_of(&v))).unwrap_or(Err("화면이 준비되지 않았습니다".into()));
    match plan.and_then(|p| pg::reorder(p.list, p.go)) {
        Ok(m) => {
            let moved = away(&name, &format!("{}/받음", DIR)).await;
            let mut m = format!("{} — 페이지 차례 제안을 받았습니다 (바로 되돌리기(Ctrl+Z)로 돌아갈 수 있고, 저장하기를 해야 문서에 남음)", m.trim());
            if !moved { m += " · 제안 파일은 옮기지 못함 (폴더 허락을 확인해 주세요)"; }
            if l.len() > 1 { m += &format!(" · 다른 페이지 차례 제안 {}건은 받지 않음", l.len() - 1); }
            toast(&m);
            if moved { LIST.with(|l| l.borrow_mut().retain(|x| x.0 != name)); }
        }
        Err(e) => {
            toast(&format!("페이지 차례 제안을 받지 못했습니다 — {}", e));
            TRIED.with(|t| t.borrow_mut().insert(name, e));
        }
    }
    SEEN.with(|s| s.borrow_mut().clear());
    badge(LIST.with(|l| l.borrow().len()));
    draw().await;
    BUSY.with(|b| b.set(false));
}
/// 그 페이지로 감
pub fn see(p: usize) { if let Some(sh) = sheet_of(p) { if he(&sh).offset_parent().is_none() { info::show_tab("all"); } sh.scroll_into_view(); with(|a| a.set_cur(p)); } }
pub fn close() { open(false); }
pub fn open(on: bool) {
    let Some(p) = q("#propPop") else { return };
    cls(&p, "on", on);
    if let Some(b) = q("#bProp") { cls(&b, "on", on); b.set_attribute("aria-pressed", if on { "true" } else { "false" }).ok(); }
    TIMER.with(|t| { if let Some(id) = t.borrow_mut().take() { win().clear_interval_with_handle(id); } });
    if !on { return; }
    spawn_local(refresh(true));
    let c = Closure::<dyn FnMut()>::new(|| { if q("#propPop.on").is_some() { spawn_local(refresh(false)); } });
    let id = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 5000).unwrap_or(0);
    c.forget();
    TIMER.with(|t| *t.borrow_mut() = Some(id));
}
pub fn wire() {
    let b = create("button", "");
    b.set_id("bProp");
    b.set_attribute("title", "AI 제안 — 문서 폴더 「제안」에 AI가 둔 고칠 거리를 페이지별로 보고 받기 · 버리기 (받은 것은 되돌리기 가능)").ok();
    b.set_inner_html(r#"제안 <b class="pbdg zero">0</b>"#);
    if let Some(o) = q("#bOut") { if let Some(p) = o.parent_node() { p.insert_before(&b, Some(&o)).ok(); } }
    let pop = create("div", "pop");
    pop.set_id("propPop");
    pop.set_inner_html(r#"<div class="ph">AI 제안 <small>문서 폴더 「제안」 · 5초마다 다시 봄</small></div><div id="propList"></div><div class="mut">받기 = 화면에 바로 적용하고 파일은 「제안\받음」으로 · 버리기 = 「제안\버림」으로. 받은 것은 되돌리기(Ctrl+Z) 한 번으로 모두 취소됩니다.</div>"#);
    if memweb::has_box() {
        if let Some(e) = pop.query_selector(".ph small").ok().flatten() { e.set_text_content(Some(words::PROP_WEB_HEAD)); }
        if let Some(e) = pop.query_selector(":scope > .mut").ok().flatten() { e.set_text_content(Some(words::PROP_WEB_FOOT)); }
    }
    doc().body().unwrap().append_child(&pop).ok();
    listen::<MouseEvent>(&b, "click", None, |_| { let on = q("#propPop.on").is_none(); open(on); });
    listen::<MouseEvent>(&pop, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".prAll").is_some() { take_all(); }
        else if let Some(x) = closest(&t, ".prOk") { act(data(&x, "i").parse().unwrap_or(0), true); }
        else if let Some(x) = closest(&t, ".prNo") { act(data(&x, "i").parse().unwrap_or(0), false); }
        else if let Some(x) = closest(&t, ".prpg b[data-p]") { if let Ok(p) = data(&x, "p").parse::<usize>() { see(p); } }
    });
    // 닫혀 있어도 허락된 폴더면 가끔 수만 셈 (묻지 않음)
    spawn_local(refresh(false));
    let c = Closure::<dyn FnMut()>::new(|| { if q("#propPop.on").is_none() { spawn_local(refresh(false)); } });
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 30000);
    c.forget();
}
