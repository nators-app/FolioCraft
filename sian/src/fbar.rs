//! v2.6.21 칸 옆 작은 도구줄 — 고른 것의 종류에 맞는 짧은 단추만. 끌어서 옮기면 그 자리를 기억
use super::*;
use super::wdock as w;
const KEY: &str = "pas-fbar";
thread_local! { static MV: RefCell<Option<(f64, f64)>> = const { RefCell::new(None) }; }

fn b(attr: &str, tip: &str, ic: &str, on: bool) -> String { format!(r#"<button type="button" {} class="{}" title="{}" aria-label="{}">{}</button>"#, attr, if on { "on" } else { "" }, tip, tip.split(" — ").next().unwrap_or(tip), if ic.chars().any(|c| !c.is_ascii()) { format!("<b>{}</b>", ic) } else { look::svg(ic) }) }
fn val(a: &App, id: &str, tip: &str) -> String {
    let u = vals::by_id(id).map(|d| d.unit).unwrap_or("");
    match vals::common(a, id) { Some(v) => format!(r#"<span class="ftv" data-dkd="{}" title="{}"><b>{}</b>{}</span>"#, id, tip, v, u), None => format!(r#"<span class="ftv" data-dkd="{}" title="{}">{}</span>"#, id, tip, w::V_MIX) }
}
/// 도구줄 안쪽 (고른 칸이 바뀌거나 값이 바뀌면 다시)
pub fn html(a: &App) -> String {
    let ks = multi::targets(a);
    let st = ks.last().map(|k| style::effective(a, k)).unwrap_or(Value::Null);
    let g = num::group(a);
    let hex = |k: &str| st[k].as_str().map(pal::hex_now).filter(|v| !v.is_empty());
    let bg = hex("bg").filter(|_| st["nobg"] != true);
    let chip = format!(r#"<button type="button" data-dkpop="bg" title="{}" aria-label="{}"><i class="ftc{}" style="--c:{}"></i></button>"#, cwords::T_FILL, cwords::T_FILL, if bg.is_none() { " no" } else { "" }, bg.unwrap_or("transparent".into()));
    let fg = format!(r#"<button type="button" data-dkpop="fg" title="{}" aria-label="{}"><i class="ftc t" style="--c:{}">가</i></button>"#, cwords::T_TEXT, cwords::T_TEXT, hex("fg").unwrap_or("var(--t1)".into()));
    let s = r#"<i class="fs"></i>"#;
    let size = || b(r#"data-act="fs-""#, "글자 작게", "textdown", false) + &val(a, "fs", w::F_FS) + &b(r#"data-act="fs+""#, "글자 크게", "textup", false);
    let ta = st["ta"].as_str().unwrap_or("왼쪽");
    let al = |op: &str, tip: &str, ic: &str| b(&format!(r#"data-dkal="{}""#, op), tip, ic, false);
    let fit = st["fit"].as_str().unwrap_or("");
    let mid = match g {
        "여러 칸" => al("l", "왼쪽 끝 맞추기", "alignl") + &al("c", "가로 가운데 맞추기", "alignc") + &al("r", "오른쪽 끝 맞추기", "alignr") + s + &al("t", "위 끝 맞추기", "위") + &al("m", "세로 가운데 맞추기", "중") + &al("b", "아래 끝 맞추기", "밑") + s + &al("sw", "같은 너비", "너비") + &al("sh", "같은 높이", "높이") + s + &chip + &b(r#"data-act="group""#, words::GP_DO, "group", false),
        "그림" => b(r#"data-dkpic="swap""#, w::F_PIC, "image", false) + &b(r#"data-dkpic="crop""#, w::F_CROP, "frame", false) + s + &b(r#"data-dkim="채우기""#, w::F_FILL, "채움", fit == "채우기") + &b(r#"data-dkim="다 보이기""#, w::F_FIT, "전체", fit == "다 보이기") + s + &val(a, "vz", w::F_ZOOM) + &b(r#"data-act="rotr""#, "그림 돌리기", "rotr", false),
        "표" => b(r#"data-dktb="edit""#, w::F_TBL, "표", false) + s + &size() + s + &chip + &fg,
        "글" => size() + &b(r#"data-dkfw="1""#, w::F_B, "굵", st["fw"] == true) + s + &chip + &fg + s + &[("왼쪽", "alignl"), ("가운데", "alignc"), ("오른쪽", "alignr")].iter().map(|(v, ic)| b(&format!(r#"data-dkta="{}""#, v), &format!("{} 정렬", v), ic, ta == *v)).collect::<String>(),
        _ => chip.clone() + &b(r#"data-act="front""#, "맨 앞으로", "tofront", false) + &b(r#"data-act="back""#, "맨 뒤로", "toback", false),
    };
    let mid = if ks.len() == 1 && a.s.dat.get(&ks[0]).map(v2614::is_shape).unwrap_or(a.img_of(&ks[0]).is_some()) { b("data-ved", "도형 편집 창으로 열기", "편집 창", false) + s + &mid } else { mid };
    format!(r#"<i class="ftgr" title="{}"></i>{}{}{}{}{}"#, w::F_GRIP, mid, s, b(r#"data-act="copy""#, "복사 (Ctrl+C)", "copy", false), b(r#"data-act="del""#, "지우기 (Delete)", "trash", false), b(r#"data-act="prop""#, w::F_MORE, "sliders", false))
}
/// 옮겨 둔 자리 (없으면 칸 옆)
pub fn place() -> Option<(f64, f64)> { let v = view::get(KEY, ""); let (x, y) = v.split_once(',')?; Some((x.parse().ok()?, y.parse().ok()?)) }
fn click(e: &MouseEvent) {
    let t = e.target();
    let Some(x) = closest(&t, "#ftb button") else { return };
    let at = |n: &str| x.get_attribute(n);
    let sty = |key: &'static str, v: Value| { with(|a| { kan::prop_change(a, |a, k| edfix::set_look(a, k, key, v.clone())); kan::draw_prop(a); }); };
    if let Some(k) = at("data-dkpop") { tools::pop(&x, &k); }
    else if at("data-dkfw").is_some() { let on = has(&x, "on"); sty("fw", if on { Value::Null } else { json!(true) }); }
    else if let Some(v) = at("data-dkta") { sty("ta", if v == "왼쪽" { Value::Null } else { json!(v) }); }
    else if let Some(op) = at("data-dkal") { with(|a| multi::arrange(a, &op)); }
    else if at("data-dktb").is_some() { if let Some(k) = with(|a| a.sel.clone()).flatten() { tbl::start_edit(&k); } }
    else if let Some(v) = at("data-dkim") { let on = has(&x, "on"); with(|a| hub::fit_to(a, if on { Value::Null } else { json!(v) })); }
    else if let Some(v) = at("data-dkpic") {
        if v == "crop" { with(|a| { let k = a.sel.clone(); a.set_mode(Mode::Img); if let Some(k) = k { a.select(&k); } }); }
        else if let Some(k) = with(|a| a.sel.clone()).flatten() { pics::pick(vec![k]); }
    }
    else { return }
    with(|a| edit::update_ftb(a));
}
pub fn wire() {
    let Some(f) = q("#ftb") else { return };
    listen::<MouseEvent>(&f, "click", None, |e| click(&e));
    listen::<MouseEvent>(&f, "dblclick", None, |e| if closest(&e.target(), ".ftgr").is_some() { view::put(KEY, ""); with(|a| edit::update_ftb(a)); });
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || closest(&e.target(), "#ftb .ftgr").is_none() { return; }
        let Some(r) = q("#ftb").map(|f| f.get_bounding_client_rect()) else { return };
        e.prevent_default(); e.stop_propagation();
        MV.with(|m| *m.borrow_mut() = Some((e.client_x() as f64 - r.left(), e.client_y() as f64 - r.top())));
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        let Some((dx, dy)) = MV.with(|m| *m.borrow()) else { return };
        e.stop_propagation();
        view::put(KEY, &format!("{},{}", (e.client_x() as f64 - dx).round(), (e.client_y() as f64 - dy).round()));
        with(|a| edit::update_ftb(a));
    });
    hub::cap::<PointerEvent>("pointerup", |_| MV.with(|m| *m.borrow_mut() = None));
}
