//! 오른쪽 창의 왼쪽 가장자리에 붙는 세로 탭 줄 (작가 12-25): 맨 위 삼각형 = 여닫기, 그 아래 = 탭 (목록은 words.rs의 RTABS 표)
//! 탭이 여는 창은 모두 같은 자리에 한 번에 하나. 창은 페이지를 밀지 않고 덮음. 여닫음(F4와 같은 값)과 고른 탭은 이 PC에 기억
use super::*;
use words::RTABS;

const KEY: &str = "pas-side-tab";

/// 고른 탭 (닫혀 있어도 마지막 탭)
fn now() -> &'static str { let v = view::get(KEY, ""); RTABS.iter().map(|t| t.0).find(|k| *k == v).unwrap_or(RTABS[0].0) }
/// 창이 보이는지. 「도구」 창은 그림 · 칸 방식에서만 있음
fn is_open(k: &str) -> bool { !acts::on_body("sidehide") && (k != "side" || acts::on_body("m-img") || acts::on_body("m-blk")) }
/// 그 탭의 창이 지금 보이는지 (도구 창을 떼어 놓았으면 다른 탭이어도 보임)
pub fn shown(k: &str) -> bool { is_open(k) && (now() == k || k == "side" && dock::is_float()) }
/// 탭 고르기: 닫혀 있으면 열고, 이미 보이면 그대로
pub fn pick(k: &str) {
    view::put(KEY, k);
    if k == "side" { with(|a| if a.mode == Mode::View { a.set_mode(Mode::Blk); }); }
    look::side_set(false);
}
/// 삼각형: 여닫기만 (열면 마지막 탭)
fn fold() { if is_open(now()) { look::side_set(true); } else { pick(now()); } }

/// 탭 줄과 창들을 지금 상태대로 (방식 · 여닫음 · 떼어 놓기가 바뀔 때마다)
pub fn paint() {
    let Some(bar) = q(".rtb") else { return };
    let (k, fl) = (now(), dock::is_float());
    let open = is_open(k);
    let out = detach::on("side");
    let dock = open && !out && !(k == "side" && fl);
    cls(&bar, "open", open); cls(&bar, "dock", dock);
    if let Some(e) = q("#dkEdge") { cls(&e, "on", dock); }
    if let Some(s) = q("#side") { cls(&s, "rtoff", k != "side" && !fl); }
    for t in RTABS {
        let on = t.0 == k;
        if let Some(b) = q(&format!("#{}", t.3)) { cls(&b, "on", on); b.set_attribute("aria-selected", if on { "true" } else { "false" }).ok(); }
        if t.0 != "side" { if let Some(p) = q(t.2) { cls(&p, "rtp", true); cls(&p, "on", on && open); } }
    }
    if let Some(b) = q("#sideTog") {
        let n = if open { words::RT_SHUT } else { words::RT_OPEN };
        b.set_attribute("aria-expanded", if open { "true" } else { "false" }).ok(); b.set_attribute("aria-label", n).ok(); b.set_attribute("data-tip", &format!("{} (F4)", n)).ok();
    }
    if open && k == "pages" { pedit::refresh(); }
    oscroll::moved();
}
pub fn build() {
    if vq::print_win() || q(".rtb").is_some() { return; }
    let Some(body) = doc().body() else { return };
    let bar = create("div", "rtb"); bar.set_attribute("role", "group").ok(); bar.set_attribute("aria-label", words::RT_BAR).ok();
    let tabs: String = RTABS.iter().filter(|t| q(t.2).is_some()).map(|t| format!(r#"<button type="button" role="tab" id="{}" data-rk="{}" aria-controls="{}" data-tip="{}">{}</button>"#, t.3, t.0, &t.2[1..], t.4, t.1)).collect();
    bar.set_inner_html(&format!(r#"<button type="button" id="sideTog" class="rtf"><svg viewBox="0 0 11 12" aria-hidden="true"><path d="M1 1l9 5-9 5z"/></svg></button><div class="rtl" role="tablist" aria-orientation="vertical" aria-label="{}">{}</div>"#, words::RT_BAR, tabs));
    body.append_child(&bar).ok();
    listen::<MouseEvent>(&bar, "click", None, |e| {
        let Some(b) = closest(&e.target(), "button") else { return };
        look::hide_tip();
        if b.id() == "sideTog" { fold(); } else { pick(&data(&b, "rk")); }
    });
}
