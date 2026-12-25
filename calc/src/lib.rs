//! PAS 로컬 계산 도구 — AI가 SVG(도형 칸)를 쓸 때 머리로 어림하지 않고 이 PC에서 셈하게 하는 묶음.
//! 인터넷 · 파일 · 프로세스를 쓰지 않음(글꼴 폴더 읽기만). 들어온 것은 글자와 숫자, 나가는 것도 글자와 숫자와 PNG.
//! 단위: 도형 칸의 vb 와 같은 mm. 글자 크기 pt 는 1pt = 25.4/72 mm.
pub mod color;
pub mod font;
pub mod glyph;
pub mod geom;
pub mod grid;
pub mod svg;
use serde_json::{json, Value};

pub type R<T> = Result<T, String>;
pub const PT: f64 = 25.4 / 72.0;
/// 한 번에 받는 SVG 크기 · 그림 크기 한도 (멈춤 막기)
pub const MAX_SVG: usize = 4 * 1024 * 1024;
pub const MAX_PX: u32 = 2400;

pub struct Out { pub v: Value, pub png: Vec<(String, Vec<u8>)> }
impl From<Value> for Out { fn from(v: Value) -> Self { Out { v, png: vec![] } } }

pub(crate) fn num(a: &Value, k: &str) -> R<f64> { a[k].as_f64().filter(|x| x.is_finite()).ok_or(format!("「{}」에 숫자가 필요합니다", k)) }
pub(crate) fn text<'a>(a: &'a Value, k: &str) -> R<&'a str> { a[k].as_str().ok_or(format!("「{}」에 글이 필요합니다", k)) }
pub(crate) fn r3(x: f64) -> f64 { let y = (x * 1000.0).round() / 1000.0; if y == 0.0 { 0.0 } else { y } }

/// 도구 입력 이름: 밖(AI)에는 영문, 안에서는 한글. AI 서비스가 도구 입력 이름에 영문 · 숫자 · _ . - 만 받기 때문 (한글이면 도구 목록 전체가 거절됨)
const KEYS: [(&str, &str); 37] = [("image", "그림"), ("bg", "바탕"), ("min_pt", "최소pt"), ("texts", "글들"), ("text", "글"), ("weight", "굵기"), ("font", "글꼴"), ("tracking", "자간"), ("width", "너비"), ("line_height", "줄간격"), ("wrap", "줄바꿈"), ("fit", "맞춤"),
    ("op", "할일"), ("distance", "거리"), ("join", "모서리"), ("tolerance", "오차"), ("fill_rule", "채움"), ("scale", "축척"), ("boxes", "상자"), ("name", "이름"), ("ref", "기준"), ("gap", "간격"), ("area", "자리"), ("cols", "열"), ("rows", "줄"),
    ("gap_x", "가로간격"), ("gap_y", "세로간격"), ("margin", "여백"), ("ratio", "비율"), ("points", "점"), ("real", "실제"), ("paper", "종이"), ("box", "칸"), ("bar", "막대"), ("pairs", "짝"), ("color", "글색"), ("bold", "굵게")];
fn inner(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (KEYS.iter().find(|y| y.0 == k).map(|y| y.1).unwrap_or(k).to_string(), inner(x))).collect()),
        Value::Array(l) => Value::Array(l.iter().map(inner).collect()),
        x => x.clone(),
    }
}
/// 목록의 입력 이름(properties · required)을 영문으로
fn outer(v: &mut Value) {
    let en = |k: &str| KEYS.iter().find(|y| y.1 == k).map(|y| y.0).unwrap_or(k).to_string();
    if let Some(o) = v.get("properties").and_then(|p| p.as_object()).cloned() { v["properties"] = Value::Object(o.into_iter().map(|(k, mut x)| { outer(&mut x); (en(&k), x) }).collect()); }
    if let Some(l) = v.get("required").and_then(|r| r.as_array()).cloned() { v["required"] = Value::Array(l.iter().filter_map(|x| x.as_str()).map(|x| json!(en(x))).collect()); }
    if v["items"].is_object() { outer(&mut v["items"]); }
}

