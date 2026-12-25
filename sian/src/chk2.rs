//! v2.6.27 내보내기 전 검사 더하기 — 흐린 그림 · 못 읽은 그림 · 없는 글꼴 · 목차 번호 · 비어 있는 인적사항 · 복합 칸 안 글 넘침
//! 「검사」 목록에 함께 나오고, 내보내기 창을 열면 고른 범위의 것만 세어 한 줄로 알림 (내보내기를 막지는 않음)
use super::*;

/// 인쇄하면 흐린 그림으로 보는 촘촘함 (그림 목록과 같은 값)
pub const LOW: f64 = 110.0;
pub fn kname(k: &str) -> Option<&'static str> {
    Some(match k { "흐린그림" => "흐린 그림", "그림못읽음" => "못 읽은 그림", "글꼴없음" => "없는 글꼴", "목차" => "목차 번호", "목차뺌" => "목차에 뺀 묶음", "자리표" => "빈 인적사항", _ => return None })
}
fn item(kind: &str, p: usize, k: &str, msg: String) -> Value { json!({"종류": kind, "쪽": p + 1, "칸": k, "말": msg}) }

fn width(c: &web_sys::CanvasRenderingContext2d, font: &str) -> f64 { c.set_font(font); c.measure_text("가나다라 ABCgmwi 0123").map(|m| m.width()).unwrap_or(0.0) }
/// 이 컴퓨터(또는 문서)에 있는 글꼴인가 — 없으면 기본 글꼴 셋과 너비가 저마다 똑같이 나옴
fn has_font(c: &web_sys::CanvasRenderingContext2d, f: &str) -> bool {
    let f = f.replace(['\'', '"', '\\', ';'], "");
    ["monospace", "serif", "sans-serif"].iter().any(|b| (width(c, &format!("40px '{}', {}", f, b)) - width(c, &format!("40px {}", b))).abs() > 0.01)
}
fn fonts_in(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => for (k, x) in o { if (k == "ff" || k == "f" || k == "글꼴") && x.is_string() { out.push(sv(x)); } else { fonts_in(x, out); } },
        Value::Array(a) => for x in a { fonts_in(x, out); },
        _ => {}
    }
}
fn missing(a: &App, keys: &[String]) -> Vec<Value> {
    let Some(ctx) = doc().create_element("canvas").ok().and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok()).and_then(|c| c.get_context("2d").ok().flatten()).and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()) else { return vec![] };
    let mut used: Vec<(String, Vec<&String>)> = vec![];
    for k in keys {
        let mut l = vec![];
        if let Some(f) = style::effective(a, k)["ff"].as_str() { l.push(f.to_string()); }
        if let Some(r) = a.s.rt.get(k) { fonts_in(r, &mut l); }
        if let Some(d) = a.s.dat.get(k).filter(|d| !v2614::is_shape(d)) { fonts_in(d, &mut l); }
        l.sort(); l.dedup();
        for f in l { if f.trim().is_empty() { continue; } match used.iter_mut().find(|u| u.0 == f) { Some(u) => u.1.push(k), None => used.push((f, vec![k])) } }
    }
    used.into_iter().filter(|(f, _)| !f.split(',').any(|x| { let x = x.trim().trim_matches(['\'', '"']); x == "Pretendard" || has_font(&ctx, x) }))
        .map(|(f, ks)| item("글꼴없음", a.page_of(ks[0]), ks[0], format!("글꼴 「{}」이(가) 이 컴퓨터에 없어 다른 글꼴로 보입니다 (칸 {}개)", f, ks.len()))).collect()
}
/// 「검사」에 더할 것들 (뺀 묶음 · 지운 묶음의 페이지는 보지 않음). seen = 이미 넘침으로 적힌 칸
pub fn more(a: &App, keys: &[String], out: &mut Vec<Value>) {
    let on: Vec<usize> = bundle::page_order().into_iter().filter(|x| !x.1).map(|x| x.0).collect();
    let keys: Vec<String> = keys.iter().filter(|k| on.contains(&a.page_of(k))).cloned().collect();
    // 그림
    for r in pics::list(a) {
        if !on.contains(&r.p) { continue; }
        let k = pics::base(&r.k);
        if r.bad { out.push(item("그림못읽음", r.p, k, format!("{}의 그림 파일을 읽지 못했습니다{}", chk::name_of(a, k), if r.file.is_empty() { String::new() } else { format!(" ({})", r.file) }))); }
        else if r.dpi > 0.0 && r.dpi.round() < LOW { out.push(item("흐린그림", r.p, k, format!("{}의 그림이 {:.0}dpi라 인쇄하면 흐릴 수 있습니다 — 더 큰 그림으로 바꾸거나 칸을 줄이세요", chk::name_of(a, k), r.dpi))); }
    }
    out.extend(missing(a, &keys));
    // 목차
    for r in tocx::rows(a) {
        if !on.contains(&r.page) { continue; }
        match r.want {
            None => out.push(item("목차뺌", r.page, &r.kan, format!("목차의 「{}」은(는) 지금 뺀 묶음입니다 — 그 줄을 지우거나 묶음을 되살리세요", r.name))),
            Some(n) if n != r.old => out.push(item("목차", r.page, &r.kan, format!("목차의 「{}」은(는) {}페이지로 적혀 있지만 실제로는 {}페이지입니다", r.name, r.old, n))),
            _ => {}
        }
    }
    for k in &keys {
        let Some(el) = blk(k) else { continue };
        let mut e: Vec<String> = qa_in(&el, ".pv0").iter().map(|x| data(x, "pk")).collect();
        e.sort(); e.dedup();
        if !e.is_empty() { out.push(item("자리표", a.page_of(k), k, format!("{}에 들어갈 인적사항이 비어 있습니다: {}", chk::name_of(a, k), e.join(" · ")))); }
        // 복합 칸 안 글 조각이 제 자리보다 긴 것
        if out.iter().any(|x| x["종류"] == "넘침" && x["칸"] == **k) { continue; }
        let n = qa_in(&el, ".part:not(.poff)").iter().filter(|p| {
            let (Some(i), Some(t)) = (p.query_selector(":scope > .pin").ok().flatten(), p.query_selector(".ptx:not(.hide), .ptbl").ok().flatten()) else { return false };
            if t.text_content().unwrap_or_default().trim().is_empty() { return false; }
            let (r, s) = (t.get_bounding_client_rect(), i.get_bounding_client_rect());
            let unit = s.height() / he(&i).offset_height().max(1) as f64;
            r.height() > 0.0 && (r.bottom() > s.bottom() + 3.0 * unit || r.top() < s.top() - 3.0 * unit)
        }).count();
        if n > 0 { out.push(item("넘침", a.page_of(k), k, format!("{} 안 글 {}곳이 제 자리보다 길어 잘립니다", chk::name_of(a, k), n))); }
    }
}

