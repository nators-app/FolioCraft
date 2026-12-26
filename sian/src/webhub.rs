//! 본체 없는 웹 화면의 허브: 「AI와 대화」가 화면을 보고 움직이는 길. 규칙(할 수 있는 일 · 허락 30분 · 거절 5분 · 멈추기)은 설치판과 같은 core/hands.rs.
//! 화면 쪽(ai.rs)은 설치판과 똑같이 「일」을 받고 「답」을 보냄. 다른 것은 웹소켓 대신 이 창 안에서 주고받는 것뿐.
//! 부르는 쪽은 demo/부르기.js: __fcHub.call(일, 값 json, 누가) → 답 json · __fcHub.paused() → 멈춘 까닭(없으면 빈 글)
use super::*;
use pas_core::hands::{self, job, level_no, HAND, LEVELS};

struct Ctl { level: usize, stopped: bool, until: f64, refused: f64, next: u64, wait: HashMap<u64, Function> }
thread_local! { static CTL: RefCell<Ctl> = RefCell::new(Ctl { level: 1, stopped: false, until: 0.0, refused: f64::MIN, next: 0, wait: HashMap::new() }); }
fn ctl<R>(f: impl FnOnce(&mut Ctl) -> R) -> R { CTL.with(|c| f(&mut c.borrow_mut())) }
fn now() -> f64 { win().performance().map(|p| p.now()).unwrap_or(0.0) }
fn level() -> usize { let t = now(); ctl(|c| { if c.level == HAND && t > c.until { c.level = 1; } c.level }) }
fn stopped() -> bool { ctl(|c| c.stopped) }
fn refused() -> bool { let t = now(); ctl(|c| t - c.refused < hands::REFUSE_MS as f64) }
/// 화면으로 (웹소켓처럼 언제나 한 박자 뒤에)
fn tell(v: Value) { spawn_local(async move { ai::on_msg(v) }); }
fn tell_state() { let l = level(); tell(json!({"꼴": "상태", "허용": LEVELS[l], "멈춤": stopped()})); }
async fn nap(ms: i32) { let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); }); let _ = JsFuture::from(p).await; }
fn paused() -> &'static str { if stopped() { hands::P_STOP } else if level() == 0 { hands::P_OFF } else { "" } }

/// 화면이 보낸 것
pub fn from_screen(v: Value) {
    match sv(&v["꼴"]).as_str() {
        "답" => { if let Some(f) = ctl(|c| c.wait.remove(&v["번호"].as_u64().unwrap_or(0))) { let _ = f.call1(&JsValue::NULL, &v.to_string().into()); } }
        "멈추기" => {
            let all: Vec<Function> = ctl(|c| { c.stopped = true; c.wait.drain().map(|x| x.1).collect() });
            for f in all { let _ = f.call1(&JsValue::NULL, &json!({"됨": false, "꼴": "멈춤", "까닭": hands::STOP2}).to_string().into()); }
            tell_state();
        }
        "다시맡기기" => { ctl(|c| c.stopped = false); tell_state(); }
        "거절" => { let t = now(); ctl(|c| c.refused = t); tell(json!({"꼴": "물음끝"})); }
        "허용" => { let (l, t) = (level_no(&sv(&v["단계"])), now()); ctl(|c| { c.level = l; c.refused = f64::MIN; c.until = if l == HAND { t + hands::HAND_MS as f64 } else { 0.0 }; }); tell_state(); }
        _ => {} // 인사 · 창상태 · 만짐 · 일어남은 바깥 AI 앱에게 알리는 것이라 웹에서는 쓰지 않음
    }
}
async fn ask_hand(name: &str, val: &Value, who: &str) -> Result<(), (&'static str, &'static str)> {
    const NO: (&str, &str) = (hands::NO, "거절");
    if refused() { return Err(NO); }
    tell(json!({"꼴": "물음", "누가": who, "이름": name, "값": val}));
    let t0 = now();
    while now() - t0 < hands::ASK_MS as f64 {
        nap(120).await;
        if stopped() { return Err((hands::STOP2, "멈춤")); }
        let l = level();
        if l == HAND { return Ok(()); }
        if l == 0 || refused() { return Err(NO); }
    }
    Err((hands::WAIT, "허락기다림"))
}
async fn call(name: String, val: Value, who: String) -> Value {
    let no = |why: &str, code: &str| json!({"됨": false, "까닭": why, "꼴": code, "허용": LEVELS[level()]});
    let Some((need, _)) = job(&name) else { return no(&format!("모르는 일: {}", name), "모름") };
    if stopped() { return no(hands::STOP, "멈춤"); }
    let lv = level();
    if lv == 0 { return no(hands::OFF, "허용안됨"); }
    if lv < need { if let Err((why, code)) = ask_hand(&name, &val, &who).await { return no(why, code); } }
    const PATIENCE: i32 = 8000;
    let n = ctl(|c| { c.next += 1; c.next });
    let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_1(&ok, PATIENCE + 30_000, &JsValue::NULL); ctl(|c| c.wait.insert(n, ok)); });
    tell(json!({"꼴": "일", "번호": n, "이름": name, "값": val, "누가": who, "양보": PATIENCE}));
    let r = JsFuture::from(p).await.ok().and_then(|v| v.as_string()).and_then(|t| serde_json::from_str(&t).ok());
    ctl(|c| c.wait.remove(&n));
    r.unwrap_or_else(|| { tell(json!({"꼴": "취소", "번호": n})); no(hands::LOST, "끊김") })
}
pub fn wire() {
    let o = js_sys::Object::new();
    let c = Closure::<dyn FnMut(String, String, String) -> Promise>::new(|name: String, val: String, who: String| {
        wasm_bindgen_futures::future_to_promise(async move { Ok(call(name, serde_json::from_str(&val).unwrap_or(Value::Null), who).await.to_string().into()) })
    });
    let _ = Reflect::set(&o, &"call".into(), c.as_ref()); c.forget();
    let c = Closure::<dyn FnMut() -> String>::new(|| paused().to_string());
    let _ = Reflect::set(&o, &"paused".into(), c.as_ref()); c.forget();
    let _ = Reflect::set(&win(), &"__fcHub".into(), &o);
    tell(json!({"꼴": "이름", "창": "이 창"}));
}
