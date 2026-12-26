//! 자동 저장 10칸의 목록 (열기 창 · 메뉴 「최근 파일 열기」).
//! 브라우저의 차례표로 바로 그리고, 폴더에 있는 것은 뒤에서 견줘 같으면 한 줄, 다르면 두 줄로 보임.
//! 문서 이름과 페이지 수는 폴더 파일을 읽어야 알 수 있으므로 그다음에 칸마다 채움 (파일이 크거나 폴더가 느려도 창은 바로 뜸)
use super::*;
use super::words as w;
use std::cell::Cell;

const KEY: &str = "auto:";
const N: i64 = save::AUTO_N as i64;
/// 한 칸에 브라우저 것과 폴더 것이 있을 수 있음. 같으면 Both 한 줄, 다르면 Here와 Folder 두 줄 (시계만 보고 한쪽을 숨기지 않음)
#[derive(Clone, Copy, PartialEq, Debug)]
enum From { Both, Folder, Here }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Read { Yet, Done, /// 읽지 못함 (다시 물음)
    Miss, /// 파일이 깨짐
    Bad }
/// t = 보일 때, id = 브라우저 것의 때, ft = 폴더 파일의 때 (목록에서 본 그것인지 견줌)
#[derive(Clone, PartialEq, Debug)]
struct Row { t: f64, id: f64, ft: f64, name: String, n: i64, pages: i64, from: From, read: Read, made: String }
#[derive(Clone, Copy, PartialEq)]
enum Folder { Wait, Seen, Fail }
#[derive(Default)]
struct List { next: i64, m: BTreeMap<i64, Vec<Row>> }
thread_local! {
    static LIST: RefCell<List> = RefCell::new(List::default());
    static FOLDER: Cell<Folder> = const { Cell::new(Folder::Wait) };
    /// 새로 읽기 시작할 때마다 하나씩: 앞서 읽던 것이 늦게 와 덮지 않게
    static GEN: Cell<u32> = const { Cell::new(0) };
}
impl Row {
    /// 폴더 파일에서 더 읽어야 하나 (폴더 것은 이름 · 페이지 수, 같은 것이면 옛 버전이 적지 않은 페이지 수)
    fn ask(&self) -> bool { self.ft > 0.0 && matches!(self.read, Read::Yet | Read::Miss) && (self.from == From::Folder || self.pages < 0) }
    fn same(&self, o: &Row) -> bool { (self.from == From::Folder) == (o.from == From::Folder) && self.id == o.id && (self.from == From::Here || o.from == From::Here || self.ft == o.ft) }
}
fn get(x: &JsValue, k: &str) -> JsValue { Reflect::get(x, &k.into()).unwrap_or(JsValue::NULL) }
fn num(x: &JsValue, k: &str) -> f64 { get(x, k).as_f64().unwrap_or(0.0) }
fn row(x: &JsValue, from: From) -> Row {
    let meta: Value = get(x, "meta").as_string().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let t = num(x, "t");
    Row { t, id: if from == From::Folder { 0.0 } else { t }, ft: num(x, "ft"), name: sv(&meta["바탕이름"]), n: meta["손본칸"].as_i64().unwrap_or(-1), pages: meta["페이지"].as_i64().unwrap_or(-1), from, read: Read::Yet, made: String::new() }
}
fn items(r: &JsValue) -> Vec<(i64, JsValue)> { let l = get(r, "items"); if !Array::is_array(&l) { return vec![]; } Array::from(&l).iter().map(|x| (num(&x, "slot") as i64, x)).collect() }
/// 앞서 읽어 둔 이름과 페이지 수를 같은 것에 이어 씀
fn carry(new: &mut Row, old: &[Row]) {
    let Some(o) = old.iter().find(|o| new.same(o)) else { return };
    if new.pages < 0 { new.pages = o.pages; }
    if new.name.is_empty() { new.name = o.name.clone(); }
    if new.from == o.from { new.read = o.read; new.made = o.made.clone(); new.t = o.t; }
}
/// 폴더 파일에서 읽은 것을 줄에 담음 (None = 읽지 못함: 깨진 것이 아니므로 다시 물음)
fn fill(r: &mut Row, info: Option<&Value>) {
    let Some(v) = info else { r.read = Read::Miss; return };
    if v["bad"] == true { r.read = Read::Bad; if r.from != From::Folder { r.pages = 0; } return; }
    r.read = Read::Done;
    r.pages = v["pages"].as_i64().unwrap_or(0);
    if r.name.is_empty() { r.name = sv(&v["name"]); }
    r.made = sv(&v["made"]);
}
/// 문서에 적힌 「고친때」(YYYYMMDD-HHMMSS). 폴더 파일의 때는 옮기거나 시계가 틀리면 달라지므로 보일 때는 이것
fn made_t(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if b.len() != 15 || b[8] != b'-' || !b.iter().enumerate().all(|(i, c)| i == 8 || c.is_ascii_digit()) { return None; }
    let g = |a: usize, z: usize| s[a..z].parse::<i32>().unwrap_or(0);
    let t = js_sys::Date::new_with_year_month_day_hr_min_sec(g(0, 4) as u32, g(4, 6) - 1, g(6, 8), g(9, 11), g(11, 13), g(13, 15)).get_time();
    t.is_finite().then_some(t)
}

