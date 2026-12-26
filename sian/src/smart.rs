//! v2.6.29 스마트 오브젝트 — 작가 12-26: 「이미지파일과 json 코드로 합쳐진 … 하나의 svg 파일로」 「외부폴더에서 우리 프로그램으로 드래그앤 드롭 하면 이미지 칸 채워지듯」
//! - 칸 하나(그림 · 도형)를 보통 .svg 하나로 꺼냄. 그림은 원본 바이트 그대로 파일 안에, 우리 정보(칸 설정 · 레이어)는 metadata의 JSON으로
//! - 끌어다 놓으면 빈 칸 · 그림 칸 · 도형 칸은 채우고, 나머지 자리에는 새 칸. JSON이 없는 svg는 걸러서 보통 그림으로 (lib.rs의 add_files)
//! - 꺼내는 함수는 svg(칸) 하나. 「패키지 만들기」와 온라인 체험판도 이것을 부름
use super::*;
use pas_core::shapes as s;

const NEED: &str = "그림이나 도형이 든 칸을 골라 주세요";
const TOO_BIG: &str = "60MB를 넘어 저장하지 못합니다. 그림을 줄인 뒤 다시 해 주세요";

/// 꺼낼 칸에서 모은 것. 그림 바이트만 나중에 받아 옴
struct Got { name: String, mm: [f64; 2], pic: Option<(String, s::SmartPic)>, shape: Option<s::SmartShape>, flip: (bool, bool), font: String, meta: Value }

