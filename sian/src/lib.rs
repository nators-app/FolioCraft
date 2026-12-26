//! PAS 포트폴리오 배치 시안 — 손보기 화면 (Rust → WASM)
//!
//! 시안 HTML 안에서 돌며, 그림 끌기 · 휠 확대 · 칸끼리 바꾸기 · 그림 서랍(내 그림 추가) · 칸 견본 ·
//! 레이아웃 17가지 · 칸 옮기기/크기/빼기 · 이름 · 글 고치기 · 되돌리기 · 배치표 내보내기를 맡는다.
//! 브라우저 저장 기능(IndexedDB · 폴더 저장 창 · 파일 내려받기)만 시안틀의 얇은 JS 다리(window.__pasBridge)를 부른다.

use js_sys::{Array, Function, Promise, Reflect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
mod edit;
mod info;
mod kan;
mod out;
mod save;
mod opens; mod autolist; mod pgback; mod libback;
// v2.6.3 (B) 화면 편집: 머리 칸 · 표 편집 · 서식 있는 글 · 글꼴/글자 스타일 · 여러 칸 · 다시 하기 · 잠금 · 인쇄 모드 · 검사 · 기록
mod hub; mod webhub; mod tip;
#[path = "../../ai/src/guard.rs"] mod guard; // AI가 낸 명령을 거르는 문은 ai 와 한 벌
mod conv; // 기본 편의: 표 셀 · 자동 목록 · 넘침 표시
mod mouse; // 마우스 기본 편의
mod hd;
mod tbl;
mod rt;
mod style;
mod multi;
mod rec; mod trace; // v2.6.29 고친 과정
mod prt;
mod pdfout; // v2.6.20 단추 한 번으로 PDF 파일
mod chk;
// v2.6.3 C: 묶음 · 인적사항 끼워 넣기 · 명령 · 기록 · 제안 · 위 줄
mod bundle;
mod cmd;
mod take; mod say; mod tocx; mod chk2; mod fit2; mod guide; mod pdfx; // v2.6.22 명령을 코어로 적용 · 명령을 말로
mod log;
mod person;
mod pitems;
mod propose;
mod ui;
mod preset;
mod rule;
mod ext; // 바깥 프로그램 창
mod imgcut; // v2.6.24 레이아웃 그림 → 칸
mod part; // v2.6.5 복합 칸 조각
mod words; // v2.6.8 화면 문구 표 (디자인 영역)
mod pal; // v2.6.13 색 프리셋
mod cell; // v2.6.13 표 셀 색
mod xlp; // v2.6.13 엑셀 표 붙여넣기
mod hist; // v2.6.19 지난 도장 기록
mod chat; // AI와 대화 (17번)
mod stamp; // v2.6.13 검수 도장
mod v269; // v2.6.9 칸 스타일 · 밀리미터 자리 · 칸 이름표
mod vq; // v2.6.13 그림 보기 품질
mod v2614; // v2.6.14 도형 · 꾸밈 더함
mod pool; mod imgq; mod lazy; // v2.6.14 큰 도형 모아 두기
mod pgl; // 페이지 차례를 화면 안에서 바로
mod pedit; // v2.6.22 「편집」 탭 · 통합정보 「쪽 구성」
mod note;
mod fitx;
mod edfix; // v2.6.20 글 고치기 고침
mod find;
mod lay; // v2.6.14 칸 목록 · 그림 자리
mod handles; // v2.6.20 여덟 손잡이 · 돌리기
mod inner; // v2.6.21 칸 크기를 따라가는 표 · 글
mod mover; // v2.6.20 칸 끌기 · 다른 페이지로
mod snapto; // v2.6.14 옆 칸 끝선에 붙기
mod pics; // v2.6.14 그림 목록 · 바꿔 넣기
mod picback; // v2.6.20 다시 펼친 문서의 보이는 범위
mod pg; // v2.6.14 페이지 차례 · 문서 바꿔 열기 // v2.6.14 꺾쇠 주기
mod aiconn; // AI 연결 창
mod aiset; // 통합정보의 AI · API · MCP · 플러그인 자리
mod shp;
mod ved;
mod smart; // v2.6.29 스마트 오브젝트 파일 하나로 꺼내기 · 끌어다 놓기 // 도형 편집 창 // v2.6.14 도형 고치기
mod hed; // v2.6.23 머리말 편집
mod foot; // 꼬리말 편집
mod cx; // 오른쪽 클릭 메뉴 (누른 영역별)
mod away; mod pan; // 작은 창 닫기 한 곳 · 화면 끌기
mod art; // v2.6.27 도형 꾸미기 · SVG 가져오기/내보내기
mod turn; // v2.6.16 칸 안 그림 돌리기
mod grp; // v2.6.16 그룹 · 칸 등록
mod comp; // v2.6.29 등록한 칸을 고치면 쓴 곳도 함께
mod cline; mod copyx; mod cwords; mod md; // v2.6.17 명령어 창
mod draw; // v2.6.17 그리기 · 변형 도구
mod jsx; mod keep; mod crash; mod dragx; // v2.6.20 보관 자리 · 멈춤 알림 · 끌기 그만두기
mod ai; // v2.6.23 AI의 눈과 손
mod safe; // v2.6.20 저장 지키기
mod resume; // v2.6.18 업데이트 · 꺼짐 뒤 하던 작업 이어서
mod tools; // v2.6.17 왼쪽 도구 모음
mod acts; mod keys; mod keyset; mod keypg; mod menu; mod bar; mod howto; // v2.6.21 메뉴바 · 아이콘줄 · 단축키 한 곳 · 도움말
mod setwin; // 설정 창
mod setfont; // 설정 창의 글꼴과 색 (대표 글꼴 · 새 문서 색)
mod winlink; // 윈도우 연결 · 탐색기에서 연 문서
mod packw; mod htmlout; mod wpack; // 파일 메뉴: 패키지 만들기 · HTML로 내보내기
mod dmapw; mod memow; mod memweb; // v2.6.28 데이터 지도 · 프로젝트 기억
mod webm; // 웹 모드 (HTML 원본 그대로 열기)
#[path = "../../src/interop/zipx.rs"] #[allow(dead_code)] mod zipx;
mod skin; // 스킨 파일 (자리마다 그림 · 움직임)
mod theme; // 나만의 테마 (패널마다 색 · 밝기 · 무늬)
mod view; // v2.6.16 넓은 대지 · 마우스 자리 확대 · 어두운 화면
mod num; mod wdock; // v2.6.20 패널 값 칸
mod vals; mod dock; mod fbar; mod peek; mod valfind; mod colw; mod oscroll; // v2.6.21 속성 패널
mod dsplit; mod lyr; mod lyrdrop; mod wlyr; // 오른쪽 패널 위아래 두 영역 · 레이어 창
mod outwin; // v2.6.27 내보내기 · 인쇄 창
mod paper; // v2.6.25 편집용지 설정
mod rtabs; // 오른쪽 세로 탭 줄
mod detach; // v2.6.28 도구창 떼어내기
mod look; // v2.6.10 단추 그림표 · 설명 풍선 · 위 도구줄 묶음

use web_sys::{Document, Element, HtmlElement, HtmlImageElement, HtmlInputElement, PointerEvent, WheelEvent, MouseEvent, KeyboardEvent, DragEvent};

// ───────────────────────── 작은 도구 ─────────────────────────
fn win() -> web_sys::Window { web_sys::window().unwrap() }
fn doc() -> Document { win().document().unwrap() }
fn q(sel: &str) -> Option<Element> { doc().query_selector(sel).ok().flatten() }
fn qa(sel: &str) -> Vec<Element> {
    let nl = doc().query_selector_all(sel).unwrap();
    (0..nl.length()).filter_map(|i| nl.item(i).and_then(|n| n.dyn_into::<Element>().ok())).collect()
}
fn qa_in(el: &Element, sel: &str) -> Vec<Element> {
    let nl = el.query_selector_all(sel).unwrap();
    (0..nl.length()).filter_map(|i| nl.item(i).and_then(|n| n.dyn_into::<Element>().ok())).collect()
}
/// 화면 요소로 봄. svg 요소가 와도 멈추지 않게 확인 없이 바꿈 (style · focus 는 둘 다 있고, 없는 값은 0으로 읽힘)
fn he(el: &Element) -> HtmlElement { el.clone().unchecked_into::<HtmlElement>() }
fn css(el: &Element, k: &str, v: &str) { let v = view::spot(el, k, v).unwrap_or_else(|| v.to_string()); let _ = he(el).style().set_property(k, &v); }
fn cls(el: &Element, c: &str, on: bool) { let _ = el.class_list().toggle_with_force(c, on); }
fn has(el: &Element, c: &str) -> bool { el.class_list().contains(c) }
thread_local! {
    /// v2.6.18 되돌리기에서 바뀐 칸만 다시 그릴 때의 칸 이름들 (None = 전부)
    static ONLY: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    /// 그림 서랍에 지금 그려 둔 목록 (쓰는 곳 수는 뺀 것)
    static TRAY: RefCell<String> = const { RefCell::new(String::new()) };
    /// 마지막 되돌리기가 화면에 다 그려진 때 (그 전에 눌려 밀려 있던 글쇠 반복은 버림)
    static UNDO_BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static UNDO_END: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}
/// 이 칸을 다시 그려야 하나
fn want(k: &str) -> bool { ONLY.with(|o| o.borrow().as_ref().map(|s| s.contains(k)).unwrap_or(true)) }
fn closest(t: &Option<web_sys::EventTarget>, sel: &str) -> Option<Element> {
    t.as_ref().and_then(|t| t.dyn_ref::<Element>()).and_then(|e| e.closest(sel).ok().flatten())
}
fn create(tag: &str, class: &str) -> Element { let e = doc().create_element(tag).unwrap(); e.set_class_name(class); e }
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn sv(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() } }
fn fv(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
fn now_ms() -> f64 { js_sys::Date::now() }
fn rand36() -> String {
    let n = (js_sys::Math::random() * 2_176_782_336.0) as u64; // 36^6
    let mut s = String::new();
    let mut x = n;
    for _ in 0..6 { let d = (x % 36) as u32; s.push(std::char::from_digit(d, 36).unwrap()); x /= 36; }
    s
}
fn listen<E: JsCast + wasm_bindgen::convert::FromWasmAbi + 'static>(target: &web_sys::EventTarget, ev: &str, passive: Option<bool>, f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    match passive {
        Some(p) => {
            let o = web_sys::AddEventListenerOptions::new();
            o.set_passive(p);
            let _ = target.add_event_listener_with_callback_and_add_event_listener_options(ev, c.as_ref().unchecked_ref(), &o);
        }
        None => { let _ = target.add_event_listener_with_callback(ev, c.as_ref().unchecked_ref()); }
    }
    c.forget();
}
fn bridge() -> JsValue { Reflect::get(&win(), &"__pasBridge".into()).unwrap_or(JsValue::UNDEFINED) }
async fn call(name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: Function = Reflect::get(&bridge(), &name.into())?.dyn_into()?;
    let arr = Array::new();
    for a in args { arr.push(a); }
    let r = f.apply(&bridge(), &arr)?;
    match r.dyn_into::<Promise>() { Ok(p) => JsFuture::from(p).await, Err(v) => Ok(v) }
}

