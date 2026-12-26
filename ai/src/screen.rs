//! 화면 도구(screen_*)의 한 곳: 이름 · 설명 · 인자를 허브(src/hub.rs)의 일로 옮기는 법. 웹에서는 화면 안의 허브(sian/src/webhub.rs)가 같은 일을 받음.
//! pas mcp(pas_cli/live.rs)는 127.0.0.1로, 채팅(chat.rs)은 같은 프로그램 안에서 바로 보냄 — 허락 · 멈춤 · 바깥 자료 규칙은 허브 한 곳이 봄.
use serde_json::{json, Value};

fn t(name: &str, desc: &str, props: Value, req: &[&str]) -> Value {
    let mut p = props; p["window"] = json!({"type": "string", "description": "여러 창일 때 창 이름 (없으면 잡고 있는 창 → 작가님이 가장 최근에 만진 창)"});
    json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": p, "required": req}})
}
const PG: &str = "페이지 번호 (1부터, 화면에 보이는 번호). 없으면 지금 보는 페이지";
const HAND: &str = " [손] 처음 쓸 때 화면에서 작가님께 묻고, 허락하면 30분 동안 됩니다. 작가님이 만지는 중이면 기다렸다가 양보합니다.";
fn at() -> Value { json!({"kan": {"type": "string", "description": "screen_look · screen_read · screen_find이 알려 준 칸 이름(2_1)이나 이름표 — 그 칸의 가운데 (get_page의 칸 이름은 저장본 번호라 다를 수 있음)"}, "page": {"type": "integer", "description": PG}, "mm": {"type": "array", "items": {"type": "number"}, "description": "[x, y] mm. kan과 함께면 그 칸의 왼쪽 위에서, 아니면 페이지의 왼쪽 위에서"},
    "button": {"type": "string", "description": "화면에 보이는 단추 · 입력칸의 이름 (screen_find what:단추 로 찾은 것)"}}) }