fn gather(a: &App, k: &str, body: Option<String>) -> Result<Got, String> {
    let d = a.s.dat.get(k);
    let shape = d.filter(|d| v2614::is_shape(d)).map(|d| {
        let vb: Vec<f64> = d["vb"].as_array().map(|v| v.iter().map(fv).collect()).unwrap_or_default();
        s::SmartShape { vb: match vb.as_slice() { [x, y, w, h] if *w > 0.0 && *h > 0.0 => [*x, *y, *w, *h], _ => [0.0, 0.0, 100.0, 100.0] }, par: d["par"].as_str().unwrap_or("xMidYMid meet").into(), body: body.unwrap_or_else(|| v2614::clean(&pool::svg(d), "")) }
    });
    if d.is_some() && shape.is_none() { return Err(NEED.into()); }
    let src = a.img_of(k).filter(|i| a.imgs.contains_key(i));
    if src.is_none() && shape.is_none() { return Err(NEED.into()); }
    let r = v269::rect(a, k);
    let (mut mm, mut pic, mut pj) = ([r[2], r[3]], None, Value::Null);
    if let Some(i) = &src {
        let (bw, bh, ar, w0) = a.base(k, i); let v = a.get_view(k, i); let it = &a.imgs[i];
        let (w, h) = (w0 * v.z, w0 * v.z / ar);
        mm = [bw, bh];
        let size = if v.r % 2 == 1 { [h, w] } else { [w, h] };
        pic = Some((it.url.clone(), s::SmartPic { data: String::new(), size, center: [bw / 2.0 - v.ox * w + w / 2.0, bh / 2.0 - v.oy * h + h / 2.0], turn: v.r }));
        pj = json!({"이름": it.label, "너비": it.w, "높이": it.h, "z": v.z, "ox": v.ox, "oy": v.oy, "r": v.r});
    }
    let g = a.s.geo.get(k).copied().unwrap_or([0, 4, 0, 3]);
    let tag = a.s.tag.get(k).cloned().unwrap_or_default();
    let label = a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() });
    let name = [&tag, &label].iter().map(|t| t.trim()).find(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| format!("{}페이지 {}", a.page_of(k) + 1, if shape.is_some() { "도형" } else { "그림" }));
    let name = match name.rsplit_once('.') { Some((b, x)) if !b.is_empty() && ["png", "jpg", "jpeg", "webp", "gif", "svg"].contains(&x.to_lowercase().as_str()) => b.to_string(), _ => name };
    let name: String = safe_name(&name).chars().take(60).collect();
    // 칸 스타일의 값까지 적음 (그 스타일이 없는 문서에서도 같은 모양)
    let mut sty = Some(v269::sty(a, k)).filter(|s| s.is_object()).unwrap_or(json!({}));
    // 순서 · 그룹 · 견본 코드(cn)는 그 문서 안에서만 뜻이 있음
    if let Some(o) = sty.as_object_mut() { for x in ["z", "gp", "cn"] { o.remove(x); } }
    let meta = json!({"형식": s::SMART_KIND, "버전": 1, "이름": tag, "라벨": label, "종류": a.kind_of(k), "칸": {"n": g[1], "m": g[3], "mm": [r[2], r[3]]}, "꾸밈": sty,
        "그림": pj, "넘침": d.map(|d| d["넘침"] == true).unwrap_or(false), "레이어": shape.as_ref().map(|x| s::layers(&x.body)).unwrap_or(json!([]))});
    let flip = draw::mir_of(a, k);
    let font = blk(k).and_then(|e| win().get_computed_style(&e).ok().flatten()).and_then(|c| c.get_property_value("font-family").ok()).unwrap_or_default();
    Ok(Got { name, mm, pic, shape, flip, font, meta })
}
/// 주소(blob: · 본체 · data:)의 바이트를 그대로 → data URL
async fn data_of(url: &str) -> Option<String> {
    if url.starts_with("data:image/") && url.contains(";base64,") { return Some(url.to_string()); }
    let f = Reflect::get(&win(), &"fetch".into()).ok()?.dyn_into::<Function>().ok()?;
    let r = JsFuture::from(f.call1(&win(), &url.into()).ok()?.dyn_into::<js_sys::Promise>().ok()?).await.ok()?;
    if Reflect::get(&r, &"ok".into()).ok()?.as_bool() != Some(true) { return None; }
    let b = Reflect::get(&r, &"arrayBuffer".into()).ok()?.dyn_into::<Function>().ok()?.call0(&r).ok()?;
    let b = js_sys::Uint8Array::new(&JsFuture::from(b.dyn_into::<js_sys::Promise>().ok()?).await.ok()?).to_vec();
    let kind = match b.as_slice() { [0x89, b'P', b'N', b'G', ..] => "png", [0xff, 0xd8, ..] => "jpeg", [b'G', b'I', b'F', ..] => "gif", x if x.len() > 12 && &x[8..12] == b"WEBP" => "webp", x if x.len() > 12 && &x[4..8] == b"ftyp" => "avif", _ => return None };
    Some(format!("data:image/{};base64,{}", kind, pas_core::b64::encode(&b)))
}
async fn build(g: Got) -> Result<(String, String), String> {
    let pic = match g.pic { None => None, Some((u, mut p)) => { p.data = data_of(&u).await.ok_or("칸의 그림을 읽지 못했습니다 (svg로 넣은 그림은 도형으로 넣어 주세요)")?; Some(p) } };
    let t = s::smart_svg(g.mm, pic.as_ref(), g.shape.as_ref(), g.flip, &g.font, &g.meta.to_string());
    if t.len() > s::SMART_MAX { return Err(TOO_BIG.into()); }
    Ok((g.name, t))
}
/// 칸 하나 → (파일 이름에 쓸 이름, 스마트 오브젝트 svg 글). 그림 · 도형 칸이 아니면 Err(안내 글)
pub async fn svg(k: &str) -> Result<(String, String), String> {
    let g = with(|a| gather(a, k, None)).unwrap_or(Err(NEED.into()))?;
    build(g).await
}
/// 「패키지 만들기」용: 문서의 도형 칸마다 (파일 이름, svg 글). 이름은 「3페이지_이름.svg」, 겹치면 번호를 붙임
pub async fn package() -> Vec<(String, String)> {
    let ks = with(|a| { let mut v: Vec<(usize, String)> = a.s.dat.iter().filter(|(k, d)| v2614::is_shape(d) && a.live(k)).map(|(k, _)| (a.page_of(k), k.clone())).collect(); v.sort(); v }).unwrap_or_default();
    let mut o: Vec<(String, String)> = vec![];
    for (p, k) in ks {
        let Ok((n, t)) = svg(&k).await else { continue };
        let (b, mut i) = (format!("{}페이지_{}", p + 1, n), 1); let mut f = format!("{}.svg", b);
        while o.iter().any(|x| x.0 == f) { i += 1; f = format!("{} ({}).svg", b, i); }
        o.push((f, t));
    }
    o
}
/// 파일로 저장. body = 편집 창에서 아직 칸에 넣지 않은 모양
pub fn save(k: String, body: Option<String>) {
    let g = match with(|a| gather(a, &k, body)) { Some(Ok(g)) => g, Some(Err(m)) => { toast(&m); return; } None => return };
    spawn_local(async move {
        match build(g).await {
            Ok((n, t)) => { let mb = t.len() as f64 / 1048576.0; art::save_file(&t, &format!("{}.svg", n)); toast(&format!("스마트 오브젝트로 저장했습니다: {}.svg{}", n, if mb >= 1.0 { format!(" ({:.1}MB)", mb) } else { String::new() })); }
            Err(m) => toast(&m),
        }
    });
}
pub fn save_sel() { match with(|a| a.sel.clone()).flatten() { Some(k) => save(k, None), None => toast(NEED) } }

