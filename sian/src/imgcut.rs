//! 「그림에서 칸 나누기」 창 (v2.6.24) — 레이아웃 그림(JPG · PNG)을 넣으면 칸을 어림해 그림 위에 겹쳐 보이고,
//! 사람이 나누기 · 합치기 · 끌기로 고쳐 칸 프리셋에 저장하거나 지금 페이지에 놓음.
//! 계산은 pas_core::imgrid (AI 없이, 이 화면 안에서). 여는 곳: 견본 목록 위 단추 · window.__sianCut()
//! 창 안 자리는 모두 고정 크기 — 고르거나 글이 바뀌어도 좌우로 밀리지 않음.
use super::*;
use pas_core::imgfill::{self, Item};
use pas_core::imgrid;

pub const DOOR: &str = r#"<button type="button" class="sdbtn" id="cutOpen" style="width:100%;margin:0 0 6px" title="레이아웃이 담긴 JPG · PNG 그림을 넣으면 칸을 찾아 줍니다">레이아웃 그림에서 칸 나누기</button>"#;
const STYLE: &str = "<style>#cutDlg .bwin{width:min(1240px,calc(96vw/var(--uiz,1)));height:calc(90vh/var(--uiz,1));max-height:calc(90vh/var(--uiz,1));box-sizing:border-box;display:flex;flex-direction:column;overflow:hidden}\
#cutDlg .ct{flex:1;min-height:0;display:flex;gap:12px}#cutDlg .cs{flex:1;min-width:0;position:relative;background:var(--bg0,#E9EDED);border-radius:8px;overflow:hidden}\
#cutDlg .cp{position:absolute;touch-action:none;user-select:none;background:#fff}#cutDlg .cp img{position:absolute;inset:0;width:100%;height:100%;pointer-events:none;opacity:.72}\
#cutDlg .cc{position:absolute;box-sizing:border-box;border:2px solid #1D7A8C;background:rgba(29,122,140,.12);cursor:move;pointer-events:none}\
#cutDlg .cc[data-n='글'],#cutDlg .cc[data-n='제목']{border-color:#8A5A12;background:rgba(214,158,60,.16)}#cutDlg .cc[data-n='표']{border-color:#5B4AA0;background:rgba(110,90,190,.14)}\
#cutDlg .cc.un{border-style:dashed}#cutDlg .cc.on{box-shadow:0 0 0 2px #fff,0 0 0 5px #E0662B;z-index:2}\
#cutDlg .cc b{position:absolute;left:3px;top:3px;background:#1E2C30;color:#fff;font:600 11px/1.5 sans-serif;padding:0 6px;border-radius:9px;white-space:nowrap}\
#cutDlg .cn{position:absolute;inset:0;display:flex;flex-direction:column;gap:10px;align-items:center;justify-content:center;text-align:center;color:var(--t2);padding:20px}\
#cutDlg .cr{width:262px;flex:none;box-sizing:border-box;overflow-y:scroll;padding-right:6px}#cutDlg .cr h4{margin:12px 0 5px;font-size:12.5px}#cutDlg .cr h4:first-child{margin-top:0}\
#cutDlg .cb{display:grid;grid-template-columns:1fr 1fr;gap:5px}#cutDlg .cb button{padding:5px 4px}#cutDlg .cb .w{grid-column:1/3}#cutDlg button:disabled{opacity:1;color:var(--t3);cursor:default}#cutDlg button.pri:disabled{opacity:.6;color:#fff}\
#cutDlg .cy{min-height:50px;margin:8px 0 0;padding:6px 9px;background:var(--sf2,#F3F6F6);color:var(--t1,#22343A);border-radius:6px;overflow:hidden;flex:none;box-sizing:border-box}\
#cutDlg .cr input[type=text],#cutDlg .cr select{width:100%;box-sizing:border-box;font:inherit;padding:5px 6px;border:1px solid var(--rule);border-radius:5px;margin-bottom:5px}#cutDlg .ck{display:flex;gap:6px;align-items:flex-start;margin:4px 0}\
#cutDlg .cl{line-height:1.55}</style>";
const TITLE: &str = "레이아웃 그림에서 칸 나누기";
const HELLO: &str = "JPG나 PNG 그림을 넣어 주세요. 그림은 이 PC 밖으로 나가지 않습니다.";