/// 새로 읽음: 브라우저 것까지는 기다리고, 폴더 것은 뒤에서 (ms = 큰 파일을 읽기 앞서 쉬는 때)
pub async fn refresh(ms: i32) {
    let g = GEN.with(|x| { x.set(x.get() + 1); x.get() });
    if let Ok(r) = call("autoList", &[]).await {
        if GEN.with(|x| x.get()) != g { return; }
        LIST.with(|l| {
            let mut l = l.borrow_mut();
            if FOLDER.with(|f| f.get()) != Folder::Seen { l.next = num(&r, "next") as i64; }
            for (i, x) in items(&r) {
                let new = row(&x, From::Both); // 폴더와 견주기 전에는 출처를 적지 않음
                let v = l.m.entry(i).or_default();
                if v.iter().any(|o| o.from != From::Folder && o.id == new.id) { continue; }
                v.retain(|o| o.from == From::Folder);
                v.insert(0, new);
            }
        });
        paint();
    }
    spawn_local(folder(g, ms));
}
async fn folder(g: u32, ms: i32) {
    let live = || GEN.with(|x| x.get()) == g;
    let r = call("autoMix", &[]).await.ok();
    if !live() { return; }
    let Some(r) = r else { FOLDER.with(|f| f.set(Folder::Fail)); paint(); return };
    let seen = get(&r, "seen").is_truthy();
    FOLDER.with(|f| f.set(if seen || !pg::server() { Folder::Seen } else { Folder::Fail }));
    if seen || !pg::server() {
        LIST.with(|l| {
            let mut l = l.borrow_mut();
            let mut m: BTreeMap<i64, Vec<Row>> = BTreeMap::new();
            for (i, x) in items(&r) {
                let mut new = row(&x, match get(&x, "from").as_string().as_deref() { Some("folder") => From::Folder, Some("browser") if seen => From::Here, _ => From::Both });
                if let Some(o) = l.m.get(&i) { carry(&mut new, o); }
                m.entry(i).or_default().push(new);
            }
            *l = List { next: num(&r, "next") as i64, m };
        });
    }
    paint();
    if ms > 0 { save::wait(ms).await; if !live() { return; } }
    // 읽지 못한 것은 조금 쉬었다 다시 (그래도 안 되면 다음에 창을 열 때)
    for rest in [2000, 6000, 15000, 0] {
        read_all(g).await;
        if !live() || rest == 0 || !LIST.with(|l| l.borrow().m.values().flatten().any(|r| r.ask())) { break; }
        save::wait(rest).await;
        if !live() { return; }
    }
}
/// 이름과 페이지 수: 새것부터 세 개씩. 한 칸이 느려도 나머지가 막히지 않게
async fn read_all(g: u32) {
    let mut todo: Vec<(i64, f64)> = LIST.with(|l| l.borrow().m.iter().flat_map(|(i, v)| v.iter().filter(|r| r.ask()).map(|r| (*i, r.ft))).collect());
    todo.sort_by(|a, b| a.1.total_cmp(&b.1));
    let todo = std::rc::Rc::new(RefCell::new(todo));
    let run = Array::new();
    for _ in 0..3 {
        let todo = todo.clone();
        run.push(&wasm_bindgen_futures::future_to_promise(async move { read_some(g, todo).await; Ok(JsValue::NULL) }));
    }
    let _ = JsFuture::from(Promise::all(&run)).await;
}
async fn read_some(g: u32, todo: std::rc::Rc<RefCell<Vec<(i64, f64)>>>) {
    loop {
        let Some((i, ft)) = todo.borrow_mut().pop() else { return };
        let v: Option<Value> = call("autoInfo", &[JsValue::from_f64(i as f64), JsValue::from_f64(ft)]).await.ok().and_then(|v| v.as_string()).and_then(|s| serde_json::from_str(&s).ok());
        if GEN.with(|x| x.get()) != g { return; }
        let twin = LIST.with(|l| {
            let mut l = l.borrow_mut();
            let v2 = l.m.get_mut(&i)?;
            for r in v2.iter_mut().filter(|r| r.ft == ft) { fill(r, v.as_ref()); if r.from == From::Folder { if let Some(t) = made_t(&r.made) { r.t = t; } } }
            let made = v2.iter().find(|r| r.from == From::Folder && r.read == Read::Done && !r.made.is_empty())?.made.clone();
            v2.iter().find(|r| r.from == From::Here).map(|h| (h.id, made))
        });
        paint();
        // 두 줄의 내용이 사실은 같으면 한 줄로
        let Some((id, made)) = twin else { continue };
        let same = call("autoSame", &[JsValue::from_f64(i as f64), JsValue::from_f64(id), JsValue::from_f64(ft), made.into()]).await.map(|v| v.is_truthy()).unwrap_or(false);
        if GEN.with(|x| x.get()) != g { return; }
        if !same { continue; }
        LIST.with(|l| if let Some(v) = l.borrow_mut().m.get_mut(&i) {
            let pages = v.iter().find(|r| r.from == From::Folder).map(|r| r.pages).unwrap_or(-1);
            v.retain(|r| r.from != From::Folder);
            for r in v.iter_mut() { r.from = From::Both; r.ft = ft; r.read = Read::Done; if r.pages < 0 { r.pages = pages; } }
        });
        paint();
    }
}

