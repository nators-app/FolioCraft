//! 통합정보 인적사항 (D1) — 항목 추가 · 숨기기(「이 문서에서 안 씀」으로 접힘) · 끌어서 순서 · 이름 바꾸기 · 값
//! 통합정보.인적사항항목 = [{키, 이름, 숨김}] (없으면 배치표 「인적사항칸」에서 만듦) · 통합정보.인적사항 = {키: 값}
use super::*;

thread_local! { static PDRAG: RefCell<Option<(String, f64, bool)>> = RefCell::new(None); }

/// 인적사항.항목 명령: 할일 = 추가 | 숨김 | 보임 | 순서 | 이름 | 빼기
pub fn item_raw(c: &Value) -> Result<String, String> {
    let what = sv(&c["할일"]);
    let key = sv(&c["키"]).trim().trim_matches(|ch| ch == '{' || ch == '}').to_string();
    let name = sv(&c["이름"]);
    let mut res: Result<String, String> = Err(format!("할 일 「{}」을 모릅니다 (추가 · 숨김 · 보임 · 순서 · 이름)", what));
    info::upd_set(|s| {
        if !s["인적사항항목"].is_array() { s["인적사항항목"] = json!([]); }
        let a = s["인적사항항목"].as_array_mut().unwrap();
        let pos = a.iter().position(|x| sv(&x["키"]) == key);
        res = match what.as_str() {
            "추가" => {
                if key.is_empty() || key.contains(char::is_whitespace) || key.chars().count() > 20 { Err("키는 띄어쓰기 없이 20자까지 (예: 블로그)".into()) }
                else if pos.is_some() { Err(format!("「{}」 항목은 이미 있습니다", key)) }
                else { a.push(json!({"키": key, "이름": if name.trim().is_empty() { key.clone() } else { name.clone() }, "숨김": false})); Ok(format!("인적사항 항목 「{}」을 더했습니다 — 글 안에 {{{}}}로 넣을 수 있습니다", key, key)) }
            }
            "숨김" | "보임" => match pos { Some(i) => { a[i]["숨김"] = json!(what == "숨김"); Ok(if what == "숨김" { format!("「{}」을 「이 문서에서 안 씀」으로 접었습니다", key) } else { format!("「{}」을 다시 씁니다", key) }) } None => Err(format!("「{}」 항목이 없습니다", key)) },
            "이름" => match pos { Some(i) => { a[i]["이름"] = json!(name); Ok(format!("「{}」 이름을 「{}」로 바꿨습니다", key, name)) } None => Err(format!("「{}」 항목이 없습니다", key)) },
            "빼기" => match pos { Some(i) => { a.remove(i); Ok(format!("「{}」 항목을 뺐습니다 (값은 남음)", key)) } None => Err(format!("「{}」 항목이 없습니다", key)) },
            "순서" => {
                let ord: Vec<String> = c["순서"].as_array().map(|x| x.iter().map(sv).collect()).unwrap_or_default();
                if ord.is_empty() { Err("순서가 비었습니다".into()) } else {
                    let mut out: Vec<Value> = ord.iter().filter_map(|k| a.iter().find(|x| &sv(&x["키"]) == k).cloned()).collect();
                    for x in a.iter() { if !ord.contains(&sv(&x["키"])) { out.push(x.clone()); } }
                    *a = out;
                    Ok("인적사항 항목 순서를 바꿨습니다".into())
                }
            }
            _ => res.clone(),
        };
    });
    res
}
/// 인적사항.값 명령
pub fn value_raw(key: &str, v: &str) {
    info::upd_set(|s| { if !s["인적사항"].is_object() { s["인적사항"] = json!({}); } s["인적사항"][key] = json!(v); });
    push_to_blocks(key, v);
}
/// 배치표 「작가정보」 칸에 바로 (손본 글로 남아 배치표 내보내기에도 들어감)
fn push_to_blocks(k: &str, v: &str) {
    let plan = with(|a| a.plan.clone()).unwrap_or(Value::Null);
    let mut keys = vec![];
    for (pi, pg) in plan["쪽"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        for (bi, b) in pg["블록"].as_array().cloned().unwrap_or_default().iter().enumerate() { if sv(&b["작가정보"]) == k { keys.push(format!("{}_{}", pi, bi)); } }
    }
    if keys.is_empty() { return; }
    with(|a| {
        for bk in &keys {
            a.s.txt.insert(bk.clone(), v.to_string());
            if let Some(el) = blk(bk) {
                if el.query_selector(":scope > .tx").ok().flatten().is_none() { let tx = create("div", "tx"); el.append_child(&tx).ok(); }
                for st in qa_in(&el, ":scope > .state") { st.remove(); }
                cls(&el, "st-need", false);
            }
        }
        a.render_all(); a.save();
    });
}
/// 화면에서 항목 명령 하나 (되돌리기 · 기록 · 다시 그리기)
fn run(c: Value) {
    info::snap_all();
    match item_raw(&c) {
        Ok(m) => { let mut c2 = c.clone(); c2["명령"] = json!("인적사항.항목"); log::push(c2); info::redraw(); toast(&m); }
        Err(e) => { info::drop_snap(); toast(&e); }
    }
}
/// 쓰는 곳 수: 배치표 「작가정보」 칸 + 글 안 {키}
fn uses() -> BTreeMap<String, usize> {
    with(|a| {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for (pi, pg) in a.plan["쪽"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            for (bi, b) in pg["블록"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                let k = sv(&b["작가정보"]);
                if !k.is_empty() { *m.entry(k).or_default() += 1; }
                let key = format!("{}_{}", pi, bi);
                let t = a.s.txt.get(&key).cloned().unwrap_or_else(|| sv(&b["text"]));
                count_in(&t, &mut m);
            }
        }
        for (k, t) in &a.s.txt { if !is_orig(k) && a.live(k) { count_in(t, &mut m); } }
        m
    }).unwrap_or_default()
}
fn count_in(t: &str, m: &mut BTreeMap<String, usize>) {
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        match after.find('}') { Some(j) if j <= 60 => { *m.entry(after[..j].trim().to_string()).or_default() += 1; rest = &after[j + 1..]; } _ => { rest = after; } }
    }
}
pub fn draw() {
    let Some(host) = q("#personEd") else { return };
    let set = info::set_now();
    let its = person::items(&set);
    let u = uses();
    let row = |k: &str, n: &str, hid: bool| {
        let v = sv(&set["인적사항"][k]);
        let cnt = u.get(k).copied().unwrap_or(0);
        let tall = v.lines().count() > 1 || matches!(k, "프로필" | "그밖업무" | "도구" | "기타현상" | "기타실무" | "맺음말");
        format!(r#"<div class="pirow{}" data-pk="{}"><div class="pihd"><span class="piGrip" title="끌어서 순서 바꾸기">⠿</span><input class="piName" value="{}" title="항목 이름 (보이는 이름만 바뀜 · 키는 그대로)"><code title="글 안에 이렇게 쓰면 이 값이 들어감">{{{}}}</code><small>{}</small><button class="piHide" title="{}">{}</button></div><textarea class="pIn" data-k="{}" rows="{}">{}</textarea></div>"#,
            if hid { " hid" } else { "" }, esc(k), esc(n), esc(k), if cnt > 0 { format!("쓰는 곳 {}", cnt) } else { "아직 안 씀".into() },
            if hid { "다시 이 문서에 씀" } else { "이 문서에서 안 씀 — 아래 「이 문서에서 안 씀」으로 접힘 (값은 남음)" }, if hid { "다시 쓰기" } else { "숨기기" }, esc(k), if tall { 4 } else { 1 }, esc(&v))
    };
    let mut h = String::from(r#"<div class="mut" style="margin-bottom:8px">여기 적은 것은 표지 · 프로필 · 수행 범위 · 마무리 페이지의 해당 칸에 바로 들어갑니다. 어느 글에든 <code>{이름}</code>처럼 <b>{키}</b>를 넣으면(글을 고칠 때 「인적사항 넣기 ▾」) 그 자리에 값이 보이고, 여기서 값을 고치면 모든 쪽이 함께 바뀝니다. ⠿를 끌면 순서, 이름 칸에서 이름을 바꿉니다. 공개할 범위는 작가님이 정해 주세요.</div><div class="pilist">"#);
    for (k, n, hid) in &its { if !hid { h += &row(k, n, false); } }
    h += "</div>";
    let nh = its.iter().filter(|x| x.2).count();
    h += &format!(r#"<details class="pihid"{}><summary>이 문서에서 안 씀 ({})</summary><div class="pilist2">"#, if nh > 0 && q("#personEd details.pihid[open]").is_some() { " open" } else { "" }, nh);
    for (k, n, hid) in &its { if *hid { h += &row(k, n, true); } }
    if nh == 0 { h += r#"<div class="mut">없음 — 항목의 「숨기기」를 누르면 여기로 접힙니다.</div>"#; }
    h += "</div></details>";
    h += r#"<div class="piadd"><b>새 항목</b><input id="piKey" placeholder="키 (예: 블로그 · 띄어쓰기 없이)"><input id="piNm" placeholder="보이는 이름 (예: 블로그 주소)"><button id="piAdd">항목 추가</button></div>"#;
    host.set_inner_html(&h);
    for el in qa("#personEd .pIn") {
        let el2 = el.clone();
        listen::<web_sys::Event>(&el, "input", None, move |_| {
            let k = data(&el2, "k");
            if el2.get_attribute("data-sn").is_none() { el2.set_attribute("data-sn", "1").ok(); info::snap_all(); }
            let v = Reflect::get(&el2, &"value".into()).ok().and_then(|x| x.as_string()).unwrap_or_default();
            value_raw(&k, &v);
            person::paint_all();
        });
        let el3 = el.clone();
        listen::<web_sys::Event>(&el, "change", None, move |_| {
            el3.remove_attribute("data-sn").ok();
            let v = Reflect::get(&el3, &"value".into()).ok().and_then(|x| x.as_string()).unwrap_or_default();
            log::push(json!({"명령": "인적사항.값", "키": data(&el3, "k"), "값": v}));
        });
    }
    for el in qa("#personEd .piName") {
        let el2 = el.clone();
        listen::<web_sys::Event>(&el, "change", None, move |_| {
            let k = el2.closest(".pirow").ok().flatten().map(|r| data(&r, "pk")).unwrap_or_default();
            let v = el2.clone().dyn_into::<HtmlInputElement>().map(|x| x.value()).unwrap_or_default();
            run(json!({"할일": "이름", "키": k, "이름": v}));
        });
    }
    for el in qa("#personEd .piHide") {
        let el2 = el.clone();
        listen::<MouseEvent>(&el, "click", None, move |_| {
            let r = el2.closest(".pirow").ok().flatten();
            let k = r.as_ref().map(|r| data(r, "pk")).unwrap_or_default();
            let hid = r.map(|r| has(&r, "hid")).unwrap_or(false);
            run(json!({"할일": if hid { "보임" } else { "숨김" }, "키": k}));
        });
    }
    if let Some(b) = q("#piAdd") {
        listen::<MouseEvent>(&b, "click", None, |_| {
            let v = |id: &str| q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            run(json!({"할일": "추가", "키": v("#piKey"), "이름": v("#piNm")}));
        });
    }
}
/// 끌어서 순서 (보이는 항목끼리)
pub fn wire() {
    let d: web_sys::EventTarget = doc().into();
    listen::<PointerEvent>(&d, "pointerdown", None, |e| {
        let Some(g) = closest(&e.target(), "#personEd .piGrip") else { return };
        let k = g.closest(".pirow").ok().flatten().map(|r| data(&r, "pk")).unwrap_or_default();
        e.prevent_default();
        PDRAG.with(|x| *x.borrow_mut() = Some((k, e.client_y() as f64, false)));
    });
    listen::<PointerEvent>(&d, "pointermove", None, |e| {
        let y = e.client_y() as f64;
        PDRAG.with(|x| {
            let mut x = x.borrow_mut();
            let Some(g) = x.as_mut() else { return };
            if (y - g.1).abs() > 5.0 { g.2 = true; }
            if !g.2 { return; }
            for el in qa("#personEd .pirow.dropB, #personEd .pirow.dropA") { cls(&el, "dropB", false); cls(&el, "dropA", false); }
            if let Some((el, before)) = row_at(y) { cls(&el, if before { "dropB" } else { "dropA" }, true); }
        });
    });
    listen::<PointerEvent>(&d, "pointerup", None, |e| {
        let Some((k, _, moved)) = PDRAG.with(|x| x.borrow_mut().take()) else { return };
        for el in qa("#personEd .pirow.dropB, #personEd .pirow.dropA") { cls(&el, "dropB", false); cls(&el, "dropA", false); }
        if !moved { return; }
        let Some((el, before)) = row_at(e.client_y() as f64) else { return };
        let to = data(&el, "pk");
        if to == k { return; }
        let mut keys: Vec<String> = person::items(&info::set_now()).into_iter().map(|x| x.0).filter(|x| *x != k).collect();
        let at = keys.iter().position(|x| *x == to).map(|i| if before { i } else { i + 1 }).unwrap_or(keys.len());
        keys.insert(at, k);
        run(json!({"할일": "순서", "순서": keys}));
    });
}
fn row_at(y: f64) -> Option<(Element, bool)> {
    for el in qa("#personEd .pilist .pirow") {
        let r = el.get_bounding_client_rect();
        if y >= r.top() && y < r.bottom() { return Some((el, y < r.top() + r.height() / 2.0)); }
    }
    None
}
