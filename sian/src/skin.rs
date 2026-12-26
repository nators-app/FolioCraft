//! 스킨 — 작가 12-26: 「유저가 스킨파일을 가져다가 수정해서 나만의 애니메이션 스타일등 의 화면을 구축할수 있게 하는」
//! - 테마(theme.rs)의 자리마다 그림 한 장과 움직임. 그림은 이 브라우저의 보관함(IndexedDB)에, 테마에는 이름과 값만
//! - 스킨 파일 = zip (skin.json + 그림). 정해진 값과 그림만 받으므로, 남이 만든 스킨이 화면의 단추나 문서를 건드릴 수 없음
use super::*;
use super::words as t;

const ONE: usize = 4 << 20;
const FILE: usize = 32 << 20;
/// 화소 한도: 그림 한 장, 한 스킨의 모든 그림
const DOT: f64 = 16e6;
const DOTS: f64 = 40e6;
/// 흐르는 그림의 가장 빠른 속도(초에 px)와, 자리를 오가는 그림의 가장 짧은 한 번(초)
const FAST: f64 = 40.0;
/// (테마 안 이름, 파일 안 이름)
const PARTS: [(&str, &str); 7] = [("base", "base"), ("menu", "menubar"), ("top", "iconbar"), ("ltb", "toolbox"), ("side", "panel"), ("cl", "command"), ("board", "desktop")];
/// 공식 스킨 (이름, skin.json, 그림, 미리보기). 파일은 sian/skins — 유저가 만드는 스킨 파일과 꼴이 같음
type Own = (&'static str, &'static str, &'static [(&'static str, &'static [u8])], &'static [u8]);
macro_rules! own { ($n:literal, $d:literal) => { ($n, include_str!(concat!("../skins/", $d, "/skin.json")), &[own!(@ $d, "menubar.webp"), own!(@ $d, "iconbar.webp"), own!(@ $d, "toolbox.webp"), own!(@ $d, "panel.webp"), own!(@ $d, "command.webp"), own!(@ $d, "desktop.webp")], include_bytes!(concat!("../skins/", $d, "/thumb.webp"))) }; (@ $d:literal, $f:literal) => { ($f, include_bytes!(concat!("../skins/", $d, "/", $f)) as &[u8]) }; }
static OWN: [Own; 3] = [own!("저녁 기차", "train"), own!("야간 도면", "blue"), own!("종이 모형", "paper")];
/// 글자가 있는 자리에서 그림이 바탕을 넘지 못하는 밝기 (어두운 화면 · 밝은 화면). 남이 만든 스킨이라도 글자가 묻히지 않게
const LIM: (f64, f64) = (92.0, 198.0);
thread_local! { static PICK: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; static URLS: RefCell<HashMap<String, (String, Option<String>)>> = RefCell::new(HashMap::new()); }