struct Pic { url: String, w: usize, h: usize, rgb: Vec<u8> }
#[derive(Clone, Copy, PartialEq)]
enum Do { Move, Side(bool, bool, bool, bool), New }
struct Drag { what: Do, at: (f64, f64), from: Vec<([i64; 4], usize)>, moved: bool, before: Vec<Item> }
#[derive(Default)]
struct St { pic: Option<Pic>, v: Vec<Item>, sel: Vec<usize>, back: Vec<Vec<Item>>, area: [f64; 4], grid: (i64, i64), gut: (f64, f64), say: String, name: String, topic: String, same: bool, busy: bool, drag: Option<Drag> }
thread_local! { static ST: RefCell<St> = RefCell::new(St::default()); }
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R { ST.with(|s| f(&mut s.borrow_mut())) }

/// 판 높이 mm
fn high(a: &App) -> f64 { a.pan_eff()["h"].as_f64().filter(|h| *h > 10.0).unwrap_or(297.0) }

impl St {
    fn keep(&mut self) { self.back.push(self.v.clone()); if self.back.len() > 100 { self.back.remove(0); } }
    /// 칸 자리 → 그림에서의 자리(0~1)
    fn rect(&self, g: &[i64; 4]) -> [f64; 4] {
        let (w, h) = (self.area[2] - self.area[0], self.area[3] - self.area[1]);
        let (sx, sy) = ((w + self.gut.0) / self.grid.0 as f64, (h + self.gut.1) / self.grid.1 as f64);
        [self.area[0] + g[0] as f64 * sx, self.area[1] + g[2] as f64 * sy, g[1] as f64 * sx - self.gut.0, g[3] as f64 * sy - self.gut.1]
    }
    /// 그림에서의 자리 → 격자(소수)
    fn cell(&self, p: (f64, f64)) -> (f64, f64) {
        let (w, h) = (self.area[2] - self.area[0] + self.gut.0, self.area[3] - self.area[1] + self.gut.1);
        ((p.0 - self.area[0] + self.gut.0 / 2.0) / w * self.grid.0 as f64, (p.1 - self.area[1] + self.gut.1 / 2.0) / h * self.grid.1 as f64)
    }
    fn find(&mut self) {
        let Some(p) = &self.pic else { return };
        let a = if self.same { with(|a| { let g = &a.g; let h = high(a); [g.ml / g.w, g.mt / h, (g.x(g.cols - 1) + g.cw) / g.w, (g.y(g.rows - 1) + g.rh) / h] }) } else { None };
        match imgrid::analyze(p.w, p.h, &p.rgb, self.grid.0, self.grid.1, a) {
            Ok(f) => {
                if !self.v.is_empty() { self.keep(); }
                self.area = f.area;
                self.v = imgfill::items(&imgfill::cells(&f));
                self.sel.clear();
                let n = self.v.iter().filter(|x| x.sure < 0.65).count();
                self.say = if self.v.is_empty() { "칸을 찾지 못했습니다. 그림 위를 끌어 칸을 직접 그려 주세요.".into() } else { format!("칸 {}개를 찾았습니다.{} 맞지 않는 칸은 눌러서 고쳐 주세요.", self.v.len(), if n > 0 { format!(" 점선 칸 {}개는 종류나 자리가 확실하지 않습니다.", n) } else { String::new() }) };
            }
            Err(e) => self.say = e,
        }
    }
}

