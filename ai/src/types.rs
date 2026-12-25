use serde_json::Value;

/// 한 조각
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    /// b64 = 머리말 없는 base64
    Image { mime: String, b64: String },
    Call { id: String, name: String, args: Value },
    /// 도구 결과. parts 는 Text · Image 만
    Result { id: String, name: String, parts: Vec<Part>, is_error: bool },
}

/// 제공자가 준 그대로의 답. 같은 제공자 · 같은 모델에 다시 보낼 때만 씀
/// (Claude 생각 블록 · Gemini 서명 · OpenAI 추론 항목은 한 글자도 바꾸면 안 됨)
#[derive(Clone, Debug, PartialEq)]
pub struct Raw { pub prov: String, pub model: String, pub v: Value }

#[derive(Clone, Debug, PartialEq)]
pub enum Msg { User(Vec<Part>), Assistant { parts: Vec<Part>, raw: Option<Raw> } }

#[derive(Clone, Debug)]
pub struct Tool { pub name: String, pub desc: String, pub schema: Value }

#[derive(Clone, Debug)]
pub struct Req { pub model: String, pub system: String, pub msgs: Vec<Msg>, pub tools: Vec<Tool>, pub max_out: u64, pub effort: Effort, /** Ollama 문맥 크기 */ pub ctx: u64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effort { Low, Medium, High }
impl Effort { pub fn s(self) -> &'static str { match self { Effort::Low => "low", Effort::Medium => "medium", Effort::High => "high" } } }

/// 쓴 토큰. input 은 캐시로 읽은 것 · 쓴 것을 뺀 나머지 (제공자마다 다른 셈을 여기서 맞춤)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage { pub input: u64, pub cached: u64, pub cache_write: u64, pub output: u64 }
impl Usage {
    pub fn add(&mut self, o: &Usage) { self.input += o.input; self.cached += o.cached; self.cache_write += o.cache_write; self.output += o.output; }
    pub fn all_in(&self) -> u64 { self.input + self.cached + self.cache_write }
    pub fn total(&self) -> u64 { self.all_in() + self.output }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stop { Done, Tools, TooLong, Refused, /** 이어서 더 받아야 함 */ Pause, Other(String) }

#[derive(Clone, Debug)]
pub struct Turn { pub parts: Vec<Part>, pub raw: Raw, pub stop: Stop, pub usage: Usage }

/// 화면에 흘려 보낼 일
#[derive(Clone, Debug, PartialEq)]
pub enum Ev { Text(String), /** 도구 이름이 정해짐 */ Call(String), /** 다시 해 봄: 지금까지 흘린 글은 지움 */ Retry { n: u32, wait_ms: u64, why: String } }

/// 틀린 까닭 — 화면 문구는 `say()`
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Key, NoMoney, Denied, NoModel, TooBig, Busy { wait_s: Option<u64> }, Server(u16), Net(String), Bad(String), Broken(String), Stopped,
}
impl Fail {
    pub fn retry(&self) -> bool { matches!(self, Fail::Busy { .. } | Fail::Server(_) | Fail::Net(_) | Fail::Broken(_)) }
    pub fn say(&self) -> String {
        match self {
            Fail::Key => "API 키가 맞지 않습니다. 「AI 설정」에서 키를 다시 넣어 주세요.".into(),
            Fail::NoMoney => "이 계정의 사용 금액이 다 찼거나 결제에 문제가 있습니다. 제공자 홈페이지에서 확인해 주세요.".into(),
            Fail::Denied => "이 계정으로는 이 모델을 쓸 수 없습니다. 다른 모델을 골라 주세요.".into(),
            Fail::NoModel => "이 모델을 찾지 못했습니다. 「AI 설정」에서 모델을 다시 골라 주세요.".into(),
            Fail::TooBig => "한 번에 보낸 내용이 너무 큽니다. 페이지를 나눠서 시켜 주세요.".into(),
            Fail::Busy { .. } => "지금 AI 쪽이 붐빕니다. 잠시 뒤에 다시 눌러 주세요.".into(),
            Fail::Server(_) => "AI 쪽 서버에 문제가 있습니다. 잠시 뒤에 다시 눌러 주세요.".into(),
            Fail::Net(_) => "인터넷 연결이 끊겼습니다. 연결을 확인하고 다시 눌러 주세요.".into(),
            Fail::Broken(_) => "답이 중간에 끊겼습니다. 다시 눌러 주세요.".into(),
            Fail::Bad(_) => "AI가 요청을 받아 주지 않았습니다. 「자세히」의 글을 개발 담당에게 보내 주세요.".into(),
            Fail::Stopped => "멈췄습니다.".into(),
        }
    }
}