// ───────────────────────── 자료 ─────────────────────────
#[derive(Serialize, Deserialize, Clone, Debug)]
struct View { src: String, z: f64, ox: f64, oy: f64,
    /// v2.6.16 칸 안 그림 돌림: 시계 방향 90°를 몇 번 (0~3). 0이면 문서에 적지 않음
    #[serde(default, skip_serializing_if = "is_zero")] r: i64 }
fn is_zero(n: &i64) -> bool { *n == 0 }
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Add { p: usize, kind: String, label: String,
    /// 배치표 칸을 옮기거나 복사해 만든 칸이면 그 원래 칸 (특수 칸 모양 · 배치표 내용을 이어받음)
    #[serde(default, skip_serializing_if = "Option::is_none")] from: Option<String> }
/// 브라우저에 보관한 상태. 칸이 하나도 없는 문서도 제목 · 여백 · 페이지를 고쳤을 수 있으므로, 못 읽는 것(칸 자리 줄이 아예 없음)만 버림
fn read_st(t: &str) -> Option<St> { let v: Value = serde_json::from_str(t).ok()?; if !v["geo"].is_object() { return None; } serde_json::from_value(v).ok() }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct St {
    geo: BTreeMap<String, [i64; 4]>,
    img: BTreeMap<String, Option<String>>,
    view: BTreeMap<String, View>,
    add: BTreeMap<String, Add>,
    del: BTreeMap<String, bool>,
    lab: BTreeMap<String, String>,
    txt: BTreeMap<String, String>,
    tpl: BTreeMap<String, String>,
    /// 칸 꾸밈: 바탕 · 글씨 · 글자(pt) · 테두리
    sty: BTreeMap<String, Value>,
    /// 자료 칸: 면적표 · 개요 · 타임라인 · 복합(칸 안 나눔)
    dat: BTreeMap<String, Value>,
    /// 판 설정을 바꾼 것 (간격 · 여백 · 머리 · 색) — 비어 있으면 배치표 그대로
    pan: Value,
    /// 서식 있는 글(조각) · 머리 칸 · 잠금 (v2.6.3)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rt: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    hd: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    lock: BTreeMap<String, String>,
    /// v2.6.9: 밀리미터 자리 [x, y, 너비, 높이] (격자 밖) · 칸 이름표
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    mm: BTreeMap<String, [f64; 4]>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    tag: BTreeMap<String, String>,
    /// v2.6.13 검수 도장 (편집.도장) — 화면에만, 출력에는 안 나옴
    #[serde(rename = "도장", skip_serializing_if = "Vec::is_empty")]
    stamp: Vec<Value>,
    /// 화면에서 바꾼 페이지 차례 (pgl.rs) — 비어 있으면 처음 배치표 그대로. 저장 문서에는 넣지 않음
    #[serde(rename = "쪽차례", skip_serializing_if = "Vec::is_empty")]
    pp: Vec<pgl::PageRef>,
    /// 이 판이 따로 다루지 않는 편집 정보(다른 판 · 다른 도구가 넣은 것)를 잃지 않고 그대로 저장
    #[serde(flatten)]
    ext: BTreeMap<String, Value>,
}
#[derive(Clone)]
struct Img { url: String, name: String, spec: Value, w: f64, h: f64, label: String, added: bool, file: String }
#[derive(Clone, Copy, PartialEq)]
enum Mode { View, Img, Blk }
enum Drag {
    Tray { s: String, g: Element },
    Smp { i: usize, x: f64, y: f64, g: Option<Element> },
    Swap { k: String, g: Element },
    Pan { k: String, x: f64, y: f64, ox: f64, oy: f64, s: f64 },
    /// v2.6.13 복합 칸 그림 조각 안 그림 위치 끌기: 처음 왼쪽 · 위(px, 칸 안 자리 기준) · 안 자리 · 그림 크기(px) · 움직일 쪽
    PPan { k: String, j: usize, x: f64, y: f64, l0: f64, t0: f64, rw: f64, rh: f64, iw: f64, ih: f64, ax: bool, ay: bool, moved: bool },
    Move(mover::Mv),
}
struct G { w: f64, h: f64, ml: f64, mt: f64, gut: f64, rgut: f64, cols: i64, rows: i64, cw: f64, rh: f64 }
impl G {
    /// 판(배치표 「판」 + 손본 판 설정)에서 격자 계산. 칸 너비 = (판 너비 − 여백 − 간격×(열−1)) ÷ 열
    /// → 바깥 여백선은 그대로, 간격만 바뀜. 간격을 1mm 늘리면 n칸 너비는 (n/열 − 1)mm만 바뀜 (12칸 전체는 그대로)
    fn new(g: &Value) -> G {
        let (cols, rows) = (g["cols"].as_i64().unwrap_or(12), g["rows"].as_i64().unwrap_or(12));
        let cw = (fv(&g["w"]) - fv(&g["ml"]) - fv(&g["mr"]) - (cols as f64 - 1.0) * fv(&g["gut"])) / cols as f64;
        let rh = (fv(&g["h"]) - fv(&g["mt"]) - fv(&g["mb"]) - (rows as f64 - 1.0) * fv(&g["rgut"])) / rows as f64;
        G { w: fv(&g["w"]), h: fv(&g["h"]), ml: fv(&g["ml"]), mt: fv(&g["mt"]), gut: fv(&g["gut"]), rgut: fv(&g["rgut"]), cols, rows, cw, rh }
    }
    fn x(&self, c: i64) -> f64 { self.ml + c as f64 * (self.cw + self.gut) }
    fn y(&self, r: i64) -> f64 { self.mt + r as f64 * (self.rh + self.rgut) }
    fn ww(&self, n: i64) -> f64 { n as f64 * self.cw + (n as f64 - 1.0) * self.gut }
    fn hh(&self, m: i64) -> f64 { m as f64 * self.rh + (m as f64 - 1.0) * self.rgut }
}
const PICK: [&str; 2] = ["img", "dwg"];
fn is_pick(k: &str) -> bool { PICK.contains(&k) }
fn kn(k: &str) -> &'static str { match k { "img" => "그림", "dwg" => "도면", "txt" => "글", "tbl" => "표", "role" => "역할", "mix" => "복합", _ => "강조" } }
/// 견본 하나: 칸 견본(몇 칸 묶음, 빈 자리에 넣음) 또는 쪽 레이아웃(지금 쪽 칸을 다시 놓음)
#[derive(Clone)]
struct Pat { name: String, slots: Vec<Slot>, page: bool, from: String, cat: &'static str, arr: String, dat: Vec<Value>, sty: Vec<Value>, user: Option<String>,
    /// 칸 프리셋의 PDF 묶음 · 원본 미리보기 (v2.6.4)
    bundle: String, pv: Option<String>,
    /// v2.6.16 등록한 칸의 속: 칸마다 mm 자리 · 글 · 서식 글 · 이름 (없으면 Null)
    inner: Value }
type Slot = (String, i64, i64, i64, i64);
fn sl(v: &[(&str, i64, i64, i64, i64)]) -> Vec<Slot> { v.iter().map(|s| (s.0.to_string(), s.1, s.2, s.3, s.4)).collect() }
/// 칸 견본 — 한 칸짜리와 「그림/도면/표 + 글」 묶음
fn group_samples() -> Vec<(&'static str, Vec<Slot>)> {
    vec![
        ("도면", sl(&[("dwg", 0, 4, 0, 4)])),
        ("도면 크게", sl(&[("dwg", 0, 6, 0, 8)])),
        ("도면 + 아래 설명", sl(&[("dwg", 0, 4, 0, 3), ("txt", 0, 4, 3, 1)])),
        ("도면 + 옆 설명", sl(&[("dwg", 0, 4, 0, 4), ("txt", 4, 2, 0, 4)])),
        ("도면 2장 + 아래 설명", sl(&[("dwg", 0, 3, 0, 4), ("dwg", 3, 3, 0, 4), ("txt", 0, 6, 4, 1)])),
        ("그림 + 작은 도면 2", sl(&[("img", 0, 4, 0, 4), ("dwg", 4, 2, 0, 2), ("dwg", 4, 2, 2, 2)])),
        ("그림", sl(&[("img", 0, 4, 0, 4)])),
        ("그림 크게", sl(&[("img", 0, 6, 0, 6)])),
        ("그림 띠", sl(&[("img", 0, 12, 0, 4)])),
        ("그림 + 아래 글", sl(&[("img", 0, 4, 0, 3), ("txt", 0, 4, 3, 1)])),
        ("그림 + 옆 글", sl(&[("img", 0, 4, 0, 4), ("txt", 4, 2, 0, 4)])),
        ("그림 2장 나란히", sl(&[("img", 0, 3, 0, 3), ("img", 3, 3, 0, 3)])),
        ("그림 3장 + 키워드", sl(&[("img", 0, 2, 0, 2), ("img", 2, 2, 0, 2), ("img", 4, 2, 0, 2), ("acc", 0, 2, 2, 1), ("acc", 2, 2, 2, 1), ("acc", 4, 2, 2, 1)])),
        ("표", sl(&[("tbl", 0, 4, 0, 4)])),
        ("표 + 아래 글", sl(&[("tbl", 0, 4, 0, 3), ("txt", 0, 4, 3, 1)])),
        ("글 + 표", sl(&[("txt", 0, 4, 0, 2), ("tbl", 0, 4, 2, 3)])),
        ("글", sl(&[("txt", 0, 4, 0, 3)])),
        ("역할", sl(&[("role", 0, 5, 0, 2)])),
        ("강조 (이슈 · 키워드)", sl(&[("acc", 0, 3, 0, 3)])),
        ("제목 강조 + 본문", sl(&[("acc", 0, 4, 0, 1), ("txt", 0, 4, 1, 3)])),
        ("글 2단", sl(&[("txt", 0, 3, 0, 4), ("txt", 3, 3, 0, 4)])),
    ]
}
/// 쪽 레이아웃 (12×12 한 쪽 전체)
fn page_layouts() -> Vec<(&'static str, Vec<Slot>)> {
    vec![
        ("전면 그림", sl(&[("img", 0, 12, 0, 12)])),
        ("큰 그림 + 글", sl(&[("img", 0, 8, 0, 12), ("txt", 8, 4, 0, 6), ("acc", 8, 4, 6, 6)])),
        ("반반", sl(&[("img", 0, 6, 0, 12), ("img", 6, 6, 0, 12)])),
        ("반반 + 글 줄", sl(&[("img", 0, 6, 0, 9), ("img", 6, 6, 0, 9), ("txt", 0, 6, 9, 3), ("txt", 6, 6, 9, 3)])),
        ("3단", sl(&[("img", 0, 4, 0, 9), ("img", 4, 4, 0, 9), ("img", 8, 4, 0, 9), ("acc", 0, 4, 9, 3), ("acc", 4, 4, 9, 3), ("acc", 8, 4, 9, 3)])),
        ("4분할", sl(&[("img", 0, 6, 0, 6), ("img", 6, 6, 0, 6), ("img", 0, 6, 6, 6), ("img", 6, 6, 6, 6)])),
        ("그림 6칸", sl(&[("img", 0, 4, 0, 6), ("img", 4, 4, 0, 6), ("img", 8, 4, 0, 6), ("img", 0, 4, 6, 6), ("img", 4, 4, 6, 6), ("img", 8, 4, 6, 6)])),
        ("위 띠 + 아래 4", sl(&[("img", 0, 12, 0, 7), ("dwg", 0, 3, 7, 5), ("dwg", 3, 3, 7, 5), ("dwg", 6, 3, 7, 5), ("dwg", 9, 3, 7, 5)])),
        ("오프닝 (P2)", sl(&[("img", 0, 7, 0, 8), ("role", 7, 5, 0, 2), ("tbl", 7, 5, 2, 2), ("acc", 7, 5, 4, 4), ("img", 0, 3, 8, 4), ("dwg", 3, 3, 8, 4), ("dwg", 6, 3, 8, 4), ("dwg", 9, 3, 8, 4)])),
        ("콘셉트 (P3)", sl(&[("tbl", 0, 3, 0, 4), ("img", 0, 3, 4, 8), ("img", 3, 6, 0, 8), ("acc", 3, 6, 8, 4), ("acc", 9, 3, 0, 4), ("acc", 9, 3, 4, 4), ("acc", 9, 3, 8, 4)])),
        ("배치 (P4)", sl(&[("dwg", 0, 3, 0, 4), ("dwg", 0, 3, 4, 4), ("dwg", 0, 3, 8, 4), ("dwg", 3, 6, 0, 9), ("txt", 3, 6, 9, 3), ("img", 9, 3, 0, 6), ("dwg", 9, 3, 6, 6)])),
        ("평면 · 단면 (P5)", sl(&[("dwg", 0, 5, 0, 8), ("dwg", 5, 5, 0, 8), ("tbl", 10, 2, 0, 8), ("dwg", 0, 4, 8, 4), ("dwg", 4, 4, 8, 4), ("dwg", 8, 4, 8, 4)])),
        ("특화 (P6)", sl(&[("dwg", 0, 7, 0, 7), ("dwg", 7, 5, 0, 7), ("acc", 0, 3, 7, 5), ("acc", 3, 3, 7, 5), ("acc", 6, 3, 7, 5), ("img", 9, 3, 7, 5)])),
        ("단계 비교 (P9)", sl(&[("dwg", 0, 6, 0, 9), ("dwg", 6, 6, 0, 9), ("acc", 0, 4, 9, 3), ("acc", 4, 4, 9, 3), ("acc", 8, 4, 9, 3)])),
        ("세 장면", sl(&[("img", 0, 4, 0, 9), ("img", 4, 4, 0, 9), ("img", 8, 4, 0, 9), ("acc", 0, 4, 9, 3), ("acc", 4, 4, 9, 3), ("acc", 8, 4, 9, 3)])),
        ("타임라인 (P10)", sl(&[("tbl", 0, 8, 0, 12), ("img", 8, 4, 0, 6), ("acc", 8, 4, 6, 6)])),
        ("글 2단", sl(&[("txt", 0, 6, 0, 12), ("txt", 6, 6, 0, 12)])),
    ]
}
/// 위계: 도면 > 그림 > 표 > 글 — 섞여 있으면 들어 있는 것 중 가장 높은 것
const CATS: [&str; 6] = [preset::PRESET, "도면", "그림", "표", "글", kan::MINE];
fn cat_of(slots: &[Slot]) -> &'static str {
    if slots.iter().any(|s| s.0 == "dwg") { "도면" } else if slots.iter().any(|s| s.0 == "img" || s.0 == "mix") { "그림" } else if slots.iter().any(|s| s.0 == "tbl") { "표" } else { "글" }
}
#[allow(dead_code)]
fn cat_of_old(slots: &[Slot]) -> &'static str {
    if slots.iter().any(|s| s.0 == "dwg") { "도면" } else if slots.iter().any(|s| s.0 == "img") { "그림" } else if slots.iter().any(|s| s.0 == "tbl") { "표" } else { "글" }
}
/// 배치 방식 — 주인공(도면·그림 / 표 / 글)이 몇 개, 어떻게 놓였고, 곁들인 칸이 어디 있는지
fn arr_of(slots: &[Slot], cat: &str) -> String {
    let has_txt = slots.iter().any(|s| s.0 == "txt");
    let main_k = |k: &str| match cat { "도면" | "그림" => k == "dwg" || k == "img", "표" => k == "tbl", _ => !has_txt || k == "txt" };
    let main: Vec<&Slot> = slots.iter().filter(|s| main_k(&s.0)).collect();
    let side: Vec<&Slot> = slots.iter().filter(|s| !main_k(&s.0)).collect();
    let area = |s: &Slot| s.2 * s.4;
    let mut areas: Vec<i64> = main.iter().map(|s| area(s)).collect();
    areas.sort_by(|a, b| b.cmp(a));
    let n = main.len();
    let head = if n == 1 { "한 개".to_string() }
        else if areas.iter().all(|a| *a == areas[0]) {
            if main.iter().all(|s| s.3 == main[0].3) { format!("나란히 {}", n) } else { format!("격자 {}", n) }
        } else if areas[0] >= areas[1] * 2 { "큰 것 1 + 작은 것".into() } else { "크기 섞음".into() };
    if side.is_empty() { return format!("{} · 곁들임 없음", head); }
    let (c0, c1) = (main.iter().map(|s| s.1).min().unwrap(), main.iter().map(|s| s.1 + s.2).max().unwrap());
    let (r0, r1) = (main.iter().map(|s| s.3).min().unwrap(), main.iter().map(|s| s.3 + s.4).max().unwrap());
    let pos = |s: &Slot| if s.3 >= r1 { "아래" } else if s.3 + s.4 <= r0 { "위" } else if s.1 >= c1 { "옆" } else if s.1 + s.2 <= c0 { "옆" } else { "사이사이" };
    let ps: Vec<&str> = side.iter().map(|s| pos(s)).collect();
    let where_ = if ps.iter().all(|p| *p == ps[0]) { ps[0] } else { "여러 곳" };
    let what = if side.iter().any(|s| s.0 == "tbl") { "표·글" } else if cat == "글" { "강조" } else { "글" };
    format!("{} · {} {}", head, where_, what)
}
fn mk_pat(name: String, slots: Vec<Slot>, page: bool, from: &str) -> Pat {
    let cat = cat_of(&slots);
    let arr = arr_of(&slots, cat);
    let n = slots.len();
    Pat { name, slots, page, from: from.into(), cat, arr, dat: vec![Value::Null; n], sty: vec![Value::Null; n], user: None, bundle: String::new(), pv: None, inner: Value::Null }
}
/// 전체 견본 목록 = 칸 견본 + 쪽 레이아웃 + 이 배치표의 쪽들(지금 들어 있는 배치를 그대로 견본으로)
fn catalog(plan: &Value) -> Vec<Pat> {
    // v2.6.4: 06\칸프리셋\ 폴더(목록.json + 레이아웃 파일)를 먼저. 기본 레이아웃도 그 폴더에 파일로 있으면 코드 안 것 대신 씀
    let (kan_pre, base_pre) = preset::pats();
    let mut v: Vec<Pat> = if preset::has_base() { base_pre } else {
        let mut v: Vec<Pat> = group_samples().into_iter().map(|(n, s)| mk_pat(n.into(), s, false, "칸 견본")).collect();
        v.extend(page_layouts().into_iter().map(|(n, s)| mk_pat(n.into(), s, true, "페이지 레이아웃")));
        v
    };
    v.extend(kan_pre);
    let mut seen: Vec<Vec<Slot>> = v.iter().filter(|p| p.page).map(|p| { let mut s = p.slots.clone(); s.sort(); s }).collect();
    if let Some(pages) = plan["쪽"].as_array() {
        for (pi, pg) in pages.iter().enumerate() {
            let slots: Vec<Slot> = pg["블록"].as_array().map(|bs| bs.iter().filter_map(|b| {
                let k = sv(&b["k"]);
                if !matches!(k.as_str(), "img" | "dwg" | "txt" | "tbl" | "role" | "acc") { return None; }
                Some((k, b["c"].as_i64()?, b["n"].as_i64()?, b["r"].as_i64()?, b["m"].as_i64()?))
            }).collect()).unwrap_or_default();
            if slots.is_empty() { continue; }
            let mut key = slots.clone(); key.sort();
            if seen.contains(&key) { continue; }
            seen.push(key);
            v.push(mk_pat(format!("{:02}페이지 · {}", pi, sv(&pg["이름"])), slots, true, "이 포트폴리오의 페이지"));
        }
    }
    v
}

struct App {
    plan: Value,
    plan_name: String,
    key: String,
    g: G,
    imgs: BTreeMap<String, Img>,
    orig_geo: BTreeMap<String, [i64; 4]>,
    orig_img: BTreeMap<String, Option<String>>,
    s: St,
    undo: Vec<String>,
    mode: Mode,
    cur: usize,
    drag: Option<Drag>,
    save_timer: Option<i32>,
    /// 마지막으로 내보낸 때의 손본 상태 (같으면 「내보냄」)
    exp_sig: String,
    /// 칸 견본 · 레이아웃 목록 (카테고리 · 배치 방식으로 나눔)
    cat: Vec<Pat>,
    orig_sty: BTreeMap<String, Value>,
    orig_dat: BTreeMap<String, Value>,
    /// 칸 · 레이아웃에서 고른 칸 (속성 창)
    sel: Option<String>,
    /// 내 견본 라이브러리 {칸: [...], 레이아웃: [...]}
    lib: Value,
    /// 바탕 배치표 지문 (저장 파일이 이 시안 것인지)
    base: String,
    /// 복사한 칸 · 붙여 넣는 중인 칸 · 놓을 자리
    clip: Option<Value>,
    placing: Option<Value>,
    place_at: Option<(usize, i64, i64)>,
}
thread_local! { static APP: RefCell<Option<App>> = RefCell::new(None); }
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}
fn is_orig(k: &str) -> bool { let mut it = k.split('_'); matches!((it.next(), it.next(), it.next()), (Some(a), Some(b), None) if a.parse::<usize>().is_ok() && b.parse::<usize>().is_ok()) }
thread_local! {
    /// 방금 보관한 상태의 지문 (같은 것을 다시 풀지 않게)
    static NOW_SIG: RefCell<Option<String>> = const { RefCell::new(None) };
    /// 곧 보관하며 셀 것이라 그리면서는 손본 칸을 세지 않음
    static NO_COUNT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 손본 배치표 칸 (바뀐 칸만 다시 견주려고 · 다른 때에는 새로 셈)
    static EDN: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    /// 처음 배치의 지문 (EDN과 같은 때에 새로)
    static SIG0: RefCell<Option<String>> = const { RefCell::new(None) };
}
thread_local! { static ELS: RefCell<HashMap<String, Element>> = RefCell::new(HashMap::new()); }
/// 열려 있는 창이 있나 — 문서 전체를 훑는 긴 고르개 대신 (번호 = on이 붙은 것 · 이름 = 같은 갈래)
fn opened(ids: &[&str], cl: &[&str]) -> bool {
    ids.iter().any(|i| doc().get_element_by_id(i).map(|e| has(&e, "on")).unwrap_or(false)) || cl.iter().any(|c| on_body(c).iter().any(|e| has(e, "on")))
}
/// 몸통 바로 밑의 것 (창 · 메뉴)
fn on_body(c: &str) -> Vec<Element> { let Some(b) = doc().body() else { return vec![] }; let l = b.children(); (0..l.length()).filter_map(|i| l.item(i)).filter(|e| has(e, c)).collect() }
fn by_class(c: &str) -> Vec<Element> { let l = doc().get_elements_by_class_name(c); (0..l.length()).filter_map(|i| l.item(i)).collect() }
/// 바뀐 칸만 그리는 중인가
fn only_some() -> bool { ONLY.with(|o| o.borrow().is_some()) }
/// 이름으로 요소 찾기. 한 번 찾은 것은 기억해 문서 전체를 다시 훑지 않음 (빠졌거나 이름이 바뀌었으면 다시 찾음)
fn find_el(key: String, attr: &str, v: &str, sel: impl Fn() -> String) -> Option<Element> {
    if let Some(e) = ELS.with(|m| m.borrow().get(&key).cloned()) { if e.is_connected() && e.get_attribute(attr).as_deref() == Some(v) { return Some(e); } }
    let e = q(&sel());
    ELS.with(|m| { let mut m = m.borrow_mut(); match &e { Some(e) => { m.insert(key, e.clone()); } None => { m.remove(&key); } } });
    e
}
/// 새 이름을 붙인 요소를 미리 기억 (페이지를 옮긴 뒤 하나씩 다시 찾지 않게)
fn know(key: String, e: &Element) { ELS.with(|m| { m.borrow_mut().insert(key, e.clone()); }); }
fn blk(k: &str) -> Option<Element> { find_el(format!("b{}", k), "data-k", k, || format!(".blk[data-k=\"{}\"]", k)) }
fn sheet_of(p: usize) -> Option<Element> { let v = p.to_string(); find_el(format!("s{}", v), "data-p", &v, || format!(".sheet[data-p=\"{}\"]", v)) }
fn data(el: &Element, k: &str) -> String { el.get_attribute(&format!("data-{}", k)).unwrap_or_default() }

