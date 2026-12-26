//! 명령을 화면에 적용 (v2.6.22) — 화면이 명령을 따로 풀지 않고 코어(pas_core::cmd) 하나만 씀.
//! 그래서 AI(MCP) · 명령줄 · 화면에서 같은 명령은 같은 뜻이고, 값 검사 · 잠금도 한 곳(rules.rs)만 봄.
//! 제안 하나 = 모두 되거나 하나도 안 됨. 안 되면 까닭을 돌려주고 화면은 그대로.
//! 묶음 네 명령만 화면 것(bundle.rs)을 씀 — 화면의 「묶음 삭제」는 페이지를 바로 지우지 않고 표시만 해서 되살릴 수 있음.
use super::*;
use pas_core::{find, rules, PasDoc};

/// 받을 제안 하나
pub struct Item { pub title: String, pub who: String, pub prop: Value, pub cmds: Vec<Value>, pub pics: Vec<String> }
/// 된 것: 바꾼 말 · 실제로 적용한 명령 · 알릴 말
pub struct Done { pub said: Vec<String>, pub cmds: Vec<Value>, pub notes: Vec<String> }

/// 「명령」: 목록이거나 하나 (예전 AI 연결은 하나를 그대로 적었음)
pub fn cmds_of(v: &Value) -> Vec<Value> {
    match &v["명령"] { Value::Array(a) => a.clone(), x @ Value::Object(_) => vec![x.clone()], _ => vec![] }
}

/// 지금 화면 → 코어 문서. 도형은 「@지문」 그대로(가볍게) 두고, 제안(props)이 노린 칸과 견줄 도형만 알맹이로 (글을 견줌)
/// 이 칸들의 도형 알맹이까지 넣음 (doc_now는 도형을 이름으로만 둠)
pub fn fill_shapes(a: &App, d: &mut PasDoc, ks: impl IntoIterator<Item = String>) {
    for k in ks { if let Some(x) = a.s.dat.get(&k).filter(|x| v2614::is_shape(x)) { d.v["편집"]["dat"][&k] = pool::full(x); } }
}
pub fn doc_now(a: &App, props: &[&Value]) -> PasDoc {
    let mut ed = serde_json::to_value(&a.s).unwrap_or(json!({}));
    for k in pas_core::doc::ED_MAPS { if !ed[k].is_object() { ed[k] = json!({}); } }
    // 화면 서랍의 그림도 이름(번호)으로 찾을 수 있게
    for (id, i) in &a.imgs { if ed["그림목록"].get(id).is_none() { ed["그림목록"][id] = i.spec.clone(); } }
    let mut plan = a.plan.clone();
    for b in plan["쪽"].as_array_mut().into_iter().flatten().flat_map(|p| p["블록"].as_array_mut().into_iter().flatten()) { if let Some(d) = b["자료"].as_object_mut() { d.remove("svg"); } }
    let mut d = PasDoc { v: json!({"PAS문서": 1, "판번호": 1, "배치표": plan, "편집": ed, "통합정보": info::set_now(), "기록": []}) };
    // 이름표가 다른 칸은 어차피 견주지 않음 (find::locate) — 200~300장 문서의 모든 도형을 받지 않게
    let want: HashSet<String> = props.iter().flat_map(|p| p["칸표"].as_object().into_iter().flatten()).map(|(_, m)| sv(&m["이름표"])).collect();
    if !want.is_empty() {
        let ks: Vec<String> = a.s.dat.iter().filter(|(k, x)| v2614::is_shape(x) && want.contains(&d.tag(k))).map(|x| x.0.clone()).collect();
        for k in ks { let x = pool::full(&a.s.dat[&k]); d.v["편집"]["dat"][&k] = x; }
    }
    d
}
fn imgs(a: &App) -> Vec<(String, Value)> { a.imgs.iter().map(|(k, i)| (k.clone(), i.spec.clone())).collect() }
/// 제안을 지금 문서에 맞춤 (칸 · 쪽 · 그림 번호). 다른 문서의 제안 · 하나로 정해지지 않는 칸이면 까닭
pub fn fit(a: &App, d: &PasDoc, prop: &Value, cmds: &[Value]) -> Result<(Vec<Value>, Vec<String>), String> {
    if find::other_doc(d, &save::cur_doc_name(), prop) { return Err(format!("다른 문서(「{}」)의 제안입니다", find::doc_stem(&sv(&prop["문서"])))); }
    find::rebind(d, prop, cmds, &imgs(a))
}