pub fn tools() -> Vec<Value> { let h = |d: &str| format!("{}{}", d, HAND); vec![
    t("screen_look", "켜져 있는 PAS 화면의 지금 상태: 열린 문서 · 저장 안 한 것이 있는지 · 보는 페이지 · 작가님이 고른 칸(이름 · 자리 mm · 글 · 잠금) · 도장 수 · 작가님이 만지는 중인지 · 열린 창들. 작가님이 「이거」 「여기」라고 하면 먼저 이것으로 고른 칸을 보세요.", json!({}), &[]),
    t("screen_read", "화면에 있는 그대로(저장 안 한 고침 포함) 페이지 하나의 칸 · 글 · 표 · 자리와 문제 목록. 「쪽」은 명령에 쓰는 번호(0부터), 「페이지」는 보이는 번호(1부터).", json!({"page": {"type": "integer", "description": PG}}), &[]),
    t("screen_shot", "페이지 하나를 화면에 있는 그대로 그림으로 (저장 안 한 고침 포함, 화면을 움직이지 않음, 1초 안팎).", json!({"page": {"type": "integer", "description": PG}, "width": {"type": "integer", "description": "그림 너비 px (기본 1200, 최대 2400)"}, "stamps": {"type": "boolean", "description": "도장도 보이게"}}), &[]),
    t("screen_find", "화면에서 찾기. what: 글 = 문서 전체에서 그 글이 든 칸, 문제 = 글 넘침 · 겹침(mm) · 판 밖 · 빈칸 · 깨진 그림 · 작은 글자 · 끝선 어긋남, 단추 = 지금 누르거나 글을 넣을 수 있는 단추와 입력칸.", json!({"what": {"type": "string", "enum": ["글", "문제", "단추"]}, "text": {"type": "string", "description": "찾을 글 (글 · 단추)"}, "page": {"type": "integer", "description": "페이지 번호 (1부터). 없으면 전체"}}), &["what"]),
    t("screen_say", "화면의 칸을 네모로 짚고 말풍선으로 짧게 말함 (문서에는 남지 않음). 글이 없으면 짚기만, clear:true면 지움.", json!({"text": {"type": "string", "description": "짧고 쉬운 한국어 (400자까지)"}, "kan": {"type": "string"}, "page": {"type": "integer", "description": PG}, "mm": {"type": "array", "items": {"type": "number"}, "description": "칸 대신 자리 [x, y, 너비, 높이] mm"}, "keep": {"type": "boolean", "description": "앞의 말풍선을 남김"}, "clear": {"type": "boolean"}}), &[]),
    t("screen_listen", "작가님이 화면에서 한 일을 들음: 고름 · 고침 · 도장(메모) · 저장 · 멈춤 · 허용 바꿈. since 뒤의 것이 없으면 wait초까지 기다림.", json!({"since": {"type": "integer", "description": "지난번 답의 「다음」 (처음엔 0)"}, "wait": {"type": "integer", "description": "기다릴 초 (0~50, 기본 0)"}}), &[]),
    t("screen_go", &h("화면을 그 페이지로 옮기고, 칸을 주면 골라 보임."), json!({"page": {"type": "integer", "description": PG}, "kan": {"description": "칸 이름(2_1)이나 이름표, 또는 여럿 [..]", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}}), &[]),
    t("screen_click", &h("화면을 누름: 페이지 위의 칸 · 자리, 또는 편집 도구 · 오른쪽 설정의 단추. 저장 · 내보내기 · 제안 받기 · 잠금 · AI 설정은 누를 수 없음."), { let mut p = at(); p["double"] = json!({"type": "boolean", "description": "두 번 누름 (글 고치기 들어가기)"}); p["right"] = json!({"type": "boolean", "description": "오른쪽 단추"}); p["shift"] = json!({"type": "boolean"}); p }, &[]),
    t("screen_drag", &h("누른 채 끌어서 놓음. 도중에 작가님이 만지면 그만두고 되돌림."), json!({"from": {"type": "object", "properties": at()}, "to": {"type": "object", "properties": at()}, "shift": {"type": "boolean"}, "alt": {"type": "boolean", "description": "붙기 없이 자유롭게"}}), &["from", "to"]),
    t("screen_type", &h("글 넣기: button(입력칸 이름)이나 kan(그 칸의 글)에, 없으면 지금 커서 자리에. 칸 글을 통째로 바꿀 때는 screen_apply가 더 확실함."), { let mut p = at(); p["text"] = json!({"type": "string"}); p["append"] = json!({"type": "boolean", "description": "있던 글 뒤에 이어서"}); p["key"] = json!({"type": "string", "enum": KEYS, "description": "글 대신, 또는 글을 넣은 뒤 누를 글쇠"}); p }, &[]),
    t("screen_apply", &h("명령(list_commands)을 켜져 있는 화면에 바로 적용. 이어서 낸 것은 Ctrl+Z 한 번으로 함께 돌아감. 하나라도 틀리면 아무것도 안 바뀜. 잠금은 바꿀 수 없음. 칸 이름은 screen_read · screen_look이 알려 준 것으로. 허락 없이 고칠 것을 내려면 apply_commands(제안)를 쓰세요."), json!({"commands": {"anyOf": [{"type": "object"}, {"type": "array", "items": {"type": "object"}}]}, "note": {"type": "string", "description": "무엇을 고치는지 한 줄 (화면에 보임, 쉬운 한국어)"}, "undo": {"type": "boolean", "description": "true = AI가 화면에서 한 것을 한 번에 되돌림"}}), &[]),
] }
pub const KEYS: [&str; 9] = ["Escape", "Enter", "Tab", "Delete", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "F2"];
pub fn text(v: &Value) -> Value { json!({"type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default()}) }
/// 도구 인자의 자리 → 화면이 아는 자리
fn spot(a: &Value) -> Value {
    let mut o = json!({});
    for (k, n) in [("kan", "칸"), ("page", "페이지"), ("mm", "mm"), ("button", "단추")] { if !a[k].is_null() { o[n] = a[k].clone(); } }
    o
}
/// 도구 하나 → 허브의 일 (이름, 값)
pub fn plan(name: &str, a: &Value) -> Result<(&'static str, Value), String> {
    Ok(match name {
        "screen_look" => ("화면.보기", json!({})),
        "screen_read" => ("페이지.읽기", spot(a)),
        "screen_find" => match a["what"].as_str().unwrap_or("") {
            "문제" => ("문제.찾기", spot(a)),
            n @ ("글" | "단추") => { let mut v = spot(a); v["글"] = a["text"].clone(); (if n == "글" { "글.찾기" } else { "단추.찾기" }, v) }
            _ => return Err("what은 글 · 문제 · 단추 가운데 하나".into()),
        },
        "screen_shot" => { let mut v = spot(a); v["너비"] = a["width"].clone(); v["도장"] = a["stamps"].clone(); ("페이지.찍기", v) }
        "screen_go" => (if a["kan"].is_null() { "페이지.가기" } else { "칸.고르기" }, spot(a)),
        "screen_say" => if a["clear"] == true { ("말.지우기", json!({})) } else { let mut v = spot(a); v["글"] = a["text"].clone(); v["남기기"] = a["keep"].clone(); ("말.하기", v) },
        "screen_click" => { let mut v = spot(a); v["두번"] = a["double"].clone(); v["오른쪽"] = a["right"].clone(); v["shift"] = a["shift"].clone(); ("누르기", v) }
        "screen_drag" => ("끌기", json!({"부터": spot(&a["from"]), "까지": spot(&a["to"]), "shift": a["shift"], "alt": a["alt"]})),
        "screen_type" => {
            if let Some(k) = a["key"].as_str() { if !KEYS.contains(&k) { return Err(format!("누를 수 있는 글쇠: {}", KEYS.join(" · "))); } }
            let mut v = spot(a); v["글"] = a["text"].clone(); v["이어서"] = a["append"].clone(); v["글쇠"] = a["key"].clone(); ("입력", v)
        }
        "screen_apply" => if a["undo"] == true { ("내것.되돌리기", json!({})) } else { ("명령.바로", json!({"명령": a["commands"], "설명": a["note"]})) },
        _ => return Err(format!("모르는 도구: {}", name)),
    })
}
/// 허브의 답 → 도구 답(tools/call) 꼴
pub fn answer(name: &str, a: &Value, mut r: Value) -> Value {
    if name == "screen_shot" {
        let (d, m) = (r["그림"].take(), r["꼴"].take());
        if let Some(o) = r.as_object_mut() { o.remove("그림"); o.remove("꼴"); }
        return json!({"content": [{"type": "image", "data": d, "mimeType": m}, text(&r)], "isError": false});
    }
    if name == "screen_go" && !a["kan"].is_null() { r = json!({"고른칸": r}); }
    json!({"content": [text(&r)], "isError": false})
}
/// go = 허브에 일 하나를 부탁하는 길
pub fn run(name: &str, a: &Value, go: &dyn Fn(&str, Value) -> Result<Value, String>) -> Result<Value, String> {
    let (job, v) = plan(name, a)?;
    Ok(answer(name, a, go(job, v)?))
}