impl App {
    fn ob(&self, k: &str) -> &Value {
        let mut it = k.split('_');
        let p: usize = it.next().unwrap().parse().unwrap();
        let b: usize = it.next().unwrap().parse().unwrap();
        &self.plan["쪽"][p]["블록"][b]
    }
    fn page_of(&self, k: &str) -> usize { if is_orig(k) { k.split('_').next().unwrap().parse().unwrap() } else { self.s.add.get(k).map(|a| a.p).unwrap_or(usize::MAX) } }
    fn live(&self, k: &str) -> bool { !self.s.del.get(k).copied().unwrap_or(false) && (is_orig(k) || self.s.add.contains_key(k)) }
    fn page_keys(&self, p: usize) -> Vec<String> { self.s.geo.keys().filter(|k| self.live(k) && self.page_of(k) == p).cloned().collect() }
    fn img_of(&self, k: &str) -> Option<String> { self.s.img.get(k).cloned().flatten() }
    fn snap(&mut self) {
        pool::pack_all(&mut self.s.dat); // v2.6.14 큰 도형은 한 벌만
        self.undo.push(serde_json::to_string(&self.s).unwrap());
        // 되돌리기 200번 · 합쳐 80MB까지
        let mut sum: usize = self.undo.iter().map(|u| u.len()).sum();
        while self.undo.len() > 200 || (sum > 80_000_000 && self.undo.len() > 10) { sum -= self.undo.remove(0).len(); info::on_trim(); comp::on_trim(); }
    }
    fn save(&mut self) {
        v269::fill_tags(self); // v2.6.9 이름표 없는 칸에 이름표
        let fitted = self.refit_shapes(); // v2.6.20 직접 그린 선 · 원은 칸 크기를 따라 좌표만
        let ch = rec::on_save(self); // 잠금 검사 · 기록 (v2.6.3)
        pool::pack_all(&mut self.s.dat);
        pool::store(&self.key, &self.s.dat);
        let t = self.sig();
        let ok = keep::put(&self.key, &t);
        if !ok { pool::full_warn(); }
        NOW_SIG.with(|n| *n.borrow_mut() = Some(safe::hash(&t)));
        self.count_of(ch); keep::mark(&self.key, ok);
        NOW_SIG.with(|n| *n.borrow_mut() = None);
        if !fitted.is_empty() { self.render_some(fitted); }
        pgback::soon();
    }
    fn refit_shapes(&mut self) -> HashSet<String> {
        let mine = [cwords::LINE_NAME, cwords::SHAPE_NAME];
        let new: Vec<(String, Value)> = self.s.dat.iter().filter(|(k, d)| d["par"] == "none" && self.live(k)).filter_map(|(k, d)| {
            let name = self.s.add.get(k).map(|a| a.label.clone()).unwrap_or_else(|| if is_orig(k) { sv(&self.ob(k)["label"]) } else { String::new() });
            if !mine.contains(&name.as_str()) { return None; }
            let r = v269::rect(self, k);
            pas_core::shapefit::refit(d, r[2], r[3]).map(|n| (k.clone(), n))
        }).collect();
        new.into_iter().map(|(k, n)| { self.s.dat.insert(k.clone(), n); k }).collect()
    }
    fn sig(&self) -> String { serde_json::to_string(&self.s).unwrap() }
    /// 칸 상태 + 통합정보 (저장했는지 견주는 값 · v2.6.20)
    fn full_sig(&self) -> String { format!("#{}\n{}", NOW_SIG.with(|n| n.borrow().clone()).unwrap_or_else(|| safe::hash(&self.sig())), safe::set_sig()) }
    /// 처음 배치에서 손본 것이 있고, 마지막 내보내기 뒤에 또 바뀌었으면 true
    fn unexported(&self) -> bool { let f = self.full_sig(); f != self.exp_sig && (!self.s.pp.is_empty() || safe::set_differs(f.rsplit('\n').next().unwrap_or("")) || self.moved(f.trim_start_matches('#').split('\n').next().unwrap_or(""))) }
    /// 처음 배치와 다른가 — 눈에 띄게 다르면 글로 풀어 견주지 않음
    fn moved(&self, now: &str) -> bool {
        if self.s.geo != self.orig_geo || self.s.img != self.orig_img || EDN.with(|e| e.borrow().as_ref().map(|e| !e.is_empty()).unwrap_or(false)) { return true; }
        SIG0.with(|s| s.borrow_mut().get_or_insert_with(|| safe::hash(&serde_json::to_string(&self.fresh()).unwrap())) != now)
    }
    /// 저장을 시작할 때의 상태(sig)까지 저장됨 — 그 사이 고친 것이 있으면 「저장 안 함」 그대로
    fn mark_saved(&mut self, sig: String) -> bool {
        if sig == self.full_sig() { self.mark_exported(); return true; }
        self.exp_sig = sig;
        if let Ok(Some(ls)) = win().local_storage() { let _ = ls.set_item(&format!("{}:내보냄", self.key), &self.exp_sig); }
        self.count();
        false
    }
    fn mark_exported(&mut self) {
        self.exp_sig = self.full_sig();
        if let Ok(Some(ls)) = win().local_storage() { let _ = ls.set_item(&format!("{}:내보냄", self.key), &self.exp_sig); }
        self.count(); keep::saved(&self.key);
    }
    fn fresh(&self) -> St { let (rt, hd, lock) = hub::orig(); let (mm, tag) = v269::orig(); St { geo: self.orig_geo.clone(), img: self.orig_img.clone(), sty: self.orig_sty.clone(), dat: self.orig_dat.clone(), rt, hd, lock, mm, tag, stamp: self.plan["도장"].as_array().cloned().unwrap_or_default(), view: picback::orig(), pp: self.s.pp.clone(), ..Default::default() } }
    /// 지금 판 = 배치표 「판」 + 손본 판 설정. 머리 = 위 여백(hdrTop) + 머리 높이 + 머리–칸 간격 → 칸 영역 위(mt)
    fn pan_eff(&self) -> Value {
        let mut p = self.plan["판"].clone();
        if !p.is_object() { p = json!({}); }
        let (top0, mt0) = (fv(&p["hdrTop"]), fv(&p["mt"]));
        if p.get("머리높이").is_none() { p["머리높이"] = json!(((mt0 - top0) * 0.86 * 100.0).round() / 100.0); }
        if p.get("머리간격").is_none() { p["머리간격"] = json!(((mt0 - top0) * 0.14 * 100.0).round() / 100.0); }
        if let Value::Object(o) = &self.s.pan {
            for (k, v) in o {
                if (k == "색" || k == "머리" || k == "머리띠" || k == "쪽번호") && v.is_object() {
                    if !p[k].is_object() { p[k] = json!({}); }
                    for (kk, vv) in v.as_object().unwrap() { p[k][kk] = vv.clone(); }
                } else { p[k] = v.clone(); }
            }
            if o.contains_key("mb") { p["footY"] = json!(fv(&p["h"]) - fv(&p["mb"]) / 2.0); }
        }
        p["mt"] = json!(fv(&p["hdrTop"]) + fv(&p["머리높이"]) + fv(&p["머리간격"]));
        pas_core::layout::derive(&mut p); // v2.6.4 머리 띠 · 전체 줄 수 · 쪽번호
        p
    }
    /// 판 설정이 바뀌면: 격자 · 모든 칸 · 머리 · 쪽 번호 · 격자 그림을 다시 놓음
    /// 칸 하나 고르기 — 오른쪽 '고른 칸' 패널을 그 칸으로
    pub fn select(&mut self, k: &str) {
        self.sel = Some(k.to_string());
        hub::on_select(k);
        { let p = self.page_of(k); if p != usize::MAX && p != self.cur { self.set_cur(p); } } // 고른 칸의 쪽이 '지금 쪽'
        for e in qa(".blk.sel") { cls(&e, "sel", false); }
        if let Some(el) = blk(k) { cls(&el, "sel", true); }
        kan::draw_prop(self);
        edit::side_tab("sel");
        edit::update_ftb(self);
    }
    fn regeom(&mut self) {
        self.g = G::new(&self.pan_eff());
        kan::apply_pan_dom(self);
        self.render_all();
    }
    fn kind_of(&self, k: &str) -> String { if is_orig(k) { sv(&self.ob(k)["k"]) } else { self.s.add.get(k).map(|a| a.kind.clone()).unwrap_or_default() } }