/// 도구 하나를 돌림
pub fn run(name: &str, a: &Value) -> R<Out> {
    let a = &inner(a);
    match name {
        "calc_text" => font::measure(a).map(Into::into),
        "calc_svg_check" => svg::check(a),
        "calc_svg_clean" => svg::clean_tool(a).map(Into::into),
        "calc_svg_render" => svg::render_tool(a),
        "calc_path" => geom::path_tool(a).map(Into::into),
        "calc_align" => grid::align(a).map(Into::into),
        "calc_grid" => grid::grid(a).map(Into::into),
        "calc_scale" => grid::scale(a).map(Into::into),
        "calc_contrast" => color::tool(a).map(Into::into),
        _ => Err(format!("모르는 계산 도구: {}", name)),
    }
}

/// MCP tools/list 에 그대로 이어 붙일 목록
pub fn tools() -> Value {
    let t = |n: &str, d: &str, p: Value, r: &[&str]| json!({"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": r}, "annotations": {"readOnlyHint": true, "openWorldHint": false}});
    let t = |n: &str, d: &str, p: Value, r: &[&str]| { let mut x = t(n, d, p, r); outer(&mut x["inputSchema"]); x };
    let svg = json!({"type": "string", "description": "도형 칸의 svg 글 (바깥 <svg> 없이 안쪽만, 통째로 줘도 됨)"});
    let vb = json!({"type": "array", "items": {"type": "number"}, "description": "[x, y, 너비, 높이] mm — 도형 칸의 vb 와 같음"});
    json!([
        t("calc_svg_check", "도형(SVG)을 쓴 뒤 이것 하나로 확인: 위험한 것 걸러 내기 · 종이 밖으로 나간 것 · 글끼리 겹침 · 선이 글을 지나감 · 5pt 아래 글 · 글과 바탕 색 대비를 재고, 그린 그림(PNG)을 돌려줍니다. 문제 목록의 자리로 고친 뒤 다시 부르세요. 칸.자료 명령을 내기 전에 꼭.",
            json!({"svg": svg, "vb": vb, "그림": {"type": "boolean", "description": "PNG도 받기 (기본 true)"}, "px": {"type": "integer", "description": "그림 긴 변 (기본 1000, 최대 2400)"}, "바탕": {"type": "string", "description": "도형 뒤 칸 · 종이 색 #RRGGBB (모르면 비움)"}, "최소pt": {"type": "number", "description": "이보다 작은 글을 알림 (기본 5)"}}), &["svg", "vb"]),
        t("calc_text", "글이 차지하는 너비 · 줄 수 · 높이(mm)를 실제 글꼴로 잽니다. width를 주면 화면과 같은 규칙으로 줄을 나눠 줄마다 돌려줍니다. fit이면 그 너비에 한 줄로 들어가는 가장 큰 pt.",
            json!({"글들": {"type": "array", "description": "한 번에 여럿", "items": {"type": "object", "properties": {"글": {"type": "string"}, "pt": {"type": "number"}, "mm": {"type": "number", "description": "pt 대신 SVG의 font-size(mm)"}, "굵기": {"type": "number", "description": "100~900, 기본 400"}, "글꼴": {"type": "string", "description": "기본 Pretendard"}, "자간": {"type": "number", "description": "글자 크기의 % (PAS 꾸밈 ls)"}, "너비": {"type": "number", "description": "줄을 나눌 너비 mm"}, "줄간격": {"type": "number", "description": "% 기본 138"}, "줄바꿈": {"type": "string", "enum": ["낱말", "글자"]}, "맞춤": {"type": "boolean"}}, "required": ["글"]}}}), &["글들"]),
        t("calc_path", "경로(d) 계산: 합치기 · 빼기 · 겹친곳 · 겹친곳빼기 · 간격(안팎으로 띄운 테두리, mm) · 선을면으로 · 재기(넓이 · 둘레 · 가운데 · 상자). 곡선은 허용 오차 안의 짧은 직선으로 바뀝니다. scale을 주면 실제 ㎡도.",
            json!({"할일": {"type": "string", "enum": ["합치기", "빼기", "겹친곳", "겹친곳빼기", "간격", "선을면으로", "재기"]}, "d": {"description": "경로 글 하나 또는 목록 (빼기는 첫째에서 나머지를 뺌)", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}, "거리": {"type": "number", "description": "간격 mm (밖 +, 안 -) · 선을면으로의 선 굵기"}, "모서리": {"type": "string", "enum": ["뾰족", "둥글", "깎기"]}, "오차": {"type": "number", "description": "곡선 허용 오차 mm (기본 0.02)"}, "채움": {"type": "string", "enum": ["nonzero", "evenodd"]}, "축척": {"type": "number", "description": "1:N 의 N"}}), &["할일", "d"]),
        t("calc_align", "상자들을 정렬하거나 같은 간격으로 놓을 때 옮길 거리(dx, dy)를 셈합니다.",
            json!({"상자": {"type": "array", "items": {"type": "object"}, "description": "[{\"name\", \"x\", \"y\", \"w\", \"h\"}]"}, "할일": {"type": "array", "items": {"type": "string", "enum": ["왼쪽", "가로가운데", "오른쪽", "위", "세로가운데", "아래", "가로간격", "세로간격"]}}, "기준": {"description": "\"모두\"(기본) | \"첫째\" | [x, y, w, h]"}, "간격": {"type": "number", "description": "간격을 정한 mm 로 (없으면 양 끝 사이 같은 간격)"}}), &["상자", "할일"]),
        t("calc_grid", "종이나 칸을 열 · 줄로 나눈 자리(mm)를 셈합니다. points를 주면 가장 가까운 격자선으로 맞춘 값도.",
            json!({"자리": vb, "열": {"type": "integer"}, "줄": {"type": "integer"}, "가로간격": {"type": "number"}, "세로간격": {"type": "number"}, "여백": {"type": "array", "items": {"type": "number"}, "description": "[위, 오른쪽, 아래, 왼쪽]"}, "비율": {"type": "object", "description": "{\"cols\": [2,1], \"rows\": [1,1]} 고르지 않은 나눔"}, "점": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}}}), &["자리"]),
        t("calc_scale", "도면 축척: 실제 길이 ↔ 종이 mm, 칸에 들어가는 가장 큰 표준 축척, 축척 막대 SVG.",
            json!({"축척": {"type": "number", "description": "1:N 의 N"}, "실제": {"type": "array", "items": {"type": "number"}, "description": "실제 길이들 m"}, "종이": {"type": "array", "items": {"type": "number"}, "description": "종이 길이들 mm"}, "칸": {"type": "array", "items": {"type": "number"}, "description": "[너비, 높이] mm — real 앞의 둘을 넣을 칸"}, "막대": {"type": "array", "items": {"type": "number"}, "description": "[x, y] mm — 축척 막대를 그릴 자리"}}), &[]),
        t("calc_contrast", "글색과 바탕색의 대비(1~21)를 재고, 모자라면 같은 색 느낌으로 읽히는 가장 가까운 글색을 알려 줍니다.",
            json!({"짝": {"type": "array", "items": {"type": "object"}, "description": "[{\"color\": \"#…\", \"bg\": \"#…\", \"pt\": 9, \"bold\": false}]"}}), &["짝"]),
        t("calc_svg_clean", "SVG 정리: 화면이 받아들이지 않는 것(스크립트 · 바깥 주소) 빼기 · 안 쓰는 id 빼기 · 숫자 짧게. 정리 앞뒤 그림이 다르면 숫자는 줄이지 않습니다.", json!({"svg": svg, "vb": vb}), &["svg", "vb"]),
        t("calc_svg_render", "SVG를 그림(PNG)으로 봅니다. area로 한 곳만 크게.", json!({"svg": svg, "vb": vb, "자리": vb, "px": {"type": "integer"}, "바탕": {"type": "string", "description": "#RRGGBB 기본 흰색"}}), &["svg", "vb"]),
    ])
}
