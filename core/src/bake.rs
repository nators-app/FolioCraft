//! PAS 문서 → 배치표 (편집을 배치표에 굳힘) — 화면 build_plan과 같은 규칙.
//! P-002(시안 만들기)가 이 배치표를 그대로 그린다. 추가 그림은 문서 「그림」 지도대로 `그림/…` 경로로 바꾼다.
use crate::doc::{fresh_edit, PasDoc, CAP_KEYS, STY_NAMED, TXT_KEYS};
use crate::util::*;
use serde_json::{json, Map, Value};

/// aspect: 그림 지정(spec) → 잘라 낸 그림의 가로/세로 비 (모르면 None — 그때는 보이는 범위를 무시함)
pub fn bake(doc: &PasDoc, aspect: &dyn Fn(&Value) -> Option<f64>) -> (Value, Vec<String>) { run(doc, Some(aspect)) }
/// 굳히되 그림의 보이는 범위는 자르기로 바꾸지 않고 칸에 「보기」로 붙임 (그림 지정은 원본 그대로).
/// 화면을 다시 펼칠 때 씀: 자르기 · 맞춤 · 위치만으로는 줄인 그림의 크기를 적을 수 없음 (v2.6.30)
pub fn bake_open(doc: &PasDoc) -> Value { run(doc, None).0 }
fn run(doc: &PasDoc, aspect: Option<&dyn Fn(&Value) -> Option<f64>>) -> (Value, Vec<String>) {
    let ed = doc.ed();
    let mut out = doc.plan().clone();
    let orig = fresh_edit(doc.plan());
    let grid = doc.grid();
    let mut log = vec![];
    let n_pages = doc.page_count();
    let edited = |k: &str| -> bool {
        if !is_orig(k) { return true; }
        ["geo", "img", "sty", "dat", "mm"].iter().any(|f| ed[*f].get(k) != orig[*f].get(k))
            || ["view", "lab", "txt", "rt"].iter().any(|f| ed[*f].get(k).is_some())
    };
    let spec_for = |k: &str, g: [i64; 4]| -> Option<Value> {
        let src = doc.img_of(k)?;
        let mut sp = doc.img_spec(&src)?;
        let o = sp.as_object_mut()?;
        let v = match ed["view"].get(k) { Some(v) if sv(&v["src"]) == src => v.clone(), _ => { if src != k { o.shift_remove("위치"); } return Some(sp); } };
        let Some(aspect) = aspect else { if src != k { o.shift_remove("위치"); } return Some(sp) };
        crate::util::turn_spec(o, v["r"].as_i64().unwrap_or(0)); // v2.6.16 칸 안 그림 돌림
        let Some(ar) = aspect(&sp).filter(|a| *a > 0.0) else { return Some(sp) };
        let o = sp.as_object_mut()?;
        // v2.6.14: 밀리미터로 정한 칸은 그 크기로 (예전엔 칸 줄 크기로 잘라 그림이 조금 어긋남)
        let (bw, bh) = match crate::doc::mm_of(&ed["mm"][k]) { Some(m) => (m[2], m[3].max(0.5)), None => (grid.ww(g[1]), grid.hh(g[3]).max(5.0)) };
        let fit = o.get("맞춤").and_then(|v| v.as_str()).unwrap_or("cover").to_string();
        let w0 = if fit == "contain" { bw.min(bh * ar) } else { bw.max(bh * ar) };
        let (z, ox, oy) = (fv(&v["z"]).max(0.01), fv(&v["ox"]), fv(&v["oy"]));
        let (w, h) = (w0 * z, w0 * z / ar);
        let (left, top) = (bw / 2.0 - ox * w, bh / 2.0 - oy * h);
        let (mut u0, mut u1, mut v0, mut v1) = (-left / w, (bw - left) / w, -top / h, (bh - top) / h);
        let inside = u0 >= -1e-3 && v0 >= -1e-3 && u1 <= 1.0 + 1e-3 && v1 <= 1.0 + 1e-3;
        u0 = u0.max(0.0); v0 = v0.max(0.0); u1 = u1.min(1.0); v1 = v1.min(1.0);
        let c: Vec<f64> = o.get("자르기").and_then(|x| x.as_array()).map(|a| a.iter().map(fv).collect()).filter(|c: &Vec<f64>| c.len() == 4).unwrap_or(vec![0.0, 0.0, 1.0, 1.0]);
        let (cw, ch) = (c[2] - c[0], c[3] - c[1]);
        let r4 = |x: f64| (x * 10000.0).round() / 10000.0;
        o.insert("자르기".into(), json!([r4(c[0] + u0 * cw), r4(c[1] + v0 * ch), r4(c[0] + u1 * cw), r4(c[1] + v1 * ch)]));
        o.shift_remove("위치");
        if inside { o.insert("맞춤".into(), json!("cover")); } else {
            o.insert("맞춤".into(), json!("contain"));
            let (wv, hv, lx, ty) = ((u1 - u0) * w, (v1 - v0) * h, left + u0 * w, top + v0 * h);
            let px = if bw - wv > 0.5 { (lx / (bw - wv) * 100.0).clamp(0.0, 100.0) } else { 50.0 };
            let py = if bh - hv > 0.5 { (ty / (bh - hv) * 100.0).clamp(0.0, 100.0) } else { 50.0 };
            o.insert("위치".into(), json!(format!("{}% {}%", px.round(), py.round())));
        }
        Some(sp)
    };
    let put_sty_dat = |k: &str, o: &mut Map<String, Value>| {
        for pk in ["배경", "글씨", "테두리", "글자꾸밈", "순서", "글모양", "테두리색", "이름보이기", "그림설명", "글자스타일", "서식글", "칸꾸밈", "mm"] { o.shift_remove(pk); }
        if let Some(m) = doc.mm(k) { o.insert("mm".into(), json!(m)); }
        if let Some(st) = ed["sty"].get(k) {
            if let Some(z) = st.get("z").and_then(|v| v.as_i64()) { o.insert("순서".into(), json!(z)); }
            let g: Map<String, Value> = TXT_KEYS.iter().filter_map(|t| st.get(*t).filter(|v| !v.is_null()).map(|v| (t.to_string(), v.clone()))).collect();
            if !g.is_empty() { o.insert("글모양".into(), Value::Object(g)); }
            for (key, pk) in [("bg", "배경"), ("fg", "글씨"), ("bd", "테두리"), ("bc", "테두리색"), ("ts", "글자스타일")] { if let Some(v) = st.get(key).filter(|v| v.is_string()) { o.insert(pk.into(), v.clone()); } }
            if st.get("lb").and_then(|v| v.as_str()) == Some("숨김") { o.insert("이름보이기".into(), json!(false)); }
            if st.get("lb").and_then(|v| v.as_str()) == Some("자리만") { o.insert("이름보이기".into(), json!("자리만")); }
            let c: Map<String, Value> = CAP_KEYS.iter().filter_map(|t| st.get(*t).filter(|v| !v.is_null()).map(|v| (t.to_string(), v.clone()))).collect();
            if !c.is_empty() { o.insert("그림설명".into(), Value::Object(c)); }
            if let Some(v) = st.get("fs").filter(|v| v.is_number()) { o.insert("글자".into(), v.clone()); o.insert("글자꾸밈".into(), json!(true)); }
            // 따로 이름이 없는 꾸밈(그림 맞춤 · 둥글기 · 투명도 · 부제 띠 · 칸 스타일 …)은 「칸꾸밈」에 그대로 — 다시 만들어도 남음 (v2.6.9)
            let rest: Map<String, Value> = st.as_object().map(|m| m.iter().filter(|(t, v)| !v.is_null() && !STY_NAMED.contains(&t.as_str()) && !TXT_KEYS.contains(&t.as_str()) && !CAP_KEYS.contains(&t.as_str())).map(|(t, v)| (t.clone(), v.clone())).collect()).unwrap_or_default();
            if !rest.is_empty() { o.insert("칸꾸밈".into(), Value::Object(rest)); }
        }
        if let Some(r) = ed["rt"].get(k).filter(|v| v.is_array()) { o.insert("서식글".into(), r.clone()); }
        match ed["dat"].get(k).filter(|v| v.is_object()) {
            Some(d) => {
                let mut d = d.clone();
                if let Some(ps) = d.get_mut("칸").and_then(|v| v.as_array_mut()) {
                    for p in ps.iter_mut() {
                        let src = p.get("src").and_then(|v| v.as_str()).map(|s| s.to_string());
                        if let Some(o2) = p.as_object_mut() { o2.shift_remove("src"); o2.shift_remove("그림"); }
                        if let Some(s) = src { if let Some(sp) = doc.img_spec(&s) { p["그림"] = sp; } }
                    }
                }
                o.insert("자료".into(), d);
            }
            None => { o.shift_remove("자료"); }
        }
    };
    let look = |k: &str| -> Option<Value> {
        let v = ed["view"].get(k).filter(|v| aspect.is_none() && v["src"].is_string() && v["src"].as_str() == doc.img_of(k).as_deref())?;
        Some(json!({"z": v["z"], "ox": v["ox"], "oy": v["oy"], "r": v["r"].as_i64().unwrap_or(0).rem_euclid(4)}))
    };
    // v2.6.14 검수 도장: 굳힌 뒤의 칸 번호로 바꿔 배치표에 함께 담음 (문서를 다시 열어도 남게)
    let stamps: Vec<Value> = ed["도장"].as_array().cloned().unwrap_or_default().into_iter().map(|mut s| {
        let k = sv(&s["칸"]);
        if !k.is_empty() { for pi in 0..n_pages { if let Some(i) = doc.page_keys(pi).iter().position(|x| *x == k) { s["칸"] = json!(format!("{}_{}", pi, i)); s["쪽"] = json!(pi); break; } } }
        s
    }).collect();
    let pages = out["쪽"].as_array_mut().unwrap();
    for (pi, pg) in pages.iter_mut().enumerate() {
        let pname = sv(&pg["이름"]);
        let mut nb: Vec<Value> = vec![];
        let blocks = pg["블록"].as_array().cloned().unwrap_or_default();
        for (bi, mut b) in blocks.into_iter().enumerate() {
            let k = format!("{}_{}", pi, bi);
            if doc.deleted(&k) { log.push(format!("{} / {} — 뺌", pname, sv(&b["label"]))); continue; }
            if !edited(&k) { nb.push(b); continue; }
            let g = doc.geo(&k).unwrap();
            let o = b.as_object_mut().unwrap();
            for (i, kk) in ["c", "n", "r", "m"].iter().enumerate() { o.insert((*kk).into(), json!(g[i])); }
            match spec_for(&k, g) { Some(sp) => { o.insert("그림".into(), sp); } None => { o.shift_remove("그림"); } }
            if let Some(l) = ed["lab"].get(&k) { o.insert("label".into(), json!(sv(l))); }
            if ed["txt"].get(&k).is_some() || ed["rt"].get(&k).is_some() { o.insert("text".into(), json!(doc.text(&k))); }
            put_sty_dat(&k, o);
            if let Some(v) = look(&k) { o.insert("보기".into(), v); }
            nb.push(b);
        }
        if let Some(adds) = ed["add"].as_object() {
            for (k, a) in adds.iter().filter(|(_, a)| a["p"].as_u64() == Some(pi as u64)) {
                if doc.deleted(k) { continue; }
                let g = doc.geo(k).unwrap_or([0, 1, 0, 1]);
                let label = doc.label(k);
                let mut b = match a["from"].as_str().filter(|f| is_orig(f)).and_then(|f| doc.block(f)) {
                    Some(x) => { let mut x = x.clone(); if let Some(o) = x.as_object_mut() { for kk in ["그림", "준비", "자료", "k", "label", "c", "n", "r", "m"] { o.shift_remove(kk); } } x }
                    None => json!({}),
                };
                for (kk, vv) in [("k", json!(sv(&a["kind"]))), ("label", json!(label)), ("c", json!(g[0])), ("n", json!(g[1])), ("r", json!(g[2])), ("m", json!(g[3]))] { b[kk] = vv; }
                let o = b.as_object_mut().unwrap();
                if ed["txt"].get(k).is_some() || ed["rt"].get(k).is_some() { o.insert("text".into(), json!(doc.text(k))); }
                put_sty_dat(k, o);
                if sv(&a["kind"]) == "mix" || ed["dat"].get(k).is_some() { let t = o.get("text").map(sv).unwrap_or_default(); o.insert("text".into(), json!(t)); }
                match spec_for(k, g) {
                    Some(sp) => { o.insert("그림".into(), sp); }
                    None => if !o.contains_key("text") { o.insert("준비".into(), json!(format!("새 칸 — {}", if ["img", "dwg"].contains(&sv(&a["kind"]).as_str()) { "그림을 넣어 주세요" } else { "글을 채워 주세요" }))); }
                }
                o.insert("새칸".into(), json!(true));
                if let Some(v) = look(k) { o.insert("보기".into(), v); }
                nb.push(b);
            }
        }
        // 이름표: 칸마다 (손보지 않은 칸도) — 다시 읽어도 같은 이름표 (v2.6.9)
        let live: Vec<String> = doc.page_keys(pi);
        for (b, k) in nb.iter_mut().zip(live.iter()) { let t = doc.tag(k); if t.is_empty() { if let Some(o) = b.as_object_mut() { o.shift_remove("이름표"); } } else { b["이름표"] = json!(t); } }
        pg["블록"] = Value::Array(nb);
        if let Some(t) = ed["tpl"].get(pi.to_string()) { pg["틀"] = json!(format!("견본: {}", sv(t))); }
        if let Some(h) = ed["hd"].get(pi.to_string()).filter(|h| h.is_object()) {
            if let Some(t) = h.get("글").filter(|t| t.is_string()) { pg["대제목"] = t.clone(); }
            pg["머리"] = h.clone();
        }
        if let Some(l) = ed["lock"].get(format!("p{}", pi)) { pg["잠금"] = l.clone(); }
    }
    let o = out.as_object_mut().unwrap();
    if stamps.is_empty() { o.shift_remove("도장"); } else { o.insert("도장".into(), Value::Array(stamps)); }
    if !ed["pan"].is_null() { o.insert("판".into(), doc.pan_eff()); }
    // 통합정보 → 배치표 (프로젝트 번호 · 이름 · 설명 · 결과, 쪽배분설정)
    let info = doc.info();
    if let Some(pi) = info["프로젝트정보"].as_object() {
        for (no, v) in pi {
            let pk = format!("P{}", no);
            if !o.get("프로젝트").map(|p| p[&pk].is_object()).unwrap_or(false) { continue; }
            for f in ["번호", "짧은이름", "설명", "결과"] { let t = sv(&v[f]); if !t.trim().is_empty() { o.get_mut("프로젝트").unwrap()[&pk][f] = json!(t); } }
        }
    }
    o.insert("쪽배분설정".into(), info.clone());
    // 뺀 묶음: 쪽에 표시 (화면 · 출력이 씀)
    let out_names: Vec<String> = info["묶음"].as_array().map(|a| a.iter().filter(|b| sv(&b["상태"]) == "빼기").map(|b| sv(&b["이름"])).collect()).unwrap_or_default();
    if !out_names.is_empty() {
        let short = |s: &str| s.split(" · ").next().unwrap_or(s).trim().to_string();
        for pg in o.get_mut("쪽").unwrap().as_array_mut().unwrap() { let b = sv(&pg["묶음"]); if out_names.iter().any(|n| *n == b || short(n) == short(&b)) { pg["묶음상태"] = json!("빼기"); } }
    }
    // 추가 그림 경로: 문서 그림 지도(「추가그림/x」 → 「그림/x」)
    let gmap = doc.v["그림"].clone();
    let fix = |sp: &mut Value| { if sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let f = sv(&sp["파일"]); if let Some(t) = gmap.get(&f).and_then(|t| t.as_str()) { sp["파일"] = json!(t); } } };
    for pg in o.get_mut("쪽").unwrap().as_array_mut().unwrap() {
        for b in pg["블록"].as_array_mut().unwrap() {
            if b["그림"].is_object() { fix(&mut b["그림"]); }
            if let Some(ps) = b.get_mut("자료").and_then(|d| d.get_mut("칸")).and_then(|c| c.as_array_mut()) { for pt in ps { if pt["그림"].is_object() { fix(&mut pt["그림"]); } } }
        }
    }
    let ver = sv(&o.get("버전").cloned().unwrap_or(Value::Null)).split(" → ").next().unwrap_or("").to_string();
    o.insert("버전".into(), json!(format!("{} → PAS 문서 {}판", ver, doc.version_no())));
    o.insert("PAS문서판".into(), json!(doc.version_no()));
    (out, log)
}