/// 파일로 가리킨 그림 → 화면 서랍의 그림 번호. 서랍에 없으면 None
fn have(a: &App, sp: &Value) -> Option<String> {
    let f = sv(&sp["파일"]);
    let base = f.rsplit('/').next().unwrap_or("").to_string();
    let (same_cut, any_cut) = (|i: &Img| i.spec["쪽"] == sp["쪽"] && i.spec["자르기"] == sp["자르기"], sp["쪽"].is_null() && sp["자르기"].is_null());
    let hit = |i: &Img| sv(&i.spec["파일"]) == f || (i.added && i.file == base);
    a.imgs.iter().find(|(_, i)| hit(i) && same_cut(i)).or_else(|| if any_cut { a.imgs.iter().find(|(_, i)| hit(i)) } else { None }).map(|x| x.0.clone())
}
async fn bring(sp: &Value) -> Result<(String, bool), String> {
    if let Some(id) = with(|a| have(a, sp)).flatten() { return Ok((id, false)); }
    let f = sv(&sp["파일"]);
    if f.is_empty() || f.contains("..") || f.contains(':') || f.starts_with(['/', '\\']) { return Err(format!("그림 「{}」: 문서 폴더 안의 파일만 넣을 수 있습니다", f)); }
    if sp["추가"].as_bool() != Some(true) { return Err(format!("그림 「{}」은(는) 이 화면에 없는 그림이라 넣지 못합니다 (문서 폴더의 「그림」에 넣은 파일만 됩니다)", f)); }
    let base = f.rsplit(['/', '\\']).next().unwrap_or(&f).to_string();
    for p in [f.clone(), format!("그림/{}", base), format!("추가그림/{}", base)] {
        let Ok(b) = call("readFile", &[p.into(), false.into(), false.into()]).await else { continue };
        if b.is_null() || b.is_undefined() { continue; }
        let file = format!("{}{}_{}", (now_ms() as u64) % 1_000_000_000, rand36(), safe_name(&base));
        return save::put_image(&file, b).await.map(|id| (id, true)).ok_or(format!("그림 「{}」을(를) 열지 못했습니다 (jpg · png · webp만)", f));
    }
    Err(format!("그림 파일 「{}」을(를) 문서 폴더에서 찾지 못했습니다", f))
}
/// 적용하기 전에 새 그림을 서랍에 넣고 명령을 그 번호로 바꿈 (파일 읽기는 기다려야 해서 먼저). 하나라도 못 읽으면 그 제안은 안 함
pub async fn pics(it: &mut Item) -> Result<(), String> {
    for c in it.cmds.iter_mut() {
        if c["그림"].is_object() { let (id, new) = bring(&c["그림"]).await?; if new { it.pics.push(id.clone()); } c["그림"] = json!(id); }
        // get_mut 로만: d["칸"] 으로 찾으면 없는 열쇠가 「칸: null」로 생겨, 도형 · 표만 든 제안이 값 검사에서 떨어짐 (v2.6.26)
        for p in c.get_mut("자료").and_then(|d| d.get_mut("칸")).and_then(|x| x.as_array_mut()).into_iter().flatten() {
            if !p["그림"].is_object() || p["src"].is_string() { continue; }
            let (id, new) = bring(&p["그림"]).await?;
            if new { it.pics.push(id.clone()); }
            p["src"] = json!(id);
        }
    }
    Ok(())
}
fn drop_pics(l: &[String]) { with(|a| for id in l { a.imgs.remove(id); }); }

