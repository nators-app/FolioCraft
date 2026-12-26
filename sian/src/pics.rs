//! v2.6.14 그림 목록 — 페이지마다 어떤 그림이 얼마나 크게 · 몇 dpi로 들어갔는지 보고, 보이는 범위를 지킨 채 바꿔 넣기
//! 작가 12-24: 「그외에는 내가 직접 이미지를 넣거나 해야 할거 같은데, 이걸 PAS 프로그램 상에서 구현할수 있는 인터페이스」
use super::*;
use super::words as w;

struct Row { k: String, p: usize, src: Option<String>, mm: [f64; 2], dpi: f64 }
thread_local! { static WANT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; static LOW: RefCell<bool> = const { RefCell::new(false) }; static KIND: RefCell<String> = const { RefCell::new(String::new()) }; }

/// 인쇄에 쓰이는 촘촘함: 칸을 덮는(cover) 그림이면 큰 쪽에 맞춘 뒤 확대까지
fn dpi(im: &Img, mm: [f64; 2], z: f64, contain: bool) -> f64 {
    let ar = im.w / im.h.max(1.0);
    let wide = if contain { mm[0].min(mm[1] * ar) } else { mm[0].max(mm[1] * ar) } * z.max(0.01);
    if wide <= 0.0 { 0.0 } else { im.w / wide * 25.4 }
}
fn rows(a: &App) -> Vec<Row> {
    let mut v = vec![];
    for p in 0..a.plan["쪽"].as_array().map(|x| x.len()).unwrap_or(0) {
        let mut ks: Vec<String> = a.page_keys(p).into_iter().filter(|k| a.live(k)).collect();
        ks.sort_by(|x, y| { let (r, q) = (v269::rect(a, x), v269::rect(a, y)); (r[1], r[0]).partial_cmp(&(q[1], q[0])).unwrap_or(std::cmp::Ordering::Equal) });
        for k in ks {
            let src = a.img_of(&k);
            let kind = a.s.add.get(&k).map(|x| x.kind.clone()).unwrap_or_else(|| if is_orig(&k) { sv(&a.ob(&k)["k"]) } else { String::new() });
            let d = a.s.dat.get(&k);
            let r = v269::rect(a, &k);
            // v2.6.20 복합 칸 안 그림 조각도 한 줄씩 (열쇠 「칸#번호」)
            if let Some(d) = d.filter(|d| d["종류"] == "복합") {
                let ps = d["칸"].as_array().cloned().unwrap_or_default();
                for (j, (pt, f)) in ps.iter().zip(pas_core::preset::resolve_parts(d, r[2], r[3])).enumerate() {
                    let src = pt["src"].as_str().map(|s| s.to_string());
                    if src.is_none() && !pas_core::preset::takes_image(&sv(&pt["k"])) { continue; }
                    let mm = [r[2] * f[2], r[3] * f[3]];
                    let dp = src.as_ref().and_then(|s| a.imgs.get(s)).map(|i| dpi(i, mm, 1.0, sv(&i.spec["맞춤"]) == "contain")).unwrap_or(0.0);
                    v.push(Row { src, p, mm, dpi: dp, k: format!("{}#{}", k, j) });
                }
                continue;
            }
            // 도형을 얹은 그림 칸은 목록에 남김
            if d.map(|d| !(v2614::is_shape(d) && src.is_some()) && !note::is_lead(d)).unwrap_or(false) || (src.is_none() && !["img", "dwg"].contains(&kind.as_str())) { continue; }
            let z = a.s.view.get(&k).filter(|v| Some(&v.src) == src.as_ref()).map(|v| v.z).unwrap_or(1.0);
            let d = src.as_ref().and_then(|s| a.imgs.get(s)).map(|i| dpi(i, [r[2], r[3]], z, sv(&i.spec["맞춤"]) == "contain")).unwrap_or(0.0);
            v.push(Row { src, p, mm: [r[2], r[3]], dpi: d, k });
        }
    }
    v
}
fn part_of(k: &str) -> Option<(&str, usize)> { let (b, j) = k.split_once('#')?; Some((b, j.parse().ok()?)) }
/// v2.6.27 검사용: 그림이 든 자리마다 촘촘함 · 파일을 못 읽었는지
pub struct Seen { pub k: String, pub p: usize, pub dpi: f64, pub bad: bool, pub file: String }
/// 파일을 읽지 못한 그림 (크기를 모름)
fn broken(i: &Img) -> bool { i.w <= 1.0 && i.h <= 1.0 }
pub fn list(a: &App) -> Vec<Seen> {
    rows(a).into_iter().filter_map(|r| { let i = a.imgs.get(r.src.as_ref()?)?; Some(Seen { k: r.k, p: r.p, dpi: r.dpi, bad: broken(i), file: sv(&i.spec["파일"]).rsplit(['/', '\\']).next().unwrap_or("").to_string() }) }).collect()
}
pub fn base(k: &str) -> &str { part_of(k).map(|x| x.0).unwrap_or(k) }
/// 그 자리에 지금 그 그림이 들어 있는가 (잠긴 칸은 되돌려짐)
fn holds(a: &App, k: &str, id: &str) -> bool {
    match part_of(k) { Some((b, j)) => a.s.dat.get(b).map(|d| d["칸"][j]["src"] == id).unwrap_or(false), None => a.img_of(k).as_deref() == Some(id) }
}
/// 그림을 바꿔 넣되 가로세로 비가 비슷하면 보이는 범위를 그대로
pub fn put(a: &mut App, k: &str, id: &str) {
    if let Some((base, j)) = part_of(k) {
        if let Some(d) = a.s.dat.get_mut(base) { pas_core::preset::part_put_image(d, Some(j), id); }
        return;
    }
    let ar = |a: &App, s: &str| a.imgs.get(s).map(|i| i.w / i.h.max(1.0));
    let old = a.img_of(k);
    let same = match (old.as_ref().and_then(|s| ar(a, s)), ar(a, id)) { (Some(x), Some(y)) => (x / y - 1.0).abs() < 0.04, _ => false };
    let v = a.s.view.get(k).cloned().filter(|v| same && Some(&v.src) == old.as_ref());
    a.s.img.insert(k.into(), Some(id.into()));
    conv::low_res(k);
    match v { Some(mut v) => { v.src = id.into(); a.s.view.insert(k.into(), v); } None => { a.s.view.remove(k); } }
}
/// 여러 장을 한 번에 놓으면: 놓은 칸 다음부터 같은 페이지의 빈 그림 칸에 차례로 → 넣은 장수
pub fn fill_next(a: &mut App, k: &str, ids: &[String]) -> usize {
    if ids.is_empty() { return 0; }
    let p = a.page_of(k);
    let ks: Vec<(String, bool)> = rows(a).into_iter().filter(|r| r.p == p).map(|r| (r.k, r.src.is_none())).collect();
    let at = ks.iter().position(|x| x.0 == k).map(|i| i + 1).unwrap_or(0);
    let free: Vec<String> = ks[at..].iter().chain(ks[..at].iter()).filter(|x| x.1 && x.0 != k && part_of(&x.0).is_none()).map(|x| x.0.clone()).collect();
    let mut n = 0;
    for (f, id) in free.iter().zip(ids) { put(a, f, id); n += 1; }
    n
}
fn stem(n: &str) -> String {
    let n = n.rsplit(['/', '\\']).next().unwrap_or(n).trim_start_matches("추가 · ");
    n.rsplit_once('.').map(|x| x.0).unwrap_or(n).trim().to_lowercase()
}
/// 파일 고르기 → 그 칸들에
pub fn pick(ks: Vec<String>) { WANT.with(|x| *x.borrow_mut() = ks); if let Some(i) = input("#pcIn", false) { i.click(); } }
fn input(id: &str, many: bool) -> Option<HtmlInputElement> {
    if q(id).is_none() {
        let i = create("input", ""); i.set_id(&id[1..]);
        for (n, v) in [("type", "file"), ("accept", "image/*"), ("hidden", "")] { i.set_attribute(n, v).ok(); }
        if many { i.set_attribute("multiple", "").ok(); }
        doc().body().unwrap().append_child(&i).ok();
        listen::<web_sys::Event>(&i, "change", None, move |e| {
            let Some(x) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let fs = file_list(x.files()); x.set_value("");
            if !fs.is_empty() { spawn_local(taken(fs, many)); }
        });
    }
    q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
}
async fn taken(fs: Vec<web_sys::File>, many: bool) {
    if !many {
        let Some(id) = add_files(fs.into_iter().take(1).collect()).await.pop() else { return };
        let ks = WANT.with(|x| x.borrow().clone());
        let n = with(|a| { let ks: Vec<String> = ks.into_iter().filter(|k| a.live(base(k))).collect(); a.snap(); for k in &ks { put(a, k, &id); } a.render_all(); a.save(); ks.iter().filter(|k| holds(a, k, &id)).count() }).unwrap_or(0);
        if n > 0 { toast(&format!("그림 {}곳을 바꿨습니다 (Ctrl+Z로 되돌리기)", n)); }
    } else {
        // 이름이 같은 그림끼리 (확장자는 달라도 됨)
        let used: Vec<(String, String)> = with(|a| rows(a).into_iter().filter_map(|r| r.src.and_then(|s| a.imgs.get(&s).map(|i| (r.k, stem(if i.added { &i.label } else { i.spec["파일"].as_str().unwrap_or("") }))))).collect()).unwrap_or_default();
        let total = fs.len();
        let fit: Vec<web_sys::File> = fs.into_iter().filter(|f| used.iter().any(|(_, n)| *n == stem(&f.name()))).collect();
        if fit.is_empty() { toast(w::PC_NOMATCH); return; }
        let names: Vec<String> = fit.iter().map(|f| stem(&f.name())).collect();
        let ids = add_files(fit).await;
        let n = with(|a| {
            a.snap(); let mut done: Vec<(String, String)> = vec![];
            for id in &ids { let Some(nm) = a.imgs.get(id).map(|i| stem(&i.label)) else { continue }; for (k, _) in used.iter().filter(|(_, x)| *x == nm) { put(a, k, id); done.push((k.clone(), id.clone())); } }
            a.render_all(); a.save(); done.iter().filter(|(k, id)| holds(a, k, id)).count()
        }).unwrap_or(0);
        toast(&format!("이름이 같은 그림 {}장으로 {}곳을 바꿨습니다{}", names.len(), n, if total > names.len() { format!(" · {}장은 같은 이름이 없어 넣지 않음", total - names.len()) } else { String::new() }));
    }
    if q("#pcDlg.on").is_some() { draw(); }
}
/// 그 칸 · 페이지가 화면 가운데 오게 (다른 탭에 숨어 있으면 「전체」로)
pub fn go_to(b: &Element) {
    if b.get_bounding_client_rect().width() < 1.0 { if let Some(t) = q(".tab[data-tab=\"all\"]") { he(&t).click(); } }
    let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center); b.scroll_into_view_with_scroll_into_view_options(&o);
}
fn hide() { if let Some(d) = q("#pcDlg") { cls(&d, "on", false); } }
fn dlg() -> Element {
    q("#pcDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("pcDlg"); doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
            if closest(&t, "#pcMany").is_some() { if let Some(i) = input("#pcMany2", true) { i.click(); } return; }
            if closest(&t, "#pcLow").is_some() { LOW.with(|l| { let x = !*l.borrow(); *l.borrow_mut() = x; }); draw(); return; }
            if let Some(b) = closest(&t, "[data-pcf]") { let f = data(&b, "pcf"); KIND.with(|k| { let mut k = k.borrow_mut(); *k = if *k == f { String::new() } else { f }; }); draw(); return; }
            let Some(r) = closest(&t, ".pcr[data-k]") else { return };
            let k = data(&r, "k");
            match closest(&t, "[data-pc]").map(|b| data(&b, "pc")).as_deref() {
                Some("one") => pick(vec![k]),
                Some("all") => { let ks = with(|a| { let rs = rows(a); let s = rs.iter().find(|r| r.k == k).and_then(|r| r.src.clone()); rs.into_iter().filter(|r| s.is_some() && r.src == s).map(|r| r.k).collect() }).unwrap_or_default(); pick(ks); }
                _ => { hide(); let k = base(&k).to_string(); if let Some(b) = blk(&k) { go_to(&b); } with(|a| { a.set_mode(Mode::Blk); a.select(&k); }); }
            }
        });
        listen::<KeyboardEvent>(&doc().into(), "keydown", None, |e| { if e.key() == "Escape" && q("#pcDlg.on").is_some() { hide(); } });
        d
    })
}
fn label(a: &App, k: &str) -> String {
    let b = base(k);
    let l = a.s.lab.get(b).cloned().unwrap_or_else(|| if is_orig(b) { sv(&a.ob(b)["label"]) } else { a.s.add.get(b).map(|x| x.label.clone()).unwrap_or_default() });
    match part_of(k) { Some((_, j)) => format!("{} · {}번 조각", l, j + 1), None => l }
}
fn draw() {
    let d = dlg();
    let top = d.query_selector(".pcl").ok().flatten().map(|l| l.scroll_top()).unwrap_or(0);
    let only = LOW.with(|l| *l.borrow());
    let kind = KIND.with(|k| k.borrow().clone());
    let mut cnt = [0usize; 3]; // 비어 있음 · 흐림 · 파일 없음
    let (h, n, bad) = with(|a| {
        let rs = rows(a);
        let (mut h, mut bad, mut last) = (String::new(), 0, usize::MAX);
        for r in &rs {
            let im = r.src.as_ref().and_then(|s| a.imgs.get(s));
            let (cl, note) = match im { None => ("no", w::PC_NONE.to_string()), Some(i) if broken(i) => ("no bad", w::PC_BROKEN.to_string()), Some(_) if r.dpi.round() < chk2::LOW => ("low", format!("{:.0} dpi · {}", r.dpi, w::PC_LOW)), Some(_) => ("", format!("{:.0} dpi", r.dpi)) };
            if !cl.is_empty() { bad += 1; } else if only { continue; }
            match cl { "no" => cnt[0] += 1, "low" => cnt[1] += 1, "no bad" => cnt[2] += 1, _ => {} }
            if !kind.is_empty() && kind != cl { continue; }
            if last != r.p { last = r.p; h += &format!(r#"<div class="pch">{} <small>{}</small></div>"#, r.p + 1, esc(&sv(&a.plan["쪽"][r.p]["이름"]))); }
            let uses = rs.iter().filter(|x| x.src.is_some() && x.src == r.src).count();
            let nm = im.map(|i| if i.label.is_empty() { i.name.clone() } else { i.label.clone() }).unwrap_or_default();
            h += &format!(r#"<div class="pcr {}" data-k="{}"><span class="pct">{}</span><span class="pcn" title="{}">{}<small>{}</small></span><span class="pcs">{:.0}×{:.0}mm<small>{}</small></span><em>{}</em><button class="sm" data-pc="one">{}</button>{}</div>"#,
                cl, esc(&r.k), im.map(|i| format!(r#"<img {} loading="lazy">"#, imgq::attr(&i.url))).unwrap_or_default(), esc(&im.map(|i| sv(&i.spec["파일"])).filter(|f| !f.is_empty()).map(|f| format!("그림 파일: {}", f)).unwrap_or_default()), esc(&label(a, &r.k)), esc(&nm), r.mm[0], r.mm[1],
                im.map(|i| format!("{:.0}×{:.0}px", i.w, i.h)).unwrap_or_default(), note, if im.is_some() { w::PC_SWAP } else { w::PC_PUT },
                if uses > 1 { format!(r#"<button class="sm" data-pc="all">{} {}{}</button>"#, w::PC_ALL, uses, w::PC_ALL2) } else { String::new() });
        }
        (h, rs.len(), bad)
    }).unwrap_or_default();
    // 종류마다 몇 장인지 — 누르면 그것만 (12: 링크 관리)
    let chips: String = [("no", w::PC_NONE), ("low", w::PC_BLUR), ("no bad", w::PC_BROKEN)].iter().zip(cnt).filter(|(k, n)| *n > 0 || kind == k.0).map(|((k, t), n)| format!(r#"<button class="sm{}" data-pcf="{}" aria-pressed="{}">{} {}</button>"#, if kind == *k { " on" } else { "" }, k, kind == *k, t, n)).collect();
    d.set_inner_html(&format!(r#"<div class="bwin"><div class="bh"><b>{}</b><span class="mut">{}장 · 살필 것 {}장</span>{}<span class="sp"></span><button class="sm{}" id="pcLow">{}</button><button class="sm" id="pcMany" title="{}">{}</button><button class="bclose">닫기</button></div><div class="pcl">{}</div></div>"#,
        w::PC_TITLE, n, bad, chips, if only { " on" } else { "" }, w::PC_ONLY, w::PC_MANY_TIP, w::PC_MANY, if h.is_empty() { format!(r#"<div class="mut">{}</div>"#, w::PC_OK) } else { h }));
    if let Some(l) = d.query_selector(".pcl").ok().flatten() { l.set_scroll_top(top); }
}
pub fn open() { draw(); cls(&dlg(), "on", true); }
pub fn wire() {
    if super::vq::print_win() { return; }
    if let Some(t) = q("#tray") {
        let b = create("button", "sm pcopen"); b.set_text_content(Some(w::PC_TITLE)); b.set_attribute("title", w::PC_TIP).ok();
        if let Some(p) = t.parent_node() { p.insert_before(&b, Some(&t)).ok(); }
        listen::<MouseEvent>(&b, "click", None, |_| open());
    }
}
