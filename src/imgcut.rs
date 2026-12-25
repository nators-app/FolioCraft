//! v2.6.24 레이아웃 그림(JPG · PNG) → 칸: 그림 풀기 · 프리셋 폴더에 넣기 (계산은 pas_core::imgrid, 답 검사는 imgfill)
//! 명령줄 `pas 그림칸` · AI 도구 read_layout · 화면의 「그림에서 칸 나누기」가 같이 씀
use pas_core::{imgfill, imgrid, PasDoc};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// 그림 파일 → 화소. 투명한 곳은 흰색으로
pub fn pixels(p: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let e = |x: String| format!("{}: 그림을 읽지 못했습니다 ({})", p.display(), x);
    if fs::metadata(p).map_err(|x| e(x.to_string()))?.len() > 200 * 1024 * 1024 { return Err(format!("{}: 그림 파일이 너무 큽니다 (200MB까지)", p.display())); }
    let r = image::ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|x| e(x.to_string()))?;
    if r.format().is_none() { return Err(format!("{}: JPG · PNG · WEBP · BMP · TIFF 그림을 주세요", p.display())); }
    let im = r.decode().map_err(|x| e(x.to_string()))?;
    // 큰 그림은 먼저 줄여 자리를 아낌 (계산은 어차피 긴 쪽 1000화소에서)
    let im = if im.width().max(im.height()) > 3000 { im.thumbnail(3000, 3000) } else { im };
    let im = im.to_rgba8();
    let (w, h) = (im.width() as usize, im.height() as usize);
    let mut v = Vec::with_capacity(w * h * 3);
    for q in im.pixels() { let a = q[3] as u32; for i in 0..3 { v.push(((q[i] as u32 * a + 255 * (255 - a)) / 255) as u8); } }
    Ok((w, h, v))
}
/// 문서 판의 칸 자리 [x0, y0, x1, y1] 0~1
pub fn area_of(d: &PasDoc) -> [f64; 4] { let g = d.grid(); [g.ml / g.w, g.mt / g.h, (g.w - g.mr) / g.w, (g.h - g.mb) / g.h] }
/// 그림 → 칸 목록
pub fn cut(p: &Path, cols: i64, rows: i64, area: Option<[f64; 4]>) -> Result<Value, String> {
    let (w, h, v) = pixels(p)?;
    let f = imgrid::analyze(w, h, &v, cols, rows, area)?;
    let mut c = imgfill::cells(&f);
    if c["칸"].as_array().map(|a| a.is_empty()).unwrap_or(true) { return Err("그림에서 칸을 찾지 못했습니다".into()); }
    c["그림크기"] = json!([w, h]);
    Ok(c)
}