// ───────────────────────── 내보내기 창의 한 줄 ─────────────────────────
/// 고른 범위에서 살펴볼 것을 셈 (겹침은 일부러 겹친 것이 많아 여기서는 세지 않음)
pub fn line() {
    let Some(b) = q("#oChk") else { return };
    b.set_inner_html("내보내기 전 검사 중…");
    after(30, || {
        let Some(b) = q("#oChk") else { return };
        let ps: Vec<i64> = out::sheets_of(&out::selv("#oScope"), with(|a| a.cur).unwrap_or(0)).iter().filter_map(|s| data(s, "p").parse::<i64>().ok()).map(|p| p + 1).collect();
        let l: Vec<Value> = chk::run_list().as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["종류"] != "겹침" && x["쪽"].as_i64().map(|p| ps.contains(&p)).unwrap_or(false)).collect();
        let mut c: Vec<(String, usize)> = vec![];
        for x in &l { let n = chk::kname(&sv(&x["종류"])).to_string(); match c.iter_mut().find(|y| y.0 == n) { Some(y) => y.1 += 1, None => c.push((n, 1)) } }
        b.set_inner_html(&if l.is_empty() { "내보내기 전 검사: 살펴볼 것이 없습니다".to_string() } else {
            format!(r#"<b>내보내기 전 검사: 살펴볼 것 {}곳</b> <button type="button" id="oChkGo" style="font:inherit;font-size:12px;color:inherit;background:transparent;border:1px solid currentColor;border-radius:6px;padding:1px 9px;cursor:pointer">보기</button><br>{}"#, l.len(), esc(&c.iter().map(|(n, k)| format!("{} {}", n, k)).collect::<Vec<_>>().join(" · "))) });
    });
}
fn after(ms: i32, f: impl FnOnce() + 'static) { let c = Closure::once_into_js(f); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }
pub fn wire() {
    let Some(go) = q("#outGo") else { return };
    let d = create("div", "mut"); d.set_id("oChk"); d.set_attribute("role", "status").ok();
    if let Some(p) = go.parent_node() { p.insert_before(&d, Some(&go)).ok(); }
    listen::<MouseEvent>(&d, "click", None, |e| { if closest(&e.target(), "#oChkGo").is_some() { if let Some(p) = q("#outPop") { cls(&p, "on", false); } if q("#chkPop.on").is_none() { chk::toggle(); } } });
    if let Some(s) = q("#oScope") { listen::<web_sys::Event>(&s, "change", None, |_| line()); }
}
