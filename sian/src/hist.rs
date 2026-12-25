//! v2.6.19 지난 도장 — 처리한 도장과 AI 답을 버리지 않고 남김
//! 작가 12-25: 「체크한 도장과 AI 답변기록도 저장하는 기능이 있었으면 좋겠어. 다 학습 데이터인데 그냥 바로 사라지는건 좀... 아깝다」
//! - 도장이 화면에서 사라질 때(제안 받기 · 직접 지우기 · 명령) 그 순간의 메모 · 답 · 붙인 그림 · 칸 글 · AI가 바꾼 것을 적음
//! - 자리: 문서 폴더 「도장기록\도장기록_연월.json」 (문서와 따로라 문서를 바꿔 열거나 되돌려도 남음)
//! - 파일에 쓰기 전까지는 브라우저에 두었다가 다음에 이어서 씀 → 그 사이 꺼져도 사라지지 않음
use super::*;
use super::words as w;
use pas_core::stamp::LOG_DIR;

const PEND: &str = "pas-stamp-log";
thread_local! {
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALL: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}
fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
fn pend() -> Vec<Value> { ls().and_then(|s| s.get_item(PEND).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn set_pend(v: &[Value]) { if let Some(s) = ls() { let _ = if v.is_empty() { s.remove_item(PEND) } else { s.set_item(PEND, &json!(v).to_string()) }; } }
fn key(s: &Value) -> String { let i = sv(&s["id"]); if i.is_empty() { format!("{}|{}|{}", s["번호"], s["쪽"], sv(&s["메모"])) } else { i } }
fn local() -> String { let d = js_sys::Date::new_0(); format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds()) }

/// 지금 있는 도장들의 모습 (없으면 None — 비용 없음)
pub fn watch(a: &App) -> Option<Vec<Value>> {
    if a.s.stamp.is_empty() { return None; }
    Some(a.s.stamp.iter().map(|s| {
        let k = sv(&s["칸"]);
        let mut o = s.clone();
        let p = if !k.is_empty() && a.live(&k) { a.page_of(&k) } else { s["쪽"].as_u64().unwrap_or(0) as usize };
        o["쪽"] = json!(p);
        o["쪽이름"] = a.plan["쪽"][p]["이름"].clone();
        if !k.is_empty() {
            o["칸이름"] = json!(super::chk::name_of(a, &k));
            let t = kan::text_of(a, &k);
            if !t.is_empty() { o["칸글"] = json!(t.chars().take(400).collect::<String>()); }
        }
        o
    }).collect())
}
/// 앞서 본 도장 가운데 사라진 것을 적음
pub fn gone(before: Vec<Value>, how: &str, who: &str, title: &str, cmds: &[Value]) {
    let now: Vec<String> = with(|a| a.s.stamp.iter().map(|s| format!("{}|{}", s["번호"], sv(&s["id"]))).collect()).unwrap_or_default();
    let out: Vec<Value> = before.into_iter().filter(|s| !now.contains(&format!("{}|{}", s["번호"], sv(&s["id"])))).collect();
    if out.is_empty() { return; }
    let mut l = pend();
    for mut s in out {
        let p = s["쪽"].as_u64().map(|x| x as usize);
        let did: Vec<String> = cmds.iter().filter(|c| !sv(&c["명령"]).starts_with("도장.")).filter(|c| { let q = cmd::page_of_cmd(c); q.is_none() || q == p }).map(|c| cmd::describe(c).chars().take(160).collect()).take(40).collect();
        // 같은 제안 안에서 답을 달고 지운 것도 답을 남김
        if let Some(c) = cmds.iter().rev().find(|c| sv(&c["명령"]) == "도장.답" && sv(&c["번호"]) == sv(&s["번호"])) { s["답"] = c["답"].clone(); }
        s["열쇠"] = json!(key(&s));
        s["처리한때"] = json!(local());
        s["처리"] = json!(how);
        if !who.is_empty() { s["처리한이"] = json!(who); }
        if !title.is_empty() { s["제안"] = json!(title); }
        if !did.is_empty() { s["바꾼것"] = json!(did); }
        s["문서"] = json!(save::cur_doc_name());
        l.push(s);
    }
    set_pend(&l);
    spawn_local(flush());
}
async fn read(f: &str) -> Option<Value> {
    let t = call("readFile", &[format!("{}/{}", LOG_DIR, f).into(), true.into()]).await.ok()?.as_string()?;
    serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok().filter(|v| v["기록"].is_array())
}
async fn files() -> Option<Vec<String>> {
    let v = call("listFiles", &[LOG_DIR.into(), ".json".into(), false.into()]).await.ok()?;
    if v.is_null() || v.is_undefined() { return None; }
    let mut l: Vec<String> = Array::from(&v).iter().filter_map(|x| Reflect::get(&x, &"name".into()).ok()?.as_string()).collect();
    l.sort();
    Some(l)
}
/// 기다리는 기록을 이달 파일에 더함. 있던 파일을 못 읽으면 덮지 않고 새 이름으로
async fn flush() {
    if BUSY.with(|b| b.replace(true)) { return; }
    for _ in 0..20 {
        let l = pend();
        if l.is_empty() { break; }
        let Some(have) = files().await else { break };
        let m = sv(&l[0]["처리한때"]).chars().take(7).filter(|c| *c != '-').collect::<String>();
        let mut name = format!("도장기록_{}.json", m);
        let mut v = json!({"PAS도장기록": 1, "설명": w::HIST_FILE, "기록": []});
        let mut i = 1;
        while have.contains(&name) {
            if let Some(x) = read(&name).await { v = x; break; }
            i += 1; name = format!("도장기록_{}_{}.json", m, i);
        }
        let n = l.len();
        if let Some(a) = v["기록"].as_array_mut() {
            for s in &l { let k = sv(&s["열쇠"]); a.retain(|x| sv(&x["열쇠"]) != k); a.push(s.clone()); } // 되돌렸다 다시 처리한 도장은 마지막 것만
        }
        let Ok(b) = out::blob(serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes(), "application/json") else { break };
        if !call("quietPut", &[format!("{}/{}", LOG_DIR, name).into(), b.into()]).await.map(|v| v.is_truthy()).unwrap_or(false) { break; }
        set_pend(&pend()[n..]); // 쓰는 동안 더 들어온 것은 남김
    }
    BUSY.with(|b| b.set(false));
}
async fn load() {
    flush().await;
    let mut l = vec![];
    for f in files().await.unwrap_or_default() { if let Some(v) = read(&f).await { l.extend(v["기록"].as_array().cloned().unwrap_or_default()); } }
    l.extend(pend());
    l.sort_by_key(|x| std::cmp::Reverse(sv(&x["처리한때"])));
    ALL.with(|a| *a.borrow_mut() = l);
    draw("");
}
fn draw(find: &str) {
    let Some(host) = q("#histDlg .hsl") else { return };
    let live: Vec<String> = with(|a| a.s.stamp.iter().map(key).collect()).unwrap_or_default();
    let f = find.trim().to_lowercase();
    let mut n = 0;
    let mut h = String::new();
    ALL.with(|a| for s in a.borrow().iter() {
        if !f.is_empty() && !s.to_string().to_lowercase().contains(&f) { continue; }
        n += 1;
        if n > 200 { continue; }
        let ps: String = super::stamp::pics(s).iter().map(|p| format!(r#"<img data-pic="{}" alt="">"#, esc(p))).collect();
        let did: String = s["바꾼것"].as_array().map(|l| l.iter().map(|x| format!("<li>{}</li>", esc(&sv(x)))).collect()).unwrap_or_default();
        let kn = sv(&s["칸이름"]);
        h += &format!(r#"<div class="hse"><div class="hsh">{} · {}페이지 {}{} · {}{}{}</div><div class="hsm">{}</div>{}{}{}</div>"#,
            esc(&sv(&s["처리한때"]).chars().take(16).collect::<String>()), s["쪽"].as_u64().unwrap_or(0) + 1, esc(&sv(&s["쪽이름"])), if kn.is_empty() { String::new() } else { format!(" · {}", esc(&kn)) },
            esc(&sv(&s["처리"])), { let t = sv(&s["제안"]); if t.is_empty() { String::new() } else { format!(" 「{}」", esc(&t)) } }, if live.contains(&sv(&s["열쇠"])) { w::HIST_BACK } else { "" },
            { let m = sv(&s["메모"]); if m.trim().is_empty() { w::HIST_NOMEMO.to_string() } else { esc(&m) } },
            if s["답"].is_null() { String::new() } else { format!(r#"<div class="hsa"><b>AI 답</b> {}</div>"#, esc(&sv(&s["답"]))) },
            if did.is_empty() { String::new() } else { format!(r#"<details class="hsc"><summary>{}</summary><ul>{}</ul></details>"#, w::HIST_DID, did) },
            if ps.is_empty() { String::new() } else { format!(r#"<div class="hsp">{}</div>"#, ps) });
    });
    if n == 0 { h = format!(r#"<p class="mut">{}</p>"#, if f.is_empty() { w::HIST_NONE } else { w::HIST_NOFIND }); }
    if n > 200 { h += &format!(r#"<p class="mut">{}</p>"#, w::hist_more(n)); }
    host.set_inner_html(&h);
    if let Some(c) = q("#histDlg .hsn") { c.set_text_content(Some(&format!("{}건", n))); }
    super::stamp::fill_pics(&host);
}
pub fn open() {
    let d = q("#histDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("histDlg"); doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| { let t = e.target(); if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { if let Some(d) = q("#histDlg") { cls(&d, "on", false); } } });
        listen::<web_sys::Event>(&d, "input", None, |e| { if let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) { draw(&i.value()); } });
        listen::<KeyboardEvent>(&doc().into(), "keydown", None, |e| { if e.key() == "Escape" && q("#picBig").is_none() { if let Some(d) = q("#histDlg.on") { cls(&d, "on", false); } } });
        d
    });
    d.set_inner_html(&format!(r#"<div class="bwin"><div class="bh"><b>{}</b><button type="button" class="bclose">×</button></div><div class="hstop"><input type="search" placeholder="{}"><span class="hsn mut"></span></div><div class="hsl"></div><p class="mut">{}</p></div>"#, w::HIST_TITLE, w::HIST_FIND, w::HIST_NOTE));
    cls(&d, "on", true);
    spawn_local(load());
}
pub fn wire() { if !pend().is_empty() { spawn_local(flush()); } }