/// 칸 목록을 프리셋 폴더에 새 레이아웃으로 (파일 하나 + 목록.json 한 줄). 있는 것은 바꾸지 않음
pub fn save(dir: &Path, cells: &Value, name: &str) -> Result<Value, String> {
    let ip = dir.join(crate::preset_io::INDEX);
    let text = fs::read_to_string(&ip).map_err(|e| format!("칸 프리셋 목록을 읽지 못했습니다 ({})", e))?;
    let mut idx: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("칸 프리셋 목록이 깨져 있어 넣지 않았습니다 ({})", e))?;
    if !idx["레이아웃"].is_array() { return Err("칸 프리셋 목록에 「레이아웃」이 없어 넣지 않았습니다".into()); }
    let rows = idx["레이아웃"].as_array().cloned().unwrap_or_default();
    let base = name.trim();
    let taken = |n: &str| rows.iter().any(|r| r["이름"] == n && r["묶음"] == imgfill::BUNDLE);
    let mut name = base.to_string();
    let mut i = 2;
    while taken(&name) { name = format!("{} ({})", base, i); i += 1; }
    let when = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let folder = dir.join("레이아웃").join(imgfill::FOLDER);
    let mut id = format!("img-{}", when);
    let mut n = 2;
    while folder.join(format!("{}.json", id)).exists() || rows.iter().any(|r| r["id"] == id.as_str()) { id = format!("img-{}-{}", when, n); n += 1; }
    let p = imgfill::preset(cells, &id, &name)?;
    let say = |e: std::io::Error| format!("칸 프리셋을 저장하지 못했습니다 ({})", e);
    fs::create_dir_all(&folder).map_err(say)?;
    crate::inst::write_atomic(&folder.join(format!("{}.json", id)), p.to_string().as_bytes()).map_err(say)?;
    if !idx["묶음"].is_array() { idx["묶음"] = json!([]); }
    if let Some(b) = idx["묶음"].as_array_mut() { if !b.iter().any(|x| x["이름"] == imgfill::BUNDLE) { b.push(json!({"이름": imgfill::BUNDLE, "폴더": imgfill::FOLDER, "출처": "화면이나 명령줄에서 그림을 넣어 나눈 것"})); } }
    if let Some(l) = idx["레이아웃"].as_array_mut() { l.push(json!({"id": id, "이름": name, "종류": "쪽", "분류": p["분류"], "묶음": imgfill::BUNDLE, "파일": format!("레이아웃/{}/{}.json", imgfill::FOLDER, id)})); }
    // 있던 파일처럼 한 칸 들여쓰기
    let out: String = serde_json::to_string_pretty(&idx).map_err(|e| e.to_string())?.lines().map(|l| { let t = l.trim_start_matches(' '); format!("{}{}\n", " ".repeat((l.len() - t.len()) / 2), t) }).collect();
    crate::inst::write_atomic(&ip, out.trim_end().as_bytes()).map_err(say)?;
    Ok(p)
}

/// 칸 채우기 한 바퀴: 답이 없으면 부탁 글, 있으면 검사해 명령이나 다시 물을 글 (문서는 고치지 않음)
pub fn fill(cells: &Value, d: &PasDoc, page: usize, pages: &[usize], topic: &str, answer: Option<&Value>, kept: &Value) -> Result<Value, String> {
    imgfill::sound(cells)?;
    if page >= d.page_count() { return Err(format!("{}쪽이 없습니다 (0부터 {}까지)", page, d.page_count().saturating_sub(1))); }
    let (g, pics) = (d.grid(), imgfill::pics(d, pages));
    let Some(a) = answer else { return Ok(json!({"부탁": imgfill::ask(cells, &pics, topic, Some(&g), &[])})) };
    let a = match a { Value::String(s) => imgfill::read(s).unwrap_or(Value::Null), v => v.clone() };
    let r = imgfill::check(cells, &a, kept, &pics, Some(&g));
    if !r.bad.is_empty() {
        return Ok(json!({"맞은칸": r.kept.len(), "틀린칸": r.bad.iter().map(|b| json!({"번호": b.0, "까닭": b.1})).collect::<Vec<_>>(), "맞은답": r.kept, "부탁": imgfill::ask(cells, &pics, topic, Some(&g), &r.bad), "알림": r.notes}));
    }
    let mut mark = format!("그림칸{}", chrono::Local::now().format("%H%M%S"));
    while (0..d.page_count()).flat_map(|p| d.page_keys(p)).any(|k| d.tag(&k).starts_with(&format!("{}-", mark))) { mark.push('0'); }
    let mut notes = r.notes;
    let n = d.page_keys(page).len();
    if n > 0 { notes.push(format!("{}쪽에는 이미 칸이 {}개 있어 새 칸과 겹칩니다. 빈 페이지에 넣는 것이 좋습니다", page + 1, n)); }
    Ok(json!({"맞은칸": r.kept.len(), "틀린칸": [], "맞은답": r.kept, "명령": imgfill::commands(cells, &r.kept, page, Some(&g), &mark)?, "알림": notes}))
}