// ───── 끌어다 놓기 ─────
pub fn is_svg(f: &web_sys::File) -> bool { f.type_() == "image/svg+xml" || f.name().to_lowercase().ends_with(".svg") }
/// 밖에서 온 svg를 그림으로 넣기 전에 거름
pub async fn filtered(f: &web_sys::File) -> Result<web_sys::Blob, String> {
    if f.size() > s::SMART_MAX as f64 { return Err("60MB보다 큰 SVG는 받지 않습니다".into()); }
    let t = JsFuture::from(f.text()).await.ok().and_then(|v| v.as_string()).ok_or("파일을 읽지 못했습니다")?;
    let t = s::safe_picture(&t)?;
    let opt = web_sys::BlobPropertyBag::new(); opt.set_type("image/svg+xml");
    web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&t.into()), &opt).map_err(|_| "파일을 읽지 못했습니다".to_string())
}
/// 꾸밈은 남의 손을 거친 파일에서 오므로 짧은 값만 받음
fn tame(v: &Value, d: usize) -> Option<Value> {
    match v {
        Value::Bool(_) | Value::Number(_) => Some(v.clone()),
        Value::String(t) => (t.chars().count() <= 200 && !t.contains(['<', '>', '\\', '{', '}', ';']) && !t.to_lowercase().contains("url(")).then(|| v.clone()),
        Value::Array(l) if d < 4 && l.len() <= 60 => Some(json!(l.iter().filter_map(|x| tame(x, d + 1)).collect::<Vec<_>>())),
        Value::Object(o) if d < 4 && o.len() <= 60 => Some(Value::Object(o.iter().filter(|(k, _)| k.chars().count() <= 40).filter_map(|(k, x)| tame(x, d + 1).map(|x| (k.clone(), x))).collect())),
        _ => None,
    }
}
fn short(v: &Value) -> String { v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(80).collect() }