    // 그림 놓기 계산 (mm)
    fn base(&self, k: &str, src: &str) -> (f64, f64, f64, f64) {
        let r = v269::rect(self, k);
        let hs = if self.s.mm.contains_key(k) { 1.0 } else { hd::hscale(self, self.page_of(k)) };
        let (bw, bh) = (r[2], (r[3] * hs - kan::cap_out_h(self, k)).max(if self.s.mm.contains_key(k) { 0.5 } else { 5.0 }));
        let it = &self.imgs[src];
        let ar = if turn::of(self, k, src) % 2 == 1 { it.h / it.w } else { it.w / it.h };
        let uf = kan::fit_of(self, k);
        let ins = if uf.as_deref() == Some("contain") { 1.0 } else { 0.0 }; // 화면에서 고른 「다 보이기」: 테두리에 가리지 않게 1mm 안쪽 (v2.6.3)
        let fit = uf.unwrap_or_else(|| it.spec.get("맞춤").and_then(|v| v.as_str()).unwrap_or("cover").to_string());
        let fit = fit.as_str();
        let w0 = if fit == "contain" { (bw - ins).max(1.0).min((bh - ins).max(1.0) * ar) } else { bw.max(bh * ar) };
        (bw, bh, ar, w0)
    }
    fn get_view(&self, k: &str, src: &str) -> View {
        if let Some(v) = self.s.view.get(k) { if v.src == src { return v.clone(); } }
        let pos = if src == k { self.imgs[src].spec.get("위치").and_then(|v| v.as_str()).unwrap_or("50% 50%").to_string() } else { "50% 50%".into() };
        let pp: Vec<f64> = pos.split_whitespace().map(|x| x.trim_end_matches('%').parse::<f64>().unwrap_or(50.0) / 100.0).collect();
        let (px, py) = (*pp.first().unwrap_or(&0.5), *pp.get(1).unwrap_or(&0.5));
        let (bw, bh, ar, w0) = self.base(k, src);
        let (w, h) = (w0, w0 / ar);
        let (left, top) = ((bw - w) * px, (bh - h) * py);
        View { src: src.into(), z: 1.0, ox: (bw / 2.0 - left) / w, oy: (bh / 2.0 - top) / h, r: 0 }
    }
    fn place(&self, k: &str) {
        let Some(el) = blk(k) else { return };
        let src = self.img_of(k);
        let mut im = el.query_selector(":scope > img.fill").ok().flatten();
        let mut cap = el.query_selector(":scope > .src").ok().flatten();
        cls(&el, "hasimg", src.is_some());
        let empty = src.is_none() && el.query_selector(".state, .tx, .mx, .tl, .toc, .dl, .card, .dat").ok().flatten().is_none();
        cls(&el, "empty-now", empty);
        let Some(src) = src else { if let Some(i) = im { i.remove(); } if let Some(c) = cap { c.remove(); } return };
        let it = &self.imgs[&src];
        if im.is_none() { let i = create("img", "fill"); i.set_attribute("draggable", "false").ok(); let _ = el.insert_before(&i, el.first_child().as_ref()); im = Some(i); }
        let im = im.unwrap();
        if data(&im, "u") != src { imgq::put(&im, &it.url); im.set_attribute("data-u", &src).ok(); }
        if cap.is_none() { let c = create("div", "src"); el.append_child(&c).ok(); cap = Some(c); }
        cap.unwrap().set_text_content(Some(&it.name));
        let (bw, bh, ar, w0) = self.base(k, &src);
        let v = self.get_view(k, &src);
        let (w, h) = (w0 * v.z, w0 * v.z / ar);
        // 돌린 그림: 요소는 돌리기 전 크기로 두고 가운데를 맞춰 돌림 (w · h는 돌린 뒤 보이는 크기)
        let (ew, eh) = if v.r % 2 == 1 { (h, w) } else { (w, h) };
        for (a, b) in [("inset", "auto".to_string()), ("object-fit", "fill".into()), ("width", format!("{}mm", ew)), ("height", format!("{}mm", eh)),
                       ("left", format!("{}mm", bw / 2.0 - v.ox * w + (w - ew) / 2.0)), ("top", format!("{}mm", bh / 2.0 - v.oy * h + (h - eh) / 2.0))] {
            css(&im, a, &b);
        }
        turn::css_turn(&im, v.r);
        draw::css_mir(&im, draw::mir_of(self, k), (bw - 2.0 * (bw / 2.0 - v.ox * w + w / 2.0), bh - 2.0 * (bh / 2.0 - v.oy * h + h / 2.0)));
    }
    fn geo(&self, k: &str) {
        let (Some(el), Some(g)) = (blk(k), self.s.geo.get(k)) else { return };
        cls(&el, "mmfix", self.s.mm.contains_key(k));
        handles::mark_out(self, k, &el);
        if let Some(m) = self.s.mm.get(k) { // v2.6.9 밀리미터 자리는 그 숫자 그대로
            for (p, v) in [("left", m[0]), ("top", m[1]), ("width", m[2]), ("height", m[3])] { css(&el, p, &format!("{}mm", v)); }
            return;
        }
        let (y, hh) = hd::yfix(self, self.page_of(k), self.g.y(g[2]), self.g.hh(g[3])); // 머리 칸 「칸 맞추기」
        css(&el, "left", &format!("{}mm", self.g.x(g[0])));
        css(&el, "top", &format!("{}mm", y));
        css(&el, "width", &format!("{}mm", self.g.ww(g[1])));
        css(&el, "height", &format!("{}mm", hh));
    }
    fn edited(&self, k: &str) -> bool {
        if !is_orig(k) { return true; }
        self.s.geo.get(k) != self.orig_geo.get(k) || self.s.img.get(k) != self.orig_img.get(k) || picback::changed(&self.s, k)
            || self.s.del.get(k).copied().unwrap_or(false) || self.s.lab.contains_key(k) || self.s.txt.contains_key(k)
            || self.s.sty.get(k) != self.orig_sty.get(k) || self.s.dat.get(k) != self.orig_dat.get(k) || hub::edited(self, k) || v269::edited(self, k)
    }
    fn overlaps(&self) {
        for sh in lazy::passed() {
            let p: usize = data(&sh, "p").parse().unwrap_or(0);
            let ks = self.page_keys(p);
            let mut bad = HashSet::new();
            for i in 0..ks.len() { for j in i + 1..ks.len() {
                let (a, b) = (v269::rect(self, &ks[i]), v269::rect(self, &ks[j])); // v2.6.9 밀리미터 자리도
                const E: f64 = 0.05;
                if a[0] + E < b[0] + b[2] && b[0] + E < a[0] + a[2] && a[1] + E < b[1] + b[3] && b[1] + E < a[1] + a[3] { bad.insert(ks[i].clone()); bad.insert(ks[j].clone()); }
            } }
            for k in ks { if let Some(e) = blk(&k) { cls(&e, "ovl", bad.contains(&k)); } }
        }
    }
    fn count(&self) {
        let ed: HashSet<String> = self.s.geo.keys().filter(|k| is_orig(k) && self.edited(k)).cloned().collect();
        EDN.with(|e| *e.borrow_mut() = Some(ed));
        SIG0.with(|s| *s.borrow_mut() = None);
        self.count_up();
    }
    /// 칸 ch만 바뀐 때 (None = 모름)
    fn count_of(&self, ch: Option<HashSet<String>>) {
        let ok = ch.map(|ch| EDN.with(|e| match e.borrow_mut().as_mut() {
            Some(e) => { for k in ch.iter().filter(|k| is_orig(k)) { if self.s.geo.contains_key(k) && self.edited(k) { e.insert(k.clone()); } else { e.remove(k); } } true }
            None => false,
        })).unwrap_or(false);
        if ok { self.count_up(); } else { self.count(); }
    }
    fn count_up(&self) {
        let n = EDN.with(|e| e.borrow().as_ref().map(|e| e.len()).unwrap_or(0)) + self.s.geo.keys().filter(|k| !is_orig(k) && self.live(k)).count()
            + self.s.del.keys().filter(|k| is_orig(k) && !self.s.geo.contains_key(*k)).count();
        let pending = self.unexported(); keep::pend(pending);
        if let Some(c) = q("#cnt") {
            c.set_text_content(Some(&if n > 0 { format!("손본 칸 {}개 · {}", n, if pending { "아직 저장 안 함" } else { "저장함" }) } else if pending { "통합정보 고침 · 아직 저장 안 함".into() } else { String::new() }));
            cls(&c, "warn", pending);
        }
    }
    fn ensure_dom(&self) {
        // 바뀐 칸만 그릴 때는 그 칸들만 찾음
        let some: Option<Vec<String>> = ONLY.with(|o| o.borrow().as_ref().map(|ks| ks.iter().cloned().collect()));
        let els = || match &some { Some(ks) => ks.iter().filter_map(|k| blk(k)).collect(), None => qa(".blk[data-k]") };
        for el in els() { let k = data(&el, "k"); if !is_orig(&k) && !self.s.add.contains_key(&k) { el.remove(); } }
        for (k, a) in &self.s.add {
            if !want(k) { continue; }
            let el = match blk(k) {
                Some(e) => {
                    // 다른 쪽으로 옮긴 칸은 그 쪽 판 안으로
                    if let Some(sh) = sheet_of(a.p) { if e.closest(".sheet").ok().flatten().map(|x| !x.is_same_node(Some(&sh))).unwrap_or(true) { sh.append_child(&e).ok(); } }
                    e
                }
                None => {
                    let e = create("div", "");
                    e.set_attribute("data-k", k).ok();
                    if let Some(sh) = sheet_of(a.p) { sh.append_child(&e).ok(); }
                    // 배치표 칸에서 옮겨 온 칸: 특수 칸 모양(프로젝트 카드 · 단계표 · 목차 …)과 글을 그대로 가져옴
                    if let Some(o) = a.from.as_ref().and_then(|f| blk(f)) {
                        for c in qa_in(&o, ":scope > *") {
                            if ["lab", "swap", "rzh", "kill", "fill", "src", "dat"].iter().any(|x| has(&c, x)) { continue; }
                            if let Ok(n) = c.clone_node_with_deep(true) { e.append_child(&n).ok(); }
                        }
                    }
                    e
                }
            };
            let was_sel = has(&el, "sel");
            el.set_class_name(&format!("blk k-{} newblk", a.kind));
            if was_sel { cls(&el, "sel", true); }
            if let Some(sh) = sheet_of(a.p) {
                let pc = win().get_computed_style(&sh).ok().flatten().and_then(|s| s.get_property_value("--pc").ok()).unwrap_or_default();
                css(&el, "--pc", &pc);
            }
            if el.query_selector(":scope > .lab").ok().flatten().is_none() {
                let l = create("div", "lab");
                l.set_inner_html(r#"<span class="bar"></span><span class="lt"></span>"#);
                el.append_child(&l).ok();
            }
            if !is_pick(&a.kind) && a.kind != "mix" && el.query_selector(":scope > .tx").ok().flatten().is_none() {
                let t = create("div", "tx");
                css(&t, "font-size", "7.5pt");
                el.append_child(&t).ok();
            }
            decorate(&el);
        }
        let active = doc().active_element();
        for el in els() {
            let k = data(&el, "k");
            if !want(&k) { continue; }
            cls(&el, "gone", self.s.del.get(&k).copied().unwrap_or(false));
            if !lazy::pass(self.page_of(&k)) { continue; }
            decorate(&el);
            wrap_label(&el);
            // 어떤 칸이든(그림 · 도면 · 복합 빼고) 내용을 채울 글 상자를 둠 — 배치표에 글이 없던 표 칸도
            { let kd = self.kind_of(&k); if !is_pick(&kd) && kd != "mix" && el.query_selector(":scope > .tx").ok().flatten().is_none() {
                let t = create("div", "tx"); css(&t, "font-size", "7.5pt");
                let tt = kan::text_of(self, &k); if !tt.trim().is_empty() { t.set_text_content(Some(&tt)); }
                el.append_child(&t).ok();
            } }
            let lab = if let Some(l) = self.s.lab.get(&k) { l.clone() } else if is_orig(&k) { sv(&self.ob(&k)["label"]) } else { self.s.add.get(&k).map(|a| a.label.clone()).unwrap_or_default() };
            cls(&el, "lab0", lab.trim().is_empty() && active.as_ref().map(|x| el.contains(Some(x.as_ref()))) != Some(true));
            if let Some(lt) = el.query_selector(":scope > .lab .lt").ok().flatten() {
                if lt.text_content().unwrap_or_default() != lab && active.as_ref() != Some(&lt) { lt.set_text_content(Some(&lab)); }
            }
            if let Some(tx) = el.query_selector(":scope > .tx").ok().flatten() { match self.s.txt.get(&k) {
                Some(t) => { if active.as_ref() != Some(&tx) { tx.set_text_content(Some(t)); } tx.set_attribute("data-own", "").ok(); }
                // 되돌려서 고친 글이 없어졌으면 배치표의 글로 (안 그러면 되돌려도 화면에는 고친 글이 남음)
                None if tx.has_attribute("data-own") => { tx.remove_attribute("data-own").ok(); tx.set_text_content(Some(&kan::text_of(self, &k))); }
                None => {}
            } }
        }
    }
    fn render_all(&self) {
        ONLY.with(|o| lazy::begin(self, o.borrow().as_ref()));
        self.ensure_dom();
        for k in self.s.geo.keys().filter(|k| self.wanted(k)) { if let Some(el) = blk(k) { self.geo(k); kan::render(self, k, &el); kan::render_card(self, k, &el); self.place(k); kan::apply_sty(self, k, &el); cls(&el, "edited", self.edited(k)); cls(&el, "sel", self.sel.as_deref() == Some(k.as_str())); } }
        for sh in lazy::passed() { self.grid_of(&sh); }
        self.overlaps();
        if !lazy::filling() {
            if !NO_COUNT.with(|c| c.get()) { self.count(); }
            self.draw_tray();
            edit::update_ftb(self);
        }
        hub::after_render(self);
        let mut cc = vec![]; // 먼저 다 읽고 나서 씀 (번갈아 하면 칸마다 자리를 다시 셈함)
        for k in self.s.geo.keys().filter(|k| self.wanted(k)) { if let Some(el) = blk(k) { cc.push((count_of(&el), el)); } }
        for (n, el) in cc { put_count(&el, n); } // 서식 글까지 놓인 뒤에 셈 (v2.6.18)
        stamp::draw(self);
        note::draw(self); shp::after(self); hed::after(self); foot::after(self); // v2.6.14
        edit::z_draw(self); handles::draw(self); // v2.6.20
        lazy::far_texts(self);
        lazy::end(self);
    }
    /// 이번에 속까지 그릴 칸인가 (바뀐 칸이고 가까운 페이지)
    fn wanted(&self, k: &str) -> bool { want(k) && lazy::pass(self.page_of(k)) }
    /// 시트에 격자 그림이 없으면 넣음
    fn grid_of(&self, sh: &Element) {
        if sh.query_selector(":scope > .gridov").ok().flatten().is_some() { return; }
        let ov = create("div", "gridov");
        sh.append_child(&ov).ok();
        kan::grid_html(self, &self.pan_eff(), &ov);
    }
    /// 손놀림 하나를 마침: 바뀐 칸만 다시 그리고 보관 (칸 밖이 바뀌었으면 모두). 손본 칸 수는 보관할 때 한 번만 셈
    fn commit(&mut self) { self.commit_with(HashSet::new()); }
    fn commit_with(&mut self, mut also: HashSet<String>) {
        v269::fill_tags(self);
        also.extend(self.refit_shapes());
        NO_COUNT.with(|c| c.set(true));
        match rec::touched(self) { Some(mut ks) => { ks.extend(also); self.render_some(ks) } None => self.render_all() }
        NO_COUNT.with(|c| c.set(false));
        self.save();
    }
    /// v2.6.18 바뀐 칸만 다시 그림 (판 · 머리 · 끼운 페이지가 그대로일 때)
    fn render_some(&self, ks: HashSet<String>) {
        ONLY.with(|o| *o.borrow_mut() = Some(ks));
        self.render_all();
        ONLY.with(|o| *o.borrow_mut() = None);
    }
    /// '지금 쪽'이 다른 탭에 숨어 있거나 화면 밖이면, 지금 보이는 쪽 중 화면에 가장 많이 걸친 쪽으로 바꿈
    /// (탭을 바꾼 뒤 레이아웃 · 견본을 누르면 안 보이는 표지 쪽에 들어가던 문제)
    pub fn cur_visible(&mut self) {
        let vh = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0);
        let seen = |el: &Element| -> f64 {
            if he(el).offset_parent().is_none() { return 0.0; }
            let r = el.get_bounding_client_rect();
            (r.bottom().min(vh) - r.top().max(0.0)).max(0.0)
        };
        if let Some(sh) = sheet_of(self.cur) { if seen(&sh) > 40.0 { return; } }
        let mut best: Option<(f64, usize)> = None;
        for sh in qa(".sheet[data-p]") {
            let v = seen(&sh);
            if v <= 0.0 { continue; }
            let p: usize = data(&sh, "p").parse().unwrap_or(0);
            if best.map(|b| v > b.0).unwrap_or(true) { best = Some((v, p)); }
        }
        if let Some((_, p)) = best { self.set_cur(p); }
    }
    fn set_cur(&mut self, p: usize) {
        self.cur = p;
        lazy::one(self, p);
        for s in qa(".sheet.cur") { cls(&s, "cur", false); }
        let sh = sheet_of(p);
        if let Some(s) = &sh { cls(s, "cur", true); }
        let pno = sh.as_ref().and_then(|s| s.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(".pcap b").ok().flatten()).and_then(|b| b.text_content()).unwrap_or_default();
        let name = sv(&self.plan["쪽"][p]["이름"]);
        let tpl = self.s.tpl.get(&p.to_string()).map(|t| format!(" ({})", t)).unwrap_or_default();
        if let Some(e) = q("#sdP") { e.set_text_content(Some(&format!(" · 대상: {} {}{}", pno, name, tpl))); }
    }
    fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        let b = doc().body().unwrap();
        cls(&b, "m-img", m == Mode::Img);
        cls(&b, "m-blk", m == Mode::Blk);
        for (id, mm) in [("#mView", Mode::View), ("#mImg", Mode::Img), ("#mBlk", Mode::Blk)] { if let Some(e) = q(id) { cls(&e, "on", m == mm); } }
        if let Some(e) = q("#sdT") { e.set_text_content(Some(match m { Mode::Img => "그림 손보기", Mode::Blk => "칸 · 레이아웃", _ => "" })); }
        rtabs::paint();
        let c = self.cur;
        self.set_cur(c);
        let st = doc().body().and_then(|b| b.get_attribute("data-st")).unwrap_or_default();
        if m == Mode::Img && st != "sel" { edit::side_tab("img"); }
        if m == Mode::Blk && (st.is_empty() || st == "img") { edit::side_tab(if self.sel.is_some() { "sel" } else { "add" }); }
        edit::update_ftb(self);
    }
    fn draw_tray(&self) {
        let used = safe::uses(self);
        let hid = safe::hidden(self); // 뺀 그림 (v2.6.20)
        let mut keys: Vec<&String> = self.imgs.keys().filter(|k| !hid.contains(*k)).collect();
        keys.sort_by_key(|k| if self.imgs[*k].added { 0 } else { 1 });
        let badge = |s: &String| match used.get(s) { Some(n) => (n.to_string(), false), None => ("안 씀".to_string(), true) };
        let Some(t) = q("#tray") else { return };
        let mut sig = format!("{}\n", hid.len());
        for s in &keys { let it = &self.imgs[*s]; sig += &format!("{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\n", s, it.name, it.label, it.url, it.added); }
        // v2.6.18 그림 목록이 그대로면 원본 그림을 다시 불러오지 않고 쓰는 곳 수만 고침
        let ths = qa_in(&t, ":scope > .th");
        if ths.len() == keys.len() && TRAY.with(|x| *x.borrow() == sig) {
            for th in ths {
                let Some(em) = th.query_selector("em").ok().flatten() else { continue };
                let (w, no) = badge(&data(&th, "s"));
                if em.text_content().unwrap_or_default() != w { em.set_text_content(Some(&w)); }
                if has(&em, "no") != no { cls(&em, "no", no); }
            }
            return;
        }
        let mut h = String::new();
        for s in keys {
            let it = &self.imgs[s];
            let lab = if it.label.is_empty() { &it.name } else { &it.label };
            let (w, no) = badge(s);
            h += &format!(r#"<div class="th{}" data-s="{}" title="{}"><img {} draggable="false" loading="lazy" decoding="async"><span>{}</span><em{}>{}</em>{}</div>"#,
                if it.added { " add" } else { "" }, esc(s), esc(&it.name), imgq::attr(&it.url), esc(lab), if no { r#" class="no""# } else { "" }, w,
                if it.added { r#"<b class="rm" title="서랍에서 빼기 (쓰는 칸도 비게 됨)">×</b>"# } else { "" });
        }
        h += &safe::bin_row(hid.len());
        t.set_inner_html(&h);
        TRAY.with(|x| *x.borrow_mut() = sig);
    }
    fn free_spot(&self, p: usize, n: i64, m: i64) -> (i64, i64) {
        let ks = self.page_keys(p);
        for r in 0..=(self.g.rows - m) { for c in 0..=(self.g.cols - n) {
            if !ks.iter().any(|k| { let a = self.s.geo[k]; c < a[0] + a[1] && a[0] < c + n && r < a[2] + a[3] && a[2] < r + m }) { return (c, r); }
        } }
        (0, 0)
    }
    fn new_block(&mut self, p: usize, kind: &str, label: &str, g: [i64; 4]) -> String {
        let k = format!("n{}{}", (now_ms() as u64) % 1_000_000_000, rand36());
        self.s.add.insert(k.clone(), Add { p, kind: kind.into(), label: label.into(), from: None });
        self.s.geo.insert(k.clone(), g);
        self.s.img.insert(k.clone(), None);
        k
    }
    fn remove_block(&mut self, k: &str) {
        self.s.del.insert(k.into(), true);
        if !is_orig(k) { self.s.add.remove(k); self.s.geo.remove(k); self.s.img.remove(k); self.s.view.remove(k); self.s.del.remove(k); }
    }
    fn mm_per_px(&self, sh: &Element) -> f64 { self.g.w / sh.get_bounding_client_rect().width() }
    fn cell_at(&self, sh: &Element, x: f64, y: f64, n: i64, m: i64) -> (i64, i64) {
        let r = sh.get_bounding_client_rect();
        let s = self.mm_per_px(sh);
        let (mx, my) = ((x - r.left()) * s, (y - r.top()) * s);
        let my = hd::unfix_y(self, data(sh, "p").parse().unwrap_or(usize::MAX), my);
        let c =((mx - self.g.ml) / (self.g.cw + self.g.gut) - n as f64 / 2.0 + 0.5).round() as i64;
        let rr = ((my - self.g.mt) / (self.g.rh + self.g.rgut) - m as f64 / 2.0 + 0.5).round() as i64;
        (dragx::bound(c, 0, self.g.cols - n), dragx::bound(rr, 0, self.g.rows - m))
    }
    /// 칸 견본 묶음의 크기 (칸 수)
    fn pat_box(&self, i: usize) -> (i64, i64) {
        let s = &self.cat[i].slots;
        (s.iter().map(|x| x.1 + x.2).max().unwrap_or(1), s.iter().map(|x| x.3 + x.4).max().unwrap_or(1))
    }
    /// 칸 견본 묶음을 p쪽 (c, r)에 넣기
    fn insert_group(&mut self, i: usize, p: usize, c: i64, r: i64) {
        let pat = self.cat[i].clone();
        let one = pat.slots.len() == 1;
        // v2.6.16 등록한 칸: 글 · 이름 · mm 자리까지 그대로, 여러 칸이면 그룹으로 들어옴
        let grp = if !one && pat.inner.is_object() { Some(grp::fresh_name(self)) } else { None };
        // v2.6.29 등록한 칸이면 칸마다 여덟 자리 코드 (견본을 고치면 함께 바뀌게)
        let codes = match (&pat.user, pat.page) { (Some(u), false) => comp::codes(self, u), _ => vec![] };
        // 넣은 칸은 이 쪽의 맨 앞에 (등록할 때의 앞뒤 순서 값은 쓰지 않음)
        let front = self.s.geo.keys().filter(|k| self.page_of(k) == p).map(|k| self.z_of(k)).max().unwrap_or(0).max(0);
        for (j, s) in pat.slots.iter().enumerate() {
            let label = pat.inner["lab"][j].as_str().map(|t| t.to_string()).unwrap_or_else(|| if one { pat.name.clone() } else { kn(&s.0).to_string() });
            let k = self.new_block(p, &s.0, &label, [c + s.1, s.2, r + s.3, s.4]);
            if !pat.dat[j].is_null() { self.s.dat.insert(k.clone(), pat.dat[j].clone()); }
            let mut st = pat.sty[j].clone();
            if s.0 != "img" { setfont::start(&mut st); }
            if !st.is_null() { self.s.sty.insert(k.clone(), st); }
            if let Some(o) = self.s.sty.get_mut(&k).and_then(|s| s.as_object_mut()) { o.remove("z"); }
            if front > 0 { kan::sty_set(self, &k, "z", json!(front + 1)); }
            if let Some(t) = pat.inner["txt"][j].as_str() { self.s.txt.insert(k.clone(), t.to_string()); }
            if pat.inner["rt"][j].is_array() { self.s.rt.insert(k.clone(), pat.inner["rt"][j].clone()); }
            if let Some(m) = pas_core::doc::mm_of(&pat.inner["mm"][j]) { self.s.mm.insert(k.clone(), [self.g.x(c) + m[0], self.g.y(r) + m[1], m[2], m[3]]); }
            if let Some(g) = &grp { grp::set_name(self, &k, Some(g)); }
            if let Some(v) = codes.get(j) { kan::sty_set(self, &k, pas_core::comp::KEY, json!(v)); }
        }
    }
    /// 오른쪽 견본 목록 다시 그리기 (카테고리 · 배치 방식 드롭다운)
    fn draw_pats(&self, reset_arr: bool) {
        let sel = |id: &str| q(id).and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok());
        let cat = sel("#catSel").map(|s| s.value()).unwrap_or("도면".into());
        let arr_sel = sel("#arrSel");
        let is_pre = cat == preset::PRESET;
        let hid = preset::hidden();
        let seen = |p: &&Pat| !hid.contains(&preset::key_of(p));
        if let Some(s) = sel("#catSel") { for o in qa_in(&s, "option") { let c = o.get_attribute("value").unwrap_or_default(); o.set_text_content(Some(&format!("{} ({})", c, self.cat.iter().filter(|p| p.cat == c).filter(seen).count()))); } }
        if reset_arr && is_pre { if let Some(a) = &arr_sel {
            let ps: Vec<&Pat> = self.cat.iter().filter(|p| p.cat == cat).filter(seen).collect();
            a.set_inner_html(&preset::arr_options(&ps));
        } }
        if reset_arr && !is_pre { if let Some(a) = &arr_sel {
            let mut arrs: Vec<String> = vec![];
            for p in self.cat.iter().filter(|p| p.cat == cat).filter(seen) { if !arrs.contains(&p.arr) { arrs.push(p.arr.clone()); } }
            arrs.sort();
            let mut h = format!(r#"<option value="">배치 방식 · 전체 ({})</option>"#, self.cat.iter().filter(|p| p.cat == cat).filter(seen).count());
            for x in &arrs { h += &format!(r#"<option value="{}">{} ({})</option>"#, esc(x), esc(x), self.cat.iter().filter(|p| p.cat == cat && &p.arr == x).filter(seen).count()); }
            a.set_inner_html(&h);
        } }
        let arr = arr_sel.map(|s| s.value()).unwrap_or_default();
        let mut h = String::new();
        if cat == kan::MINE { h += &kan::mine_head(self); }
        h += imgcut::DOOR;
        h += r#"<button type="button" class="sdbtn" id="patReg" style="width:100%;margin:0 0 6px" title="지금 고른 칸(여러 개도 됨)을 내 견본에 넣어 두고 다시 씀 (Ctrl+Shift+G)">고른 칸을 내 견본으로 등록</button>"#;
        for kind in [false, true] {
            let items: Vec<(usize, &Pat)> = self.cat.iter().enumerate().filter(|(_, p)| seen(p)).filter(|(_, p)| p.cat == cat && p.page == kind && if is_pre { preset::matches(p, &arr) } else { arr.is_empty() || p.arr == arr }).collect();
            if items.is_empty() { continue; }
            if is_pre { h += r#"<div class="pk">칸 프리셋 <small>참고 레이아웃 PDF에서 뽑은 칸 — 누르거나 끌어 넣고, 고른 칸에서 수치를 바꿉니다</small></div>"#; } else {
            h += &format!(r#"<div class="pk">{}</div>"#, if kind { "페이지 레이아웃 <small>누르면 지금 페이지(파란 테두리)의 칸을 이대로 다시 놓음</small>" } else { "칸 견본 <small>누르면 지금 페이지 빈 자리에 · 페이지에 끌어 놓아도 됨</small>" }); }
            let mut groups: Vec<String> = vec![];
            let gk = |p: &Pat| if is_pre { preset::group_key(p, &arr) } else { p.arr.clone() };
            for (_, p) in &items { let g = gk(p); if !groups.contains(&g) { groups.push(g); } }
            if !is_pre { groups.sort(); }
            for gname in groups {
                if arr.is_empty() || is_pre { h += &format!(r#"<div class="pa">{}<b class="lrm" data-hg="{}" title="이 묶음을 목록에서 빼기 (되살릴 수 있음)">×</b></div>"#, esc(&gname), esc(&gname)); }
                h += r#"<div class="pgrid">"#;
                for (i, p) in items.iter().filter(|(_, p)| gk(p) == gname) {
                    let (bw, bh) = if p.page { let b = self.pat_box(*i); (12.max(b.0), if b.1 > 12 { 24.max(b.1) } else { 12 }) } else { self.pat_box(*i) };
                    let boxes: String = if is_pre { preset::boxes(&p.dat[0]) } else { p.slots.iter().map(|s| format!(r#"<i class="{}" style="left:{}%;width:{}%;top:{}%;height:{}%"></i>"#,
                        match s.0.as_str() { "dwg" => "d", "img" => "p", "mix" => "x", "tbl" => "b", _ => "t" },
                        s.1 as f64 / bw as f64 * 100.0, s.2 as f64 / bw as f64 * 100.0, s.3 as f64 / bh as f64 * 100.0, s.4 as f64 / bh as f64 * 100.0)).collect() };
                    let ratio = if p.page { "aspect-ratio:297/150".to_string() } else {
                        let r = (bw as f64 * 19.2) / (bh as f64 * 10.0);
                        let (mut w, mut hh) = (40.0 * r, 40.0);
                        if w > 92.0 { w = 92.0; hh = w / r; }
                        format!("width:{:.0}px;height:{:.0}px", w, hh)
                    };
                    let rm = p.user.as_ref().map(|u| format!(r#"<b class="lrm" data-u="{}" title="내 견본에서 지우기">×</b>"#, esc(u))).unwrap_or_else(|| format!(r#"<b class="lrm" data-h="{}" title="목록에서 빼기 (되살릴 수 있음)">×</b>"#, esc(&preset::key_of(p))));
                    let pv = p.pv.as_ref().map(|u| format!(r#"<img class="ppv" src="{}" alt="원본">"#, u)).unwrap_or_default();
                    h += &format!(r#"<div class="{} pat{}" data-i="{}" title="{} — {} · {}">{}<div class="lt-box" style="{}">{}</div>{}<span>{}</span></div>"#,
                        if p.page { "lay" } else { "smp" }, if is_pre { " pre" } else { "" }, i, esc(&p.name), esc(&p.from), esc(&p.arr), rm, ratio, boxes, pv, esc(&p.name));
                }
                h += "</div>";
            }
        }
        h += &preset::hidden_html(&cat, &self.cat.iter().filter(|p| p.cat == cat).collect::<Vec<_>>(), &hid);
        if let Some(l) = q("#patList") { l.set_inner_html(&h); }
    }
    fn apply_layout(&mut self, li: usize) -> (String, usize) {
        let Pat { name, slots, dat, sty, .. } = self.cat[li].clone();
        let extra: Vec<(Slot, Value, Value)> = slots.iter().cloned().zip(dat.into_iter().zip(sty)).map(|(s, (d, t))| (s, d, t)).collect();
        let find = |s: &Slot| extra.iter().find(|x| &x.0 == s).map(|x| (x.1.clone(), x.2.clone())).unwrap_or((Value::Null, Value::Null));
        let p = self.cur;
        self.snap();
        let ks = self.page_keys(p);
        let is_pic = |a: &App, k: &str| a.img_of(k).is_some() || is_pick(&a.kind_of(k));
        let area = |g: [i64; 4]| g[1] * g[3];
        let mut pics: Vec<String> = ks.iter().filter(|k| is_pic(self, k)).cloned().collect();
        pics.sort_by(|a, b| (self.img_of(b).is_some()).cmp(&self.img_of(a).is_some()).then(area(self.s.geo[b]).cmp(&area(self.s.geo[a]))));
        let mut txts: Vec<String> = ks.iter().filter(|k| !is_pic(self, k)).cloned().collect();
        txts.sort_by(|a, b| { let (x, y) = (self.s.geo[a], self.s.geo[b]); (x[2], x[0]).cmp(&(y[2], y[0])) });
        let mut pslots: Vec<Slot> = slots.iter().filter(|s| is_pick(&s.0)).cloned().collect();
        pslots.sort_by(|a, b| (b.2 * b.4).cmp(&(a.2 * a.4)));
        let tslots: Vec<Slot> = slots.iter().filter(|s| !is_pick(&s.0)).cloned().collect();
        let mut pics = pics.into_iter();
        let mut txts = txts.into_iter();
        for (list, sl) in [(&mut pics, pslots), (&mut txts, tslots)] {
            for s in sl {
                let (d, t) = find(&s);
                let k = match list.next() {
                    Some(k) => { self.s.geo.insert(k.clone(), [s.1, s.2, s.3, s.4]); self.s.view.remove(&k); k }
                    None => self.new_block(p, &s.0, kn(&s.0), [s.1, s.2, s.3, s.4]),
                };
                if !d.is_null() && !self.s.dat.contains_key(&k) { self.s.dat.insert(k.clone(), d); }
                if !t.is_null() { self.s.sty.insert(k.clone(), t); }
            }
        }
        let rest: Vec<String> = pics.chain(txts).collect();
        for k in &rest { self.remove_block(k); }
        self.s.tpl.insert(p.to_string(), name.to_string());
        (name.to_string(), rest.len())
    }

    // 손본 그림 → 배치표 「자르기」 (다시 조립하면 원본 해상도로 같은 장면)
    fn spec_for(&self, k: &str) -> Option<Value> {
        let src = self.img_of(k)?;
        let mut sp = self.imgs[&src].spec.clone();
        let o = sp.as_object_mut().unwrap();
        let v = match self.s.view.get(k) { Some(v) if v.src == src => v.clone(), _ => { if src != k { o.remove("위치"); } return Some(sp); } };
        pas_core::util::turn_spec(o, v.r);
        let (bw, bh, ar, w0) = self.base(k, &src);
        let (w, h) = (w0 * v.z, w0 * v.z / ar);
        let (left, top) = (bw / 2.0 - v.ox * w, bh / 2.0 - v.oy * h);
        let (mut u0, mut u1, mut v0, mut v1) = (-left / w, (bw - left) / w, -top / h, (bh - top) / h);
        let inside = u0 >= -1e-3 && v0 >= -1e-3 && u1 <= 1.0 + 1e-3 && v1 <= 1.0 + 1e-3;
        u0 = u0.max(0.0); v0 = v0.max(0.0); u1 = u1.min(1.0); v1 = v1.min(1.0);
        let c: Vec<f64> = o.get("자르기").and_then(|x| x.as_array()).map(|a| a.iter().map(fv).collect()).unwrap_or(vec![0.0, 0.0, 1.0, 1.0]);
        let (cw, ch) = (c[2] - c[0], c[3] - c[1]);
        let r4 = |x: f64| (x * 10000.0).round() / 10000.0;
        o.insert("자르기".into(), json!([r4(c[0] + u0 * cw), r4(c[1] + v0 * ch), r4(c[0] + u1 * cw), r4(c[1] + v1 * ch)]));
        o.remove("위치");
        if inside { o.insert("맞춤".into(), json!("cover")); } else {
            o.insert("맞춤".into(), json!("contain"));
            let (wv, hv, lx, ty) = ((u1 - u0) * w, (v1 - v0) * h, left + u0 * w, top + v0 * h);
            let px = if bw - wv > 0.5 { (lx / (bw - wv) * 100.0).clamp(0.0, 100.0) } else { 50.0 };
            let py = if bh - hv > 0.5 { (ty / (bh - hv) * 100.0).clamp(0.0, 100.0) } else { 50.0 };
            o.insert("위치".into(), json!(format!("{}% {}%", px.round(), py.round())));
        }
        Some(sp)
    }
    fn build_plan(&self) -> (Value, usize, Vec<String>, String) {
        let mut out = self.plan.clone();
        let mut log: Vec<String> = vec![];
        let mut files: Vec<String> = vec![];
        let pages = out["쪽"].as_array_mut().unwrap();
        for (pi, pg) in pages.iter_mut().enumerate() {
            let pname = sv(&pg["이름"]);
            let mut nb: Vec<Value> = vec![];
            let blocks = match pg["블록"].take() { Value::Array(l) => l, _ => vec![] };
            for (bi, mut b) in blocks.into_iter().enumerate() {
                let k = format!("{}_{}", pi, bi);
                let label = sv(&b["label"]);
                if self.s.del.get(&k).copied().unwrap_or(false) { log.push(format!("{} / {} — 뺌", pname, if label.is_empty() { "(이름 없음)".into() } else { label })); continue; }
                if !self.edited(&k) && !self.s.view.contains_key(&k) { v269::put_tag(self, &k, &mut b); nb.push(b); continue; }
                let g = self.s.geo[&k];
                let o = b.as_object_mut().unwrap();
                for (i, kk) in ["c", "n", "r", "m"].iter().enumerate() { o.insert((*kk).into(), json!(g[i])); }
                match self.spec_for(&k) {
                    Some(sp) => { if sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let s = self.img_of(&k).unwrap(); if !files.contains(&s) { files.push(s); } } o.insert("그림".into(), sp); }
                    None => match safe::lost(&k, None) { Some(g) => { o.insert("그림".into(), g); } None => { o.remove("그림"); } }
                }
                if let Some(l) = self.s.lab.get(&k) { o.insert("label".into(), json!(l)); }
                if let Some(t) = self.s.txt.get(&k) { o.insert("text".into(), json!(t)); }
                kan::put_sty_dat(self, &k, o);
                let mut why = vec![];
                if Some(&g) != self.orig_geo.get(&k) { why.push("칸".to_string()); }
                if self.s.img.get(&k) != self.orig_img.get(&k) { why.push(match self.img_of(&k) { Some(s) => format!("그림 바꿈({})", self.imgs[&s].name), None => "그림 뺌".into() }); }
                if picback::changed(&self.s, &k) { why.push("보이는 범위".into()); }
                if self.s.lab.contains_key(&k) || self.s.txt.contains_key(&k) { why.push("글".into()); }
                if self.s.sty.get(&k) != self.orig_sty.get(&k) { why.push("색 · 글자".into()); }
                if self.s.dat.get(&k) != self.orig_dat.get(&k) { why.push("자료".into()); }
                let lab = sv(&o["label"]);
                if self.edited(&k) { log.push(format!("{} / {} — {}", pname, if lab.is_empty() { "(이름 없음)".into() } else { lab }, why.join(" · "))); }
                v269::put_tag(self, &k, &mut b); nb.push(b);
            }
            for (k, a) in self.s.add.iter().filter(|(_, a)| a.p == pi) {
                let g = self.s.geo[k];
                let label = self.s.lab.get(k).cloned().unwrap_or(a.label.clone());
                // 배치표 칸을 옮기거나 복사한 칸은 원래 칸 내용(특수 · 글 · 프로젝트 색 …)을 바탕으로
                let mut b = match a.from.as_ref().filter(|f| is_orig(f)) {
                    Some(f) => { let mut x = self.ob(f).clone(); if let Some(o) = x.as_object_mut() { o.remove("그림"); o.remove("준비"); o.remove("자료"); for kk in ["k", "label", "c", "n", "r", "m"] { o.remove(kk); } } x }
                    None => json!({}),
                };
                for (kk, vv) in [("k", json!(a.kind)), ("label", json!(label)), ("c", json!(g[0])), ("n", json!(g[1])), ("r", json!(g[2])), ("m", json!(g[3]))] { b[kk] = vv; }
                let o = b.as_object_mut().unwrap();
                if let Some(t) = self.s.txt.get(k) { o.insert("text".into(), json!(t)); }
                kan::put_sty_dat(self, k, o);
                if a.kind == "mix" || self.s.dat.contains_key(k) { o.insert("text".into(), json!(sv(&o.get("text").cloned().unwrap_or(Value::Null)))); }
                match self.spec_for(k) {
                    Some(sp) => { if sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let s = self.img_of(k).unwrap(); if !files.contains(&s) { files.push(s); } } o.insert("그림".into(), sp); }
                    None => if let Some(g) = safe::lost(k, a.from.as_deref()) { o.insert("그림".into(), g); } else if !o.contains_key("text") { o.insert("준비".into(), json!(format!("새 칸 — {}", if is_pick(&a.kind) { "그림을 넣어 주세요" } else { "글을 채워 주세요" }))); }
                }
                o.insert("새칸".into(), json!(true));
                log.push(format!("{} / {} — {}", pname, label, match &a.from { Some(f) if is_orig(f) => format!("{}페이지 칸을 옮기거나 복사함", f.split('_').next().unwrap_or("")), _ => "새 칸".into() }));
                v269::put_tag(self, k, &mut b); nb.push(b);
            }
            pg["블록"] = Value::Array(nb);
            if let Some(t) = self.s.tpl.get(&pi.to_string()) { pg["틀"] = json!(format!("견본: {}", t)); }
        }
        let d = js_sys::Date::new_0();
        let stamp = format!("{}{:02}{:02}-{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes());
        // 복합 칸 안 그림 중 추가 그림 → 같이 내보냄
        for d in self.s.dat.values() { for f in kan::part_srcs(d) { if self.imgs.get(&f).map(|i| i.added).unwrap_or(false) && !files.contains(&f) { files.push(f); } } }
        let o = out.as_object_mut().unwrap();
        if !self.s.pan.is_null() { o.insert("판".into(), self.pan_eff()); log.push("판 — 간격 · 여백 · 머리 · 색 바꿈".into()); }
        if self.lib_used() { o.insert("내견본".into(), comp::lib_out(self)); }
        // 통합정보에서 고친 프로젝트 번호 · 제목 · 설명 · 결과 → 배치표 「프로젝트」에도 (시안만 다시 만들어도 남게)
        let set = info::set_now();
        if let Some(pi) = set["프로젝트정보"].as_object() {
            for (no, v) in pi {
                let pk = format!("P{}", no);
                if !o["프로젝트"][&pk].is_object() { continue; }
                for f in ["번호", "짧은이름", "설명", "결과"] { let t = sv(&v[f]); if !t.trim().is_empty() && sv(&o["프로젝트"][&pk][f]) != t { o["프로젝트"][&pk][f] = json!(t); log.push(format!("프로젝트 {} — {} 「{}」 (통합정보)", no, f, t)); } }
            }
        }
        if set.is_object() { o.insert("쪽배분설정".into(), set); }
        let ver = sv(&o["버전"]).split(" → ").next().unwrap_or("").to_string();
        o.insert("버전".into(), json!(format!("{} → 시안에서 손봄 {}", ver, stamp)));
        // 앞 판에서 이어받은 손본 내역은 그대로 두고, 이번에 손본 것을 날짜와 함께 덧붙임
        let mut all_log: Vec<Value> = self.plan.get("손본내역").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        all_log.extend(log.iter().map(|l| json!(format!("[{}] {}", stamp, l))));
        o.insert("손본내역".into(), Value::Array(all_log));
        // 배치표가 쓰는 추가 그림 전부 (앞 판에서 넣은 것 포함) — 배치표 옆 추가그림\ 에 있어야 함
        let mut add_paths: Vec<String> = vec![];
        for pg in o["쪽"].as_array().unwrap() { for b in pg["블록"].as_array().unwrap() {
            if b["그림"].get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let f = sv(&b["그림"]["파일"]); if !add_paths.contains(&f) { add_paths.push(f); } }
            if let Some(ps) = b["자료"]["칸"].as_array() { for pt in ps { if pt["그림"].get("추가").and_then(|x| x.as_bool()).unwrap_or(false) { let f = sv(&pt["그림"]["파일"]); if !add_paths.contains(&f) { add_paths.push(f); } } } }
        } }
        if !add_paths.is_empty() { o.insert("추가그림".into(), json!(add_paths)); }
        hub::put_plan(self, &mut out);
        bundle::reorder_plan(out.as_object_mut().unwrap());
        let n = log.len();
        (out, n, files, format!("배치표_손봄_{}.json", stamp))
    }
}

fn wrap_label(el: &Element) {
    let Some(l) = el.query_selector(":scope > .lab").ok().flatten() else { return };
    if l.query_selector(".lt").ok().flatten().is_some() { return; }
    let t = create("span", "lt");
    let bar = l.query_selector(".bar").ok().flatten();
    let kids = l.child_nodes();
    let nodes: Vec<web_sys::Node> = (0..kids.length()).filter_map(|i| kids.item(i)).collect();
    for n in nodes { if bar.as_ref().map(|b| b.is_same_node(Some(&n))).unwrap_or(false) { continue; } t.append_child(&n).ok(); }
    l.append_child(&t).ok();
}
/// 글자수 표시 (화면에서만 — 출력 · PDF에는 안 나옴): 글만 쓰는 칸에 「N자 · 공백 빼고 M자」
pub(crate) fn char_count(el: &Element) { put_count(el, count_of(el)); }
fn count_of(el: &Element) -> Option<String> {
    if has(el, "hasimg") || has(el, "hasdat") || has(el, "xmix") { return None; }
    let txt = he(&el.query_selector(":scope > .tx").ok().flatten()?).inner_text();
    let txt = txt.trim_end_matches('\n');
    if txt.trim().is_empty() { return None; }
    let all = txt.chars().filter(|c| *c != '\n' && *c != '\r').count();
    let nosp = txt.chars().filter(|c| !c.is_whitespace()).count();
    Some(format!("{}자 · 공백 빼고 {}자 · {}줄", all, nosp, txt.lines().count()))
}
fn put_count(el: &Element, n: Option<String>) {
    let cc = el.query_selector(":scope > .cc").ok().flatten();
    let Some(n) = n else { if let Some(c) = cc { c.remove(); } return };
    let c = cc.unwrap_or_else(|| { let c = create("div", "cc"); c.set_attribute("title", "글자수 (화면에서만 보이고 출력에는 안 나옴)").ok(); el.append_child(&c).ok(); c });
    if c.text_content().as_deref() != Some(&n) { c.set_text_content(Some(&n)); }
}
fn decorate(el: &Element) {
    if el.query_selector(":scope > .swap").ok().flatten().is_some() { return; }
    for (c, t, title) in [("swap", "⇄", "다른 칸이나 그림 서랍에 끌어 놓기"), ("rzh", "", "끌어서 크기 바꾸기"), ("kill", "×", "이 칸 빼기")] {
        let d = create("div", c);
        d.set_text_content(Some(t));
        d.set_attribute("title", title).ok();
        el.append_child(&d).ok();
    }
}
fn toast(t: &str) {
    cline::say(t);
    let el = q(".toast").unwrap_or_else(|| { let e = create("div", "toast"); doc().body().unwrap().append_child(&e).ok(); e });
    el.set_text_content(Some(t));
    cls(&el, "on", true);
    if let Some(old) = el.get_attribute("data-t") { win().clear_timeout_with_handle(old.parse().unwrap_or(0)); }
    mouse::hide_later(el, mouse::toast_ms(t));
}
fn ghost(x: f64, y: f64, url: Option<&str>, txt: &str) -> Element {
    let g = create("div", "ghost");
    match url { Some(u) => css(&g, "background-image", &format!("url({})", u)), None => { g.set_text_content(Some(txt)); cls(&g, "gt", true); } }
    doc().body().unwrap().append_child(&g).ok();
    css(&g, "left", &format!("{}px", x + 12.0));
    css(&g, "top", &format!("{}px", y + 12.0));
    g
}
fn clear_drop() { for x in qa(".blk.drop, .sd-img.drop") { cls(&x, "drop", false); } }
struct Under { b: Option<Element>, sh: Option<Element>, tray: Option<Element> }
fn under(x: f64, y: f64) -> Under {
    match doc().element_from_point(x as f32, y as f32) {
        Some(t) => Under { b: t.closest(".blk[data-k]:not(.gone)").ok().flatten(), sh: t.closest(".sheet[data-p]").ok().flatten(), tray: t.closest("#tray, .sd-img").ok().flatten() },
        None => Under { b: None, sh: None, tray: None },
    }
}

// ───────────────────────── 내 그림 (IndexedDB는 JS 다리) ─────────────────────────
fn safe_name(n: &str) -> String {
    let s: String = n.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() { "그림".into() } else { s }
}
async fn info_of(rec: &JsValue) -> Option<(String, f64, f64)> {
    let r = call("imageInfo", &[Reflect::get(rec, &"blob".into()).ok()?]).await.ok()?;
    Some((Reflect::get(&r, &"url".into()).ok()?.as_string()?, Reflect::get(&r, &"w".into()).ok()?.as_f64()?, Reflect::get(&r, &"h".into()).ok()?.as_f64()?))
}
fn img_from_rec(name: &str, file: &str, url: String, w: f64, h: f64) -> Img {
    Img { url, name: format!("추가 · {}", name), spec: json!({"파일": format!("추가그림/{}", file), "자르기": [0, 0, 1, 1], "맞춤": "cover", "추가": true}),
          w: w.max(1.0), h: h.max(1.0), label: name.into(), added: true, file: file.into() }
}
/// 그림 하나를 서랍에 넣음 → 이름. 열 수 없으면 None
async fn add_blob(name: &str, b: &web_sys::Blob) -> Option<String> {
    let id = format!("a{}{}", (now_ms() as u64) % 1_000_000_000, rand36());
    let file = format!("{}_{}", &id[1..], safe_name(name));
    let rec = js_sys::Object::new();
    Reflect::set(&rec, &"name".into(), &name.into()).ok();
    Reflect::set(&rec, &"file".into(), &file.clone().into()).ok();
    Reflect::set(&rec, &"blob".into(), b).ok();
    let _ = call("idbPut", &[id.clone().into(), rec.clone().into()]).await;
    match info_of(&rec).await {
        Some((url, w, h)) if w >= 1.0 && h >= 1.0 => { let im = img_from_rec(name, &file, url, w, h); with(|a| { a.imgs.insert(id.clone(), im); a.draw_tray(); }); Some(id) }
        _ => { let _ = call("idbDel", &[id.into()]).await; None }
    }
}
async fn add_files(files: Vec<web_sys::File>) -> Vec<String> {
    let mut ids = vec![];
    let mut bad: Vec<String> = vec![];
    for f in files {
        // v2.6.29 밖에서 온 svg는 스크립트 · 이벤트 · 바깥 주소를 뺀 것을 넣음
        if smart::is_svg(&f) { match smart::filtered(&f).await { Ok(b) => { match add_blob(&f.name(), &b).await { Some(id) => ids.push(id), None => bad.push(f.name()) } } Err(m) => toast(&format!("{}: {}", f.name(), m)) } continue; }
        if !f.type_().starts_with("image/") { toast(&format!("그림 파일(jpg · png · webp)만 넣을 수 있습니다: {}", f.name())); continue; }
        // v2.6.20 열 수 없는 파일(깨짐 · PSD · TIFF)은 넣지 않고 알림
        match add_blob(&f.name(), &f).await { Some(id) => ids.push(id), None => bad.push(f.name()) }
    }
    if !bad.is_empty() {
        let msg = format!("열 수 없는 그림이라 넣지 않았습니다: {} — PSD · TIFF는 JPG나 PNG로 저장해 넣어 주세요", bad.join(", "));
        toast(&msg);
        // 다른 그림이 들어가며 뜨는 안내에 가려지지 않게 잠시 뒤 다시
        if !ids.is_empty() { let c = Closure::once_into_js(move || toast(&msg)); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 2800); }
    }
    ids
}
fn set_exp_dir(t: String) { if let Some(e) = q("#expDir") { e.set_text_content(Some(&t)); } }
fn file_list(fl: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    fl.map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect()).unwrap_or_default()
}

/// 그림의 화소 수: 본체가 적어 둔 값, 없으면 불러온 그림에서
fn dim(im: &HtmlImageElement, k: &str) -> f64 {
    data(im, k).parse::<f64>().ok().filter(|v| *v >= 1.0).unwrap_or_else(|| (if k == "w" { im.natural_width() } else { im.natural_height() }).max(1) as f64)
}
// ───────────────────────── 시작 ─────────────────────────
#[wasm_bindgen]
pub async fn start(plan_name: String, built: String) -> Result<(), JsValue> {
    // 화면이 멈추면 까닭을 개발자 도구에 남김
    crash::wire(); // v2.6.20 화면에도 알림
    detach::early(); // v2.6.28 문서 전체의 듣기를 붙이기 전에
    if !vq::print_win() { opens::first(&plan_name); }
    let mut plan: Value = serde_json::from_str(&q("#planjson").unwrap().text_content().unwrap_or_default()).map_err(|e| JsValue::from_str(&e.to_string()))?;
    pgl::keep_plan(&plan);
    if let Some(e) = q("#planjson") { e.set_text_content(None); } // 큰 글을 두 벌 들고 있지 않게
    picback::take(&mut plan);
    let gg = G::new(&plan["판"]);
    let key = format!("pas-sian-rs:{}:{}:{}", plan_name, sv(&plan["버전"]), built);
    let base = q("#basesig").and_then(|e| e.text_content()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| save::base_sig(&plan)); // 본체가 셈해 둔 바탕 지문
    // 칸이 없는 문서끼리는 바탕 지문이 같으므로 문서 이름까지 보아, 다른 빈 문서에 하던 작업을 가져오지 않음
    let who = if save::no_cells(&plan) { format!("{}·{}", base, plan_name) } else { base.clone() };
    let key = keep::pick(&key, &who, &plan_name).await; // v2.6.20 저장하지 않은 작업이 있던 자리면 그대로 이어 씀

    // 원래 그림 (배치표) — 다리가 dataURL을 blob URL로 바꿔 둠
    let mut imgs = BTreeMap::new();
    for im in qa("img.fill[data-src]") {
        let k = data(&im, "src");
        let pi: usize = k.split('_').next().unwrap().parse().unwrap();
        let bi: usize = k.split('_').nth(1).unwrap().parse().unwrap();
        let b = &plan["쪽"][pi]["블록"][bi];
        let cap = q(&format!(".src[data-src=\"{}\"]", k));
        let hi: HtmlImageElement = im.clone().dyn_into().unwrap();
        let url = im.get_attribute("data-blob").unwrap_or_else(|| hi.src());
        imgs.insert(k.clone(), Img {
            url, name: cap.as_ref().and_then(|c| c.text_content()).unwrap_or_else(|| sv(&b["그림"]["파일"]).rsplit('/').next().unwrap_or("").into()),
            spec: b["그림"].clone(), w: dim(&hi, "w"), h: dim(&hi, "h"),
            label: sv(&b["label"]), added: false, file: String::new(),
        });
        im.remove();
        if let Some(c) = cap { c.remove(); }
    }
    // 복합 칸 안 그림 (P-002가 잘라 넣음) — 열쇠 「쪽_칸#j」
    for im in qa("img.part0[data-src]") {
        let k = data(&im, "src");
        let mut it = k.split('_');
        let (pi, bi, j): (usize, usize, usize) = (it.next().and_then(|x| x.parse().ok()).unwrap_or(0), it.next().and_then(|x| x.parse().ok()).unwrap_or(0), it.next().and_then(|x| x.parse().ok()).unwrap_or(0));
        let pt = &plan["쪽"][pi]["블록"][bi]["자료"]["칸"][j];
        let hi: HtmlImageElement = im.clone().dyn_into().unwrap();
        let url = im.get_attribute("data-blob").unwrap_or_else(|| hi.src());
        imgs.insert(format!("{}_{}#{}", pi, bi, j), Img { url, name: sv(&pt["그림"]["파일"]).rsplit('/').next().unwrap_or("").into(), spec: pt["그림"].clone(),
            w: dim(&hi, "w"), h: dim(&hi, "h"), label: sv(&pt["label"]), added: false, file: String::new() });
        im.remove();
    }
    // 내 그림 (IndexedDB)
    if let Ok(all) = call("idbAll", &[]).await {
        for pair in Array::from(&all).iter() {
            let pair = Array::from(&pair);
            let (id, rec) = (pair.get(0).as_string().unwrap_or_default(), pair.get(1));
            let name = Reflect::get(&rec, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
            let file = Reflect::get(&rec, &"file".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
            if let Some((url, w, h)) = info_of(&rec).await { imgs.insert(id, img_from_rec(&name, &file, url, w, h)); }
        }
    }
    let mut orig_geo = BTreeMap::new();
    let mut orig_img = BTreeMap::new();
    let (mut orig_sty, mut orig_dat) = (BTreeMap::new(), BTreeMap::new());
    for el in qa(".blk[data-k]") {
        let k = data(&el, "k");
        let mut it = k.split('_');
        let (p, b): (usize, usize) = (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap());
        let bb = &plan["쪽"][p]["블록"][b];
        orig_geo.insert(k.clone(), [bb["c"].as_i64().unwrap_or(0), bb["n"].as_i64().unwrap_or(1), bb["r"].as_i64().unwrap_or(0), bb["m"].as_i64().unwrap_or(1)]);
        orig_img.insert(k.clone(), if imgs.contains_key(&k) { Some(k.clone()) } else { None });
        if let Some(st) = kan::sty_of_block(bb) { orig_sty.insert(k.clone(), st); }
        if let Some(d) = kan::dat_of_block(bb, &k) { orig_dat.insert(k.clone(), d); }
    }
    pool::pack_all(&mut orig_dat); pool::mark_base(&orig_dat); pool::load(&key); // v2.6.14
    safe::find_lost(&plan, &imgs);
    hub::init(&plan);
    v269::init(&plan);
    let mut app = App { plan, plan_name, key: key.clone(), g: gg, imgs, orig_geo, orig_img, s: St::default(), undo: vec![], mode: Mode::View, cur: 0, drag: None, save_timer: None, exp_sig: String::new(), cat: vec![],
        orig_sty, orig_dat, sel: None, lib: json!({"칸": [], "레이아웃": []}), base: String::new(), clip: None, placing: None, place_at: None };
    app.base = base;
    resume::note(&key);
    app.lib = kan::load_lib(&app.plan);
    app.s = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(&key).ok().flatten()).and_then(|t| read_st(&t)).unwrap_or_else(|| app.fresh());
    pool::pack_all(&mut app.s.dat);
    comp::init(&mut app);
    app.cat = catalog(&app.plan);
    kan::add_lib_pats(&mut app);
    app.g = G::new(&app.pan_eff());
    app.exp_sig = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(&format!("{}:내보냄", key)).ok().flatten()).unwrap_or_default();
    // 예전 버전은 상태를 통째로 적어 두었음 → 지문으로
    if !app.exp_sig.is_empty() && !app.exp_sig.starts_with('#') { let t = match app.exp_sig.rsplit_once('\n') { Some((a, b)) => format!("#{}\n{}", safe::hash(a), b), None => String::new() }; app.exp_sig = t; }
    // 손잡이 · 격자 · 옆 막대
    for sh in qa(".sheet[data-p]") {
        pgl::watch_sheet(&sh);
    }
    let side = create("aside", "");
    side.set_id("side");
    let mut co = String::new();
    for c in CATS { let n = app.cat.iter().filter(|p| p.cat == c).count(); if c == preset::PRESET && n == 0 { continue; } co += &format!(r#"<option value="{}">{} ({})</option>"#, c, c, n); }
    side.set_inner_html(&format!(r#"<div class="sd-tabs"><button data-st="img" title="그림 서랍 — 그림을 칸에 끌어 넣기">그림</button><button data-st="add" title="칸 견본 · 레이아웃 넣기">칸 넣기</button><button data-st="sel" title="고른 칸 꾸미기 (칸을 한 번 누르면 열림)">고른 칸</button><button data-st="pan" title="페이지 · 칸 간격 · 머리 칸 · 색">페이지</button></div>
<div class="sd-h"><b id="sdT"></b><span id="sdP"></span></div>
<div class="sd-pane" data-st="img">
 <label class="sd-add" title="탐색기에서 그림 파일을 칸 · 페이지 · 이 서랍에 바로 끌어 놓아도 되고, 윈도우에서 복사한 그림은 Ctrl+V">내 그림 추가<input type="file" id="fileIn" accept="image/*" multiple hidden></label>
 <div class="sd-tip">끌어서 칸에 · 빈 자리에 놓으면 새 칸 · 칸의 ⇄를 여기 놓으면 그림 빼기</div>
 <div id="tray"></div></div>
<div class="sd-pane" data-st="add">
 <div class="sd-row"><select id="catSel" class="sdsel" title="위계: 도면 &gt; 그림 &gt; 표 &gt; 글 — 섞여 있으면 높은 쪽">{}</select><select id="arrSel" class="sdsel" title="배치 방식"></select></div>
 <div class="sd-legend"><i style="background:#4E6C74"></i>도면<i style="background:#9AAAAD"></i>그림<i style="background:#C9B48A"></i>표<i style="background:#E0E6E6"></i>글</div>
 <div id="patList"></div></div>
<div class="sd-pane" data-st="sel"><div id="kanProp"></div></div>
<div class="sd-pane" data-st="pan"><div id="panSet"></div>{}</div>
<div class="sd-foot">오른쪽 클릭 메뉴 · <kbd>Ctrl</kbd>+<kbd>C</kbd>/<kbd>X</kbd>/<kbd>V</kbd> · <kbd>Delete</kbd> · 화살표 한 칸 · 묶기 <kbd>Ctrl</kbd>+<kbd>G</kbd></div>"#, co, view::panel_html()));
    doc().body().unwrap().append_child(&side).ok();

    let pname = app.plan_name.clone();
    APP.with(|a| *a.borrow_mut() = Some(app));
    setwin::wire(); // 설정 창의 Esc: 위에 뜬 창보다 나중에 닫히는지 먼저 봐야 함
    ved::wire(); // 편집 창이 열려 있으면 뒤 화면보다 먼저 받음
    away::wire(); // 바깥을 누르면 작은 창을 닫음: 누구보다 먼저 받아야 함
    mover::wire(); // 끄는 동안의 글쇠를 먼저 받게 맨 앞
    conv::wire(); // 고른 셀 글쇠를 먼저 받음
    keypg::wire_first(); // 새 단축키 받기 · 작은 그림과 표 줄의 글쇠 (단축키보다 먼저)
    menu::wire_keys(); // v2.6.21 단축키 · 메뉴 글쇠
    keys::wire_first(); // 키보드로 다니기: 메뉴 다음으로 먼저 받음
    mouse::wire(); wire(); dragx::wire();
    kan::wire_tools();
    edit::wire();
    save::wire();
    hub::wire();
    log::init(); ui::wire_top(&pname); ui::arrange_info(); propose::wire(); // v2.6.3 C
    if let Some(sd) = q("#side") {
        listen::<MouseEvent>(&sd, "click", None, |e| { if let Some(b) = closest(&e.target(), ".sd-tabs button[data-st]") { edit::side_tab(&data(&b, "st")); } });
    }
    edit::side_tab("add");
    if let Some(tb) = q("#tabs") {
        // 탭을 바꾸면 쪽 자리가 바뀌므로 떠 있는 도구줄도 다시 놓음
        listen::<MouseEvent>(&tb, "click", None, |_| {
            let c = Closure::once_into_js(|| { with(|a| { a.cur_visible(); edit::update_ftb(a); }); });
            let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 30);
        });
    }
    if vq::print_win() { lazy::keep_all(); }
    // 보관한 상태가 페이지 차례를 바꾼 것이면 화면을 그 차례로 먼저 (칸 번호 · 그림 번호가 그 차례 것) → 그 뒤에 빠진 그림 · 도형 손보기
    with(|a| { pgl::init(a); pgl::sync(a); lazy::first();
        let o = a.orig_dat.clone(); pool::heal(&mut a.s, &o);
        let missing: Vec<String> = a.s.img.iter().filter(|(_, v)| v.as_ref().map(|s| !a.imgs.contains_key(s)).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
        for k in missing { a.s.img.insert(k, None); }
        kan::apply_pan_dom(a); a.render_all(); a.set_cur(0); a.draw_pats(true); kan::draw_prop(a); kan::draw_pan(a); });
    pedit::wire();
    out::wire_out();
    let plan_c = with(|a| a.plan.clone()).unwrap_or(Value::Null);
    info::init_info(&plan_c); rule::wire(); rule::draw(); // v2.6.4 판 규칙
    info::wire_tabs();
    person::wire(); pitems::wire(); bundle::wire(); // v2.6.3 C
    edfix::wire(); // v2.6.20
    if let Ok(v) = call("dirName", &[]).await { if let Some(n) = v.as_string().filter(|n| !n.is_empty()) { let t = if n == "자료소스" { "· 폴더 다시 고르기 (자료소스는 원본)".to_string() } else { format!("→ {}", n) }; set_exp_dir(t.clone()); if let Some(e) = q("#svDir") { e.set_text_content(Some(&t)); } } }
    pal::ensure(); pal::wire(); pal::apply(); pal::draw_editor(); cell::wire(); // v2.6.13
    look::init(); // v2.6.10
    vq::init(); // v2.6.13
    ext::wire(); // 바깥 프로그램 창
    imgcut::wire(); // v2.6.24
    stamp::wire(); // v2.6.13 검수 도장
    chat::wire();
    hed::wire(); foot::wire(); // v2.6.23 편집 상태의 누르기를 먼저 받음
    grp::wire(); pan::wire(); view::wire(); theme::wire(); snapto::wire(); tools::wire(); cline::wire(); copyx::wire(); note::wire(); pg::wire(); pics::wire(); find::wire(); lay::wire(); shp::wire(); art::wire(); num::wire(); dock::wire(); lyr::wire(); fbar::wire(); peek::wire(); valfind::wire(); colw::wire(); oscroll::wire(); aiconn::wire(); // v2.6.14 꺾쇠 주기 · 도형 고치기
    keys::wire(); // 창의 초점 · 이름표
    safe::wire(); safe::mark_start(); pgback::start(); safe::old_notice();
    // 칸 스타일 · 프로젝트 정보는 통합정보를 읽은 뒤라야 칸에 보임 (v2.6.20)
    { let s = info::set_now(); if ["칸스타일", "프로젝트정보", "글자스타일"].iter().any(|k| s[*k].as_object().map(|o| !o.is_empty()).unwrap_or(false) || s[*k].as_array().map(|o| !o.is_empty()).unwrap_or(false)) { with(|a| a.render_all()); } }
    fit2::wire(); guide::wire(); // v2.6.27
    bar::wire(); // v2.6.21 단추가 모두 놓인 뒤 세 줄로
    detach::wire(); // v2.6.28 단추가 모두 놓인 뒤
    tip::wire();
    pg::import_note(); ai::wire();
    Reflect::set(&win(), &"__sianReady".into(), &true.into()).ok();
    lazy::wire();
    { let t = comp::news(); if !t.is_empty() && !vq::print_win() { toast(&t); } }
    prt::maybe();
    spawn_local(async { resume::run().await; winlink::check().await; });
    pool::keep_later();
    if !vq::print_win() { spawn_local(safe::sweep()); }
    Ok(())
}

fn wire() {
    let d: web_sys::EventTarget = doc().into();
    for (id, m) in [("#mView", Mode::View), ("#mImg", Mode::Img), ("#mBlk", Mode::Blk)] {
        if let Some(b) = q(id) { listen::<MouseEvent>(&b, "click", None, move |_| { with(|a| a.set_mode(m)); }); }
    }
    // 누르기
    listen::<PointerEvent>(&d, "pointerdown", None, |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        if edit::place_down(x, y, e.button()) { e.prevent_default(); return; }
        if e.button() != 0 { return; }
        let t = e.target();
        // 복합 칸 안 조각을 누르면 고른 칸 패널에서 그 조각이 골라짐 (v2.6.5)
        if let Some(pt) = closest(&t, ".part[data-j]") {
            if let Some(b) = pt.closest(".blk[data-k]").ok().flatten() { part::pick(&data(&b, "k"), data(&pt, "j").parse().unwrap_or(0)); }
        }
        with(|a| {
            if let Some(th) = closest(&t, "#tray .th") {
                if closest(&t, ".rm").is_some() { return; }
                let s = data(&th, "s");
                let Some(g) = a.imgs.get(&s).map(|i| ghost(x, y, Some(&i.url), "")) else { return };
                a.drag = Some(Drag::Tray { s, g });
                e.prevent_default();
                return;
            }
            if closest(&t, ".lrm").is_some() { return; }
            if let Some(smp) = closest(&t, ".smp.pat") {
                a.drag = Some(Drag::Smp { i: data(&smp, "i").parse().unwrap_or(0), x, y, g: None });
                e.prevent_default();
                return;
            }
            let Some(el) = closest(&t, ".blk[data-k]") else { return };
            if closest(&t, "[contenteditable=\"true\"]").is_some() { return; }
            let k = data(&el, "k");
            if a.mode == Mode::View { return; }
            let tel = t.as_ref().and_then(|t| t.dyn_ref::<Element>()).cloned();
            let on = |c: &str| tel.as_ref().map(|t| has(t, c)).unwrap_or(false);
            if on("kill") {
                if a.mode != Mode::Blk { return; }
                a.snap(); a.remove_block(&k); a.render_all(); a.save(); toast("칸을 뺐습니다 (되돌리기로 복구)");
                e.prevent_default();
                return;
            }
            let sh = el.closest(".sheet").ok().flatten().unwrap();
            if a.mode == Mode::Img {
                if on("swap") {
                    let Some(src) = a.img_of(&k) else { return };
                    let Some(g) = a.imgs.get(&src).map(|i| ghost(x, y, Some(&i.url), "")) else { return };
                    a.drag = Some(Drag::Swap { k, g });
                    e.prevent_default();
                    return;
                }
                // v2.6.13 복합 칸 그림 조각: 조각 안 그림 위치를 끔 (좌우 맞춤 = 위아래 · 상하 맞춤 = 좌우)
                if let Some(pt) = closest(&t, ".part.pimg[data-j]").filter(|_| a.s.dat.get(&k).map(|d| d["종류"] == "복합").unwrap_or(false)) {
                    let j: usize = data(&pt, "j").parse().unwrap_or(0);
                    a.snap();
                    if let Some(d) = a.s.dat.get_mut(&k) {
                        let p = d["칸"][j].clone();
                        let e0 = part::eff(&p);
                        if ["fit", "px", "py", "zm"].iter().all(|x| e0[*x].is_null()) { let _ = pas_core::preset::part_set(d, &[j], &json!({"px": 50, "py": 50})); a.render_all(); }
                        let f = part::fit_of(&p, &e0);
                        let (ax, ay) = part::fit_axes(&f);
                        let pin = blk(&k).and_then(|b| b.query_selector(&format!(".part[data-j=\"{}\"] .pin", j)).ok().flatten());
                        let im = pin.as_ref().and_then(|p| p.query_selector(":scope > img").ok().flatten());
                        if let (Some(pin), Some(im)) = (pin, im) {
                            let (pr, ir) = (pin.get_bounding_client_rect(), im.get_bounding_client_rect());
                            a.drag = Some(Drag::PPan { k, j, x, y, l0: ir.left() - pr.left(), t0: ir.top() - pr.top(), rw: pr.width(), rh: pr.height(), iw: ir.width(), ih: ir.height(), ax, ay, moved: false });
                            e.prevent_default();
                        }
                    }
                    return;
                }
                let Some(src) = a.img_of(&k) else { a.select(&k); return };
                a.snap();
                let v = a.get_view(&k, &src);
                let (ox, oy) = (v.ox, v.oy);
                a.s.view.insert(k.clone(), v);
                a.drag = Some(Drag::Pan { k, x, y, ox, oy, s: a.mm_per_px(&sh) });
                el.set_pointer_capture(e.pointer_id()).ok();
                e.prevent_default();
            } else if a.mode == Mode::Blk {
                // 셀을 골라 둔 표에서 셀을 끌면 칸이 아니라 셀 범위를 고름 (칸은 Esc 뒤 끌기)
                if closest(&t, ".dat [data-r][data-c], [data-sr][data-sc]").is_some() && cell::selection().map(|s| s.0 == k).unwrap_or(false) { e.prevent_default(); return; }
                if !mover::down(a, &k, &sh, x, y, on("rzh")) { return; }
                el.set_pointer_capture(e.pointer_id()).ok();
                e.prevent_default();
            }
        });
    });
    // 움직이기
    listen::<PointerEvent>(&d, "pointermove", None, |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        if with(|a| a.placing.is_some()).unwrap_or(false) { edit::place_move(x, y); return; }
        if with(|a| a.drag.is_some()).unwrap_or(false) { edit::tab_hover(x, y); }
        with(|a| {
            if matches!(a.drag, Some(Drag::Move(_))) { mover::drag(a, &e); return; }
            let Some(dr) = a.drag.as_mut() else { return };
            match dr {
                Drag::Smp { i, x: x0, y: y0, g } => {
                    if g.is_none() && ((x - *x0).powi(2) + (y - *y0).powi(2)).sqrt() > 6.0 {
                        let name = a.cat[*i].name.clone();
                        *g = Some(ghost(x, y, None, &name));
                    }
                    if let Some(g) = g { css(g, "left", &format!("{}px", x + 12.0)); css(g, "top", &format!("{}px", y + 12.0)); }
                }
                Drag::Tray { g, .. } | Drag::Swap { g, .. } => {
                    css(g, "left", &format!("{}px", x + 12.0));
                    css(g, "top", &format!("{}px", y + 12.0));
                    let is_swap = matches!(dr, Drag::Swap { .. });
                    let me = if let Drag::Swap { k, .. } = dr { k.clone() } else { String::new() };
                    clear_drop();
                    let u = under(x, y);
                    if is_swap && u.tray.is_some() { cls(u.tray.as_ref().unwrap(), "drop", true); }
                    else if let Some(b) = u.b { if data(&b, "k") != me { cls(&b, "drop", true); } }
                }
                Drag::PPan { k, j, x: x0, y: y0, l0, t0, rw, rh, iw, ih, ax, ay, moved } => {
                    let (dx, dy) = (if *ax { x - *x0 } else { 0.0 }, if *ay { y - *y0 } else { 0.0 });
                    if dx.abs() + dy.abs() < 2.0 && !*moved { return; }
                    *moved = true;
                    let (l, tp) = (*l0 + dx, *t0 + dy);
                    let pc = |v: f64, room: f64| if room.abs() > 0.5 { (v / room * 100.0).clamp(0.0, 100.0) } else { 50.0 };
                    let (px, py) = (pc(l, *rw - *iw), pc(tp, *rh - *ih));
                    let (k, j, axx, ayy, rw, rh, iw, ih) = (k.clone(), *j, *ax, *ay, *rw, *rh, *iw, *ih);
                    if let Some(im) = blk(&k).and_then(|b| b.query_selector(&format!(".part[data-j=\"{}\"] .pin > img", j)).ok().flatten()) {
                        let (ax0, ay0) = if turn::odd(&im) { ((iw - ih) / 2.0, (ih - iw) / 2.0) } else { (0.0, 0.0) };
                        if axx { css(&im, "left", &format!("{:.3}%", ((rw - iw) * px / 100.0 + ax0) / rw * 100.0)); }
                        if ayy { css(&im, "top", &format!("{:.3}%", ((rh - ih) * py / 100.0 + ay0) / rh * 100.0)); }
                    }
                    if let Some(d) = a.s.dat.get_mut(&k) {
                        let mut v = serde_json::Map::new();
                        if axx { v.insert("px".into(), json!((px * 10.0).round() / 10.0)); }
                        if ayy { v.insert("py".into(), json!((py * 10.0).round() / 10.0)); }
                        let _ = pas_core::preset::part_set(d, &[j], &Value::Object(v));
                    }
                }
                Drag::Pan { k, x: x0, y: y0, ox, oy, s } => {
                    let (k, dx, dy, ox, oy) = (k.clone(), (x - *x0) * *s, (y - *y0) * *s, *ox, *oy);
                    let Some(src) = a.img_of(&k) else { return };
                    let (_, _, ar, w0) = a.base(&k, &src);
                    let mi = draw::mir_of(a, &k);
                    let Some(v) = a.s.view.get_mut(&k) else { a.drag = None; return };
                    let (w, h) = (w0 * v.z, w0 * v.z / ar);
                    let (dx, dy) = (if mi.0 { -dx } else { dx }, if mi.1 { -dy } else { dy });
                    v.ox = ox - dx / w; v.oy = oy - dy / h; v.src = src;
                    a.place(&k);
                }
                Drag::Move(_) => {}
            }
        });
    });
    // 놓기
    listen::<PointerEvent>(&d, "pointerup", None, |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        with(|a| {
            let Some(dr) = a.drag.take() else { return };
            clear_drop();
            let u = under(x, y);
            match dr {
                Drag::Smp { i, g, .. } => {
                    let (bw, bh) = a.pat_box(i);
                    let name = a.cat[i].name.clone();
                    let dragged = g.is_some();
                    if let Some(g) = g { g.remove(); }
                    let (p, cr) = if dragged {
                        let Some(sh) = u.sh else { return };
                        let p: usize = data(&sh, "p").parse().unwrap_or(0);
                        (p, a.cell_at(&sh, x, y, bw, bh))
                    } else { a.cur_visible(); (a.cur, a.free_spot(a.cur, bw, bh)) };
                    a.snap();
                    a.insert_group(i, p, cr.0, cr.1);
                    a.commit(); a.set_cur(p);
                    if !dragged {
                        if let Some(sh) = sheet_of(p) {
                            let o = web_sys::ScrollIntoViewOptions::new();
                            o.set_block(web_sys::ScrollLogicalPosition::Center);
                            o.set_behavior(web_sys::ScrollBehavior::Smooth);
                            sh.scroll_into_view_with_scroll_into_view_options(&o);
                        }
                    }
                    toast(&format!("「{}」 칸을 넣었습니다", name));
                }
                Drag::Tray { s, g } => {
                    g.remove();
                    // 복합 칸이면 칸 전체가 아니라 안의 그림 조각으로 (v2.6.5)
                    if let Some(b) = &u.b { let k = data(b, "k"); if part::put_image(a, &k, x, y, &s) { return; } }
                    let Some(b) = u.b else {
                        // 칸 없는 빈 자리 → 그 자리에 새 그림 칸 (맨 앞)
                        if let Some(sh) = u.sh {
                            let p: usize = data(&sh, "p").parse().unwrap_or(0);
                            let clip = edit::img_clip(a, &s);
                            let (c, r) = a.cell_at(&sh, x, y, clip["n"].as_i64().unwrap_or(4), clip["m"].as_i64().unwrap_or(3));
                            a.snap(); let nk = a.place_clip(&clip, p, c, r); a.commit();
                            if !a.live(&nk) { return; }
                            a.select(&nk);
                            toast("빈 자리에 새 그림 칸을 만들었습니다");
                        }
                        return;
                    };
                    let k = data(&b, "k");
                    a.snap(); pics::put(a, &k, &s); a.commit();
                    if a.img_of(&k).as_deref() == Some(s.as_str()) { toast("그림을 넣었습니다"); }
                }
                Drag::Swap { k, g } => {
                    g.remove();
                    if u.tray.is_some() { a.snap(); a.s.img.insert(k.clone(), None); a.s.view.remove(&k); a.commit(); if a.img_of(&k).is_none() { toast("칸에서 그림을 뺐습니다 (서랍에는 남음)"); } return; }
                    let Some(b) = u.b else { return };
                    let c = data(&b, "k");
                    if c == k { return; }
                    a.snap();
                    let (sa, sc) = (a.img_of(&k), a.img_of(&c));
                    let had = sc.is_some();
                    let (ra, rc) = (sa.as_ref().map(|s| turn::of(a, &k, s)).unwrap_or(0), sc.as_ref().map(|s| turn::of(a, &c, s)).unwrap_or(0));
                    let before = [(k.clone(), sa.clone(), a.s.view.get(&k).cloned()), (c.clone(), sc.clone(), a.s.view.get(&c).cloned())];
                    a.s.img.insert(k.clone(), sc.clone()); a.s.img.insert(c.clone(), sa.clone());
                    turn::fresh(a, &k, rc); turn::fresh(a, &c, ra); // 돌린 그림은 돌린 채로 옮김
                    a.commit();
                    if a.img_of(&k) != sc || a.img_of(&c) != sa {
                        // 한쪽이 잠겨 되돌려졌으면 다른 쪽도 처음대로 (그림이 겹치거나 사라지지 않게)
                        for (k, s, v) in before { a.s.img.insert(k.clone(), s); match v { Some(v) => { a.s.view.insert(k, v); } None => { a.s.view.remove(&k); } } }
                        a.commit();
                        return;
                    }
                    toast(if had { "두 칸의 그림을 바꿨습니다" } else { "그림을 옮겼습니다" });
                }
                Drag::Move(m) => mover::up(a, m),
                Drag::PPan { k, moved, .. } => {
                    if !moved {
                        if let Some(prev) = a.undo.pop() { if let Ok(st) = serde_json::from_str(&prev) { a.s = st; } }
                        a.render_all();
                        a.select(&k);
                        return;
                    }
                    a.commit();
                    if a.sel.as_deref() == Some(k.as_str()) { kan::draw_prop(a); }
                }
                Drag::Pan { k, ox, oy, .. } => {
                    if a.s.view.get(&k).map(|v| v.ox == ox && v.oy == oy).unwrap_or(false) {
                        if let Some(prev) = a.undo.pop() { if let Ok(st) = serde_json::from_str(&prev) { a.s = st; } } // 그림을 끌지 않고 누르기만 했으면 칸 고르기
                        a.select(&k);
                        return;
                    }
                    if let Some(el) = blk(&k) { cls(&el, "edited", a.edited(&k)); }
                    a.save();
                }
            }
        });
    });
    // 휠 = 확대
    listen::<WheelEvent>(&d, "wheel", Some(false), |e| {
        let t = e.target();
        let (x, y, dy) = (e.client_x() as f64, e.client_y() as f64, e.delta_y());
        with(|a| {
            if a.mode != Mode::Img || e.shift_key() { return; } // Shift+휠은 그림 위에서도 화면을 옆으로
            let Some(el) = closest(&t, ".blk[data-k]") else { return };
            let k = data(&el, "k");
            // v2.6.13 복합 칸 그림 조각: 휠 = 조각 안 그림 크기
            if let Some(pt) = closest(&t, ".part.pimg[data-j]").filter(|_| a.s.dat.get(&k).map(|d| d["종류"] == "복합").unwrap_or(false)) {
                let j: usize = data(&pt, "j").parse().unwrap_or(0);
                e.prevent_default();
                if hub::barred(a, &k, true) { return; }
                if a.save_timer.is_none() { a.snap(); }
                if let Some(d) = a.s.dat.get_mut(&k) {
                    let p = d["칸"][j].clone();
                    let e0 = part::eff(&p);
                    let lo = if part::fit_of(&p, &e0) == "채움" { 100.0 } else { 20.0 };
                    let z = (e0["zm"].as_f64().unwrap_or(100.0) * (-dy * 0.0015).exp()).clamp(lo, 400.0).round();
                    let _ = pas_core::preset::part_set(d, &[j], &json!({"zm": z}));
                }
                a.render_all();
                cls(&el, "edited", true);
                if let Some(tm) = a.save_timer { win().clear_timeout_with_handle(tm); }
                let c = Closure::once_into_js(move || { with(|a| { a.save_timer = None; a.save(); if a.sel.is_some() { kan::draw_prop(a); } }); });
                a.save_timer = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 300).ok();
                return;
            }
            let Some(src) = a.img_of(&k) else { return };
            e.prevent_default();
            if hub::barred(a, &k, false) { return; }
            if a.save_timer.is_none() { a.snap(); } // v2.6.18 이미 손본 그림도 휠 한 묶음마다 되돌리기 한 자리
            let mut v = a.get_view(&k, &src);
            let (bw, bh, ar, w0) = a.base(&k, &src);
            let sh = el.closest(".sheet").ok().flatten().unwrap();
            let s = a.mm_per_px(&sh);
            let r = el.get_bounding_client_rect();
            let (cx, cy) = ((x - r.left()) * s, (y - r.top()) * s);
            let mi = draw::mir_of(a, &k); let (cx, cy) = (if mi.0 { bw - cx } else { cx }, if mi.1 { bh - cy } else { cy });
            let (w, h) = (w0 * v.z, w0 * v.z / ar);
            let (left, top) = (bw / 2.0 - v.ox * w, bh / 2.0 - v.oy * h);
            let (uu, ww) = ((cx - left) / w, (cy - top) / h);
            v.z = (v.z * (-dy * 0.0015).exp()).clamp(0.3, 8.0);
            let (w2, h2) = (w0 * v.z, w0 * v.z / ar);
            v.ox = (bw / 2.0 - (cx - uu * w2)) / w2;
            v.oy = (bh / 2.0 - (cy - ww * h2)) / h2;
            v.src = src;
            a.s.view.insert(k.clone(), v);
            a.place(&k);
            cls(&el, "edited", true);
            if let Some(tm) = a.save_timer { win().clear_timeout_with_handle(tm); }
            let c = Closure::once_into_js(move || { with(|a| { a.save_timer = None; a.save(); }); });
            a.save_timer = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 300).ok();
        });
    });
    // 두 번 누르기: 그림 = 처음대로 · 칸 = 이름/글 고치기
    listen::<MouseEvent>(&d, "dblclick", None, |e| {
        let t = e.target();
        let (x, y) = (e.client_x() as f32, e.client_y() as f32);
        let mut edit: Option<Element> = None;
        with(|a| {
            let Some(el) = closest(&t, ".blk[data-k]") else { return };
            let k = data(&el, "k");
            if a.mode == Mode::Img {
                if !a.s.view.contains_key(&k) || hub::barred(a, &k, false) { return; }
                a.snap(); let r = a.img_of(&k).map(|s| turn::of(a, &k, &s)).unwrap_or(0); turn::fresh(a, &k, r); a.place(&k); cls(&el, "edited", a.edited(&k)); a.save();
            } else if a.mode == Mode::Blk && grp::enter(a, &k) {
                // 그룹 안으로 들어감 — 글을 고치려면 한 번 더 두 번 누르기 (v2.6.16)
            } else {
                // 칸 · 레이아웃 모드뿐 아니라 보기 모드에서도 글칸은 두 번 눌러 바로 씀
                let hit = doc().element_from_point(x, y).or_else(|| t.as_ref().and_then(|t| t.dyn_ref::<Element>().cloned()));
                edit = hit.as_ref().and_then(|h| h.closest(".plt, .ptx, .lt, .tx").ok().flatten())
                    .or_else(|| hit.as_ref().and_then(|h| h.closest(".part[data-j]").ok().flatten()).and_then(|p| p.query_selector(".ptx:not(.hide)").ok().flatten()));
                // 빈 글칸: 글 상자 높이가 0이라 안쪽을 눌러도 잡히지 않음 → 칸 안 아무 곳이나 두 번 누르면 그 칸의 글 상자로
                if edit.is_none() && !has(&el, "hasimg") && !has(&el, "hasdat") && !has(&el, "xmix") {
                    edit = el.query_selector(":scope > .tx").ok().flatten();
                }
                // 그림 칸(칸 모드)은 두 번 누르면 그림 바꾸기
                if edit.is_none() && a.mode == Mode::Blk && has(&el, "hasimg") && !has(&el, "hasdat") && !has(&el, "xmix") && hub::lock_of(&a.s, &k, a.page_of(&k)) == "자유" { pics::pick(vec![k.clone()]); }
            }
        });
        // 포커스를 옮기면 다른 칸의 focusout이 바로 불리므로, 빌린 것을 놓은 뒤에 함
        if let Some(t) = edit {
            fitx::begin(&t);
            t.set_attribute("contenteditable", "true").ok();
            let _ = he(&t).focus();
            edfix::caret(&t, x as f64, y as f64);
        }
    });
    listen::<web_sys::Event>(&d, "input", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if !has(&t, "tx") || t.get_attribute("contenteditable").as_deref() != Some("true") { return; }
        if let Some(el) = t.closest(".blk[data-k]").ok().flatten() { char_count(&el); }
        fitx::live(&t);
    });
    listen::<web_sys::FocusEvent>(&d, "focusout", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("contenteditable").as_deref() != Some("true") { return; }
        t.set_attribute("contenteditable", "false").ok();
        // 03-06 · 11-01: 안 바꾸고 나가면 「손봄」 · 되돌리기 · 다시 실행에 손대지 않음
        if edfix::unchanged(&t) { let _ = he(&t).style().remove_property("white-space"); spawn_local(async { with(|a| a.render_all()); }); return; }
        let v = he(&t).inner_text().trim_end_matches('\n').to_string();
        // 글을 다 지우면 남는 <br>까지 비워 「내용을 채워주세요」가 다시 보이게
        if v.trim().is_empty() { t.set_inner_html(""); }
        let is_lab = has(&t, "lt");
        let Some(el) = t.closest(".blk[data-k]").ok().flatten() else { return };
        let k = data(&el, "k");
        if has(&t, "plt") || has(&t, "ptx") {
            let j: usize = t.closest(".part[data-j]").ok().flatten().map(|p| data(&p, "j")).and_then(|x| x.parse().ok()).unwrap_or(0);
            let field = if has(&t, "plt") { "label" } else { "text" };
            let v = rt::text_of(&t); // 03-09: Enter로 생긴 <div><br></div>가 빈 줄 둘이 되지 않게
            spawn_local(async move { with(|a| {
                a.snap();
                if let Some(d) = a.s.dat.get_mut(&k) { if let Some(p) = d["칸"].get_mut(j) { p[field] = json!(v); p["손봄"] = json!(true); } }
                cls(&el, "edited", a.edited(&k)); a.save();
            }); });
            return;
        }
        let t2 = t.clone();
        spawn_local(async move {
            with(|a| {
                a.snap();
                if is_lab { a.s.lab.insert(k.clone(), v); } else { a.s.txt.insert(k.clone(), v); rt::store(a, &k, &t2); note::fit(a, &k); fitx::end(a, &k, &t2); }
                cls(&el, "edited", a.edited(&k));
                a.save();
            });
        });
    });
    // 손본 것을 아직 안 내보냈는데 창을 닫으려 하면 한 번 묻기
    listen::<web_sys::Event>(win().as_ref(), "beforeunload", None, |e| {
        resume::keep_pos();
        let ask = |e: &web_sys::Event| { e.prevent_default(); let _ = Reflect::set(e, &"returnValue".into(), &"".into()); };
        let go = Reflect::get(&win(), &"__pasLeave".into()).unwrap_or(JsValue::NULL);
        if go.as_f64() != Some(2.0) && ved::unsaved() { ask(&e); return; } // 도형 편집 창의 것은 자동 저장에도 없음 (2 = 멈춘 화면을 다시 켬)
        if go.is_truthy() { return; } // 새 버전으로 바꾸는 중 (자동 저장을 마쳤음)
        if with(|a| a.unexported()).unwrap_or(true) { ask(&e); }
    });
    listen::<KeyboardEvent>(&d, "keydown", None, |e| {
        let t = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
        if let Some(t) = &t {
            if t.is_content_editable() {
                if e.key() == "Escape" || (e.key() == "Enter" && t.class_list().contains("lt")) { e.prevent_default(); let _ = t.blur(); }
                return;
            }
            if matches!(t.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") {
                if (e.key() == "Enter" || e.key() == "Escape") && q("#dlg.on").is_some() && edit::key(&e) { e.prevent_default(); }
                return;
            }
        }
        if (e.ctrl_key() || e.meta_key()) && e.key().to_lowercase() == "s" { e.prevent_default(); save::quick_save(); return; }
        if edit::key(&e) { e.prevent_default(); return; }
        if (e.ctrl_key() || e.meta_key()) && (e.key().to_lowercase() == "y" || (e.shift_key() && e.key().to_lowercase() == "z")) { e.prevent_default(); if undo_ok(&e) { rec::redo(); } return; }
        if (e.ctrl_key() || e.meta_key()) && e.key().to_lowercase() == "z" { e.prevent_default(); if undo_ok(&e) { undo(); } }
        if e.key() == "Escape" { multi::none(); }
    });
    // 레이아웃 고르기
    for id in ["#catSel", "#arrSel"] {
        if let Some(sl) = q(id) { let reset = id == "#catSel"; listen::<web_sys::Event>(&sl, "change", None, move |_| { with(|a| a.draw_pats(reset)); }); }
    }
    if let Some(l) = q("#patList") {
        listen::<MouseEvent>(&l, "click", None, |e| {
            if closest(&e.target(), ".lrm").is_some() { return; }
            let Some(lay) = closest(&e.target(), ".lay.pat") else { return };
            let i: usize = data(&lay, "i").parse().unwrap_or(0);
            with(|a| {
                a.cur_visible();
                let (name, rest) = a.apply_layout(i);
                a.render_all(); a.save();
                let c = a.cur; a.set_cur(c);
                toast(&format!("레이아웃 「{}」{}", name, if rest > 0 { format!(" · 남는 칸 {}개 뺌 (되돌리기로 복구)", rest) } else { String::new() }));
            });
        });
    }
    // 내 그림 추가 · 서랍에서 지우기
    if let Some(fi) = q("#fileIn") {
        listen::<web_sys::Event>(&fi, "change", None, |e| {
            let inp: HtmlInputElement = e.target().unwrap().dyn_into().unwrap();
            let files = file_list(inp.files());
            inp.set_value("");
            spawn_local(async move {
                let ids = add_files(files).await;
                if !ids.is_empty() { toast(&format!("그림 {}장을 서랍에 넣었습니다 — 칸에 끌어 놓으세요", ids.len())); }
            });
        });
    }
    if let Some(tr) = q("#tray") {
        listen::<MouseEvent>(&tr, "click", None, |e| safe::tray_click(&e));
    }
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        let Some(pt) = closest(&t, ".part[data-j]") else { return };
        let Some(b) = pt.closest(".blk[data-k]").ok().flatten() else { return };
        let k = data(&b, "k");
        with(|a| { if a.mode == Mode::Blk && a.sel.as_deref() == Some(k.as_str()) { kan::draw_prop(a); } });
    });
    listen::<DragEvent>(&d, "dragover", None, |e| {
        let Some(dt) = e.data_transfer() else { return };
        if !dt.types().iter().any(|t| t.as_string().as_deref() == Some("Files")) { return; }
        e.prevent_default();
        clear_drop();
        let u = under(e.client_x() as f64, e.client_y() as f64);
        if let Some(b) = u.b.or(u.tray) { cls(&b, "drop", true); }
    });
    listen::<DragEvent>(&d, "drop", None, |e| {
        let Some(dt) = e.data_transfer() else { return };
        let files = file_list(dt.files());
        if files.is_empty() { return; }
        e.prevent_default();
        clear_drop();
        if winlink::dropped(&files) { return; }
        let (dx, dy) = (e.client_x() as f64, e.client_y() as f64);
        let u = under(dx, dy);
        let target = u.b.map(|b| data(&b, "k"));
        let sheet = u.sh.clone();
        spawn_local(async move {
            let (files, done) = smart::take(files, target.clone(), sheet.clone(), dx, dy).await;
            if files.is_empty() { return; }
            // 스마트 오브젝트와 함께 놓은 그림은 방금 채운 칸을 덮지 않게 서랍으로
            let (target, sheet) = if done { (None, None) } else { (target, sheet) };
            let ids = add_files(files).await;
            if ids.is_empty() { return; }
            with(|a| {
                if a.mode == Mode::View { a.set_mode(Mode::Img); }
                if let (None, Some(sh)) = (&target, &sheet) {
                    let p: usize = data(sh, "p").parse().unwrap_or(0);
                    let clip = edit::img_clip(a, &ids[0]);
                    let (c, r) = a.cell_at(sh, dx, dy, clip["n"].as_i64().unwrap_or(4), clip["m"].as_i64().unwrap_or(3));
                    a.snap(); let nk = a.place_clip(&clip, p, c, r); a.render_all(); a.save();
                    if !a.live(&nk) { return; } // 잠긴 페이지 — 잠금 안내를 그대로 둠
                    a.select(&nk);
                    toast(&format!("빈 자리에 새 그림 칸을 만들었습니다{}", if ids.len() > 1 { " (나머지는 서랍에)" } else { "" }));
                    return;
                }
                if let Some(k) = &target { if part::put_image(a, k, dx, dy, &ids[0]) { return; } }
                match &target {
                    Some(k) => {
                        a.snap(); pics::put(a, k, &ids[0]);
                        let n = pics::fill_next(a, k, &ids[1..]); a.render_all(); a.save();
                        if a.img_of(k).as_deref() != Some(ids[0].as_str()) { return; } // 잠겨서 안 바뀜
                        toast(&match (n, ids.len() - 1 - n) { (0, 0) => "그림을 칸에 넣었습니다".to_string(), (n, 0) => format!("그림 {}장을 빈 그림 칸에 차례로 넣었습니다", n + 1), (n, r) => format!("그림 {}장을 칸에 넣고, 빈 칸이 없는 {}장은 서랍에 두었습니다", n + 1, r) });
                    }
                    None => toast(&format!("그림 {}장을 서랍에 넣었습니다", ids.len())),
                }
            });
        });
    });
    // 되돌리기 · 내보내기 · 저장 폴더
    if let Some(b) = q("#bUndo") { listen::<MouseEvent>(&b, "click", None, |_| undo()); }
    if let Some(b) = q("#bExp") {
        listen::<MouseEvent>(&b, "click", None, |_| {
            let Some((out, n, files, name)) = with(|a| {
                let (out, n, files, name) = a.build_plan();
                let fl: Vec<(String, String)> = files.iter().map(|s| (s.clone(), a.imgs[s].file.clone())).collect();
                (out, n, fl, name)
            }) else { return };
            let text = serde_json::to_string_pretty(&out).unwrap();
            spawn_local(async move {
                let arr = Array::new();
                for (id, file) in &files { let o = js_sys::Object::new(); Reflect::set(&o, &"id".into(), &id.into()).ok(); Reflect::set(&o, &"file".into(), &file.into()).ok(); arr.push(&o); }
                match call("exportPlan", &[name.clone().into(), text.into(), arr.into()]).await {
                    Ok(v) => {
                        let how = v.as_string().unwrap_or_default();
                        if how.is_empty() { return; } // 취소
                        if how == "blocked" { toast("「자료소스」는 원본 폴더라 저장하지 않습니다 — ▾를 눌러 「10_배치표 내보내기」를 골라 주세요"); set_exp_dir("· 폴더 다시 고르기".into()); return; }
                        with(|a| a.mark_exported());
                        set_exp_dir(if how == "download" { "→ 내려받기".into() } else { format!("→ {}", how) });
                        let extra = if files.is_empty() { String::new() } else { format!(" + 추가그림 {}장", files.len()) };
                        if how == "download" {
                            toast(&format!("내려받기: {}{} — 그림은 배치표 옆 「추가그림」 폴더에 넣어 주세요 · 손본 칸 {}개", name, extra, n));
                        } else {
                            toast(&format!("「{}」에 저장: {}{} · 손본 칸 {}개", how, name, extra, n));
                        }
                    }
                    Err(_) => toast("내보내기에 실패했습니다"),
                }
            });
        });
    }
    if let Some(b) = q("#bDir") {
        listen::<MouseEvent>(&b, "click", None, |_| {
            spawn_local(async move {
                if pg::server() { save::pick_server("").await; return; }
                match call("pickDir", &[]).await { Ok(v) if v.as_string().as_deref() == Some("blocked") => { set_exp_dir("· 폴더 다시 고르기".into()); toast("「자료소스」는 원본 폴더라 고를 수 없습니다 — 「10_배치표 내보내기」를 골라 주세요") },
                    Ok(v) if v.as_string().is_some() => { let n = v.as_string().unwrap(); set_exp_dir(format!("→ {}", n)); toast(&format!("이제 「{}」에 내보냅니다", n)) }, Ok(_) => {}, Err(_) => toast("이 브라우저는 폴더 고르기를 못 합니다 (크롬 · 엣지에서 열어 주세요)") }
            });
        });
    }
}
fn undo() {
    with(|a| {
        if dragx::cancel(a) { return; }
        let Some(t) = a.undo.pop() else { if !pg::back_ask(&a.plan_name) { toast("되돌릴 것이 없습니다"); } return };
        let cur = serde_json::to_string(&a.s).unwrap_or_default();
        let set = info::on_undo(&t, a.undo.len(), &cur);
        libback::undo(a, &t, a.undo.len(), &cur, rec::redo_len());
        if let Ok(s) = serde_json::from_str::<St>(&t) {
            comp::on_undo(a, &t, a.undo.len(), &cur);
            rec::redo_push(cur);
            let old = std::mem::replace(&mut a.s, s);
            trace::undoing(true);
            restore_view(a, &old, set);
            trace::undoing(false);
        }
    });
}
/// 글쇠를 누르고 있을 때: 앞의 되돌리기가 화면에 나오기 전에 밀려 들어온 반복은 버림 (손을 떼면 바로 멈춤)
fn undo_ok(e: &KeyboardEvent) -> bool {
    if e.repeat() && (UNDO_BUSY.with(|b| b.get()) || e.time_stamp() < UNDO_END.with(|t| t.get())) { return false; }
    UNDO_BUSY.with(|b| b.set(true));
    let c = Closure::once_into_js(|| {
        let c = Closure::once_into_js(|| { UNDO_BUSY.with(|b| b.set(false)); UNDO_END.with(|t| t.set(win().performance().map(|p| p.now()).unwrap_or(0.0))); });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    });
    let _ = win().request_animation_frame(c.unchecked_ref());
    true
}
/// 두 상태에서 다른 칸 이름. 판 · 머리 · 쪽 · 그 밖의 것이 달라졌으면 None (전부 다시 그림)
fn changed_keys(p: &St, c: &St) -> Option<HashSet<String>> {
    if beyond_cells(p, c) { None } else { Some(changed_cells(p, c)) }
}
/// 앞 상태 p를 지금 c와 같게 — 다른 칸(ks)만 옮겨 적음 (칸 밖은 같을 때)
fn follow(mut p: St, c: &St, ks: &HashSet<String>) -> St {
    fn put<T: Clone>(a: &mut BTreeMap<String, T>, b: &BTreeMap<String, T>, k: &String) { match b.get(k) { Some(v) => { a.insert(k.clone(), v.clone()); } None => { a.remove(k); } } }
    for k in ks {
        put(&mut p.geo, &c.geo, k); put(&mut p.img, &c.img, k); put(&mut p.view, &c.view, k); put(&mut p.add, &c.add, k); put(&mut p.del, &c.del, k); put(&mut p.lab, &c.lab, k);
        put(&mut p.txt, &c.txt, k); put(&mut p.sty, &c.sty, k); put(&mut p.dat, &c.dat, k); put(&mut p.rt, &c.rt, k); put(&mut p.mm, &c.mm, k); put(&mut p.tag, &c.tag, k);
    }
    p.stamp = c.stamp.clone();
    p
}
/// 칸 밖(판 · 머리 · 끼운 페이지 · 잠금)이 바뀌었나
fn beyond_cells(p: &St, c: &St) -> bool { p.pp != c.pp || p.pan != c.pan || p.hd != c.hd || p.tpl != c.tpl || p.ext != c.ext || p.lock != c.lock }
/// 두 상태에서 다른 칸들
fn changed_cells(p: &St, c: &St) -> HashSet<String> {
    let mut out = HashSet::new();
    fn cmp<T>(a: &BTreeMap<String, T>, b: &BTreeMap<String, T>, same: impl Fn(&T, &T) -> bool, out: &mut HashSet<String>) {
        for (k, v) in a { if !b.get(k).map(|w| same(v, w)).unwrap_or(false) { out.insert(k.clone()); } }
        for k in b.keys() { if !a.contains_key(k) { out.insert(k.clone()); } }
    }
    cmp(&p.geo, &c.geo, |a, b| a == b, &mut out); cmp(&p.img, &c.img, |a, b| a == b, &mut out);
    cmp(&p.view, &c.view, |a, b| a.src == b.src && (a.z, a.ox, a.oy, a.r) == (b.z, b.ox, b.oy, b.r), &mut out);
    cmp(&p.add, &c.add, |a, b| a.p == b.p && a.kind == b.kind && a.label == b.label && a.from == b.from, &mut out);
    cmp(&p.del, &c.del, |a, b| a == b, &mut out); cmp(&p.lab, &c.lab, |a, b| a == b, &mut out);
    cmp(&p.txt, &c.txt, |a, b| a == b, &mut out); cmp(&p.rt, &c.rt, |a, b| a == b, &mut out);
    cmp(&p.sty, &c.sty, |a, b| a == b, &mut out); cmp(&p.dat, &c.dat, |a, b| a == b, &mut out);
    cmp(&p.mm, &c.mm, |a, b| a == b, &mut out); cmp(&p.tag, &c.tag, |a, b| a == b, &mut out);
    out
}
/// 되돌리기 · 다시 하기 뒤 화면 다시 그리기 (old = 바로 앞 상태, set = 통합정보도 바뀌었나)
fn restore_view(a: &mut App, old: &St, set: bool) {
    rec::quiet(true);
    // 되돌린 상태의 페이지 차례로 화면부터 (칸 그림 번호가 그 차례 것)
    let paged = pgl::sync(a);
    // 페이지가 옮겨지면 모든 칸 번호가 밀리므로 칸마다 견주지 않고 여기부터 새로 견줌
    if paged { rec::init(a); pgl::log_back(old); }
    let missing: Vec<String> = a.s.img.iter().filter(|(_, v)| v.as_ref().map(|s| !a.imgs.contains_key(s)).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
    for k in missing { a.s.img.insert(k, None); }
    match if set { None } else { changed_keys(old, &a.s) } {
        Some(ks) => { a.commit_with(ks); kan::draw_prop(a); }
        None => { a.g = G::new(&a.pan_eff()); kan::apply_pan_dom(a); a.render_all(); a.save(); kan::draw_prop(a); kan::draw_pan(a); }
    }
    if paged { a.set_cur(a.cur.min(pgl::current().len().saturating_sub(1))); let c = Closure::once_into_js(info::redraw); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0); }
    rec::quiet(false);
}

// ───────────────────────── 시험용 (헤드리스 점검) ─────────────────────────
#[wasm_bindgen]
pub fn debug_state() -> String { with(|a| pool::expand(serde_json::to_value(&a.s).unwrap()).to_string()).unwrap_or_default() }
#[wasm_bindgen]
pub fn debug_build_plan() -> String {
    with(|a| { let (mut out, _, files, name) = a.build_plan(); pool::full_plan(&mut out); serde_json::to_string(&json!({"name": name, "out": out, "files": files.iter().map(|s| a.imgs[s].file.clone()).collect::<Vec<_>>()})).unwrap() }).unwrap_or_default()
}
#[wasm_bindgen]
pub async fn debug_autosave() -> i32 { save::auto_save(true).await.unwrap_or(0) as i32 }
#[wasm_bindgen]
pub async fn debug_load(text: String) { save::load_text(text, "시험".into()).await; }
#[wasm_bindgen]
pub fn debug_select(k: String) { with(|a| { if a.mode == Mode::View { a.set_mode(Mode::Blk); } a.select(&k); }); }
/// 전부 다시 그리기 (바뀐 칸만 그린 화면과 견주는 시험용)
#[wasm_bindgen]
pub fn debug_render_all() { with(|a| { kan::apply_pan_dom(a); a.render_all(); kan::draw_prop(a); }); }
#[wasm_bindgen]
pub fn debug_act(x: String) { match x.as_str() { "pack" => packw::open(), "html" => htmlout::open(), _ => edit::act(&x) } }
#[wasm_bindgen]
pub fn debug_added() -> String { with(|a| a.imgs.iter().filter(|(_, i)| i.added).map(|(k, _)| k.clone()).collect::<Vec<_>>().join(",")).unwrap_or_default() }
#[allow(dead_code)]
fn _unused(_: Map<String, Value>) {}
