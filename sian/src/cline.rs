//! v2.6.17 명령어 창 — 작가 12-24: 「캐드처럼 명령어 창을 둬서 … 떼었다 붙였다 할수 있는 형태로 하단에 위치하고 별도로 마우스 줄을 가져다 대지 않더라도
//!   … 자동으로 우선 선택되서 명령어줄에 명령어 입력이 가능하게」「내가 원하는건 캐드창이지 캐드의 명령어가 아님」
//! - 명령 하나 = 이름(*ID) + 물음 몇 개. 다음에 무엇을 물을지는 ask()가, 다 모이면 run()이 일을 함 (모양을 바꾸는 일은 draw.rs)
//! - 짧은 글쇠 · 한글 이름은 PAS_명령어표.txt에서 옴 (실행 파일 옆. 없는 명령은 안에 든 기본 표로)
//! - 입력 줄은 늘 글자를 받을 준비가 되어 있고, 비어 있을 때의 단축키(Ctrl+Z · Delete · 화살표 …)는 원래 자리로 넘겨 줌
use super::*;
use super::cwords as c;
use std::cell::Cell;

const BASE: &str = include_str!("../../v9/PAS_명령어표.txt");
#[derive(Clone, Debug, PartialEq)]
pub struct Cmd { pub id: String, pub keys: Vec<String>, pub name: String, pub help: String, pub group: String }
#[derive(Clone, Debug)]
enum Ask {
    Sel(usize),
    /// 적는 값 (물음, 고를 것, 그냥 Enter 때 값, 띄어쓰기도 글자로)
    Val(&'static str, Vec<(String, String, String)>, Option<String>, bool),
    /// 점 (물음, 앞 점, 끄는 동안 그림)
    Pt(&'static str, Option<(usize, [f64; 2])>, &'static str),
    /// 등간격 복사의 미리보기 (숫자 = 간격 · G = 그리드)
    Step,
    Blk(&'static str), Pan, Tool, Do,
}
struct Run { id: String, v: Vec<String>, ask: Ask, ok: bool }
thread_local! {
    static CMDS: RefCell<Vec<Cmd>> = const { RefCell::new(Vec::new()) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static AGAIN: RefCell<Option<(String, Vec<String>)>> = const { RefCell::new(None) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static HIST: RefCell<(Vec<String>, usize)> = const { RefCell::new((Vec::new(), 0)) };
    static PICK: Cell<usize> = const { Cell::new(0) };
    static FILE: RefCell<String> = const { RefCell::new(String::new()) };
    /// 누른 자리 (화면 x, y, 페이지, 붙은 점) — 끌어서 두 점을 한 번에
    static DOWN: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static SPT: Cell<f64> = const { Cell::new(0.0) };
    static IME: Cell<(bool, f64)> = const { Cell::new((false, 0.0)) };
    static GRAB: Cell<Option<(f64, f64, f64, f64, bool)>> = const { Cell::new(None) };
    /// 줄 수를 끌어 바꾸는 중: 누른 높이 · 그때 줄 수 · 한 줄 높이(화면 px)
    static ROWS: Cell<Option<(f64, usize, f64)>> = const { Cell::new(None) };
}

// ───────────────────────── 명령어 표 ─────────────────────────
/// 표 글 → (명령, 못 읽은 줄)
pub fn parse(text: &str, known: &[Cmd]) -> (Vec<Cmd>, Vec<String>) {
    let (mut out, mut bad, mut group): (Vec<Cmd>, Vec<String>, String) = (vec![], vec![], String::new());
    for (i, l) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let t = l.trim();
        if t.is_empty() { continue; }
        if let Some(r) = t.strip_prefix(';') { let r = r.trim(); if r.starts_with('[') && r.ends_with(']') { group = r[1..r.len() - 1].to_string(); } continue; }
        let (body, help) = t.split_once(';').unwrap_or((t, ""));
        let f: Vec<&str> = body.split(',').map(|x| x.trim()).collect();
        let id = f.get(1).and_then(|x| x.strip_prefix('*')).map(|x| x.trim().to_uppercase()).unwrap_or_default();
        if f.len() < 2 || f[0].is_empty() || id.is_empty() || f[0].contains(' ') { bad.push(c::bad_line(i + 1, c::WHY_FORM)); continue; }
        let base = known.iter().find(|k| k.id == id);
        if !known.is_empty() && base.is_none() { bad.push(c::bad_line(i + 1, &c::why_unknown(&id))); continue; }
        let key = f[0].to_uppercase();
        if let Some(o) = out.iter().find(|k| k.keys.contains(&key)) { if o.id != id { bad.push(c::bad_line(i + 1, &c::why_dup(&key, &o.id))); } continue; }
        if let Some(o) = out.iter_mut().find(|k| k.id == id) { o.keys.push(key); continue; }
        let name = f.get(2).filter(|n| !n.is_empty()).map(|n| n.to_string()).or(base.map(|b| b.name.clone())).unwrap_or(id.clone());
        let help = if help.trim().is_empty() { base.map(|b| b.help.clone()).unwrap_or_default() } else { help.trim().to_string() };
        out.push(Cmd { id, keys: vec![key], name, help, group: base.map(|b| b.group.clone()).unwrap_or(group.clone()) });
    }
    // 표에 없는 명령은 기본 글쇠로 (글쇠를 다른 명령이 쓰고 있으면 이름으로만)
    for b in known { if !out.iter().any(|o| o.id == b.id) { let mut b = b.clone(); b.keys.retain(|k| !out.iter().any(|o| o.keys.contains(k))); out.push(b); } }
    if !known.is_empty() { out.sort_by_key(|o| known.iter().position(|k| k.id == o.id).unwrap_or(999)); }
    (out, bad)
}
pub fn base() -> Vec<Cmd> { parse(BASE, &[]).0 }
fn cmds() -> Vec<Cmd> { CMDS.with(|x| x.borrow().clone()) }
pub fn name_of(id: &str) -> &'static str {
    // 화면 문구에 쓰는 이름 — 표가 바뀔 때만 새로 만들므로 새지 않음
    thread_local! { static N: RefCell<HashMap<String, &'static str>> = RefCell::new(HashMap::new()); }
    let nm = CMDS.with(|x| x.borrow().iter().find(|k| k.id == id).map(|k| k.name.clone())).unwrap_or(id.to_string());
    N.with(|m| *m.borrow_mut().entry(format!("{}\u{1}{}", id, nm)).or_insert_with(|| Box::leak(nm.into_boxed_str())))
}
/// 한글 자판 상태로 친 글 → 영문 글쇠 (채 → co)
pub fn to_eng(s: &str) -> String {
    const CHO: [&str; 19] = ["r", "R", "s", "e", "E", "f", "a", "q", "Q", "t", "T", "d", "w", "W", "c", "z", "x", "v", "g"];
    const JUNG: [&str; 21] = ["k", "o", "i", "O", "j", "p", "u", "P", "h", "hk", "ho", "hl", "y", "n", "nj", "np", "nl", "b", "m", "ml", "l"];
    const JONG: [&str; 28] = ["", "r", "R", "rt", "s", "sw", "sg", "e", "f", "fr", "fa", "fq", "ft", "fx", "fv", "fg", "a", "q", "qt", "t", "T", "d", "w", "c", "z", "x", "v", "g"];
    // 호환 자모 ㄱ(3131)~ㅎ(314E), ㅏ(314F)~ㅣ(3163)
    const CON: [&str; 30] = ["r", "R", "rt", "s", "sw", "sg", "e", "E", "f", "fr", "fa", "fq", "ft", "fx", "fv", "fg", "a", "q", "Q", "qt", "t", "T", "d", "w", "W", "c", "z", "x", "v", "g"];
    s.chars().map(|ch| {
        let u = ch as u32;
        match u {
            0xAC00..=0xD7A3 => { let i = (u - 0xAC00) as usize; format!("{}{}{}", CHO[i / 588], JUNG[i % 588 / 28], JONG[i % 28]) }
            0x3131..=0x314E => CON[(u - 0x3131) as usize].to_string(),
            0x314F..=0x3163 => JUNG[(u - 0x314F) as usize].to_string(),
            _ => ch.to_string(),
        }
    }).collect()
}
/// 적은 글에 맞는 명령들 — 글쇠가 꼭 맞는 것부터
pub fn find(cs: &[Cmd], t: &str) -> Vec<Cmd> {
    let raw = t.trim().replace(' ', "").to_lowercase();
    if raw.is_empty() { return vec![]; }
    let eng = to_eng(t.trim()).to_uppercase();
    let eng = if eng == "COMPONANT" { "COMPONENT".into() } else { eng };
    let mut v: Vec<(usize, usize, &Cmd)> = cs.iter().enumerate().filter_map(|(i, k)| {
        let nm = k.name.replace(' ', "").to_lowercase();
        let r = if k.keys.contains(&eng) { 0 } else if k.id == eng || nm == raw { 1 } else if k.keys.iter().any(|x| x.starts_with(&eng)) { 2 } else if nm.starts_with(&raw) { 3 } else if k.id.starts_with(&eng) { 4 } else if nm.contains(&raw) { 5 } else { return None };
        Some((r, i, k))
    }).collect();
    v.sort_by_key(|x| (x.0, x.1));
    v.into_iter().map(|x| x.2.clone()).collect()
}
fn load(text: &str, first: bool) {
    let b = base();
    let (v, bad) = if text.trim().is_empty() { (b, vec![]) } else { parse(text, &b) };
    CMDS.with(|x| *x.borrow_mut() = v);
    for l in bad { say(&l); }
    if !first { say(c::FILE_NEW); }
}
/// 실행 파일 옆의 표를 읽음 (바뀌었을 때만)
fn reload() {
    if !pg::server() { return; }
    spawn_local(async {
        let Some(t) = call("cmdsGet", &[]).await.ok().and_then(|v| v.as_string()) else { return };
        let old = FILE.with(|f| f.replace(t.clone()));
        if old != t { load(&t, old.is_empty()); }
    });
}

// ───────────────────────── 값 읽기 ─────────────────────────
pub fn num(s: &str) -> Option<f64> {
    let t = s.trim().trim_end_matches("mm").trim_end_matches("pt").trim_end_matches('°').trim();
    if let Some(p) = t.strip_suffix('%') { return p.trim().parse::<f64>().ok().filter(|v| v.is_finite()); }
    if let Some((a, b)) = t.split_once('/') { let (a, b): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?); return if b == 0.0 { None } else { Some(a / b) }; }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}
/// 「20,0」 「@20,0」 「20x10」 「50<30」(길이<각도) 「20」
pub fn pair(s: &str) -> Option<[f64; 2]> {
    let t = s.trim().trim_start_matches('@');
    if let Some((d, g)) = t.split_once('<') { let (d, g) = (num(d)?, num(g)?.to_radians()); return Some([d * g.cos(), -d * g.sin()]); }
    if let Some((x, y)) = t.split_once([',', 'x', 'X', '×', ' ']) { return Some([num(x)?, num(y)?]); }
    Some([num(t)?, f64::NAN])
}
fn pt_of(s: &str) -> Option<(usize, [f64; 2])> { let mut f = s.strip_prefix('@')?.split(','); Some((f.next()?.parse().ok()?, [f.next()?.parse().ok()?, f.next()?.parse().ok()?])) }
fn pt_str(p: usize, m: [f64; 2]) -> String { format!("@{},{:.3},{:.3}", p, m[0], m[1]) }
fn opts(o: &[c::Opt]) -> Vec<(String, String, String)> { o.iter().map(|x| (x.0.to_string(), x.1.to_string(), x.2.to_string())).collect() }
fn pick_opt(o: &[(String, String, String)], t: &str) -> Option<String> {
    let e = to_eng(t.trim());
    o.iter().find(|x| x.0.eq_ignore_ascii_case(&e) || x.1 == t.trim() || (x.2.eq_ignore_ascii_case(&e) && !x.2.is_empty())).map(|x| x.2.clone())
}

// ───────────────────────── 명령마다 물을 것 ─────────────────────────
fn need(id: &str) -> usize {
    match id {
        "SAMEKIND" | "SAMEFILL" | "SAMETEXT" | "COPY" | "COPYSAME" | "COPYSTEP" | "COPYCLIP" | "CUTCLIP" | "MOVE" | "ARRAY" | "AGAIN" | "ERASE" | "SIZE" | "SCALE" | "ROTATE" | "MIRROR" | "FIT" | "FITFRAME" | "FITPAGE" | "GRID" | "ALIGN" | "ORDER" | "LOCK" | "SHAPE"
        | "COLOR" | "STROKE" | "CORNER" | "OPACITY" | "MATCH" | "MATCHPASTE" | "EYEDROPPER" | "MARKDOWN" | "FONT" | "PARA" | "FONTSIZE" | "TEXTCOLOR" | "BOLD" | "ITALIC" | "UNDERLINE" | "TRACKING" | "LEADING" | "JUSTIFY" | "VALIGN" | "INSET" | "EXPLODE" | "COMPONENT" => 1,
        "DISTRIBUTE" | "GAP" | "SAMESIZE" | "GROUP" => 2,
        _ => 0,
    }
}
fn mine(a: &App) -> Vec<(String, String, String)> { a.cat.iter().enumerate().filter_map(|(i, p)| p.user.as_ref().map(|u| (i, p, u))).map(|(_, p, u)| (String::new(), p.name.clone(), u.clone())).collect() }
fn ask(id: &str, v: &[String], ok: bool) -> Ask {
    let n = with(|a| multi::targets(a).len()).unwrap_or(0);
    if need(id) > 0 && !ok && n < need(id) { return Ask::Sel(need(id)); }
    let val = |m: &'static str, d: Option<&str>| Ask::Val(m, vec![], d.map(|x| x.to_string()), false);
    let opt = |m: &'static str, o: &[c::Opt], d: Option<&str>| Ask::Val(m, opts(o), d.map(|x| x.to_string()), false);
    let from = |i: usize| v.get(i).and_then(|s| pt_of(s));
    let sel0 = || with(|a| multi::targets(a).first().map(|k| v269::seen(a, k))).flatten();
    match (id, v.len()) {
        ("COPY", 0) => opt(c::COPYQ, c::O_CP, Some("plain")),
        ("COPY", 1) if v[0] == "base" => Ask::Pt(c::BASE_COPY, None, "dot"),
        ("COPY", 2) if v[0] == "base" && !v[1].starts_with('~') => Ask::Pt(c::TO_COPY, from(1), "move"),
        ("COPYSTEP", 0) => opt(c::STEPQ, c::O_ST, Some(if copyx::has_two() { "follow" } else if copyx::is_grid() { "grid" } else { "num" })),
        ("COPYSTEP", 1) if v[0] == "fill" => Ask::Pt(c::F1, None, "dot"),
        ("COPYSTEP", 2) if v[0] == "fill" => Ask::Pt(c::F2, from(1), "line"),
        ("COPYSTEP", 3) if v[0] == "fill" => val(c::FN, Some("3")),
        ("MOVE", 0) => Ask::Pt(c::BASE, None, "dot"),
        ("MOVE", 1) if !v[0].starts_with('~') => Ask::Pt(c::TO, from(0), "move"),
        ("ARRAY", 0) => val(c::COLS, Some("3")), ("ARRAY", 1) => val(c::ROWS, Some("1")), ("ARRAY", 2) => val(c::GAPX, Some("5")), ("ARRAY", 3) => val(c::GAPY, Some("5")),
        ("SIZE", 0) => Ask::Val(c::WH, vec![], sel0().map(|m| format!("{},{}", kan::fmt_mm(m[2]), kan::fmt_mm(m[3]))), false),
        ("SCALE", 0) => val(c::FACTOR, None),
        ("ROTATE", 0) => opt(c::ANGLE, c::O_ROT, Some("90")),
        ("MIRROR", 0) => opt(c::HOW, c::O_MIR, Some("h")),
        ("FIT", 0) => opt(c::HOW, c::O_FIT, Some("cover")),
        ("FITPAGE", 0) => opt(c::WHERE, c::O_FP, Some("m")),
        ("SNAP", 0) => opt(c::HOW, c::O_SNAP, Some("t")),
        ("GRIDFIT", 0) => opt(c::WHERE, c::O_GF, Some(if n > 0 { "fit" } else { "fitp" })),
        ("GRID", 0) => opt(c::HOW, c::O_GRID, None),
        ("ALIGN", 0) => opt(c::WHERE, c::O_AL, None),
        ("DISTRIBUTE" | "GAP", 0) => opt(c::GAPDIR, c::O_DIR, Some("gx")),
        ("GAP", 1) => val(c::GAP, Some("5")),
        ("SAMESIZE", 0) => opt(c::HOW, c::O_SS, Some("ss")),
        ("ORDER", 0) => opt(c::WHERE, c::O_DR, Some("front")),
        ("LOCK", 0) => opt(c::HOW, c::O_LK, None),
        ("MEASURE", 0) => Ask::Pt(c::M1, None, "dot"), ("MEASURE", 1) => Ask::Pt(c::M2, from(0), "line"),
        ("TABLE", 0) => val(c::TROWS, Some("3")), ("TABLE", 1) => val(c::TCOLS, Some("3")),
        ("TABLE", 2) => Ask::Pt(c::P1, None, "dot"), ("TABLE", 3) => Ask::Pt(c::P2, from(2), "rect"),
        ("LINE", 0) => Ask::Pt(c::L1, None, "dot"), ("LINE", 1) => Ask::Pt(c::L2, from(0), "line"),
        ("IMAGE", 0) if with(|a| { let t = multi::targets(a); !t.is_empty() && t.iter().all(|k| a.img_of(k).is_some() || matches!(a.kind_of(k).as_str(), "img" | "dwg")) }).unwrap_or(false) => Ask::Do,
        ("TEXT" | "RECTANGLE" | "ELLIPSE" | "IMAGE", 0) => Ask::Pt(c::P1, None, "dot"),
        ("TEXT" | "RECTANGLE" | "IMAGE", 1) => Ask::Pt(c::P2, from(0), "rect"), ("ELLIPSE", 1) => Ask::Pt(c::P2, from(0), "ellipse"),
        ("COLOR" | "TEXTCOLOR", 0) => opt(c::COLORQ, c::O_COL, None),
        ("STROKE", 0) => val(c::WIDTHQ, Some("0.25")), ("STROKE", 1) if num(&v[0]) != Some(0.0) => opt(c::COLORQ, &c::O_COL[..c::O_COL.len() - 1], Some("#1B272B")),
        ("CORNER", 0) => val(c::RADQ, Some("2")), ("OPACITY", 0) => val(c::OPQ, Some("100")),
        ("EYEDROPPER", 0) => Ask::Blk(c::EYE),
        ("MARKDOWN", _) => Ask::Val(c::MDQ, opts(c::O_MD), None, true),
        ("FONTSIZE", 0) => val(c::PTQ, None), ("TRACKING", 0) => val(c::TRQ, Some("0")), ("LEADING", 0) => val(c::LHQ, Some("150")), ("INSET", 0) => val(c::INQ, Some("1")),
        ("JUSTIFY", 0) => opt(c::WHERE, c::O_TJ, None), ("VALIGN", 0) => opt(c::WHERE, c::O_VA, None),
        ("INSERT", 0) | ("COMPDEL", 0) => Ask::Val(c::NAMEQ, with(|a| mine(a)).unwrap_or_default(), None, true),
        ("INSERT", 1) => Ask::Pt(c::TO_COPY, None, "dot"),
        ("PAGE", 0) => opt(c::PAGEQ, c::O_PG, Some("+")),
        ("ZOOM", 0) => opt(c::ZOOMQ, c::O_ZOOM, Some("A")),
        ("MODE", 0) => opt(c::HOW, c::O_MO, None),
        ("PAN", _) => Ask::Pan,
        ("MARQUEE" | "LEADER", _) => Ask::Tool,
        _ => Ask::Do,
    }
}
/// 다 모인 값으로 일을 함. true = 이어서 계속(복사 · 글쓰기)
fn run(id: &str, v: &[String]) -> bool {
    let f = |i: usize| v.get(i).and_then(|s| num(s)).unwrap_or(0.0);
    let s = |i: usize| v.get(i).map(|x| x.as_str()).unwrap_or("");
    let click = |q_: &str| { if let Some(b) = q(q_) { he(&b).click(); } };
    let o = if id == "COPY" { 1 } else { 0 }; // 복사는 첫 값이 방식
    let delta = || -> [f64; 2] { if let Some(d) = s(o).strip_prefix('~') { let p = pair(d).unwrap_or([0.0, 0.0]); return [p[0], if p[1].is_nan() { 0.0 } else { p[1] }]; } match (pt_of(s(o)), pt_of(s(o + 1))) { (Some(a), Some(b)) => [b.1[0] - a.1[0], b.1[1] - a.1[1]], _ => [0.0, 0.0] } };
    let keep = |id: &str, v: Vec<String>| AGAIN.with(|a| *a.borrow_mut() = Some((id.into(), v)));
    match id {
        "SELECTALL" | "INVERT" | "SAMEKIND" | "SAMEFILL" | "SAMETEXT" => draw::select_like(id),
        "DESELECT" => multi::none(),
        "MOVE" => { let d = delta(); draw::move_by(d[0], d[1]); keep(id, vec![format!("~{},{}", d[0], d[1])]); }
        "COPY" if s(0) == "plain" => { copyx::copy(copyx::How::Plain); }
        "COPY" if s(0) == "same" => { copyx::copy(copyx::How::Same); }
        "COPY" if s(0) == "step" => next("COPYSTEP".into(), vec![], true),
        "COPY" => { let d = delta(); draw::copy_by(d[0], d[1], true); keep("COPY+", vec![format!("~{},{}", d[0], d[1])]); return !s(1).starts_with('~'); }
        "COPYSAME" => { copyx::copy(copyx::How::Same); }
        "COPYSTEP" if s(0) == "fill" => if let (Some(a), Some(b)) = (pt_of(s(1)), pt_of(s(2))) { copyx::fill(a.0, a.1, b.1, f(3).clamp(1.0, 60.0) as usize); },
        "COPYSTEP" => if copyx::begin(s(0)) { step_on(); },
        "PASTE" if v.len() == 2 => if let Some((p, m)) = pt_of(s(1)) { copyx::place_base(p, m); },
        "COPY+" => { let d = delta(); draw::copy_by(d[0], d[1], false); }
        "ARRAY" => draw::array(f(0).clamp(1.0, 50.0) as usize, f(1).clamp(1.0, 50.0) as usize, f(2), f(3)),
        "SIZE" => { let Some(p) = pair(s(0)) else { return false }; let p = if p[1].is_nan() { [p[0], p[0]] } else { p }; draw::size(p[0], p[1]); keep(id, v.to_vec()); }
        "SCALE" => { let k = if s(0).contains('%') { f(0) / 100.0 } else { f(0) }; draw::scale(k); keep(id, v.to_vec()); }
        "ROTATE" => { draw::rotate(f(0)); keep(id, v.to_vec()); }
        "MIRROR" => { draw::mirror(s(0)); keep(id, v.to_vec()); }
        "AGAIN" => again(),
        "COPYCLIP" => edit::act("copy"), "CUTCLIP" => edit::act("cut"), "PASTE" => edit::act("paste"), "ERASE" => edit::act("del"),
        "PASTEINPLACE" => draw::paste_in_place(),
        "UNDO" => undo(), "REDO" => rec::redo(),
        "FIT" if fit2::act(s(0)) => {}
        "FIT" => { with(|a| { kan::prop_change(a, |a, k| kan::sty_set(a, k, "fit", json!(s(0)))); kan::draw_prop(a); }); }
        "FITFRAME" => draw::fit_text(), "FITPAGE" => draw::fit_page(s(0)),
        "SNAP" | "GRIDFIT" => snapto::act(s(0)),
        "GRID" => edit::act(s(0)),
        "ALIGN" => draw::align(s(0)),
        "DISTRIBUTE" | "SAMESIZE" => { with(|a| multi::arrange(a, s(0))); }
        "GAP" => draw::gap(s(0), f(1)),
        "ORDER" => edit::act(s(0)),
        "LOCK" => { let l = s(0).to_string(); with(|a| { let ks = multi::targets(a); for k in &ks { hub::set_lock(a, k, &l); } toast(&c::done(name_of("LOCK"), ks.len())); }); }
        "MEASURE" => { let d = delta(); let t = c::dist(d[0].hypot(d[1]), d[0].abs(), d[1].abs()); toast(&t); }
        "TEXT" | "RECTANGLE" | "ELLIPSE" | "LINE" | "TABLE" | "IMAGE" => {
            let o = if id == "TABLE" { 2 } else { 0 };
            if v.len() <= o { let ks = with(|a| multi::targets(a)).unwrap_or_default(); pics::pick(ks); return false; }
            if let (Some(a), Some(b)) = (pt_of(s(o)), pt_of(s(o + 1))) { draw::make(id, a.0, a.1, b.1, (f(0).clamp(1.0, 60.0) as usize, f(1).clamp(1.0, 30.0) as usize)); }
        }
        "SHAPE" => { let k = with(|a| multi::targets(a).into_iter().find(|k| a.s.dat.get(k).map(v2614::is_shape).unwrap_or(false))).flatten(); match k { Some(k) => shp::start(&k), None => toast(c::NO_SHAPE) } }
        "COLOR" => draw::fill(s(0)), "TEXTCOLOR" => draw::text_color(s(0)),
        "STROKE" => draw::stroke(Some(f(0)), v.get(1).map(|x| x.as_str())),
        "CORNER" => draw::num_style("rnd", Some(f(0).max(0.0)).filter(|x| *x > 0.0)),
        "OPACITY" => draw::num_style("cop", Some(f(0).clamp(0.0, 100.0)).filter(|x| *x < 100.0)),
        "MATCH" => fitx::copy_look(), "MATCHPASTE" => fitx::paste_look(),
        "EYEDROPPER" => { let k = s(0).trim_start_matches('#').to_string(); let old = with(|a| { let o = (multi::targets(a), a.sel.clone()); a.select(&k); o }); fitx::copy_look(); if let Some((ks, l)) = old { with(|a| if ks.len() > 1 { let l = l.unwrap_or(ks[0].clone()); multi::set_in(a, ks, &l) } else if let Some(k) = ks.first() { a.select(k) }); } fitx::paste_look(); }
        "FONT" => edit::act("font"), "PARA" => edit::act("para"),
        "FONTSIZE" => draw::font_size(f(0).clamp(3.0, 200.0)),
        "BOLD" | "ITALIC" | "UNDERLINE" => draw::flip(id),
        "TRACKING" => draw::para("ls", if f(0) == 0.0 { Value::Null } else { json!(f(0)) }),
        "LEADING" => draw::para("lh", json!(f(0).clamp(60.0, 500.0))),
        "JUSTIFY" => draw::para("ta", json!(s(0))), "VALIGN" => draw::para("va", json!(s(0))), "INSET" => draw::para("pd", json!(f(0).max(0.0))),
        "FIND" => find::open(), "GROUP" => edit::act("group"), "EXPLODE" => edit::act("ungroup"), "COMPONENT" => edit::act("reg"),
        "INSERT" => insert(s(0), s(1)), "COMPDEL" => comp_del(s(0)),
        "PAGE" => go_page(s(0)),
        "PAGELIST" => click("#bPages"), "LINKS" => pics::open(),
        "ZOOM" => match s(0) { "A" => view::fit_page(), "+" => view::step(1), "-" => view::step(-1), _ => { let (x, y) = view::center(); view::zoom_to(f(0) / 100.0, x, y); } },
        "SPREAD" => click("#b2"), "MODE" => click(s(0)),
        "TOOLBAR" => tools::toggle(),
        "DARK" => { view::put("pas-theme", if doc().body().map(|b| has(&b, "dark")).unwrap_or(false) { "light" } else { "dark" }); view::apply_theme(); view::draw(); }
        "OPEN" => click("#bLoad"), "SAVE" => save::quick_save(), "EXPORT" => click("#bOut"), "CHECK" => chk::toggle(),
        "ALIASEDIT" => alias_edit(), "HELP" => help(true),
        _ => {}
    }
    false
}
pub fn can_again() -> bool { AGAIN.with(|a| a.borrow().is_some()) }
/// 명령의 (설명, 글쇠) — 메뉴 풍선이 씀
pub fn about(id: &str) -> Option<(String, String)> { CMDS.with(|x| x.borrow().iter().find(|k| k.id == id).map(|k| (k.help.clone(), k.keys.first().cloned().unwrap_or_default()))) }
pub fn again() {
    let Some((id, v)) = AGAIN.with(|a| a.borrow().clone()) else { toast(c::NO_AGAIN); return };
    if with(|a| multi::targets(a).is_empty()).unwrap_or(true) { toast(c::PICK); return; }
    run(&id, &v);
    AGAIN.with(|a| *a.borrow_mut() = Some((id, v)));
}
fn insert(uid: &str, at: &str) {
    let Some((p, m)) = pt_of(at) else { return };
    with(|a| {
        let Some(i) = a.cat.iter().position(|x| x.user.as_deref() == Some(uid)) else { toast(c::NO_COMP); return };
        let (n, h) = a.cat[i].slots.iter().fold((1, 1), |z, s| (z.0.max(s.1 + s.3), z.1.max(s.2 + s.4)));
        let Some(sh) = sheet_of(p) else { return };
        let (r, z) = (sh.get_bounding_client_rect(), a.mm_per_px(&sh));
        // 누른 자리가 왼쪽 위가 되게
        let (w, t) = (a.g.ww(n), a.g.hh(h));
        let (cc, rr) = a.cell_at(&sh, r.left() + (m[0] + w / 2.0) / z, r.top() + (m[1] + t / 2.0) / z, n, h);
        a.insert_group(i, p, cc, rr);
    });
}
fn comp_del(uid: &str) {
    with(|a| {
        for kind in ["칸", "레이아웃"] { if let Some(v) = a.lib[kind].as_array_mut() { v.retain(|x| sv(&x["id"]) != uid); } }
        kan::refresh_lib(a);
        toast(&c::done(name_of("COMPDEL"), 1).replace(": 칸", ": 견본"));
    });
}
fn go_page(t: &str) {
    let all = qa("#pages .sheet[data-p]");
    let cur = with(|a| { a.cur_visible(); a.cur }).unwrap_or(0);
    let i = all.iter().position(|s| data(s, "p") == cur.to_string()).unwrap_or(0) as i64;
    let to = match t { "+" => i + 1, "-" => i - 1, _ => num(t).unwrap_or(0.0) as i64 - 1 };
    let Some(sh) = usize::try_from(to).ok().and_then(|x| all.get(x)) else { toast(c::NO_PAGE); return };
    pics::go_to(sh);
    let p: usize = data(sh, "p").parse().unwrap_or(0);
    with(|a| a.set_cur(p));
}
fn alias_edit() {
    if !pg::server() { toast(c::NOFILE); return; }
    spawn_local(async { match call("cmdsOpen", &[]).await { Ok(v) if v.is_truthy() => toast(c::FILE_OPEN), _ => toast(c::NOFILE) } });
}

// ───────────────────────── 차례 ─────────────────────────
pub fn pointing() -> bool { RUN.with(|r| r.borrow().as_ref().map(|r| matches!(r.ask, Ask::Pt(..) | Ask::Blk(_) | Ask::Pan)).unwrap_or(false)) }
pub fn running() -> Option<String> { RUN.with(|r| r.borrow().as_ref().map(|r| r.id.clone())) }
/// 「ZOOM A」처럼 뒤에 값을 붙여도 됨
pub fn start(line: &str) {
    stop(false);
    let mut it = line.split_whitespace();
    let Some(id) = it.next().map(|s| s.to_string()) else { return };
    say(&format!("> {} ({})", name_of(&id), id));
    LAST.with(|l| *l.borrow_mut() = line.to_string());
    // 칸을 고르거나 그리는 일은 「칸 · 레이아웃」에서
    if need(&id) > 0 || matches!(id.as_str(), "SELECTALL" | "INVERT" | "MARQUEE" | "TEXT" | "RECTANGLE" | "ELLIPSE" | "LINE" | "IMAGE" | "TABLE" | "INSERT" | "MEASURE" | "PASTEINPLACE" | "PASTE" | "LEADER") {
        with(|a| if a.mode != Mode::Blk { a.set_mode(Mode::Blk); });
    }
    if with(|a| a.placing.is_some()).unwrap_or(false) { edit::stop_placing(); }
    if id != "SHAPE" && shp::on().is_some() { shp::stop(); }
    if id != "LEADER" && note::on() { note::start(); }
    match id.as_str() { "MARQUEE" => multi::force(true), "PAN" => view::hold_space(true), "LEADER" => if !note::on() { note::start() }, "INSERT" | "COMPDEL" if with(|a| mine(a).is_empty()).unwrap_or(true) => { toast(c::NO_COMPS); paint(); return; } _ => {} }
    let v: Vec<String> = it.map(|s| s.to_string()).collect();
    next(id, vec![], false);
    for x in v { if running().is_none() { break; } give(&x); }
}
fn next(id: String, v: Vec<String>, ok: bool) {
    let a = ask(&id, &v, ok);
    if let (true, Ask::Pt(_, Some(b), _)) = (id == "COPY", &a) { copyx::copy_base(b.0, b.1); }
    if let Ask::Do = a {
        RUN.with(|r| *r.borrow_mut() = None);
        draw::ghost_clear();
        if let Some(b) = doc().body() { cls(&b, "ptg", false); } // v2.6.20 다 찍고 나면 찍는 표시(십자 모양)를 끔 — 남아 있으면 손잡이가 안 보임
        let more = run(&id, &v);
        if more { let v = v[..v.len() - 1].to_vec(); next(id, v, true); return; }
        paint(); return;
    }
    if let Some(b) = doc().body() { cls(&b, "ptg", matches!(a, Ask::Pt(..) | Ask::Blk(_) | Ask::Step)); cls(&b, "mqon", id == "MARQUEE"); }
    RUN.with(|r| *r.borrow_mut() = Some(Run { id, v, ask: a, ok }));
    paint();
    fill_show();
}
/// 정한 물음을 바로 띄움 (붙여넣기가 이어서 묻는 것)
fn put_ask(id: &str, v: &str, ask: Ask) {
    if let Some(b) = doc().body() { cls(&b, "ptg", true); }
    RUN.with(|r| *r.borrow_mut() = Some(Run { id: id.into(), v: vec![v.into()], ask, ok: true }));
    paint();
}
/// 등간격 복사의 미리보기를 켬
pub fn step_on() { put_ask("COPYSTEP", "on", Ask::Step); copyx::show(); }
/// 기준점 복사를 붙임: 놓을 자리를 물음
pub fn base_on() { put_ask("PASTE", "base", Ask::Pt(c::TO_PASTE, None, "base")); }
pub fn stepping() -> bool { RUN.with(|r| r.borrow().as_ref().map(|r| matches!(r.ask, Ask::Step)).unwrap_or(false)) }
/// 페이지를 누르는 것을 명령이 받는 중
fn aiming() -> bool { pointing() || stepping() }
/// 사이 채우기의 개수를 묻는 동안 흐린 칸
fn fill_show() {
    let Some((a, b)) = RUN.with(|r| r.borrow().as_ref().filter(|r| r.id == "COPYSTEP" && r.v.len() == 3).and_then(|r| Some((pt_of(&r.v[1])?, pt_of(&r.v[2])?)))) else { return };
    copyx::fill_show(a.0, a.1, b.1, num(&val()).filter(|n| *n >= 1.0).unwrap_or(3.0) as usize);
}
/// 다른 곳(주기 · 긁어 고르기)에서 일이 끝났을 때
pub fn tool_done() { RUN.with(|r| *r.borrow_mut() = None); marks_off(); paint(); }
fn marks_off() { if let Some(b) = doc().body() { cls(&b, "ptg", false); cls(&b, "mqon", false); } DOWN.with(|d| d.set(None)); draw::ghost_clear(); }
pub fn stop(tell: bool) {
    let Some(r) = RUN.with(|r| r.borrow_mut().take()) else { return };
    match r.id.as_str() { "MARQUEE" => multi::force(false), "PAN" => view::hold_space(false), "LEADER" => if note::on() { note::start() }, "MARKDOWN" => md::end(), _ => {} }
    marks_off();
    if tell { say(c::CANCEL); }
    paint();
}
/// 물음에 답 하나 (적은 값). false = 알아듣지 못함
fn give(t: &str) -> bool {
    let Some((id, mut v, a, ok)) = RUN.with(|r| r.borrow().as_ref().map(|r| (r.id.clone(), r.v.clone(), r.ask.clone(), r.ok))) else { return false };
    let bad = |m: &str| { toast(m); false };
    // 방식을 고르지 않고 값부터 적은 때: 복사 「20,0」 = 그만큼 떨어진 자리에 · 등간격 「8」 = 간격 8mm
    if id == "COPY" && v.is_empty() && t.contains([',', '<']) && pair(t).is_some() { say(t.trim()); next(id, vec!["base".into(), format!("~{}", t.trim().trim_start_matches('@').replace(' ', ","))], ok); return true; }
    if id == "COPYSTEP" && v.is_empty() { if let Some(n) = num(t).filter(|n| *n >= 0.0) { copyx::set_gap(n, true); say(&c::mm(n)); next(id, vec!["num".into()], ok); return true; } }
    match a {
        Ask::Step => {
            let e = to_eng(t.trim()).to_uppercase();
            if e.is_empty() { stop(false); return true; }
            if e == "G" { copyx::set_grid(true); } else if e == "N" { copyx::set_grid(false); }
            else if let Some(n) = num(t).filter(|n| *n >= 0.0) { copyx::set_gap(n, true); } else { return bad(c::BADNUM); }
            say(&copyx::gap_label()); paint(); true
        }
        Ask::Sel(n) => {
            if with(|a| multi::targets(a).len()).unwrap_or(0) < n { return bad(if n > 1 { c::PICK2 } else { c::PICK }); }
            next(id, v, true); true
        }
        Ask::Val(m, o, d, free) => {
            if id == "MARKDOWN" { if t.trim().is_empty() { stop(false); } else { md::line(t); say(t); } return true; }
            let x = if t.trim().is_empty() { match d { Some(d) => d, None => return bad(m) } }
                else if let Some(x) = pick_opt(&o, t) { x }
                else if m == c::COLORQ { match draw::color(&to_eng(t)).or_else(|| draw::color(t)) { Some(x) => x, None => return bad(c::BADCOL) } }
                else if m == c::WH { if pair(t).map(|p| p[0] > 0.0 && (p[1].is_nan() || p[1] > 0.0)).unwrap_or(false) { t.trim().into() } else { return bad(c::BADNUM) } }
                else if m == c::NAMEQ { let l = t.trim().to_lowercase(); match o.iter().find(|x| x.1.to_lowercase().contains(&l)) { Some(x) => x.2.clone(), None => return bad(c::NO_COMP) } }
                else if o.is_empty() || matches!(m, c::ANGLE | c::PAGEQ | c::ZOOMQ) { match num(t) { Some(n) if n > 0.0 || !matches!(m, c::FACTOR | c::PTQ | c::ZOOMQ | c::PAGEQ | c::COLS | c::ROWS | c::TROWS | c::TCOLS | c::FN) => t.trim().into(), _ => return bad(c::BADNUM) } }
                else { return bad(c::BADOPT) };
            let _ = free;
            say(&format!("{}: {}", m, o.iter().find(|y| y.2 == x).map(|y| y.1.clone()).unwrap_or(x.clone())));
            v.push(x); next(id, v, ok); true
        }
        Ask::Pt(_, from, g) => {
            if t.trim().is_empty() { stop(false); return true; }
            let Some(p) = pair(t) else { return bad(c::BADNUM) };
            match from {
                // 기준점 대신 옮길 거리
                None if matches!(id.as_str(), "MOVE" | "COPY") => v.push(format!("~{}", t.trim().trim_start_matches('@').replace(' ', ","))),
                None => { let pg = with(|a| { a.cur_visible(); a.cur }).unwrap_or(0); v.push(pt_str(pg, [p[0], if p[1].is_nan() { p[0] } else { p[1] }])) }
                Some((pg, m)) => v.push(pt_str(pg, [m[0] + p[0], m[1] + if !p[1].is_nan() { p[1] } else if g == "move" || g == "line" { 0.0 } else { p[0] }])),
            }
            say(t.trim()); next(id, v, ok); true
        }
        _ => { stop(false); true }
    }
}
/// Enter · 스페이스 · 오른쪽 단추
fn enter() {
    let t = val();
    if running().is_some() { if give(&t) { set_val(""); } else if let Some(i) = inp() { i.select(); } hint(); return; }
    if t.trim().is_empty() { let l = LAST.with(|l| l.borrow().clone()); if !l.is_empty() { start(&l); } return; }
    push_hist(&t);
    if with(|a| md::target(a).is_some()).unwrap_or(false) && md::looks(&t) { set_val(""); say(&t); next("MARKDOWN".into(), vec![], true); md::line(&t); return; }
    let f = find(&cmds(), &t);
    let i = PICK.with(|p| p.get()).min(f.len().saturating_sub(1));
    set_val("");
    match f.get(i) { Some(k) => start(&k.id.clone()), None => { say(&format!("> {}", t.trim())); toast(c::NOCMD); } }
    hint();
}
fn push_hist(t: &str) { HIST.with(|h| { let mut h = h.borrow_mut(); if h.0.last().map(|l| l != t).unwrap_or(true) { h.0.push(t.to_string()); } h.1 = h.0.len(); }); }

// ───────────────────────── 화면 ─────────────────────────
fn inp() -> Option<HtmlInputElement> { q("#clIn").and_then(|e| e.dyn_into().ok()) }
fn val() -> String { inp().map(|i| i.value()).unwrap_or_default() }
fn set_val(t: &str) { if let Some(i) = inp() { i.set_value(t); } PICK.with(|p| p.set(0)); hint(); }
/// 기록 창에 한 줄 (알림 풍선으로 뜬 글도 여기 남음)
pub fn say(t: &str) {
    LOG.with(|l| { let mut l = l.borrow_mut(); if l.last().map(|x| x == t).unwrap_or(false) { return; } l.push(t.to_string()); if l.len() > 300 { l.remove(0); } });
    if let Some(e) = q("#cl .cll") {
        let d = create("div", if t.starts_with('>') { "c" } else { "" }); d.set_text_content(Some(t)); e.append_child(&d).ok();
        while e.child_element_count() > 300 { if let Some(f) = e.first_element_child() { f.remove(); } else { break; } }
        e.set_scroll_top(e.scroll_height());
    }
}
fn paint() {
    with(|a| edit::update_ftb(a)); // 점을 묻는 동안 떠 있는 도구줄 숨김 · 끝나면 다시 (v2.6.20)
    let Some(b) = q("#cl .clq") else { return };
    let r = RUN.with(|r| r.borrow().as_ref().map(|r| (r.id.clone(), r.ask.clone())));
    let mut h = String::new();
    if let Some((id, a)) = &r {
        h += &format!("<b>{}</b>", esc(name_of(id)));
        let (m, o, d) = match a { Ask::Sel(n) => (if *n > 1 { c::PICK2 } else { c::PICK }, vec![], None), Ask::Val(m, o, d, _) => (*m, o.clone(), d.clone()), Ask::Pt(m, ..) | Ask::Blk(m) => (*m, vec![], None), Ask::Pan => (c::PAN_ON, vec![], None), _ => ("", vec![], None) };
        if !m.is_empty() { h += &format!("<span>{}</span>", esc(m)); }
        for x in o.iter().take(14) { h += &format!(r#"<button type="button" data-clo="{}">{}{}</button>"#, esc(&if id == "MARKDOWN" { x.0.clone() } else { x.1.clone() }), esc(&x.1), if x.0.trim().is_empty() { String::new() } else { format!("<kbd>{}</kbd>", esc(x.0.trim())) }); }
        if let Ask::Step = a {
            h += &format!("<i>{}</i><span>{}</span>", esc(&copyx::gap_label()), esc(c::STEP_HOW));
            let (k, n) = if copyx::is_grid() { ("N", c::STEP_NUM) } else { ("G", c::STEP_GRID) };
            h += &format!(r#"<button type="button" data-clo="{}">{}<kbd>{}</kbd></button>"#, k, esc(n), k);
        }
        if let Some(d) = d { let n = o.iter().find(|x| x.2 == d).map(|x| x.1.clone()).unwrap_or(d); if !n.is_empty() { h += &format!("<i>&lt;{}&gt;</i>", esc(&n)); } }
    }
    b.set_inner_html(&h);
    if let Some(i) = inp() { i.set_placeholder(if r.is_some() { "" } else { c::PH }); }
    tools::sync(r.map(|r| r.0).as_deref().unwrap_or(""));
    hint();
}
/// 적는 동안 뜨는 후보
fn hint() {
    let Some(b) = q("#cl .clh") else { return };
    let t = val();
    let show = running().is_none() && !t.trim().is_empty() && !(md::looks(&t) && with(|a| md::target(a).is_some()).unwrap_or(false));
    let f = if show { find(&cmds(), &t) } else { vec![] };
    cls(&b, "on", !f.is_empty());
    let i = PICK.with(|p| p.get()).min(f.len().min(9).saturating_sub(1));
    if let Some(x) = inp() { for (n, v) in [("role", "combobox".to_string()), ("aria-expanded", (!f.is_empty()).to_string()), ("aria-activedescendant", if f.is_empty() { String::new() } else { format!("clo{}", i) })] { x.set_attribute(n, &v).ok(); } }
    b.set_inner_html(&f.iter().take(9).enumerate().map(|(n, k)| format!(r#"<button type="button" tabindex="-1" role="option" id="clo{}" aria-selected="{}" data-clc="{}" class="{}"><kbd>{}</kbd><b>{}</b><span>{}</span><em>{}</em></button>"#, n, n == i, k.id, if n == i { "on" } else { "" }, k.keys.join(" "), esc(&k.name), k.id, esc(&k.help))).collect::<String>());
}
fn help(on: bool) {
    let d = q("#clHelp").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("clHelp"); doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if closest(&t, ".bclose").is_some() || t.as_ref().and_then(|t| t.dyn_ref::<Element>()).map(|t| t.id() == "clHelp").unwrap_or(false) { help(false); return; }
            if closest(&t, "[data-che]").is_some() { alias_edit(); return; }
            if let Some(r) = closest(&t, "[data-clc]") { let id = data(&r, "clc"); help(false); start(&id); focus(); }
        });
        listen::<web_sys::Event>(&d, "input", None, |_| help_rows());
        listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.key() == "Escape" { e.stop_propagation(); help(false); focus(); } });
        d
    });
    if on {
        d.set_inner_html(&format!(r#"<div class="bwin clw" role="dialog" aria-label="{}"><div class="bh"><b>{}</b><input id="clF" type="search" placeholder="{}" autocomplete="off"><span class="sp"></span>{}<button class="bclose" type="button">닫기</button></div><p>{}</p><div class="clt"></div></div>"#,
            c::H_TITLE, c::H_TITLE, c::H_FIND, if pg::server() { format!(r#"<button class="bclose2" type="button" data-che>{}</button>"#, c::H_EDIT) } else { String::new() }, c::H_NOTE));
        help_rows(); cls(&d, "on", true);
        if let Some(i) = q("#clF") { let _ = he(&i).focus(); }
    }
    cls(&d, "on", on);
}
fn help_rows() {
    let t = q("#clF").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
    let (low, eng) = (t.trim().to_lowercase(), to_eng(t.trim()).to_uppercase());
    let (mut h, mut g) = (String::new(), String::new());
    for k in cmds().iter().filter(|k| low.is_empty() || k.name.contains(&low) || k.help.to_lowercase().contains(&low) || k.id.contains(&eng) || k.keys.contains(&eng)) {
        if k.group != g { g = k.group.clone(); h += &format!("<h4>{}</h4>", esc(&g)); }
        h += &format!(r#"<button type="button" data-clc="{}"><kbd>{}</kbd><b>{}</b><em>{}</em><span>{}</span></button>"#, k.id, k.keys.join(" "), esc(&k.name), esc(&k.help), k.id);
    }
    if h.is_empty() { h = format!("<p>{}</p>", c::NOCMD); }
    if let Some(b) = q("#clHelp .clt") { b.set_inner_html(&h); }
}

// ───────────────────────── 떼기 · 붙이기 ─────────────────────────
/// 기록을 크게 · 작게. 떼어 둔 창은 화면 밖으로 넘치지 않게 자리를 다시 잡음
pub fn big() {
    let Some(c) = q("#cl") else { return }; let on = !has(&c, "big"); cls(&c, "big", on);
    if let Some(l) = q("#cl .cll") { l.set_scroll_top(l.scroll_height()); }
    if has(&c, "fl") { put_at(&view::get("pas-cl", "dock")); }
    oscroll::moved();
}
fn store(v: &str) { view::put("pas-cl", v); }
/// 기록 줄 수 1~5 (작가 12-26: 「명령줄 크기를 늘릴수도 있게 … 최대 5줄까지」). 떼어 둔 창은 입력 줄이 제자리에 있게 위로 늘어남
pub const ROWS_MAX: usize = 5;
fn rows() -> usize { view::get("pas-clrows", "2").parse().unwrap_or(2).clamp(1, ROWS_MAX) }
fn set_rows(n: usize) {
    let Some(e) = q("#cl") else { return };
    let n = n.clamp(1, ROWS_MAX);
    let was = e.get_bounding_client_rect();
    cls(&e, "big", false);
    css(&e, "--cln", &n.to_string());
    if let Some(l) = q("#cl .cll") { l.set_scroll_top(l.scroll_height()); }
    if has(&e, "fl") && was.height() > 0.0 { put_at(&format!("{},{},{}", was.left(), was.bottom() - e.get_bounding_client_rect().height(), was.width())); }
    if n != rows() { view::put("pas-clrows", &n.to_string()); }
    oscroll::moved();
}
fn keep_place() { if let Some(c) = q("#cl.fl") { let r = c.get_bounding_client_rect(); store(&format!("{:.0},{:.0},{:.0}", r.left(), r.top(), r.width())); } }
fn wire_rows() {
    let Some(z) = q("#cl .clz") else { return };
    listen::<PointerEvent>(&z, "pointerdown", None, |e| {
        if e.button() != 0 { return; }
        let h = q("#cl .cll").map(|l| l.get_bounding_client_rect().height()).unwrap_or(0.0);
        let one = if q("#cl.big").is_some() { set_rows(ROWS_MAX); q("#cl .cll").map(|l| l.get_bounding_client_rect().height()).unwrap_or(0.0) / ROWS_MAX as f64 } else { h / rows() as f64 };
        ROWS.with(|r| r.set(Some((e.client_y() as f64, rows(), one.max(8.0)))));
        if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { t.set_pointer_capture(e.pointer_id()).ok(); }
        e.prevent_default();
    });
    listen::<PointerEvent>(&z, "pointermove", None, |e| {
        let Some((y, n, one)) = ROWS.with(|r| r.get()) else { return };
        let to = (n as f64 + (y - e.client_y() as f64) / one).round().clamp(1.0, ROWS_MAX as f64) as usize;
        if to != rows() { set_rows(to); }
    });
    for ev in ["pointerup", "pointercancel"] { listen::<PointerEvent>(&z, ev, None, |_| { if ROWS.with(|r| r.replace(None)).is_some() { keep_place(); } }); }
    listen::<MouseEvent>(&z, "dblclick", None, |_| { set_rows(if rows() == ROWS_MAX { 2 } else { ROWS_MAX }); keep_place(); });
}
/// 자리: 「dock」 또는 「x,y,너비」
fn put_at(s: &str) {
    let Some(e) = q("#cl") else { return };
    let f: Vec<f64> = s.split(',').filter_map(|x| x.parse().ok()).collect();
    let fl = f.len() == 3;
    cls(&e, "fl", fl);
    let (vw, vh) = view::size();
    for (k, v) in [("left", if fl { f[0].clamp(0.0, (vw - 160.0).max(0.0)) } else { 0.0 }), ("top", if fl { f[1].clamp(0.0, (vh - e.get_bounding_client_rect().height() - 8.0).max(0.0)) } else { 0.0 }), ("width", if fl { f[2].clamp(300.0, vw) } else { 0.0 })] {
        if fl { css(&e, k, &format!("{}px", v)); } else { let _ = he(&e).style().remove_property(k); }
    }
}
pub fn toggle_dock() {
    let Some(e) = q("#cl") else { return };
    let s = if has(&e, "fl") { "dock".to_string() } else { let (w, h) = view::size(); format!("{},{},{}", (w / 2.0 - 320.0).max(60.0), h - 200.0, 640.0) };
    put_at(&s); store(&s);
}

// ───────────────────────── 늘 받을 준비 ─────────────────────────
fn busy() -> bool { opened(&["dlg", "gdlg", "cfm", "bdlg", "outPop", "savePop", "loadPop", "stampPop", "morePop"], &["bld"]) || !on_body("mn").is_empty() || q("#mbar").map(|b| has(&b, "keys")).unwrap_or(false) }
fn shown() -> bool { q("#cl").map(|e| he(&e).offset_parent().is_some() || has(&e, "fl") && e.get_bounding_client_rect().width() > 0.0).unwrap_or(false) }
pub fn focus() {
    if !shown() || busy() || note::on() && q("#clIn").is_none() { return; }
    if win().get_selection().ok().flatten().map(|s| !s.is_collapsed()).unwrap_or(false) { return; } // 글을 긁어 고른 때
    if let Some(a) = doc().active_element() {
        if a.id() == "clIn" { return; }
        if a.matches("input:not([type=range]):not([type=checkbox]):not([type=radio]):not([type=file]), textarea, select, [contenteditable=\"true\"]").unwrap_or(false) { return; }
    }
    if let Some(i) = inp() { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = i.focus_with_options(&o); }
}
fn focus_soon(ms: i32) { let f = Closure::once_into_js(focus); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(f.unchecked_ref(), ms); }
/// 비어 있을 때의 키를 원래 단축키 자리로 → 거기서 썼으면 true
fn pass(e: &KeyboardEvent, ev: &str) -> bool {
    let o = js_sys::Object::new();
    for (k, v) in [("key", JsValue::from(e.key())), ("code", e.code().into()), ("ctrlKey", e.ctrl_key().into()), ("altKey", e.alt_key().into()), ("shiftKey", e.shift_key().into()), ("metaKey", e.meta_key().into()), ("repeat", e.repeat().into()), ("bubbles", true.into()), ("cancelable", true.into())] { Reflect::set(&o, &k.into(), &v).ok(); }
    let Ok(n) = KeyboardEvent::new_with_keyboard_event_init_dict(ev, o.unchecked_ref()) else { return false };
    doc().body().map(|b| !b.dispatch_event(&n).unwrap_or(true)).unwrap_or(false)
}
fn on_key(e: &KeyboardEvent) {
    let (k, code) = (e.key(), e.code());
    let ctrl = e.ctrl_key() || e.meta_key();
    let empty = val().is_empty();
    // 한글을 짜는 중의 Enter: 글자가 다 들어온 뒤 한 번만
    if e.is_composing() || e.key_code() == 229 {
        if code == "Enter" || code == "NumpadEnter" {
            IME.with(|i| i.set((true, now_ms())));
            let f = Closure::once_into_js(|| { if IME.with(|i| i.get().0) { IME.with(|i| i.set((false, now_ms()))); enter(); } });
            let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(f.unchecked_ref(), 40);
        }
        return;
    }
    e.stop_propagation();
    match k.as_str() {
        "Enter" => { e.prevent_default(); let (w, t) = IME.with(|i| i.replace((false, 0.0))); if w || now_ms() - t > 150.0 { enter(); } return; }
        "F2" => { e.prevent_default(); big(); return; }
        "Escape" => { e.prevent_default(); if running().is_some() { set_val(""); stop(true); } else if !empty { set_val(""); } else { pass(e, "keydown"); } return; }
        "Tab" if !empty && running().is_none() => { e.prevent_default(); if let Some(f) = find(&cmds(), &val()).get(PICK.with(|p| p.get())) { set_val(&f.name); } return; }
        // 불러온 앞 명령에서 이어서 ↑↓ (맨 끝에서 ↓ = 빈 줄로)
        "ArrowDown" | "ArrowUp" if !empty && running().is_none() && HIST.with(|h| { let h = h.borrow(); h.0.get(h.1).map(|x| *x == val()).unwrap_or(false) }) => {
            e.prevent_default();
            let t = HIST.with(|h| { let mut h = h.borrow_mut(); h.1 = if k == "ArrowUp" { h.1.saturating_sub(1) } else { h.1 + 1 }; h.0.get(h.1).cloned().unwrap_or_default() });
            set_val(&t); return;
        }
        "ArrowDown" | "ArrowUp" if !empty && q("#cl .clh.on").is_some() => { e.prevent_default(); let n = qa("#cl .clh button").len(); PICK.with(|p| p.set(if k == "ArrowDown" { (p.get() + 1) % n } else { (p.get() + n - 1) % n })); hint(); return; }
        _ => {}
    }
    if empty && k == " " { e.prevent_default(); if !e.repeat() { SPT.with(|s| s.set(now_ms())); } if running().is_none() || aiming() { pass(e, "keydown"); } return; }
    if !empty && !ctrl { return; }
    if !empty && stepping() && code == "KeyV" && e.repeat() { e.prevent_default(); return; }
    if empty || matches!(code.as_str(), "KeyS" | "KeyD") {
        // 앞 명령 불러오기: 고른 칸이 없을 때만 (있으면 화살표는 칸 옮기기)
        if empty && matches!(k.as_str(), "ArrowUp" | "ArrowDown") && !ctrl && with(|a| a.sel.is_none()).unwrap_or(true) {
            e.prevent_default();
            let t = HIST.with(|h| { let mut h = h.borrow_mut(); let n = h.0.len(); if n == 0 { return None; } h.1 = if k == "ArrowUp" { h.1.saturating_sub(1) } else { (h.1 + 1).min(n - 1) }; h.0.get(h.1).cloned() });
            if let Some(t) = t { set_val(&t); }
            return;
        }
        if k.chars().count() == 1 && !ctrl && !e.alt_key() { return; } // 글자는 입력 줄에
        if ctrl && code == "KeyV" && !e.shift_key() && !e.alt_key() { if e.repeat() && stepping() { e.prevent_default(); } return; } // 붙여넣기 사건으로 받음
        if pass(e, "keydown") { e.prevent_default(); copyx::show(); return; }
        // 화면 굴리기 글쇠
        if let Some(b) = q("#board") {
            let h = b.client_height() as f64 * 0.9;
            let d = match k.as_str() { "PageDown" => h, "PageUp" => -h, "Home" if ctrl => -1e7, "End" if ctrl => 1e7, _ => return };
            e.prevent_default(); b.scroll_by_with_x_and_y(0.0, d);
        }
    }
}

// ───────────────────────── 점 찍기 ─────────────────────────
/// 화면 자리 → (페이지, 붙은 점 mm). 앞 점이 있으면 그 페이지 기준
fn at(e: &PointerEvent) -> Option<(usize, [f64; 2], Option<[f64; 2]>, &'static str)> {
    let (id, from, g) = RUN.with(|r| match r.borrow().as_ref() { Some(Run { id, ask: Ask::Pt(_, f, g), .. }) => Some((id.clone(), *f, *g)), _ => None })?;
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    with(|a| {
        let p = match from { Some(f) => f.0, None => data(&under_sheet(x, y)?, "p").parse().ok()? };
        let sh = sheet_of(p)?;
        let (r, s) = (sh.get_bounding_client_rect(), a.mm_per_px(&sh));
        let raw = [(x - r.left()) * s, (y - r.top()) * s];
        let skip = if g == "move" { multi::targets(a) } else { vec![] };
        let mut m = if e.alt_key() { snapto::clear(); raw } else { snapto::point(a, p, raw, from.is_some() && g != "move" && g != "line", 6.0 * s, &skip) };
        if let (Some(f), true) = (from, e.shift_key()) {
            let (dx, dy) = (m[0] - f.1[0], m[1] - f.1[1]);
            if g == "line" || g == "move" { if dx.abs() >= dy.abs() { m[1] = f.1[1] } else { m[0] = f.1[0] } }
            else { let d = dx.abs().max(dy.abs()); m = [f.1[0] + d * dx.signum(), f.1[1] + d * dy.signum()]; }
            snapto::clear();
        }
        let _ = id;
        Some((p, m, from.map(|f| f.1), g))
    }).flatten()
}
pub fn under_sheet(x: f64, y: f64) -> Option<Element> {
    qa("#pages .sheet[data-p]").into_iter().find(|s| { let r = s.get_bounding_client_rect(); r.width() > 1.0 && x >= r.left() && x <= r.right() && y >= r.top() && y <= r.bottom() })
}
fn take(p: usize, m: [f64; 2]) {
    let Some((id, mut v, ok)) = RUN.with(|r| r.borrow().as_ref().map(|r| (r.id.clone(), r.v.clone(), r.ok))) else { return };
    v.push(pt_str(p, m));
    set_val("");
    next(id, v, ok);
}
fn on_board(e: &web_sys::EventTarget) -> bool { closest(&Some(e.clone()), "#board").is_some() }
fn wire_points() {
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || !aiming() || view::panning() { return; }
        let Some(t) = e.target() else { return };
        if !on_board(&t) { return; }
        // 굴림 막대
        if let Some(b) = q("#board") { let r = b.get_bounding_client_rect(); if e.client_x() as f64 > r.left() + b.client_width() as f64 || e.client_y() as f64 > r.top() + b.client_height() as f64 { return; } }
        e.prevent_default(); e.stop_propagation();
        if let Some(x) = doc().active_element().and_then(|x| x.dyn_into::<HtmlElement>().ok()) { if x.is_content_editable() { let _ = x.blur(); } }
        if stepping() { copyx::click(e.client_x() as f64, e.client_y() as f64); return; }
        let blk_ = RUN.with(|r| matches!(r.borrow().as_ref().map(|r| &r.ask), Some(Ask::Blk(_))));
        if blk_ {
            if let Some(b) = closest(&Some(t), ".blk[data-k]") {
                let (id, mut v, ok) = RUN.with(|r| r.borrow().as_ref().map(|r| (r.id.clone(), r.v.clone(), r.ok))).unwrap_or_default();
                v.push(format!("#{}", data(&b, "k"))); next(id, v, ok);
            }
            return;
        }
        if let Some((p, m, _, _)) = at(&e) { DOWN.with(|d| d.set(Some((e.client_x() as f64, e.client_y() as f64)))); take(p, m); }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        if !pointing() { return; }
        let Some((p, m, from, g)) = at(&e) else { draw::ghost_clear(); return };
        if let ("base", Some((b, boxes))) = (g, copyx::base_boxes()) { draw::ghost(p, "move", b, m, &boxes); return; }
        let boxes = if g == "move" { with(|a| multi::targets(a).iter().map(|k| v269::seen(a, k)).collect::<Vec<_>>()).unwrap_or_default() } else { vec![] };
        draw::ghost(p, g, from.unwrap_or(m), m, &boxes);
    });
    // 누른 채 끌었으면 놓은 자리가 둘째 점
    hub::cap::<PointerEvent>("pointerup", |e| {
        let Some((x, y)) = DOWN.with(|d| d.replace(None)) else { return };
        e.stop_propagation();
        if !pointing() || (e.client_x() as f64 - x).hypot(e.client_y() as f64 - y) < 6.0 { return; }
        if let Some((p, m, Some(_), _)) = at(&e) { take(p, m); }
    });
    // 점을 찍는 중의 누름은 칸 고르기 · 글 고치기로 가지 않게
    for ev in ["click", "dblclick", "mousedown"] { hub::cap::<MouseEvent>(ev, |e| { if aiming() && e.target().map(|t| on_board(&t)).unwrap_or(false) { e.stop_propagation(); e.prevent_default(); } }); }
    // 오른쪽 단추 = Enter
    hub::cap::<MouseEvent>("contextmenu", |e| { if aiming() && e.target().map(|t| on_board(&t)).unwrap_or(false) { e.stop_propagation(); e.prevent_default(); if RUN.with(|r| matches!(r.borrow().as_ref().map(|r| &r.ask), Some(Ask::Pt(..) | Ask::Step))) { enter(); } else { stop(true); } } });
}

pub fn wire() {
    load("", true);
    let Some(b) = q("#board") else { return };
    let e = create("div", ""); e.set_id("cl"); e.set_attribute("role", "region").ok(); e.set_attribute("aria-label", c::TITLE).ok();
    e.set_inner_html(&format!(r#"<div class="clz" title="{}"></div><div class="clh" role="listbox"></div><div class="cll" role="log"></div><div class="clr"><span class="clg" data-tip="{}" title="{}"></span><button type="button" class="clx" data-cl="log" title="{}">{}</button><span class="clq"></span><input id="clIn" type="text" autocomplete="off" spellcheck="false" aria-label="{}" placeholder="{}"><button type="button" class="clx" data-cl="help" title="{}">?</button></div>"#,
        c::ROWS_TIP, c::GRIP, c::GRIP, c::LOG_TIP, look::svg("terminal"), c::TITLE, c::PH, c::HELP_TIP));
    b.after_with_node_1(&e).ok();
    set_rows(rows());
    put_at(&view::get("pas-cl", "dock"));
    wire_rows();
    let Some(i) = inp() else { return };
    listen::<KeyboardEvent>(&i, "keydown", None, |e| on_key(&e));
    listen::<KeyboardEvent>(&i, "keyup", None, |e| {
        if e.key() != " " { return; }
        // 스페이스를 짧게 누르면 Enter, 누른 채 끌면 화면 이동
        let t = SPT.with(|s| s.replace(0.0));
        if t > 0.0 && now_ms() - t < 260.0 && val().is_empty() { enter(); }
    });
    listen::<web_sys::Event>(&i, "input", None, |_| {
        PICK.with(|p| p.set(0));
        let v = val();
        // 적은 뒤 스페이스 = 실행 (글을 쓰는 물음 · md 줄은 빼고)
        let free = RUN.with(|r| match r.borrow().as_ref().map(|r| &r.ask) { Some(Ask::Val(_, _, _, f)) => *f, _ => false });
        let mdl = running().is_none() && v.trim_start().starts_with(['#', '-', '>', '*', '|', '!', '1', '2', '3', '4', '5', '6', '7', '8', '9']) && with(|a| md::target(a).is_some()).unwrap_or(false);
        if v.ends_with(' ') && !v.trim().is_empty() && !free && !mdl { set_val(v.trim_end()); enter(); return; }
        if v == " " { set_val(""); return; }
        // 미리보기 중: 숫자는 치는 대로 간격이 바뀌고, G · N은 바로
        if stepping() {
            if matches!(to_eng(v.trim()).to_uppercase().as_str(), "G" | "N") { give(&v); set_val(""); } else if let Some(n) = num(&v).filter(|n| *n >= 0.0) { copyx::set_gap(n, false); }
            return;
        }
        fill_show();
        hint();
    });
    listen::<web_sys::ClipboardEvent>(&i, "paste", None, |e| { 
        if stepping() { if !val().is_empty() { give(&val()); set_val(""); } e.prevent_default(); }
        else if val().is_empty() && (running().is_none() || pointing()) { e.prevent_default(); }
    });
    listen::<MouseEvent>(&e, "click", None, |e| {
        let t = e.target();
        if let Some(x) = closest(&t, "[data-clc]") { let id = data(&x, "clc"); set_val(""); start(&id); }
        else if let Some(x) = closest(&t, "[data-clo]") { let v = data(&x, "clo"); if running().as_deref() == Some("MARKDOWN") { set_val(&format!("{}{}", v, val())); } else if give(&v) { set_val(""); } }
        else if let Some(x) = closest(&t, "[data-cl]") { if data(&x, "cl") == "help" { help(true); return; } big(); }
        focus();
    });
    if let Some(g) = q("#cl .clg") {
        listen::<MouseEvent>(&g, "dblclick", None, |_| toggle_dock());
        listen::<PointerEvent>(&g, "pointerdown", None, |e| {
            let Some(c) = q("#cl") else { return };
            let r = c.get_bounding_client_rect();
            GRAB.with(|g| g.set(Some((e.client_x() as f64 - r.left(), e.client_y() as f64 - r.top(), if has(&c, "fl") { r.width() } else { r.width().min(720.0) }, e.client_y() as f64, false))));
            if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { t.set_pointer_capture(e.pointer_id()).ok(); }
            e.prevent_default();
        });
        listen::<PointerEvent>(&g, "pointermove", None, |e| {
            let Some((x, y, w, y0, mv)) = GRAB.with(|g| g.get()) else { return };
            if !mv && (e.client_y() as f64 - y0).abs() < 8.0 && !q("#cl.fl").is_some() { return; }
            GRAB.with(|g| g.set(Some((x.min(w - 20.0), y, w, y0, true))));
            put_at(&format!("{},{},{}", e.client_x() as f64 - x.min(w - 20.0), e.client_y() as f64 - y, w));
            let (_, vh) = view::size();
            if let Some(b) = doc().body() { cls(&b, "cldock", e.client_y() as f64 > vh - 36.0); }
        });
        for ev in ["pointerup", "pointercancel"] { listen::<PointerEvent>(&g, ev, None, |e| {
            let Some(g) = GRAB.with(|g| g.replace(None)) else { return };
            if let Some(b) = doc().body() { cls(&b, "cldock", false); }
            if !g.4 { return; }
            let (_, vh) = view::size();
            // 화면 맨 아래에 놓으면 다시 붙음
            if e.client_y() as f64 > vh - 36.0 { put_at("dock"); store("dock"); return; }
            if let Some(c) = q("#cl") { let r = c.get_bounding_client_rect(); store(&format!("{:.0},{:.0},{:.0}", r.left(), r.top(), r.width())); }
        }); }
    }
    wire_points();
    // 어디를 누른 뒤에도 입력 줄이 받을 준비를 함
    hub::cap::<PointerEvent>("pointerup", |_| focus_soon(60));
    hub::cap::<web_sys::FocusEvent>("focusout", |e| { if e.related_target().is_none() && !e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.id() == "clIn").unwrap_or(false) { focus_soon(80); } });
    hub::cap::<KeyboardEvent>("keydown", |e| {
        let typing = closest(&e.target(), "input:not([type=range]):not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable=\"true\"]").map(|t| t.id() != "clIn").unwrap_or(false);
        let ctrl = e.ctrl_key() || e.meta_key();
        if typing || !shown() || busy() { return; }
        if ctrl && !e.alt_key() && !e.shift_key() && e.code() == "KeyD" { e.prevent_default(); e.stop_propagation(); if !e.repeat() || e.is_trusted() { again(); } return; }
        if ctrl && !e.alt_key() && e.shift_key() && e.code() == "KeyV" { e.prevent_default(); e.stop_propagation(); draw::paste_in_place(); return; }
        if !e.is_trusted() || ctrl || e.alt_key() || closest(&e.target(), "#clIn").is_some() { return; }
        // 탭 글쇠로 단추에 와 있을 때의 Enter · 스페이스는 그 단추 것
        if closest(&e.target(), "button, summary, a, label, input").is_some() && !(e.key().chars().count() == 1 && e.key() != " ") { return; }
        if e.key().chars().count() == 1 && e.key() != " " { focus(); }
        else if e.key() == "Escape" && running().is_some() { e.prevent_default(); e.stop_propagation(); stop(true); }
        else if e.key() == "Enter" && closest(&e.target(), "button, a").is_none() { e.prevent_default(); focus(); enter(); }
    });
    listen::<web_sys::Event>(win().as_ref(), "focus", None, |_| { reload(); focus_soon(60); });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| { if q("#cl.fl").is_some() { put_at(&view::get("pas-cl", "dock")); } });
    paint(); reload(); focus_soon(300);
}
#[wasm_bindgen]
pub fn debug_cl(line: String) { start(&line); }
#[wasm_bindgen]
pub fn debug_cl_log() -> String { LOG.with(|l| l.borrow().join("\n")) }

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn base_ok() {
        let (v, bad) = parse(BASE, &[]);
        assert!(bad.is_empty(), "{:?}", bad); assert_eq!(v.len(), 86);
        assert!(v.iter().all(|k| !k.help.is_empty() && !k.group.is_empty()));
        for t in c::TOOLS.iter().filter(|t| t.0 == "cmd") { let id = t.3.split(' ').next().unwrap(); assert!(v.iter().any(|k| k.id == id), "{}", id); }
    }
    #[test] fn hangul_keys() { for (a, b) in [("채", "co"), ("ㅡ", "m"), ("ㄱㄷㅊ", "rec"), ("노", "sh"), ("ㄹ", "f"), ("쇼", "ty"), ("값", "rkqt"), ("ㅢ", "ml")] { assert_eq!(to_eng(a), b); } }
    #[test] fn finds() {
        let v = base();
        let id = |t: &str| find(&v, t).first().map(|k| k.id.clone()).unwrap_or_default();
        for (t, w) in [("c", "COPY"), ("ㅊ", "COPY"), ("co", "COMPONENT"), ("채", "COMPONENT"), ("cc", "COPYCLIP"), ("cv", "COPYSAME"), ("등간격", "COPYSTEP"), ("group", "GROUP"), ("componant", "COMPONENT"), ("explode", "EXPLODE"), ("회전", "ROTATE"), ("rotate", "ROTATE"), ("그룹", "GROUP"), ("paste", "PASTE"), ("이동", "MOVE"), ("ㅡ", "MOVE")] { assert_eq!(id(t), w, "{}", t); }
        assert!(find(&v, "zzz").is_empty());
    }
    #[test] fn table_file() {
        let b = base();
        let (v, bad) = parse("\u{feff}; 내 표\r\nQQ, *MOVE, 밀기\r\nM, *MOVE\r\nCO, *GROUP\r\nCO, *COPY\r\n엉터리\r\nZZ, *NOPE, 없음\r\n", &b);
        assert_eq!(bad.len(), 3);
        assert_eq!(v.len(), b.len());
        let g = |id: &str| v.iter().find(|k| k.id == id).unwrap().clone();
        assert_eq!((g("MOVE").keys, g("MOVE").name), (vec!["QQ".to_string(), "M".into()], "밀기".to_string()));
        assert_eq!(g("GROUP").keys, ["CO"]);
        assert_eq!(g("COPY").keys, ["C"]); // 못 읽은 줄의 명령은 기본 글쇠로
        assert!(g("COMPONENT").keys.is_empty()); // 글쇠를 뺏겨도 이름으로는 부를 수 있음
        assert_eq!(find(&v, "component")[0].id, "COMPONENT");
    }
    #[test] fn values() {
        assert_eq!(pair("20,0"), Some([20.0, 0.0])); assert_eq!(pair("@-5.5, 3"), Some([-5.5, 3.0])); assert_eq!(pair("80x60"), Some([80.0, 60.0]));
        let p = pair("10<90").unwrap(); assert!(p[0].abs() < 1e-9 && (p[1] + 10.0).abs() < 1e-9);
        assert!(pair("20").unwrap()[1].is_nan()); assert_eq!(pair("가,나"), None);
        assert_eq!(num("50%"), Some(50.0)); assert_eq!(num("1/2"), Some(0.5)); assert_eq!(num("3/0"), None); assert_eq!(num("nan"), None);
        assert_eq!(pt_of(&pt_str(3, [1.25, 7.0])), Some((3, [1.25, 7.0])));
    }
    #[test] fn options() { let o = opts(c::O_MIR); assert_eq!(pick_opt(&o, "h").as_deref(), Some("h")); assert_eq!(pick_opt(&o, "ㅗ").as_deref(), Some("h")); assert_eq!(pick_opt(&o, "위아래").as_deref(), Some("v")); assert_eq!(pick_opt(&o, "x"), None); }
}