fn cells_html(s: &St) -> String {
    let mut order: Vec<usize> = (0..s.v.len()).collect();
    order.sort_by_key(|i| s.v.get(*i).map(|x| (x.g[2], x.g[0])).unwrap_or((0, 0)));
    let mut h = String::new();
    for (n, i) in order.iter().enumerate() {
        let Some(x) = s.v.get(*i) else { continue };
        let r = s.rect(&x.g);
        h += &format!(r#"<div class="cc{}{}" data-i="{}" data-n="{}" style="left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%"><b>{} {}</b></div>"#, if s.sel.contains(i) { " on" } else { "" }, if x.sure < 0.65 { " un" } else { "" }, i, esc(&x.kind), r[0] * 100.0, r[1] * 100.0, r[2] * 100.0, r[3] * 100.0, n + 1, esc(&x.kind));
    }
    h
}
fn put_cells() { if let Some(e) = q("#cutCells") { e.set_inner_html(&st(|s| cells_html(s))); } }
/// 그림을 자리에 꽉 차게 (비율 그대로)
fn fit() {
    let (Some(b), Some(p)) = (q("#cutDlg .cs"), q("#cutDlg .cp")) else { return };
    let Some((w, h)) = st(|s| s.pic.as_ref().map(|p| (p.w as f64, p.h as f64))) else { return };
    let (bw, bh) = (b.client_width() as f64 - 16.0, b.client_height() as f64 - 16.0);
    let k = (bw / w).min(bh / h).max(0.01);
    css(&p, "width", &format!("{:.1}px", w * k)); css(&p, "height", &format!("{:.1}px", h * k));
    css(&p, "left", &format!("{:.1}px", (bw - w * k) / 2.0 + 8.0)); css(&p, "top", &format!("{:.1}px", (bh - h * k) / 2.0 + 8.0));
}
fn who() -> String { let ai = aiset::who("시안"); if ai.is_null() { "빈 페이지를 연 다음 누르세요.".into() } else { format!("「시안 잡기」에 고른 {}이(가) 채웁니다. 빈 페이지를 연 다음 누르세요.", aiset::model_name(&ai)) } }
fn draw() {
    let Some(d) = q("#cutDlg") else { return };
    let top = d.query_selector(".cr").ok().flatten().map(|w| w.scroll_top()).unwrap_or(0);
    let here = page().map(|p| format!("지금 페이지({}페이지)에 놓기", p + 1)).unwrap_or("지금 페이지에 놓기 (페이지를 먼저 여세요)".into());
    let who = who();
    let h = st(|s| {
        let has = s.pic.is_some();
        let off = |on: bool| if on && !s.busy { "" } else { " disabled" };
        let one = s.sel.len() == 1;
        let kind = s.sel.first().and_then(|i| s.v.get(*i)).map(|x| x.kind.clone()).unwrap_or_default();
        let stage = match &s.pic {
            Some(p) => format!(r#"<div class="cp"><img src="{}" alt="넣은 레이아웃 그림"><div id="cutCells">{}</div></div>"#, esc(&p.url), cells_html(s)),
            None => r#"<div class="cn"><b>레이아웃이 담긴 그림을 여기에 끌어 놓으세요</b><span>또는</span><label class="sm pri" for="cutFile" style="padding:6px 14px">그림 고르기</label></div>"#.into(),
        };
        let kinds: String = imgrid::KINDS[..5].iter().map(|k| format!(r#"<option{}>{}</option>"#, if *k == kind { " selected" } else { "" }, k)).collect();
        let b = |x: &str, t: &str, on: bool, c: &str, tip: &str| format!(r#"<button type="button" class="sm {}" data-x="{}" title="{}"{}>{}</button>"#, c, x, tip, off(on), t);
        format!(r#"{STYLE}<div class="bwin" role="dialog" aria-label="{TITLE}"><div class="bh"><b>{TITLE}</b><span class="sp"></span><input type="file" id="cutFile" accept="image/jpeg,image/png,image/webp" hidden><button type="button" class="bclose">닫기</button></div>
<div class="ct"><div class="cs">{stage}</div><div class="cr">
<h4>그림</h4><div class="cb">{}{}</div><label class="ck"><input type="checkbox" id="cutSame"{}{}><span>그림의 여백이 우리 페이지와 같음</span></label>
<h4>고른 칸</h4><select id="cutKind" aria-label="칸 종류"{}>{}</select><div class="cb">{}{}{}{}{}</div>
<h4>칸 프리셋에 저장</h4><input type="text" id="cutName" maxlength="60" placeholder="이름" aria-label="저장할 이름" value="{}"><div class="cb">{}</div>
<h4>바로 쓰기</h4><div class="cb">{}</div>
<h4>AI로 채우기</h4><textarea id="cutTopic" rows="3" maxlength="1500" placeholder="넣을 내용 (예: 도서관 리모델링, 북측 열람실 중심)" aria-label="넣을 내용" style="width:100%;box-sizing:border-box;font:inherit;padding:5px 6px;border:1px solid var(--rule);border-radius:5px;resize:none">{}</textarea><div class="cb">{}</div><div class="mut" id="cutWho">{}</div>
<div class="mut cl" style="margin-top:12px">칸을 누르면 고르고, 끌면 옮깁니다. 고른 칸은 가장자리를 끌어 크기를 바꿉니다. 빈 곳을 끌면 새 칸이 생깁니다. Ctrl을 누른 채 누르면 여러 칸을 고릅니다.</div></div></div>
<div class="cy" role="status">{}</div></div>"#,
            b("pick", if has { "다른 그림" } else { "그림 고르기" }, true, "", ""), b("find", "다시 찾기", has, "", "고친 것을 두고 처음부터 다시 찾습니다 (되돌릴 수 있음)"),
            if s.same { " checked" } else { "" }, off(has),
            off(!s.sel.is_empty()), if s.sel.is_empty() { "<option>칸을 고르세요</option>".to_string() } else { kinds },
            b("lr", "좌우로 나누기", one, "", ""), b("tb", "위아래로 나누기", one, "", ""), b("join", "합치기", s.sel.len() > 1, "", ""), b("del", "지우기", !s.sel.is_empty(), "", "고른 칸을 뺍니다 (Delete)"), b("back", "되돌리기", !s.back.is_empty(), "w", "Ctrl+Z"),
            esc(&s.name), b("save", "칸 프리셋에 저장", !s.v.is_empty(), "w pri", ""), b("lay", &here, !s.v.is_empty(), "w", "지금 페이지의 그림과 글은 새 칸으로 옮겨 담습니다"),
            esc(&s.topic), b("fill", "AI로 채워 제안 받기", !s.v.is_empty() && pg::server(), "w", "칸 목록과 문서에 있는 그림 이름만 보냅니다"), esc(&who),
            esc(if s.say.is_empty() { HELLO } else { &s.say }))
    });
    d.set_inner_html(&h);
    if let Some(w) = d.query_selector(".cr").ok().flatten() { w.set_scroll_top(top); }
    fit();
}
fn say(t: &str) { st(|s| s.say = t.into()); if let Some(e) = q("#cutDlg .cy") { e.set_text_content(Some(t)); } }

async fn take(f: web_sys::File) {
    if !matches!(f.type_().as_str(), "image/jpeg" | "image/png" | "image/webp") { say("JPG · PNG · WEBP 그림만 넣을 수 있습니다."); return; }
    st(|s| s.busy = true);
    say("그림에서 칸을 찾는 중입니다…");
    let r = load(&f).await;
    st(|s| {
        s.busy = false;
        match r {
            Ok(p) => {
                if let Some(o) = s.pic.take() { let _ = web_sys::Url::revoke_object_url(&o.url); }
                s.pic = Some(p); s.v.clear(); s.back.clear(); s.sel.clear();
                s.name = f.name().rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(f.name()).chars().take(60).collect();
                s.find();
            }
            Err(_) => s.say = "그림을 열지 못했습니다. 파일이 깨졌는지 확인해 주세요.".into(),
        }
    });
    draw(); focus();
}
async fn load(f: &web_sys::File) -> Result<Pic, JsValue> {
    let url = web_sys::Url::create_object_url_with_blob(f)?;
    let r = async {
        let im = HtmlImageElement::new()?;
        im.set_src(&url);
        out::wait_img(&im).await?;
        let (w, h) = (im.natural_width().max(1) as f64, im.natural_height().max(1) as f64);
        let k = (2400.0 / w.max(h)).min(1.0);
        let (w, h) = ((w * k).round().max(1.0), (h * k).round().max(1.0));
        let (_c, ctx) = out::canvas(w as u32, h as u32)?;
        ctx.set_fill_style_str("#fff"); ctx.fill_rect(0.0, 0.0, w, h);
        ctx.draw_image_with_html_image_element_and_dw_and_dh(&im, 0.0, 0.0, w, h)?;
        let d = ctx.get_image_data(0.0, 0.0, w, h)?.data();
        Ok::<_, JsValue>(Pic { url: url.clone(), w: w as usize, h: h as usize, rgb: d.0.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() })
    }.await;
    if r.is_err() { let _ = web_sys::Url::revoke_object_url(&url); }
    r
}
async fn save() {
    let (c, name) = st(|s| (imgfill::list(&s.v, s.grid.0, s.grid.1), s.name.trim().to_string()));
    if name.is_empty() { say("저장할 이름을 적어 주세요."); if let Some(e) = q("#cutName") { let _ = he(&e).focus(); } return; }
    if !pg::server() { say("칸 프리셋에 저장하는 것은 PAS 프로그램(실행 파일)으로 연 화면에서 됩니다. 「지금 페이지에 놓기」는 여기서도 됩니다."); return; }
    st(|s| { s.busy = true; s.say = "칸 프리셋에 저장하는 중입니다…".into(); }); draw();
    let r = send(&json!({"cells": c, "name": name})).await;
    let t = match r {
        Ok(p) => {
            preset::put(&p);
            with(|a| { a.cat.push(mk_pat(sv(&p["이름"]), preset::slots_of(&p), true, "페이지 레이아웃")); a.draw_pats(true); });
            format!("칸 프리셋 「{}」을(를) 저장했습니다. 견본 목록의 페이지 레이아웃에서 쓸 수 있습니다.", sv(&p["이름"]))
        }
        Err(e) => e,
    };
    st(|s| { s.busy = false; s.say = t; }); draw(); focus();
}
async fn send(v: &Value) -> Result<Value, String> {
    let lost = || "PAS 프로그램이 대답하지 않습니다. 검은 창이 켜져 있는지 보고 다시 눌러 주세요.".to_string();
    let token = Reflect::get(&win(), &"__pasToken".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let (h, o) = (js_sys::Object::new(), js_sys::Object::new());
    let _ = Reflect::set(&h, &"x-pas-token".into(), &token.into());
    for (k, x) in [("method", JsValue::from("POST")), ("headers", h.into()), ("body", v.to_string().into())] { let _ = Reflect::set(&o, &k.into(), &x); }
    let f: Function = Reflect::get(&win(), &"fetch".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = f.call2(&win(), &"/api/layout-save".into(), &o).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let r = JsFuture::from(p).await.map_err(|_| lost())?;
    let text: Function = Reflect::get(&r, &"text".into()).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let p: Promise = text.call0(&r).map_err(|_| lost())?.dyn_into().map_err(|_| lost())?;
    let t = JsFuture::from(p).await.map_err(|_| lost())?.as_string().unwrap_or_default();
    match serde_json::from_str::<Value>(&t) { Ok(v) if v["ok"] == true => Ok(v["preset"].clone()), _ => Err(if t.trim().is_empty() { "칸 프리셋을 저장하지 못했습니다".into() } else { t.chars().take(200).collect() }) }
}
/// 칸을 놓을 페이지 (통합정보처럼 페이지가 안 보이는 자리면 없음)
fn page() -> Option<usize> { with(|a| { a.cur_visible(); a.cur }).filter(|p| sheet_of(*p).map(|s| s.get_bounding_client_rect().width() > 0.0).unwrap_or(false)) }
/// 지금 페이지의 칸을 이대로 (있던 그림 · 글은 새 칸에 옮겨 담는 「쪽 레이아웃」과 같은 길)
fn lay() {
    if page().is_none() { say("놓을 페이지가 보이지 않습니다. 이 창을 닫고 위의 「전체」나 프로젝트 탭에서 페이지를 연 다음 다시 눌러 주세요. 나눈 칸은 그대로 남아 있습니다."); return; }
    let c = st(|s| imgfill::list(&s.v, s.grid.0, s.grid.1));
    let Ok(p) = imgfill::preset(&c, "img", "그림에서 나눈 칸") else { return };
    let slots = preset::slots_of(&p);
    hide();
    with(|a| {
        a.cat.push(mk_pat("그림에서 나눈 칸".into(), slots, true, "페이지 레이아웃"));
        let i = a.cat.len() - 1;
        let (_, rest) = a.apply_layout(i);
        a.cat.pop();
        a.commit();
        let cur = a.cur; a.set_cur(cur);
        toast(&format!("{}페이지에 칸을 놓았습니다{} — 되돌리기 Ctrl+Z", cur + 1, if rest > 0 { format!(" · 남는 칸 {}개 뺌", rest) } else { String::new() }));
    });
}

/// 고른 AI에게 채우게 함. 진행은 「AI와 대화」에 보임
async fn fill() {
    let Some(p) = page() else { say("놓을 페이지가 보이지 않습니다. 이 창을 닫고 페이지를 연 다음 다시 눌러 주세요. 나눈 칸은 그대로 남아 있습니다."); return };
    if with(|a| take::doc_now(a, &[]).page_keys(p).len()).unwrap_or(0) > 0 { say(&format!("{}페이지에는 이미 칸이 있어 새 칸과 겹칩니다. 빈 페이지를 열고 다시 눌러 주세요.", p + 1)); return; }
    aiset::load().await;
    let (c, t) = st(|s| (imgfill::list(&s.v, s.grid.0, s.grid.1), s.topic.clone()));
    hide();
    chat::fill(c, p, t);
}

fn act(x: &str) {
    match x {
        "pick" => { if let Some(f) = q("#cutFile") { he(&f).click(); } return; }
        "save" => { spawn_local(save()); return; }
        "lay" => { lay(); return; }
        "fill" => { spawn_local(fill()); return; }
        _ => {}
    }
    st(|s| {
        if s.busy { return; }
        let old = s.v.clone();
        let r = match x {
            "find" => { s.find(); return; }
            "lr" | "tb" => { let i = s.sel.first().copied().unwrap_or(usize::MAX); imgfill::split(&mut s.v, i, x == "lr").map(|j| vec![j - 1, j]) }
            "join" => { let p = s.sel.clone(); imgfill::merge(&mut s.v, &p).map(|i| vec![i]) }
            "del" if !s.sel.is_empty() => { let p = std::mem::take(&mut s.sel); let mut i = 0; s.v.retain(|_| { i += 1; !p.contains(&(i - 1)) }); Ok(vec![]) }
            "back" => { if let Some(v) = s.back.pop() { s.v = v; s.sel.clear(); s.say = "한 단계 되돌렸습니다.".into(); } return; }
            _ => return,
        };
        match r {
            Ok(sel) => { s.back.push(old); s.sel = sel; s.say = format!("칸 {}개", s.v.len()); }
            Err(e) => s.say = e,
        }
    });
    draw(); focus();
}
fn focus() { if let Some(d) = q("#cutDlg") { let _ = he(&d).focus(); } }
fn hide() { if let Some(d) = q("#cutDlg") { cls(&d, "on", false); } }

// ───────── 끌기 ─────────
fn spot(e: &PointerEvent) -> Option<((f64, f64), (f64, f64))> {
    let r = q("#cutDlg .cp")?.get_bounding_client_rect();
    if r.width() < 1.0 || r.height() < 1.0 { return None; }
    Some((((e.client_x() as f64 - r.left()) / r.width(), (e.client_y() as f64 - r.top()) / r.height()), (8.0 / r.width(), 8.0 / r.height())))
}
/// 고른 칸의 가장자리인지 (왼, 오른, 위, 아래)
fn side(s: &St, p: (f64, f64), t: (f64, f64)) -> Option<(usize, Do)> {
    if s.sel.len() != 1 { return None; }
    let i = *s.sel.first()?;
    let r = s.rect(&s.v.get(i)?.g);
    if p.0 < r[0] - t.0 || p.0 > r[0] + r[2] + t.0 || p.1 < r[1] - t.1 || p.1 > r[1] + r[3] + t.1 { return None; }
    let near = |a: f64, b: f64, t: f64| (a - b).abs() <= t;
    let (l, rr, u, d) = (near(p.0, r[0], t.0), near(p.0, r[0] + r[2], t.0), near(p.1, r[1], t.1), near(p.1, r[1] + r[3], t.1));
    if l || rr || u || d { Some((i, Do::Side(l && !rr, rr, u && !d, d))) } else { None }
}
fn hit(s: &St, p: (f64, f64)) -> Option<usize> {
    s.v.iter().enumerate().filter(|(_, x)| { let r = s.rect(&x.g); p.0 >= r[0] && p.1 >= r[1] && p.0 <= r[0] + r[2] && p.1 <= r[1] + r[3] }).min_by_key(|(_, x)| x.g[1] * x.g[3]).map(|x| x.0)
}
fn down(e: PointerEvent) {
    if e.button() != 0 || closest(&e.target(), ".cp").is_none() { return; }
    let Some((p, t)) = spot(&e) else { return };
    e.prevent_default(); focus();
    let many = e.ctrl_key() || e.meta_key() || e.shift_key();
    st(|s| {
        if s.busy { return; }
        let before = s.v.clone();
        let edge = if many { None } else { side(s, p, t) };
        let (what, at) = if let Some((i, w)) = edge { (w, vec![i]) } else if let Some(i) = hit(s, p) {
            if many { if let Some(j) = s.sel.iter().position(|x| *x == i) { s.sel.remove(j); } else { s.sel.push(i); } return; }
            if !s.sel.contains(&i) { s.sel = vec![i]; }
            (Do::Move, s.sel.clone())
        } else { s.sel.clear(); (Do::New, vec![]) };
        let from = at.iter().filter_map(|i| s.v.get(*i).map(|x| (x.g, *i))).collect();
        s.drag = Some(Drag { what, at: p, from, moved: false, before });
    });
    if let Some(d) = q("#cutDlg") { let _ = d.set_pointer_capture(e.pointer_id()); }
    put_cells();
}
fn slide(e: PointerEvent) {
    let Some((p, t)) = spot(&e) else { return };
    let go = st(|s| {
        let Some(mut d) = s.drag.take() else { return None };
        let (cols, rows) = s.grid;
        let (a, b) = (s.cell(d.at), s.cell(p));
        let (dx, dy) = ((b.0 - a.0).round() as i64, (b.1 - a.1).round() as i64);
        if !d.moved && (p.0 - d.at.0).abs() < t.0 / 2.0 && (p.1 - d.at.1).abs() < t.1 / 2.0 { s.drag = Some(d); return Some(false); }
        match d.what {
            Do::New => {
                let f = |v: f64, n: i64| (v.floor() as i64).clamp(0, n - 1);
                let (x0, x1, y0, y1) = (f(a.0.min(b.0), cols), f(a.0.max(b.0), cols), f(a.1.min(b.1), rows), f(a.1.max(b.1), rows));
                let g = [x0, x1 - x0 + 1, y0, y1 - y0 + 1];
                if d.from.is_empty() { s.v.push(Item { g, kind: "그림".into(), sure: 1.0 }); let i = s.v.len() - 1; d.from.push((g, i)); s.sel = vec![i]; }
                else if let Some(x) = d.from.first().and_then(|f| s.v.get_mut(f.1)) { x.g = g; }
            }
            Do::Move => {
                // 여러 칸을 함께 옮겨도 서로 어긋나지 않게 같은 만큼
                let lo = |k: usize| d.from.iter().map(|f| f.0[k]).min().unwrap_or(0);
                let hi = |k: usize, n: i64| d.from.iter().map(|f| n - f.0[k] - f.0[k + 1]).min().unwrap_or(0);
                let (dx, dy) = (dx.clamp(-lo(0), hi(0, cols).max(-lo(0))), dy.clamp(-lo(2), hi(2, rows).max(-lo(2))));
                for (g, i) in &d.from { if let Some(x) = s.v.get_mut(*i) { x.g = [g[0] + dx, g[1], g[2] + dy, g[3]]; } }
            }
            Do::Side(l, r, u, w) => for (g, i) in &d.from { if let Some(x) = s.v.get_mut(*i) {
                let mut n = *g;
                if l { let q = dx.clamp(-g[0], g[1] - 1); n[0] += q; n[1] -= q; }
                if r { n[1] = (g[1] + dx).clamp(1, cols - g[0]); }
                if u { let q = dy.clamp(-g[2], g[3] - 1); n[2] += q; n[3] -= q; }
                if w { n[3] = (g[3] + dy).clamp(1, rows - g[2]); }
                x.g = n;
            } },
        }
        d.moved = true;
        s.drag = Some(d);
        Some(true)
    });
    match go {
        Some(true) => put_cells(),
        None => if let Some(c) = q("#cutDlg .cp") { // 가장자리에서는 크기 바꾸는 모양
            let m = st(|s| match side(s, p, t) { Some((_, Do::Side(l, r, u, d))) => if (l && u) || (r && d) { "nwse-resize" } else if (l && d) || (r && u) { "nesw-resize" } else if l || r { "ew-resize" } else { "ns-resize" }, _ => if hit(s, p).is_some() { "move" } else { "crosshair" } });
            css(&c, "cursor", m);
        },
        _ => {}
    }
}
fn up(cancel: bool) {
    let done = st(|s| { let d = s.drag.take()?; if cancel { s.v = d.before; s.sel.clear(); } else if d.moved && d.before != s.v { for (_, i) in &d.from { if let Some(x) = s.v.get_mut(*i) { x.sure = 1.0; } } s.back.push(d.before); } Some(()) });
    if done.is_some() { draw(); }
}

fn key(e: KeyboardEvent) {
    if q("#cutDlg.on").is_none() { return; }
    e.stop_propagation(); // 뒤 화면의 칸이 함께 움직이거나 지워지지 않게
    let typing = closest(&e.target(), "input[type=text],select,textarea").is_some();
    match e.key().as_str() {
        "Escape" => { e.prevent_default(); if st(|s| s.drag.is_some()) { up(true); } else { hide(); } }
        "Delete" | "Backspace" if !typing => { e.prevent_default(); act("del"); }
        "z" | "Z" | "ㅋ" if (e.ctrl_key() || e.meta_key()) && !typing => { e.prevent_default(); act("back"); }
        "s" | "S" | "ㄴ" | "p" | "P" | "ㅔ" if e.ctrl_key() || e.meta_key() => e.prevent_default(),
        _ => {}
    }
}
fn click(e: MouseEvent) {
    let t = e.target();
    if closest(&t, ".bclose").is_some() { hide(); return; }
    if let Some(b) = closest(&t, "[data-x]") { act(&data(&b, "x")); }
}
fn change(e: web_sys::Event) {
    let Some(t) = closest(&e.target(), "input,select") else { return };
    match t.id().as_str() {
        "cutFile" => { let Ok(i) = t.dyn_into::<HtmlInputElement>() else { return }; let f = file_list(i.files()).into_iter().next(); i.set_value(""); if let Some(f) = f { spawn_local(take(f)); } }
        "cutKind" => { let Some(k) = Reflect::get(&t, &"value".into()).ok().and_then(|v| v.as_string()) else { return }; st(|s| if imgrid::KINDS.contains(&k.as_str()) { s.keep(); for i in s.sel.clone() { if let Some(x) = s.v.get_mut(i) { x.kind = k.clone(); x.sure = 1.0; } } }); draw(); focus(); }
        "cutSame" => { let on = t.dyn_into::<HtmlInputElement>().map(|i| i.checked()).unwrap_or(false); st(|s| { s.same = on; s.find(); }); draw(); focus(); }
        _ => {}
    }
}

pub fn open() {
    let d = q("#cutDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("cutDlg");
        let _ = d.set_attribute("tabindex", "-1"); css(&d, "outline", "none");
        if let Some(b) = doc().body() { let _ = b.append_child(&d); }
        listen::<MouseEvent>(&d, "click", None, click);
        listen::<web_sys::Event>(&d, "change", None, change);
        listen::<web_sys::Event>(&d, "input", None, |e| if let Some(i) = closest(&e.target(), "#cutName") { let v = Reflect::get(&i, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default(); st(|s| s.name = v); });
        listen::<web_sys::Event>(&d, "input", None, |e| if let Some(i) = closest(&e.target(), "#cutTopic") { let v = Reflect::get(&i, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default(); st(|s| s.topic = v); });
        listen::<PointerEvent>(&d, "pointerdown", None, down);
        listen::<PointerEvent>(&d, "pointermove", None, slide);
        listen::<PointerEvent>(&d, "pointerup", None, |_| up(false));
        listen::<PointerEvent>(&d, "pointercancel", None, |_| up(true));
        listen::<KeyboardEvent>(&d, "keydown", None, key);
        for n in ["dragenter", "dragover"] { listen::<DragEvent>(&d, n, Some(false), |e| { e.prevent_default(); e.stop_propagation(); }); }
        listen::<DragEvent>(&d, "drop", Some(false), |e| { e.prevent_default(); e.stop_propagation(); if let Some(f) = e.data_transfer().and_then(|t| file_list(t.files()).into_iter().next()) { spawn_local(take(f)); } });
        listen::<web_sys::Event>(&win(), "resize", None, |_| if q("#cutDlg.on").is_some() { fit() });
        d
    });
    let g = with(|a| (a.g.cols, a.g.rows, a.g.gut / a.g.w, a.g.rgut / high(a))).unwrap_or((12, 24, 0.0095, 0.0135));
    st(|s| { if s.grid != (g.0, g.1) { s.v.clear(); s.back.clear(); s.sel.clear(); s.grid = (g.0, g.1); s.gut = (g.2, g.3); s.find(); } });
    cls(&d, "on", true);
    draw(); focus();
    if pg::server() { spawn_local(async { aiset::load().await; if let Some(e) = q("#cutWho") { e.set_text_content(Some(&who())); } }); }
}
pub fn wire() {
    let f = Closure::<dyn FnMut()>::new(open);
    let _ = Reflect::set(&win(), &"__sianCut".into(), f.as_ref());
    f.forget();
    if let Some(l) = q("#patList") { listen::<MouseEvent>(&l, "click", None, |e| if closest(&e.target(), "#cutOpen").is_some() { open(); }); }
}