fn tag(r: &Row) -> (&'static str, &'static str) { match r.from { From::Both => ("", ""), From::Folder => (w::AUTO_FOLDER, w::AUTO_FOLDER_TIP), From::Here => (w::AUTO_HERE, w::AUTO_HERE_TIP) } }
/// 한 칸의 줄들 (둘이면 새것이 위)
fn html(i: i64, v: &[Row], next: bool, f: Folder) -> String {
    let mut v: Vec<&Row> = v.iter().collect();
    v.sort_by(|a, b| b.t.total_cmp(&a.t));
    if v.is_empty() { return line(i, None, next, f); }
    v.iter().enumerate().map(|(k, r)| line(i, Some(r), next && k == 0, f)).collect()
}
fn line(i: i64, r: Option<&Row>, next: bool, f: Folder) -> String {
    let nx = if next { format!("<em>{}</em>", w::AUTO_NEXT) } else { String::new() };
    let off = |s: &str, tip: &str| format!(r#"<div class="ld off" title="{}"><b>{}</b><span>{}</span>{}</div>"#, tip, i, s, nx);
    match r {
        None => off(match f { Folder::Wait => w::AUTO_LOOK, Folder::Seen => w::AUTO_VOID, Folder::Fail => w::AUTO_NOFOLDER }, ""),
        Some(r) if r.from == From::Folder && r.read == Read::Bad => off(&format!("{}<small>{} · {}</small>", w::AUTO_BAD, save::hm(r.t), tag(r).0), w::AUTO_BAD_TIP),
        Some(r) => {
            let miss = r.from == From::Folder && r.read == Read::Miss;
            let (from, tip) = if miss { (tag(r).0, w::AUTO_MISS_TIP) } else { tag(r) };
            let name = if miss { w::AUTO_MISS.to_string() } else if r.name.is_empty() && r.ask() { w::AUTO_BUSY.to_string() } else { esc(docname::stem(&r.name)) };
            let small = [from.to_string(), name].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            format!(r#"<div class="ld" data-slot="{0}" data-from="{1:?}" title="{2}"><b>{0}</b><span>{3}<small>{4}</small></span>{5}<button class="go">열기</button></div>"#, i, r.from, tip, w::auto_when(&save::hm(r.t), r.pages, r.n), small, nx)
        }
    }
}
use pas_core::docname;
/// 열기 창이 떠 있으면 달라진 줄만 바꿔 그림
fn paint() {
    let Some(b) = q("#ldList").filter(|_| q("#loadPop.on").is_some()) else { return };
    let f = FOLDER.with(|f| f.get());
    let rows: Vec<String> = LIST.with(|l| { let l = l.borrow(); (1..=N).map(|i| html(i, l.m.get(&i).map(|v| v.as_slice()).unwrap_or(&[]), i == l.next, f)).collect() });
    if b.child_element_count() != N as u32 { b.set_inner_html(&"<div class=\"lds\"></div>".repeat(N as usize)); }
    for (i, h) in rows.iter().enumerate() {
        let Some(e) = b.children().item(i as u32) else { continue };
        if e.inner_html() == *h || data(&e, "h") == *h { continue; }
        let at = doc().active_element().map(|a| e.contains(Some(&a))).unwrap_or(false);
        e.set_attribute("data-h", h).ok();
        e.set_inner_html(h);
        if at { if let Some(x) = e.query_selector(".go").ok().flatten() { let _ = he(&x).focus(); } }
    }
}
/// 열기 창을 열 때: 아는 것을 바로 그리고 새로 읽음
pub fn show() { paint(); spawn_local(refresh(0)); }

/// 메뉴표의 `@자동저장` 자리 (새것이 위)
pub fn rows() -> Vec<(String, String, bool)> {
    let mut v: Vec<(i64, Row)> = LIST.with(|l| l.borrow().m.iter().flat_map(|(i, v)| v.iter().map(|r| (*i, r.clone()))).collect());
    v.sort_by(|a, b| b.1.t.total_cmp(&a.1.t));
    if v.is_empty() { return vec![(format!("{KEY}0"), w::AUTO_NONE.into(), false)]; }
    v.into_iter().map(|(i, r)| {
        let (when, folder) = (save::hm(r.t), r.from == From::Folder);
        let bad = folder && r.read == Read::Bad;
        let s = if bad { w::auto_line(i, &when, "", w::AUTO_BAD) } else { w::auto_line(i, &w::auto_when(&when, r.pages, r.n), if r.name.is_empty() && r.ask() { w::AUTO_BUSY } else { &r.name }, tag(&r).0) };
        (format!("{KEY}{}{}", if bad { -i } else { i }, if folder && !bad { "f" } else { "" }), s, false)
    }).collect()
}
/// 그 줄을 고름. 내 줄이 아니면 거짓
pub fn pick(k: &str) -> bool {
    let Some(k) = k.strip_prefix(KEY) else { return false };
    let Some(i) = k.trim_end_matches('f').parse::<i64>().ok() else { return false };
    if i > 0 { spawn_local(open(i, k.ends_with('f'))); } else if i < 0 { toast(w::AUTO_BAD_TIP); }
    true
}
/// 누른 줄 (열기 창)
pub fn click(row: &Element) { spawn_local(open(data(row, "slot").parse().unwrap_or(0), data(row, "from") == "Folder")); }
/// 목록에 보인 그것을 엶. 그사이 바뀌었으면 열지 않고 알림
async fn open(slot: i64, folder: bool) {
    let i = JsValue::from_f64(slot as f64);
    let r = LIST.with(|l| l.borrow().m.get(&slot).and_then(|v| v.iter().find(|r| (r.from == From::Folder) == folder).cloned()));
    let Some(r) = r else { toast(w::AUTO_GONE); return };
    let got = if folder { call("autoGetFile", &[i, JsValue::from_f64(r.ft)]).await } else { call("autoGet", &[i, JsValue::from_f64(r.id)]).await };
    let got = got.unwrap_or(JsValue::NULL);
    let say = match (got.as_string(), got.as_f64()) {
        (Some(s), _) if !s.is_empty() => { resume::open_auto(slot as f64, s).await; return; }
        (Some(_), _) => w::AUTO_MOVED,
        (_, Some(n)) if n > 0.0 => w::AUTO_NOLOOK,
        (_, Some(_)) => w::AUTO_GONE,
        _ if folder => w::AUTO_BAD_TIP,
        _ => w::AUTO_GONE,
    };
    toast(say);
    refresh(0).await;
}
pub fn wire() {
    let s = create("style", ""); s.set_text_content(Some(CSS)); doc().head().unwrap().append_child(&s).ok();
    spawn_local(refresh(3000)); // 켜는 동안에는 큰 파일을 읽지 않음
    listen::<web_sys::Event>(win().as_ref(), "focus", None, |_| spawn_local(refresh(0))); // 다른 창에서 남긴 것도
}
/// 이름이 늦게 채워져도 줄 높이가 그대로
const CSS: &str = "#ldList .ld{min-height:44px;box-sizing:border-box}";

#[cfg(test)]
mod tests {
    use super::*;
    fn r(ft: f64, from: From) -> Row { let t = if from == From::Folder { ft } else { 3.0 }; Row { t, id: if from == From::Folder { 0.0 } else { t }, ft, name: String::new(), n: -1, pages: -1, from, read: Read::Yet, made: String::new() } }
    #[test] fn unread_is_not_broken() {
        let mut a = r(5.0, From::Folder);
        fill(&mut a, None);
        assert!(a.read == Read::Miss && a.ask());
        let mut b = r(5.0, From::Folder); carry(&mut b, &[a]); assert!(b.ask()); // 다음에 다시 물음
        fill(&mut b, Some(&json!({"name": "가.folc", "pages": 6, "made": "20261226-102030"})));
        assert!(b.read == Read::Done && b.pages == 6 && !b.ask());
        let mut c = r(5.0, From::Folder);
        fill(&mut c, Some(&json!({"bad": true})));
        assert!(c.read == Read::Bad && !c.ask());
    }
    #[test] fn carried_only_to_the_same_one() {
        let mut a = r(5.0, From::Folder);
        fill(&mut a, Some(&json!({"name": "가.folc", "pages": 6})));
        let mut b = r(5.0, From::Folder); carry(&mut b, &[r(0.0, From::Here), a.clone()]); assert_eq!(b, a);
        let mut c = r(6.0, From::Folder); carry(&mut c, &[a.clone()]); assert!(c.ask()); // 새로 쓴 파일
        let mut d = r(0.0, From::Here); carry(&mut d, &[a]); assert!(d.name.is_empty()); // 브라우저 것은 다른 것
    }
}
