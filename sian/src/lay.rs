//! v2.6.14 이 페이지의 칸 목록(위에 있는 칸부터) · 그림 자리 숫자로 · 처음 그림으로
use super::*;
use super::words as w;

thread_local! { static OPEN: RefCell<bool> = const { RefCell::new(false) }; }

/// 용지 밖 칸의 「밖」 표시 (칸 목록 · 레이어 창)
pub fn out_mark(a: &App, k: &str) -> String { if handles::outside(a, k) { format!(r#"<em class="lyout" title="{}">{}</em>"#, w::LAY_OUT_TIP, w::LAY_OUT) } else { String::new() } }
/// 겹친 칸이 많은 페이지에서 화면으로 누르기 어려운 칸도 이름으로 고름
pub fn html(a: &App) -> String {
    let p = a.sel.as_ref().map(|k| a.page_of(k)).filter(|p| *p != usize::MAX).unwrap_or(a.cur);
    let open = OPEN.with(|o| *o.borrow());
    let mut h = format!(r#"<details class="kdat laylist"{}><summary>{}</summary>"#, if open { " open" } else { "" }, w::LAY_TITLE);
    if open {
        let mut ks: Vec<(i64, usize, String)> = qa(&format!(".sheet[data-p=\"{}\"] .blk[data-k]", p)).iter().enumerate().map(|(i, e)| { let k = data(e, "k"); (a.z_of(&k), i, k) }).filter(|x| a.live(&x.2)).collect();
        ks.sort_by(|x, y| (y.0, y.1).cmp(&(x.0, x.1)));
        for (_, _, k) in ks {
            let r = v269::rect(a, &k);
            let kind = a.kind_of(&k);
            let ic = if a.img_of(&k).is_some() || is_pick(&kind) { "image" } else if a.s.dat.get(&k).map(|d| !d.is_null()).unwrap_or(false) { "pen" } else { "type" };
            let own = a.s.lab.get(&k).cloned().unwrap_or_else(|| if is_orig(&k) { sv(&a.ob(&k)["label"]) } else { a.s.add.get(&k).map(|x| x.label.clone()).unwrap_or_default() });
            let t = if own.trim().is_empty() { blk(&k).and_then(|b| b.text_content()).unwrap_or_default().trim().chars().take(22).collect() } else { own };
            h += &format!(r#"<button type="button" class="lyr{}" data-ly="{}">{}<span>{}</span>{}<small>{:.0}×{:.0}</small></button>"#, if a.sel.as_deref() == Some(k.as_str()) { " on" } else { "" }, esc(&k), look::svg(ic), esc(if t.is_empty() { w::LAY_NONAME } else { &t }), out_mark(a, &k), r[2], r[3]);
        }
    }
    h + "</details>"
}
/// 그림 자리: 확대 % · 가로 % · 세로 % (0 = 왼쪽/위 끝, 100 = 오른쪽/아래 끝) + 처음 그림으로
pub fn view_html(a: &App, k: &str) -> String {
    let mut h = String::new();
    if let Some(src) = a.img_of(k) {
        let v = a.get_view(k, &src);
        let (bw, bh, ar, w0) = a.base(k, &src);
        let (iw, ih) = (w0 * v.z, w0 * v.z / ar);
        let pc = |b: f64, i: f64, o: f64| if (b - i).abs() < 0.05 { None } else { Some((b / 2.0 - o * i) / (b - i) * 100.0) };
        let f = |lab: &str, id: &str, x: Option<f64>| format!(r#"<label class="pf2">{}<input type="number" step="1" data-vw="{}" value="{}"{}><i>%</i></label>"#, lab, id, x.map(|v| format!("{:.0}", v.round() + 0.0)).unwrap_or_default(), if x.is_none() { r#" disabled placeholder="꽉 참""# } else { "" });
        h += &turn::btns(v.r);
        h += &fit2::btns();
        h += &format!(r#"<div class="pg2 vw3" title="{}">{}{}{}</div>"#, w::VW_TIP, f(w::VW_Z, "z", Some(v.z * 100.0)), f(w::VW_X, "x", pc(bw, iw, v.ox)), f(w::VW_Y, "y", pc(bh, ih, v.oy)));
    }
    if a.s.img.get(k) != a.orig_img.get(k) && a.orig_img.get(k).map(|x| x.is_some()).unwrap_or(false) { h += &format!(r#"<div class="pg2"><button class="sdbtn" data-vwo title="{}">{}{}</button></div>"#, w::VW_ORIG_TIP, look::svg("undo"), w::VW_ORIG); }
    h
}
pub fn set_view(a: &mut App, k: &str, what: &str, n: f64) {
    let Some(src) = a.img_of(k) else { return };
    let mut v = a.get_view(k, &src);
    let (bw, bh, ar, w0) = a.base(k, &src);
    let at = |b: f64, i: f64, o: f64| { if (b - i).abs() < 0.05 { 0.5 } else { (b / 2.0 - o * i) / (b - i) } };
    let (mut px, mut py) = (at(bw, w0 * v.z, v.ox), at(bh, w0 * v.z / ar, v.oy));
    match what { "z" => v.z = (n / 100.0).clamp(0.1, 20.0), "x" => px = n / 100.0, _ => py = n / 100.0 }
    let (iw, ih) = (w0 * v.z, w0 * v.z / ar);
    v.ox = (bw / 2.0 - (bw - iw) * px) / iw; v.oy = (bh / 2.0 - (bh - ih) * py) / ih; v.src = src;
    a.s.view.insert(k.into(), v);
}
pub fn wire() {
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".laylist > summary").is_some() { e.prevent_default(); OPEN.with(|o| { let x = !*o.borrow(); *o.borrow_mut() = x; }); with(|a| kan::draw_prop(a)); if let Some(l) = q(".laylist") { l.scroll_into_view(); } return; }
        if let Some(b) = closest(&t, "[data-ly]") { let k = data(&b, "ly"); if let Some(el) = blk(&k) { pics::go_to(&el); } with(|a| a.select(&k)); return; }
        if let Some(b) = closest(&t, "[data-turn]") { turn::turn(data(&b, "turn").parse().unwrap_or(1)); return; }
        if closest(&t, "[data-vwo]").is_some() { with(|a| { let Some(k) = a.sel.clone() else { return }; a.snap(); let o = a.orig_img.get(&k).cloned().flatten(); a.s.img.insert(k.clone(), o); a.s.view.remove(&k); a.render_all(); a.save(); a.select(&k); }); toast(w::VW_ORIG_DONE); }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let (Some(id), Ok(n)) = (t.get_attribute("data-vw"), t.value().parse::<f64>()) else { return };
        with(|a| { let Some(k) = a.sel.clone() else { return }; if hub::barred(a, &k, false) { kan::draw_prop(a); return; } a.snap(); set_view(a, &k, &id, n); a.place(&k); a.save(); kan::draw_prop(a); });
    });
}