/// 제안 하나를 화면 상태에 적용 (그리기는 finish). 하나라도 틀리면 모두 되돌리고 까닭
fn one(it: &Item) -> Result<Done, String> {
    if pas_core::pgcmd::only(&it.cmds)? { return Err("페이지 차례는 「AI 제안」 창에서 받습니다".into()); }
    with(|a| v269::fill_tags(a)); // 이름표로 찾을 수 있게
    let none = || "화면이 준비되지 않았습니다".to_string();
    let (cmds, notes) = if it.prop.is_null() { (it.cmds.clone(), vec![]) } else { with(|a| fit(a, &doc_now(a, &[&it.prop]), &it.prop, &it.cmds)).ok_or_else(none)?? };
    let (s0, set0) = (with(|a| a.s.clone()).ok_or_else(none)?, info::set_now());
    let mut d = with(|a| doc_now(a, &[])).ok_or_else(none)?;
    let kept = serde_json::to_value(&s0).unwrap_or_default()["그림목록"].clone();
    let when = log::stamp();
    let (mut said, mut bio) = (vec![], vec![]);
    let mut run = |c: &Value| -> Result<String, String> {
        let n = sv(&c["명령"]);
        let mut c = c.clone();
        match n.as_str() {
            "묶음.빼기" | "묶음.되살리기" | "묶음.삭제" | "묶음.순서" => {
                rules::check(&d, &c, &it.who)?;
                put_info(&d.v["통합정보"]);
                let r = match n.as_str() {
                    "묶음.빼기" => bundle::state_raw(&sv(&c["묶음"]), "빼기"),
                    "묶음.되살리기" => bundle::state_raw(&sv(&c["묶음"]), "쓰기"),
                    "묶음.삭제" => bundle::delete_raw(&sv(&c["묶음"])),
                    _ => bundle::reorder_raw(&c["순서"].as_array().map(|a| a.iter().map(sv).collect::<Vec<_>>()).unwrap_or_default()),
                };
                d.v["통합정보"] = info::set_now();
                let m = pas_core::toc::said(&tocx::fix(&mut d)); // 목차 번호도 화면 차례로 (12-07)
                return r.map(|r| if m.is_empty() { r } else { format!("{} · {}", r, m) });
            }
            "목차.맞추기" => { rules::check(&d, &c, &it.who)?; let m = pas_core::toc::said(&tocx::fix(&mut d)); return Ok(if m.is_empty() { "목차 번호가 이미 맞습니다".into() } else { m }); }
            "칸.프리셋" if !c["정의"].is_object() => if let Some(p) = c["id"].as_str().and_then(preset::find) { c["정의"] = p; } else if c["id"].is_string() { return Err(format!("칸 프리셋 「{}」이(가) 이 화면에 없습니다", sv(&c["id"]))); },
            "칸.그림" if c["그림"].is_object() => match with(|a| have(a, &c["그림"])).flatten() { Some(id) => c["그림"] = json!(id), None => return Err(format!("그림 「{}」을(를) 이 화면에서 찾지 못했습니다", sv(&c["그림"]["파일"]))) },
            "칸.그림" => if let Some(g) = c["그림"].as_str() { if d.img_spec(g).is_none() { // 그림 이름 · 파일 이름으로도
                if let Some(id) = with(|a| a.imgs.iter().find(|(_, i)| !g.is_empty() && (sv(&i.spec["파일"]) == g || i.name == g || i.file == g)).map(|x| x.0.clone())).flatten() { c["그림"] = json!(id); }
            } },
            "도형.글" => { let k = find::kan(&d, &sv(&c["칸"]), find::page_num(&c["쪽"]))?; if d.v["편집"]["dat"][&k].is_object() { let f = pool::full(&d.v["편집"]["dat"][&k]); d.v["편집"]["dat"][&k] = f; } }
            _ => {}
        }
        let r = pas_core::cmd::apply(&mut d, &c, &it.who, &when)?;
        // 새 복합 칸은 빈 조각 목록으로 시작 (화면이 그릴 수 있게)
        if n == "칸.넣기" && sv(&c["종류"]) == "mix" { let k = sv(&r.result["칸"]); d.v["편집"]["dat"][&k] = json!({"종류": "복합", "칸": []}); }
        if n == "인적사항.값" { bio.push((sv(&c["키"]).trim_matches(|x| x == '{' || x == '}').to_string(), sv(&c["값"]))); }
        Ok(r.said)
    };
    let mut fail = None;
    for (i, c) in cmds.iter().enumerate() {
        match run(c) { Ok(m) => said.push(m), Err(e) => { fail = Some(if cmds.len() > 1 { format!("{}번째 「{}」: {}", i + 1, say::line(c), e) } else { e }); break; } }
    }
    if fail.is_none() {
        // 화면이 빌려 넣은 그림 목록은 도로 뺌
        let mut ed = d.v["편집"].take();
        if let Some(o) = ed.as_object_mut() { if kept.is_object() { o.insert("그림목록".into(), kept); } else { o.remove("그림목록"); } }
        match serde_json::from_value::<St>(ed) { Ok(mut s) => { pool::pack_all(&mut s.dat); s.pp = s0.pp.clone(); with(|a| a.s = s); put_info(&d.v["통합정보"]); } Err(e) => fail = Some(format!("바꾼 결과를 화면이 읽지 못했습니다 ({})", e)) }
    }
    if let Some(e) = fail { with(|a| a.s = s0); put_info(&set0); return Err(e); }
    for (k, v) in bio { pitems::value_raw(&k, &v); } // 배치표의 작가 정보 칸에도
    Ok(Done { said, cmds, notes })
}
fn put_info(v: &Value) { if info::set_now() != *v { let v = v.clone(); info::upd_set(move |s| *s = v); } }