/// `pas 그림칸 <그림> …`
pub fn run(pos: &[String], get: &dyn Fn(&str) -> Option<String>, dir: &dyn Fn() -> Option<std::path::PathBuf>, doc: &dyn Fn(&Path) -> Result<PasDoc, String>) -> Result<(), String> {
    let src = pos.first().ok_or("그림을 주세요: pas 그림칸 <그림.jpg> [--문서 <문서> --쪽 <0부터>]")?;
    let read = |f: &str| -> Result<Value, String> { let t = fs::read_to_string(f).map_err(|e| format!("{}: {}", f, e))?; imgfill::read(&t).map_err(|e| format!("{}: {}", f, e)) };
    let d = get("문서").map(|p| doc(Path::new(&p))).transpose()?;
    let num = |k: &str| get(k).map(|v| v.parse::<i64>().map_err(|_| format!("--{} 에는 숫자를 주세요", k))).transpose();
    let g = d.as_ref().map(|d| d.grid());
    let cells = if src.ends_with(".json") { read(src)? } else {
        let area = if get("여백").as_deref() == Some("문서") { Some(area_of(d.as_ref().ok_or("--여백 문서 에는 --문서 도 필요합니다")?)) } else { None };
        cut(Path::new(src), num("열")?.unwrap_or(g.as_ref().map(|g| g.cols).unwrap_or(12)), num("줄")?.unwrap_or(g.as_ref().map(|g| g.rows).unwrap_or(24)), area)?
    };
    let mut out = cells.clone();
    if let Some(n) = get("이름") {
        let p = save(&dir().ok_or("칸프리셋 폴더를 찾지 못했습니다 — --프리셋 <폴더> 를 주세요")?, &cells, &n)?;
        out["저장"] = json!({"id": p["id"], "이름": p["이름"]});
    }
    if let (Some(d), Some(page)) = (&d, num("쪽")?) {
        let page = usize::try_from(page).map_err(|_| "--쪽 은 0부터입니다")?;
        let answer = get("답").map(|f| fs::read_to_string(&f).map(Value::String).map_err(|e| format!("{}: {}", f, e))).transpose()?;
        let kept = get("맞은답").map(|f| read(&f)).transpose()?.unwrap_or(Value::Null);
        let kept = if kept["맞은답"].is_object() { kept["맞은답"].clone() } else { kept };
        out["채우기"] = fill(&cells, d, page, &[], &get("내용").unwrap_or_default(), answer.as_ref(), &kept)?;
        // 부탁 글만 · 명령만 바로 쓰기 좋게
        match get("보임").as_deref() {
            Some("부탁") => { println!("{}", out["채우기"]["부탁"].as_str().unwrap_or("")); return Ok(()); }
            Some("명령") => { if !out["채우기"]["명령"].is_array() { return Err(format!("아직 틀린 칸이 있습니다: {}", out["채우기"]["틀린칸"])); } println!("{}", out["채우기"]["명령"]); return Ok(()); }
            _ => {}
        }
    }
    println!("{}", serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cells() -> Value { json!({"격자": [12, 24], "칸": [{"번호": 1, "종류": "그림", "자리": [0, 12, 0, 20]}, {"번호": 2, "종류": "제목", "자리": [0, 12, 20, 4]}]}) }
    #[test]
    fn saved_like_the_others() {
        let d = std::env::temp_dir().join(format!("pas_imgcut_{}", std::process::id())).join("칸프리셋");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("목록.json"), "\u{feff}{\n \"PAS칸프리셋목록\": 1,\n \"설명\": \"설명\",\n \"묶음\": [],\n \"레이아웃\": []\n}").unwrap();
        let a = save(&d, &cells(), "큰 그림").unwrap();
        let b = save(&d, &cells(), "큰 그림").unwrap();
        assert_ne!(a["id"], b["id"]); assert_eq!(b["이름"], "큰 그림 (2)");
        let l = crate::preset_io::load(&d, false).unwrap();
        assert_eq!((l.items.len(), l.bundles.len(), l.notes.len()), (2, 1, 0), "{:?}", l.notes);
        assert_eq!(l.items[0]["슬롯"], json!([["img", 0, 12, 0, 20], ["txt", 0, 12, 20, 4]]));
        assert!(fs::read_to_string(d.join("목록.json")).unwrap().contains("\"설명\": \"설명\""));
        fs::write(d.join("목록.json"), "{깨짐").unwrap();
        assert!(save(&d, &cells(), "x").is_err());
        assert_eq!(fs::read_to_string(d.join("목록.json")).unwrap(), "{깨짐");
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
}