fn mime(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some(("image/png", "png")) }
    else if b.starts_with(b"\xff\xd8\xff") { Some(("image/jpeg", "jpg")) }
    else if b.starts_with(b"GIF8") { Some(("image/gif", "gif")) }
    else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { Some(("image/webp", "webp")) }
    else { None }
}
/// 파일 머리에 적힌 가로 · 세로 (풀기 전에 큰 그림을 거름)
fn dims(b: &[u8]) -> Option<(f64, f64)> {
    let be = |i: usize, n: usize| b.get(i..i + n).map(|x| x.iter().fold(0u32, |a, c| a << 8 | *c as u32) as f64);
    let le = |i: usize, n: usize| b.get(i..i + n).map(|x| x.iter().rev().fold(0u32, |a, c| a << 8 | *c as u32));
    let r = match mime(b)?.1 {
        "png" => (be(16, 4)?, be(20, 4)?),
        "gif" => (le(6, 2)? as f64, le(8, 2)? as f64),
        "webp" => match b.get(12..16)? {
            b"VP8X" => (le(24, 3)? as f64 + 1.0, le(27, 3)? as f64 + 1.0),
            b"VP8L" => { let v = le(21, 4)?; ((v & 0x3fff) as f64 + 1.0, (v >> 14 & 0x3fff) as f64 + 1.0) }
            b"VP8 " => ((le(26, 2)? & 0x3fff) as f64, (le(28, 2)? & 0x3fff) as f64),
            _ => return None,
        },
        _ => { // jpg: 크기가 적힌 토막(SOF)을 찾아감
            let mut i = 2;
            loop {
                if *b.get(i)? != 0xff { return None; }
                let k = *b.get(i + 1)?;
                if k == 0xff { i += 1; continue; }
                if matches!(k, 0xc0..=0xcf) && !matches!(k, 0xc4 | 0xc8 | 0xcc) { break (be(i + 7, 2)?, be(i + 5, 2)?); }
                if k == 0x01 || (0xd0..=0xd8).contains(&k) { i += 2; continue; }
                i += 2 + (be(i + 2, 2)? as usize).max(2);
            }
        }
    };
    if r.0 >= 1.0 && r.1 >= 1.0 { Some(r) } else { None }
}
/// 내용으로 이름을 지음 (같은 그림은 한 번만 담김)
fn id_of(b: &[u8]) -> String {
    let h = |s: u64| b.iter().fold(s, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3));
    format!("{:016x}{:016x}{:x}", h(0xcbf2_9ce4_8422_2325), h(0x9e37_79b9_7f4a_7c15), b.len())
}
pub fn clean(m: &Value) -> Option<Value> {
    let id = m["id"].as_str().filter(|s| (33..=48).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let n = |k: &str, a: f64, b: f64, d: f64| m[k].as_f64().filter(|x| x.is_finite()).unwrap_or(d).clamp(a, b);
    let one = |k: &str, of: &[(&'static str, &str)]| of.iter().find(|x| m[k].as_str() == Some(x.0)).unwrap_or(&of[0]).0;
    Some(json!({"id": id, "w": n("w", 1.0, 16384.0, 400.0), "h": n("h", 1.0, 16384.0, 400.0), "hi": n("hi", 0.0, 255.0, 255.0), "lo": n("lo", 0.0, 255.0, 0.0), "fit": one("fit", &t::SK_FITS), "op": n("op", 5.0, 100.0, 35.0), "size": n("size", 10.0, 300.0, 100.0), "mv": one("mv", &t::SK_MOVES), "sp": n("sp", 2.0, 120.0, 30.0)}))
}
/// 글자가 읽히는 만큼의 뚜렷함 (어두운 화면, 밝은 화면)
fn most(m: &Value) -> (f64, f64) {
    let (hi, lo) = (fv(&m["hi"]), fv(&m["lo"]));
    (((LIM.0 - 42.0) / (hi - 42.0).max(1.0) * 100.0).clamp(0.0, 100.0), ((240.0 - LIM.1) / (240.0 - lo).max(1.0) * 100.0).clamp(0.0, 100.0))
}
/// 그림 → CSS. 그림 위에 그 자리의 바탕색을 옅게 덮어 글자가 읽히게 함
pub fn css(k: &str, sel: &str, m: &Value) -> Option<String> {
    let m = clean(m)?;
    let part = if k == "side" { "#side" } else { sel };
    let sel = &format!("body:not(#_) {part}"); // 패널의 본디 바탕 규칙보다 앞서게 (!important 는 움직임까지 막음)
    let (url, rest) = URLS.with(|u| u.borrow().get(m["id"].as_str()?).cloned())?;
    let (w, h, z) = (fv(&m["w"]), fv(&m["h"]), fv(&m["size"]) / 100.0);
    let (w, h) = ((w * z).max(1.0), (h * z).max(1.0));
    let (pos, size, rep) = match m["fit"].as_str()? {
        "tile" => ("0px 0px", format!("{w:.0}px {h:.0}px"), "repeat"),
        "bottom" => ("50% 100%", format!("{w:.0}px {h:.0}px"), "no-repeat"),
        "right" => ("100% 50%", format!("{w:.0}px {h:.0}px"), "no-repeat"),
        _ => ("50% 50%", "cover".to_string(), "no-repeat"),
    };
    let tile = m["fit"] == json!("tile");
    let op = fv(&m["op"]);
    let (dk, lt) = if k == "board" { (op, op) } else { most(&m) };
    let (dk, lt) = (100.0 - op.min(dk), 100.0 - op.min(lt));
    let bg = if k == "board" { "var(--skb)" } else { "var(--sf)" };
    let mut o = format!("body.dark:not(#_) {part}{{--skv:{dk:.0}%}}\nbody:not(.dark):not(#_) {part}{{--skv:{lt:.0}%}}\n");
    o += &format!("{sel}{{background-image:linear-gradient(color-mix(in srgb,{bg} var(--skv),transparent) 0 0),url(\"{url}\")!important;background-size:auto,{size}!important;background-repeat:repeat,{rep}!important;background-position:0 0,{pos}}}\n");
    if k != "board" { o += &format!("{sel}{{text-shadow:0 0 3px var(--sf),0 0 3px var(--sf)}}\n{sel} :is(button.on,.go,.pri){{text-shadow:none}}\n"); }
    // 그림을 가리는 속 바탕은 비움
    o += match k {
        "top" => "body:not(#_) header.top #tabs,header.top .row1{background:none!important}\nbody:not(#_) header.top .row1 :is(.tg-ui,.tg:not(.tg-vq))>button.on{background-image:linear-gradient(color-mix(in srgb,var(--sf) 60%,transparent) 0 0)}\n",
        "side" => "body:not(#_) #side :is(#sdLow,.dkbar,summary,details,.sd-tabs){background-color:transparent!important}\n",
        "cl" => "body:not(#_) #cl>:not(.clpop){background-color:transparent!important}\n",
        // 그림 위에서도 페이지 이름이 읽히게
        "board" => "body:not(#_) #board .pcap{background:var(--sf)!important;border-radius:6px;padding:2px 8px}\n",
        _ => "",
    };
    // 스스로 움직이는 그림도 「움직임 멈추기」를 따름
    if let Some(r) = rest {
        let on = |s: &str| format!("{s}{{background-image:linear-gradient(color-mix(in srgb,{bg} var(--skv),transparent) 0 0),url(\"{r}\")!important}}");
        o += &format!("{}\n@media (prefers-reduced-motion:reduce){{{}}}\n", on(&sel.replacen("body", "body.skstill", 1)), on(&sel.replacen("body", "body:not(.skrun)", 1)));
    }
    let way = m["mv"].as_str()?;
    let sp = fv(&m["sp"]).max(match (way, tile) { ("x", true) => w / FAST, ("y", true) => h / FAST, ("float", _) => 3.0, _ => 20.0 });
    let kf = match (way, tile) {
        ("x", true) => Some((format!("to{{background-position:0 0,-{w:.0}px 0px}}"), "linear infinite")),
        ("y", true) => Some((format!("to{{background-position:0 0,0px -{h:.0}px}}"), "linear infinite")),
        ("x", false) => Some(("from{background-position:0 0,0% 50%}to{background-position:0 0,100% 50%}".into(), "ease-in-out infinite alternate")),
        ("y", false) => Some(("from{background-position:0 0,50% 100%}to{background-position:0 0,50% 0%}".into(), "ease-in-out infinite alternate")),
        ("float", _) => { let (a, b) = pos.split_once(' ')?; Some((format!("from{{background-position:0 0,{a} calc({b} + 5px)}}to{{background-position:0 0,{a} calc({b} - 5px)}}"), "ease-in-out infinite alternate")) }
        _ => None,
    };
    if let Some((f, how)) = kf { let still = sel.replacen("body", "body:not(.skstill)", 1); o += &format!("@keyframes sk-{k}{{{f}}}\n{still}{{animation:sk-{k} {sp}s {how}}}\n@media (prefers-reduced-motion:reduce){{{sel}{{animation:none!important}}}}\n"); }
    Some(o)
}
async fn js(op: &str, id: &str, x: JsValue) -> Option<JsValue> {
    let f = jsx::func("skin", "op,id,x", include_str!("skin.js"))?;
    let p = f.call3(&JsValue::NULL, &op.into(), &id.into(), &x).ok()?;
    JsFuture::from(p.dyn_into::<js_sys::Promise>().ok()?).await.ok()
}
/// 아직 꺼내지 않은 그림을 보관함에서 꺼내 다시 입힘
pub fn need(now: &Value) {
    let ids: Vec<String> = PARTS.iter().filter_map(|(k, _)| now["part"][k]["img"]["id"].as_str().map(String::from)).filter(|i| URLS.with(|u| !u.borrow().contains_key(i))).collect();
    if ids.is_empty() { return; }
    spawn_local(async move {
        let mut got = false;
        for i in ids { let a = js_sys::Array::from(&js("get", &i, JsValue::NULL).await.filter(|u| u.is_object()).unwrap_or_else(|| js_sys::Array::new().into())); if let Some(u) = a.get(0).as_string() { URLS.with(|m| m.borrow_mut().insert(i, (u, a.get(1).as_string()))); got = true; } }
        if got { theme::apply(); } // 없는 그림은 다시 찾지 않음
    });
}
/// 어느 테마도 쓰지 않는 그림을 비움
pub fn sweep(v: &Value) {
    let ids = js_sys::Array::new();
    let add = |x: &Value| for (k, _) in PARTS { if let Some(i) = x["part"][k]["img"]["id"].as_str() { ids.push(&i.into()); } };
    add(&v["now"]);
    if let Some(m) = v["mine"].as_object() { for x in m.values() { add(x); } }
    spawn_local(async move {
        // PC에 담을 자리가 찼으면 알리고, 뺀 스킨이 설정에 적힌 뒤에 한 번 더
        if js("sweep", "", ids.clone().into()).await.and_then(|r| r.as_f64()) == Some(1.0) { toast(t::SK_FULL); js("sweep", "", ids.into()).await; }
    });
}
/// 테마를 하나 골랐음 (늦게 준비된 앞의 스킨이 나중에 고른 것을 덮지 않게 차례를 셈)
pub fn picked_one() -> u32 { PICK.with(|p| { p.set(p.get() + 1); p.get() }) }
/// own = 공식 스킨, room = 이 스킨에 더 넣을 수 있는 화소
async fn store(b: &[u8], own: bool, room: f64) -> Result<Value, &'static str> {
    if b.len() > ONE { return Err(t::SK_BIG); }
    let (mt, _) = mime(b).ok_or(t::SK_KIND)?;
    let (w, h) = dims(b).ok_or(t::SK_KIND)?;
    if w * h > DOT.min(room) { return Err(t::SK_DOTS); }
    let id = id_of(b);
    let o = js_sys::Object::new();
    Reflect::set(&o, &"b".into(), &js_sys::Uint8Array::from(b)).ok(); Reflect::set(&o, &"t".into(), &mt.into()).ok(); Reflect::set(&o, &"own".into(), &own.into()).ok();
    let s = js("put", &id, o.into()).await.ok_or(t::SK_FAIL)?;
    let a = js_sys::Array::from(&s);
    if a.get(4).as_f64() == Some(1.0) { toast(t::SK_CUT); }
    Ok(json!({"id": id, "w": a.get(0).as_f64(), "h": a.get(1).as_f64(), "hi": a.get(2).as_f64(), "lo": a.get(3).as_f64()}))
}
// ───── 테마 창 안의 줄 ─────
fn seg(name: &str, at: &str, of: &[(&str, &str)], cur: &str) -> String {
    let b: String = of.iter().map(|(k, n)| format!(r#"<button type="button" data-{}="{}" aria-pressed="{}" class="{}">{}</button>"#, at, k, *k == cur, if *k == cur { "on" } else { "" }, n)).collect();
    format!(r#"<div class="thr"><span>{}</span><div class="gdsw">{}</div></div>"#, name, b)
}
pub fn rows(m: &Value) -> String {
    let m = clean(m);
    let pick = |n: &str| format!(r#"<label class="sm">{}<input type="file" data-skpic="1" accept="image/png,image/jpeg,image/gif,image/webp"></label>"#, n);
    let Some(m) = m else { return format!(r#"<div class="skr">{}</div>"#, pick(t::SK_PUT)) };
    let (fit, mv) = (sv(&m["fit"]), sv(&m["mv"]));
    format!(r#"<div class="sk"><div class="skr">{}<button type="button" class="sm" data-skoff="1">{}</button></div>{}{}{}{}{}</div>"#,
        pick(t::SK_CHG), t::SK_OFF, seg(t::SK_FIT, "skf", &t::SK_FITS, &fit), theme::slider("img.op", t::SK_OP, 5.0, 100.0, fv(&m["op"])),
        if fit == "cover" { String::new() } else { theme::slider("img.size", t::SK_SIZE, 10.0, 300.0, fv(&m["size"])) },
        seg(t::SK_MOVE, "skm", &t::SK_MOVES, &mv), if mv.is_empty() { String::new() } else { theme::slider("img.sp", t::SK_SP, 2.0, 120.0, fv(&m["sp"])) })
}
/// 고르는 줄 아래: 파일 불러오기 · 움직임 멈추기 · 처음 모양
pub fn bring(still: bool) -> String {
    format!(r#"<div class="skr"><label class="sm">{}<input type="file" data-skin="1" multiple accept=".zip,.json,image/png,image/jpeg,image/gif,image/webp"></label><button type="button" class="sm{}" data-skstill="1" aria-pressed="{}">{}</button><button type="button" class="sm" data-thplain="1">{}</button></div>"#, t::SK_IN, if still { " on" } else { "" }, still, t::SK_STILL, t::TH_BACK)
}
pub fn foot() -> String { format!(r#"<div class="skr"><button type="button" class="sm" data-skout="1">{}</button></div>"#, t::SK_OUT) }
async fn bytes(f: &web_sys::File) -> Option<Vec<u8>> { JsFuture::from(f.array_buffer()).await.ok().map(|b| js_sys::Uint8Array::new(&b).to_vec()) }
pub fn picked(i: &HtmlInputElement) {
    let fs: Vec<web_sys::File> = i.files().map(|l| (0..l.length()).filter_map(|n| l.get(n)).collect()).unwrap_or_default();
    let whole = i.has_attribute("data-skin");
    i.set_value("");
    if fs.is_empty() { return; }
    if whole { load(fs); return; }
    let at = theme::at();
    spawn_local(async move {
        if fs[0].size() > ONE as f64 { toast(t::SK_BIG); return; }
        let Some(b) = bytes(&fs[0]).await else { toast(t::SK_KIND); return };
        match store(&b, false, DOTS - area(&theme::now().1, at)).await {
            Ok(mut m) => {
                // 글자가 있는 자리는 옅게, 작업 바탕은 뚜렷하게
                m["op"] = json!(if at == "board" { 80 } else { 35 });
                if at != "board" && fv(&m["w"]) < 600.0 { m["fit"] = json!("tile"); }
                theme::put_img(at, m);
            }
            Err(e) => toast(e),
        }
    });
}
pub fn load(fs: Vec<web_sys::File>) {
    spawn_local(async move {
        if fs.iter().map(|f| f.size()).sum::<f64>() > FILE as f64 { toast(t::SK_BAD); return; }
        let mut m = std::collections::BTreeMap::new();
        for f in &fs {
            let Some(b) = bytes(f).await else { continue };
            if b.starts_with(b"PK\x03\x04") { if let Ok(z) = zipx::read_max(&b, 2 * FILE) { m.extend(z); } } else { m.insert(f.name(), b); }
        }
        let Some((name, v, pics)) = parse(&m) else { toast(t::SK_BAD); return };
        let (v, miss) = fill(v, pics, false).await;
        match theme::take(&name, &v) { Some(n) => toast(&if miss > 0 { t::sk_miss(miss) } else { t::sk_in(&n) }), None => toast(t::SK_BAD) }
    });
}
/// 스킨의 그림을 담고 그 이름을 값에 적음 (담지 못한 그림은 빼고 그 수를 셈)
async fn fill(mut v: Value, pics: Pics, own: bool) -> (Value, usize) {
    let (mut miss, mut used) = (0, 0.0);
    for (k, b) in pics {
        match match b { Some(b) => store(&b, own, DOTS - used).await, None => Err("") } {
            Ok(s) => { used += fv(&s["w"]) * fv(&s["h"]); for f in ["id", "w", "h", "hi", "lo"] { v["part"][&k]["img"][f] = s[f].clone(); } }
            Err(_) => { miss += 1; if let Some(o) = v["part"][&k].as_object_mut() { o.remove("img"); } }
        }
    }
    (v, miss)
}
/// 한 자리를 뺀 나머지 그림의 화소
fn area(v: &Value, but: &str) -> f64 { PARTS.iter().filter(|p| p.0 != but).filter_map(|p| clean(&v["part"][p.0]["img"])).map(|m| fv(&m["w"]) * fv(&m["h"])).sum() }
/// 공식 스킨인지
pub fn own(name: &str) -> bool { OWN.iter().any(|o| o.0 == name) }
fn own_files(o: &Own) -> std::collections::BTreeMap<String, Vec<u8>> { let mut m: std::collections::BTreeMap<_, _> = o.2.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect(); m.insert("skin.json".into(), o.1.as_bytes().to_vec()); m }
/// 공식 스킨 입히기
pub fn wear(name: &str) {
    let Some(o) = OWN.iter().find(|o| o.0 == name) else { return };
    let no = picked_one();
    spawn_local(async move {
        let Some((_, v, pics)) = parse(&own_files(o)) else { return };
        let (v, miss) = fill(v, pics, true).await;
        if PICK.with(|p| p.get()) != no { return; } // 그 사이 다른 것을 골랐음
        if miss > 0 { toast(t::SK_FAIL); }
        theme::wear(o.0, &v);
    });
}
/// 고르는 줄: 앞에 기본, 이어서 공식 스킨
pub fn chips(on: &str, plain: &str) -> String {
    let b: String = OWN.iter().map(|o| { let on = o.0 == on; format!(r#"<button type="button" class="thc sko{}" data-th="{}" aria-pressed="{}"><img alt="" src="data:image/webp;base64,{}"><span>{}</span></button>"#, if on { " on" } else { "" }, o.0, on, win().btoa(&o.3.iter().map(|c| *c as char).collect::<String>()).unwrap_or_default(), o.0) }).collect();
    format!(r#"<div class="thcs skos">{plain}{b}</div>"#)
}
type Pics = Vec<(String, Option<Vec<u8>>)>;
/// 스킨 파일 → (이름, 테마 값, 자리마다 그림). 폴더째 묶은 zip도 받음
fn parse(m: &std::collections::BTreeMap<String, Vec<u8>>) -> Option<(String, Value, Pics)> {
    let base = |p: &str| p.rsplit('/').next().unwrap_or("").to_string();
    let j = m.iter().find(|(k, _)| base(k) == "skin.json")?.1;
    let v: Value = serde_json::from_str(std::str::from_utf8(j).ok()?.trim_start_matches('\u{feff}')).ok()?;
    let (mut part, mut pics) = (serde_json::Map::new(), vec![]);
    for (k, n) in PARTS {
        let p = &v["parts"][n];
        if !p.is_object() { continue; }
        let mut o = json!({"h": p["hue"], "s": p["strength"], "l": p["light"], "p": p["pattern"]});
        for (f, d) in [("h", 195), ("s", 0), ("l", 0)] { if !o[f].is_number() { o[f] = json!(d); } }
        if let Some(f) = p["image"].as_str().filter(|f| !f.is_empty()) {
            o["img"] = json!({"fit": p["fit"], "op": p["opacity"], "size": p["size"], "mv": p["move"], "sp": p["seconds"]});
            pics.push((k.to_string(), m.iter().find(|(q, _)| base(q) == base(f)).map(|x| x.1.clone())));
        }
        part.insert(k.into(), o);
    }
    Some((sv(&v["name"]), json!({"a": v["accent"], "scr": v["screen"], "part": part}), pics))
}
/// 테마 → skin.json (그림 이름은 자리 이름)
fn write_json(name: &str, v: &Value, ext: &HashMap<String, &'static str>) -> Value {
    let mut parts = serde_json::Map::new();
    for (k, n) in PARTS {
        let p = &v["part"][k];
        if !p.is_object() { continue; }
        let mut o = json!({"hue": p["h"], "strength": p["s"], "light": p["l"], "pattern": p["p"]});
        if let (Some(m), Some(e)) = (clean(&p["img"]), ext.get(k)) {
            o["image"] = json!(format!("{n}.{e}"));
            for (a, b) in [("fit", "fit"), ("opacity", "op"), ("size", "size"), ("move", "mv"), ("seconds", "sp")] { o[a] = m[b].clone(); }
        }
        parts.insert(n.into(), o);
    }
    json!({"skin": 1, "name": name, "screen": v["scr"], "accent": v["a"], "parts": parts})
}
pub fn export() {
    let (name, v) = theme::now();
    if !v.is_object() { toast(t::SK_NONE); return; }
    let name = if name.is_empty() { "내 스킨".to_string() } else { name };
    spawn_local(async move {
        let mut zip = vec![]; let (mut z, mut ext, mut pics) = (zipx::ZipW::new(&mut zip), HashMap::new(), vec![]);
        for (k, n) in PARTS {
            let Some(id) = v["part"][k]["img"]["id"].as_str() else { continue };
            let Some(b) = js("bytes", id, JsValue::NULL).await.filter(|b| b.is_object()).map(|b| js_sys::Uint8Array::new(&b).to_vec()) else { continue };
            if let Some((_, e)) = mime(&b) { ext.insert(k.to_string(), e); pics.push((format!("{n}.{e}"), b)); }
        }
        z.add("skin.json", serde_json::to_string_pretty(&write_json(&name, &v, &ext)).unwrap_or_default().as_bytes(), false);
        z.add("README.txt", format!("\u{feff}{}", t::SK_README).as_bytes(), false);
        for (n, b) in &pics { z.add(n, b, true); }
        let file = format!("{}.zip", name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect::<String>());
        let a = { z.done().ok(); js_sys::Uint8Array::from(zip.as_slice()) };
        let o = web_sys::BlobPropertyBag::new(); o.set_type("application/zip");
        let Ok(b) = web_sys::Blob::new_with_u8_array_sequence_and_options(&js_sys::Array::of1(&a), &o) else { return };
        let Ok(u) = web_sys::Url::create_object_url_with_blob(&b) else { return };
        if let Ok(l) = create("a", "").dyn_into::<web_sys::HtmlAnchorElement>() { l.set_href(&u); l.set_download(&file); if let Some(d) = doc().body() { d.append_child(&l).ok(); } l.click(); l.remove(); }
        toast(&t::sk_out(&file));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_bad_skin() {
        let id = id_of(b"x");
        let v = json!({"a": 200.0, "scr": "dark", "part": {"cl": {"h": 210.0, "s": 20.0, "l": -4.0, "p": "", "img": {"id": id, "w": 40.0, "h": 20.0, "hi": 90.0, "lo": 10.0, "fit": "tile", "op": 40.0, "size": 100.0, "mv": "x", "sp": 12.0}}}});
        let j = write_json("밤", &v, &HashMap::from([("cl".to_string(), "png")]));
        let m = std::collections::BTreeMap::from([("밤/skin.json".to_string(), j.to_string().into_bytes()), ("밤/command.png".to_string(), vec![1])]);
        let (n, mut b, p) = parse(&m).unwrap();
        assert_eq!((n.as_str(), p), ("밤", vec![("cl".to_string(), Some(vec![1]))]));
        for f in ["id", "w", "h", "hi", "lo"] { b["part"]["cl"]["img"][f] = v["part"]["cl"]["img"][f].clone(); }
        assert_eq!(b, v);
        // 남이 만든 파일: 모르는 값은 처음 값으로, 주소나 CSS는 받지 않음
        let bad = json!({"id": id, "fit": "x}body{display:none", "mv": 3, "op": 1e9});
        let c = clean(&bad).unwrap();
        assert_eq!((c["fit"].as_str(), c["mv"].as_str(), c["op"].as_f64()), (Some("cover"), Some(""), Some(100.0)));
        assert!(clean(&json!({"id": "http://a.b/c.png"})).is_none());
        assert!(mime(b"<svg onload=1>").is_none());
        // 밝기를 모르는 그림은 가장 나쁜 것으로 봄. 새하얀 그림도 어두운 화면의 글자를 묻지 못함
        assert!(most(&c).0 < 35.0 && most(&c).1 < 30.0);
        assert!(most(&json!({"hi": 60.0, "lo": 230.0})) == (100.0, 100.0));
        // 폈을 때의 크기는 목록에 적힌 것과 상관없이 넘지 못함 (앞에 가짜 표지를 둔 zip)
        let mut z = vec![]; let mut w = zipx::ZipW::new(&mut z); w.add("a", &[0; 500_000], false); w.done().unwrap();
        assert!(zipx::read_max(&z, 400_000).is_err() && zipx::read_max(&z, 600_000).is_ok());
        let mut fake = z.clone(); let n = fake.windows(4).position(|w| w == b"PK\x01\x02").unwrap(); fake[n + 24..n + 28].copy_from_slice(&9u32.to_le_bytes()); assert!(zipx::read_max(&fake, 400_000).is_err());
    }
    #[test]
    fn own_skins_are_whole() {
        for o in &OWN {
            let (n, v, p) = parse(&own_files(o)).unwrap();
            assert_eq!((n.as_str(), p.len()), (o.0, 6));
            let d: Vec<_> = p.iter().map(|x| dims(x.1.as_ref().unwrap()).unwrap()).collect();
            assert!(d.iter().all(|d| d.0 * d.1 <= DOT) && d.iter().map(|d| d.0 * d.1).sum::<f64>() < DOTS);
            assert!(d.contains(&(48.0, 680.0)) && d.contains(&(2400.0, 1500.0)));
            assert!(matches!(v["scr"].as_str(), Some("dark" | "light")));
        }
        assert!(OWN.iter().flat_map(|o| o.2).map(|x| x.1.len()).sum::<usize>() < 1 << 20);
    }
}