/// 놓은 파일 가운데 스마트 오브젝트를 칸에 넣고, 나머지를 돌려줌. 두 번째 값 = 하나라도 넣었나
pub async fn take(files: Vec<web_sys::File>, target: Option<String>, sheet: Option<Element>, x: f64, y: f64) -> (Vec<web_sys::File>, bool) {
    let (mut rest, mut n, mut last) = (vec![], 0usize, None);
    for f in files {
        if !is_svg(&f) { rest.push(f); continue; }
        if f.size() > s::SMART_MAX as f64 { toast("60MB보다 큰 svg는 받지 않습니다"); continue; }
        let Some(t) = JsFuture::from(f.text()).await.ok().and_then(|v| v.as_string()) else { rest.push(f); continue };
        let sm = match s::smart_read(&t) { Ok(Some(sm)) => sm, Ok(None) => { rest.push(f); continue; } Err(m) => { toast(&m); continue; } };
        drop(t);
        let j: Value = serde_json::from_str(&sm.meta).unwrap_or(Value::Null);
        if j["형식"] != s::SMART_KIND { rest.push(f); continue; }
        if sm.shape.as_ref().map(|x| x.body.len() > 1_500_000).unwrap_or(false) { toast(art::BIG); continue; }
        // 그림은 서랍에도 들어가는 보통 그림으로 (원본 바이트 그대로)
        let mut img = None;
        if let Some(d) = &sm.pic {
            let Some(b) = pas_core::b64::ext_of_data_url(d).zip(pas_core::b64::decode(d).ok()) else { toast("이 파일 안의 그림은 열 수 없습니다"); continue };
            let nm = { let l = short(&j["그림"]["이름"]); let l = if l.is_empty() { f.name().trim_end_matches(".svg").to_string() } else { l }; if l.to_lowercase().ends_with(&format!(".{}", b.0)) || (b.0 == "jpg" && l.to_lowercase().ends_with(".jpeg")) { l } else { format!("{}.{}", l, b.0) } };
            let opt = web_sys::BlobPropertyBag::new(); opt.set_type(if b.0 == "jpg" { "image/jpeg" } else if b.0 == "png" { "image/png" } else if b.0 == "webp" { "image/webp" } else { "image/gif" });
            let Ok(bl) = web_sys::Blob::new_with_u8_array_sequence_and_options(&js_sys::Array::of1(&js_sys::Uint8Array::from(b.1.as_slice())), &opt) else { continue };
            let Some(id) = add_blob(&nm, &bl).await else { toast("이 파일 안의 그림은 열 수 없습니다"); continue };
            img = Some(id);
        }
        if sm.shape.is_none() && img.is_none() { toast("이 스마트 오브젝트에는 넣을 것이 없습니다"); continue; }
        let off = n as i64;
        let r = with(|a| put(a, &j, sm.shape, img, if n == 0 { target.as_deref() } else { None }, target.as_deref(), sheet.as_ref(), x, y, off)).flatten();
        if let Some(r) = r { n += 1; last = Some(r); }
    }
    if let Some((k, new)) = last { with(|a| a.select(&k)); toast(&match (n, new) { (1, false) => "스마트 오브젝트로 칸을 채웠습니다".to_string(), (1, true) => "스마트 오브젝트로 새 칸을 만들었습니다".into(), (n, _) => format!("스마트 오브젝트 {}개를 넣었습니다", n) }); }
    (rest, n > 0)
}
/// → (칸, 새 칸인가)
#[allow(clippy::too_many_arguments)]
fn put(a: &mut App, j: &Value, shape: Option<s::SmartShape>, img: Option<String>, target: Option<&str>, over: Option<&str>, sheet: Option<&Element>, x: f64, y: f64, off: i64) -> Option<(String, bool)> {
    if a.mode == Mode::View { a.set_mode(Mode::Img); }
    let dat = shape.map(|h| { let mut d = json!({"종류": "도형", "vb": h.vb, "par": h.par, "svg": h.body}); if j["넘침"] == true { d["넘침"] = json!(true); } pool::pack(&mut d); d });
    let mut sty = tame(&j["꾸밈"], 0).filter(|s| s.is_object()).unwrap_or(json!({}));
    // 이 문서에 없는 견본 · 칸 스타일은 가리키지 않음. 있는 스타일이면 스타일과 같은 값은 빼서 함께 바뀌게 둠
    let def = sty["ks"].as_str().and_then(|n| v269::styles().get(n).cloned());
    if let Some(o) = sty.as_object_mut() {
        for x in ["z", "gp", "cn"] { o.remove(x); }
        match &def { Some(d) => o.retain(|n, v| n == "ks" || d.get(n) != Some(&*v)), None => { o.remove("ks"); } }
    }
    let p = &j["그림"];
    let view = |id: &str| -> Option<View> {
        let v = View { src: id.into(), z: p["z"].as_f64()?, ox: p["ox"].as_f64()?, oy: p["oy"].as_f64()?, r: p["r"].as_i64().unwrap_or(0).rem_euclid(4) };
        ((0.02..=50.0).contains(&v.z) && v.ox.abs() < 50.0 && v.oy.abs() < 50.0).then_some(v)
    };
    let size = [p_f(&j["칸"]["mm"][0]), p_f(&j["칸"]["mm"][1])];
    // 채울 수 있는 칸: 빈 칸 · 그림 칸 · 도형 칸 (글 · 표가 든 칸은 그대로 두고 새 칸을 만듦)
    let ok = |a: &App, k: &str| a.live(k) && match a.s.dat.get(k) { Some(d) => v2614::is_shape(d), None => is_pick(&a.kind_of(k)) };
    if let Some(k) = target.filter(|k| ok(a, k)) {
        if shp::locked(a, k, false) { return None; }
        a.snap();
        match dat { Some(d) => { a.s.dat.insert(k.into(), d); } None => { a.s.dat.remove(k); } }
        // 채우는 칸의 자리 · 꾸밈은 그대로 두고, 그림이 보이는 모양(맞춤 · 뒤집기)만 가져옴
        let mut st = a.s.sty.get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
        if let Some(o) = st.as_object_mut() { for n in ["fit", "mir"] { match sty.get(n) { Some(v) => { o.insert(n.into(), v.clone()); } None => { o.remove(n); } } } }
        if st.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(k); } else { a.s.sty.insert(k.into(), st); }
        a.s.view.remove(k);
        a.s.img.insert(k.into(), img.clone());
        let r = v269::rect(a, k);
        let same = size[0] > 0.0 && size[1] > 0.0 && ((r[2] / r[3]) / (size[0] / size[1]) - 1.0).abs() < 0.03;
        if let Some(v) = img.as_deref().filter(|_| same).and_then(view) { a.s.view.insert(k.into(), v); }
        a.render_all(); a.save();
        return Some((k.into(), false));
    }
    let sh = match (sheet, over.and_then(blk)) { (Some(s), _) => s.clone(), (None, Some(b)) => b.closest(".sheet").ok().flatten()?, _ => return None };
    let p: usize = data(&sh, "p").parse().ok()?;
    let (n, m) = (j["칸"]["n"].as_i64().unwrap_or(4).clamp(1, a.g.cols), j["칸"]["m"].as_i64().unwrap_or(3).clamp(1, a.g.rows));
    let (c, r) = a.cell_at(&sh, x, y, n, m);
    let (c, r) = ((c + off).clamp(0, a.g.cols - n), (r + off).clamp(0, a.g.rows - m));
    // 다른 문서의 그리드면 원래 크기를 mm로 지킴
    let far = size[0] >= 1.0 && size[1] >= 1.0 && ((a.g.ww(n) - size[0]).abs() > 0.1 || (a.g.hh(m) - size[1]).abs() > 0.1);
    let mm = far.then(|| { let (x0, y0) = (a.g.x(c), a.g.y(r)); let w = size[0].min(a.g.w); let h = size[1] * w / size[0]; json!([(a.g.w - w - x0).min(0.0), 0.0, w, h]) });
    let clip = json!({"kind": if is_pick(&short(&j["종류"])) { short(&j["종류"]) } else { "img".into() }, "label": short(&j["라벨"]), "img": img, "view": img.as_deref().and_then(view), "sty": if sty.as_object().map(|o| o.is_empty()).unwrap_or(true) { Value::Null } else { sty }, "dat": dat, "n": n, "m": m, "mm": mm});
    a.snap();
    let nk = a.place_clip(&clip, p, c, r);
    let t = short(&j["이름"]); if !t.is_empty() { log::forget(&[(nk.clone(), t.clone())]); a.s.tag.insert(nk.clone(), t); }
    a.render_all(); a.save();
    a.live(&nk).then_some((nk, true)) // 잠긴 페이지면 안내를 그대로 둠
}
fn p_f(v: &Value) -> f64 { v.as_f64().filter(|v| v.is_finite() && *v < 5000.0).unwrap_or(0.0) }