/// 여러 제안을 차례로 — 저마다 되거나 안 되고, 화면은 끝에 한 번만 그리며 되돌리기도 한 자리 (v2.6.18 모두 받기)
pub fn run(items: Vec<Result<Item, String>>) -> Vec<Result<Done, String>> {
    let set0 = info::set_now();
    info::snap_all();
    let mut who = "AI".to_string();
    let mut out = vec![];
    for it in items {
        let it = match it { Ok(i) => i, Err(e) => { out.push(Err(e)); continue; } };
        // 도장이 사라지면 그 순간의 모습을 지난 도장에 남김 (v2.6.19)
        let seen = if it.cmds.iter().any(|c| sv(&c["명령"]) == "도장.지움") { with(|a| hist::watch(a)).flatten() } else { None };
        let r = one(&it);
        match &r {
            Ok(done) => {
                if let Some(s) = seen { hist::gone(s, if it.title.is_empty() { "명령으로 지움" } else { "제안 받음" }, &it.who, &it.title, &done.cmds); }
                let tags = with(|a| { log::follow(a); done.cmds.iter().map(|c| log::tag_of(a, None, c)).collect::<Vec<_>>() }).unwrap_or_default();
                log::push_tagged(&it.who, done.cmds.iter().map(for_log).collect(), &tags);
                who = it.who.clone();
            }
            Err(_) => drop_pics(&it.pics),
        }
        out.push(r);
    }
    if out.iter().any(|r| r.is_ok()) { finish(&who, &set0); } else { info::drop_snap(); }
    out
}
fn finish(who: &str, set0: &Value) {
    log::set_actor(who);
    with(|a| {
        a.g = G::new(&a.pan_eff()); kan::apply_pan_dom(a);
        let missing: Vec<String> = a.s.img.iter().filter(|(_, v)| v.as_ref().map(|s| !a.imgs.contains_key(s)).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
        for k in missing { a.s.img.insert(k, None); }
        a.render_all(); a.save(); kan::draw_prop(a); kan::draw_pan(a);
    });
    log::set_actor("화면");
    // 통합정보를 바꾼 명령이 있을 때만 설정표까지 다시 그림
    if info::set_now() != *set0 { info::redraw(); } else { person::paint_all(); }
}
/// 기록에는 아주 큰 그림(data 주소 · 도형)을 줄여 적음 — 브라우저 보관 자리가 제안 몇 건으로 차지 않게 (화면 기록 rec.rs와 같은 「줄임」)
fn for_log(c: &Value) -> Value {
    fn cut(v: &mut Value) -> bool {
        match v {
            Value::String(s) if s.len() > 20000 => { s.clear(); true }
            Value::Array(a) => a.iter_mut().fold(false, |n, x| cut(x) | n),
            Value::Object(o) => o.values_mut().fold(false, |n, x| cut(x) | n),
            _ => false,
        }
    }
    let mut c = c.clone();
    if cut(&mut c) { c["줄임"] = json!("큰 도형이라 기록에서는 그림을 줄임"); }
    c
}

/// 시험용: 명령 목록(JSON 배열 또는 하나)을 제안처럼 적용하고 결과를 JSON으로 (작가님이 직접 하는 것과 같은 권한)
#[wasm_bindgen]
pub fn debug_cmd(json_text: String) -> String {
    let cmds = cmds_of(&json!({"명령": serde_json::from_str::<Value>(&json_text).unwrap_or(Value::Null)}));
    match run(vec![Ok(Item { title: String::new(), who: "시험".into(), prop: Value::Null, cmds, pics: vec![] })]).remove(0) {
        Ok(d) => json!({"된것": d.said, "안된것": []}).to_string(),
        Err(e) => json!({"된것": [], "안된것": [[json_text.chars().take(80).collect::<String>(), e]]}).to_string(),
    }
}
