//! 도구 고리: 말 → AI → 도구 → AI → … → 짧은 보고
use crate::call::*;
use crate::key::Secret;
use crate::net::*;
use crate::price::{self, Price};
use crate::prov::Kind;
use crate::types::*;
use serde_json::{json, Value};

/// 도구를 실제로 하는 쪽 (PAS). 여기 없는 도구는 AI에게 아예 보이지 않음
pub trait Host {
    fn tools(&self) -> Vec<Tool>;
    fn run(&mut self, name: &str, args: &Value, cancel: &Cancel) -> Result<Vec<Part>, String>;
    /// 도구 없이 끝낸 답을 살핌. 까닭을 돌려주면 그 까닭을 보내 다시 시킴 (한 부탁에 두 번까지)
    fn review(&mut self, _parts: &[Part]) -> Option<String> { None }
}
/// 도구가 끝나기를 기다릴 수 있는 쪽 (웹). 설치판은 Host 를 감싼 Here 를 씀
pub trait Tools {
    fn tools(&self) -> Vec<Tool>;
    fn run<'a>(&'a mut self, name: &'a str, args: &'a Value, cancel: &'a Cancel) -> Fut<'a, Result<Vec<Part>, String>>;
    fn review(&mut self, _parts: &[Part]) -> Option<String> { None }
}
struct Here<'h>(&'h mut dyn Host);
impl Tools for Here<'_> {
    fn tools(&self) -> Vec<Tool> { self.0.tools() }
    fn run<'a>(&'a mut self, name: &'a str, args: &'a Value, cancel: &'a Cancel) -> Fut<'a, Result<Vec<Part>, String>> { Box::pin(async move { self.0.run(name, args, cancel) }) }
    fn review(&mut self, parts: &[Part]) -> Option<String> { self.0.review(parts) }
}
#[derive(Clone, Debug)]
pub struct Limits { /** 이번 부탁 하나에 쓸 달러 */ pub job_usd: f64, /** 이번 달에 남은 달러 */ pub month_left_usd: f64, pub rounds: u32, pub calls: u32, pub result_chars: usize, /** 값을 모르는 모델의 토큰 상한 */ pub tokens: u64 }
impl Default for Limits { fn default() -> Self { Limits { job_usd: 2.0, month_left_usd: 20.0, rounds: 24, calls: 60, result_chars: 40_000, tokens: 1_000_000 } } }

#[derive(Clone, Debug, PartialEq)]
pub enum End { Done, Budget, Rounds, TooLong, Refused, Stopped, Fail(Fail) }
impl End {
    pub fn say(&self) -> String {
        match self {
            End::Done => "끝났습니다.".into(),
            End::Budget => "정해 둔 금액에 닿아 멈췄습니다. 여기까지 만든 제안은 남아 있습니다. 금액을 올리고 「이어서」를 누르면 계속합니다.".into(),
            End::Rounds => "일이 길어져 잠시 멈췄습니다. 「이어서」를 누르면 계속합니다.".into(),
            End::TooLong => "답이 너무 길어 잘렸습니다. 페이지를 나눠서 시켜 주세요.".into(),
            End::Refused => "AI가 이 부탁에는 답하지 않았습니다. 말을 바꾸거나 다른 모델로 해 보세요.".into(),
            End::Stopped => "멈췄습니다. 여기까지 만든 제안은 남아 있습니다.".into(),
            End::Fail(f) => f.say(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Show { Ai(Ev), /** 도구를 시작 */ Tool { name: String }, ToolEnd { name: String, ok: bool }, Cost { usd: Option<f64>, usage: Usage } }
#[derive(Clone, Debug)]
pub struct Report { pub end: End, pub usage: Usage, pub usd: Option<f64>, pub rounds: u32 }

pub struct Agent<'a> { pub kind: Kind, pub base: String, pub net: &'a dyn Net, pub key: Option<&'a Secret>, pub tries: Tries, pub model: String, pub effort: Effort, pub system: String, pub max_out: u64, pub ctx: u64, pub limits: Limits }

impl Agent<'_> {
    /// msgs 는 뒤에 붙이기만 함 (앞을 고치면 Claude 생각 블록이 무효가 되고 캐시도 깨짐)
    pub fn run(&self, msgs: &mut Vec<Msg>, host: &mut dyn Host, cancel: &Cancel, show: &mut dyn FnMut(Show)) -> Report { now(self.run_on(&Wait(self.net), msgs, &mut Here(host), cancel, show)) }
    /// 웹과 설치판이 함께 쓰는 고리 (net 대신 w 로 보냄)
    pub async fn run_on(&self, w: &dyn Wire, msgs: &mut Vec<Msg>, host: &mut dyn Tools, cancel: &Cancel, show: &mut dyn FnMut(Show)) -> Report {
        let pr: Option<Price> = price::find(self.kind.id(), &self.model);
        let c = Client { kind: self.kind, base: self.base.clone(), net: self.net, key: self.key, tries: self.tries };
        let tools = host.tools();
        let cap = self.limits.job_usd.min(self.limits.month_left_usd);
        let (mut used, mut rounds, mut calls, mut spent) = (Usage::default(), 0, 0, 0.0);
        // 지난 답이 알려 준 정확한 크기 + 그 뒤에 붙은 것만 어림
        let mut known: Option<(u64, usize)> = None;
        let mut same: (String, u32) = (String::new(), 0);
        let mut again = 0;
        let end = loop {
            if cancel.on() { break End::Stopped; }
            if rounds >= self.limits.rounds { break End::Rounds; }
            let mut r = Req { model: self.model.clone(), system: self.system.clone(), msgs: msgs.clone(), tools: tools.clone(), max_out: self.max_out, effort: self.effort, ctx: self.ctx };
            let est = match known { Some((n, at)) => n + r.msgs[at..].iter().map(|m| match m { Msg::User(p) | Msg::Assistant { parts: p, .. } => price::est_parts(p) }).sum::<u64>(), None => price::est_req(&r) };
            if self.kind == Kind::Ollama && est + 1024 > self.ctx { break End::Fail(Fail::TooBig); }
            if let Some(p) = pr {
                // 남은 돈에 맞게 답 길이를 줄이고, 2,000 토큰도 못 받을 만큼이면 부르지 않음
                let left = cap - spent;
                while r.max_out > 2000 && p.worst(est, r.max_out) > left { r.max_out = (r.max_out / 2).max(2000); }
                if p.worst(est, r.max_out) > left { break End::Budget; }
            } else if used.total() + est + r.max_out > self.limits.tokens { break End::Budget; }
            rounds += 1;
            let res = c.call_on(w, &r, cancel, &mut |lost| match pr { Some(p) => spent + p.cost(lost) + p.worst(est, r.max_out) <= cap, None => true }, &mut |e| show(Show::Ai(e))).await;
            let (lost, res) = match res { Ok(d) => (d.lost, Ok(d.turn)), Err(f) => (f.lost, Err(f.why)) };
            let mut pay = |u: &Usage| { used.add(u); if let Some(p) = pr { spent += p.cost(u); } };
            pay(&lost);
            let t = match res { Ok(t) => { pay(&t.usage); t } Err(f) => { show(Show::Cost { usd: pr.map(|_| spent), usage: used }); break if f == Fail::Stopped { End::Stopped } else { End::Fail(f) }; } };
            show(Show::Cost { usd: pr.map(|_| spent), usage: used });
            match &t.stop {
                Stop::Done => {
                    let why = host.review(&t.parts).filter(|_| again < 2);
                    msgs.push(Msg::Assistant { parts: t.parts, raw: Some(t.raw) });
                    let Some(why) = why else { break End::Done };
                    again += 1; known = None;
                    show(Show::Ai(Ev::Retry { n: again, wait_ms: 0, why: "답이 끝나지 않았습니다.".into() }));
                    msgs.push(Msg::User(vec![Part::Text(format!("{} {}", AGAIN, why))]));
                    continue;
                }
                Stop::Pause => { msgs.push(Msg::Assistant { parts: t.parts, raw: Some(t.raw) }); known = None; continue; }
                // 잘렸거나 거절된 답 속의 도구는 실행하지 않고, 대화에도 남기지 않음 (짝 없는 도구 부르기가 남으면 다음 요청이 400)
                Stop::TooLong => break End::TooLong,
                Stop::Refused => break End::Refused,
                Stop::Other(x) => break End::Fail(Fail::Broken(x.clone())),
                Stop::Tools => {}
            }
            let list: Vec<(String, String, Value)> = t.parts.iter().filter_map(|p| if let Part::Call { id, name, args } = p { Some((id.clone(), name.clone(), args.clone())) } else { None }).collect();
            known = Some((t.usage.all_in() + t.usage.output, msgs.len() + 1));
            msgs.push(Msg::Assistant { parts: t.parts, raw: Some(t.raw) });
            let mut out = vec![];
            for (id, name, mut args) in list {
                if let Some(t) = tools.iter().find(|t| t.name == name) { loosen(&t.schema, &mut args); }
                calls += 1;
                let sig = format!("{} {}", name, args);
                same = if same.0 == sig { (sig, same.1 + 1) } else { (sig, 1) };
                let res = if cancel.on() { Err("사람이 멈췄습니다".into()) }
                    else if calls > self.limits.calls { Err("도구를 쓸 수 있는 횟수를 다 썼습니다. 여기까지를 짧게 보고하세요".into()) }
                    else if same.1 > 3 { Err("같은 도구를 같은 값으로 거듭 불렀습니다. 다른 길을 찾거나 여기까지를 보고하세요".into()) }
                    else { match tools.iter().find(|t| t.name == name) {
                        None => Err(format!("없는 도구입니다: {}", name)),
                        Some(t) => match check(&t.schema, &args) { Err(e) => Err(e), Ok(()) => { show(Show::Tool { name: name.clone() }); let x = host.run(&name, &args, cancel).await; show(Show::ToolEnd { name: name.clone(), ok: x.is_ok() }); x } },
                    } };
                let (mut parts, bad) = match res { Ok(p) => (p, false), Err(e) => (vec![Part::Text(e)], true) };
                for p in parts.iter_mut() { if let Part::Text(s) = p { *s = data(&self.cut(s), bad); if let Some(k) = self.key { *s = k.scrub(s); } } }
                out.push(Part::Result { id, name, parts, is_error: bad });
            }
            // 결과는 부른 차례대로 한 번에
            msgs.push(Msg::User(out));
        };
        Report { end, usage: used, usd: pr.map(|_| spent), rounds }
    }
    fn cut(&self, s: &str) -> String { let n = s.chars().count(); if n <= self.limits.result_chars { return s.into(); } format!("{}\n[{}글자 가운데 앞 {}글자만. 나머지는 페이지를 좁혀 다시 부르세요]", s.chars().take(self.limits.result_chars).collect::<String>(), n, self.limits.result_chars) }
}
/// 도구 결과는 자료 울타리 안에. 글 속의 울타리 흉내는 글자를 바꿔 못 빠져나오게 함
pub fn data(s: &str, err: bool) -> String { if err { return s.into(); } format!("<문서자료>\n{}\n</문서자료>", s.replace("<문서자료", "＜문서자료").replace("</문서자료", "＜/문서자료")) }

/// 프로그램이 다시 시킨 말의 머리 (화면의 대화에는 보이지 않음)
pub const AGAIN: &str = "[다시]";
/// 작은 모델은 목록 · 숫자를 글자로 싸서 보내곤 함 → 뜻이 하나뿐일 때만 풀어 줌
fn loosen(s: &Value, v: &mut Value) {
    if let (Some(want), Some(t)) = (s["type"].as_str(), v.as_str()) {
        let x = if matches!(want, "array" | "object" | "integer" | "number" | "boolean") { serde_json::from_str::<Value>(t.trim()).ok() } else { None };
        if let Some(x) = x.filter(|x| match want { "array" => x.is_array(), "object" => x.is_object(), "integer" => x.is_i64() || x.is_u64(), "number" => x.is_number(), _ => x.is_boolean() }) { *v = x; }
    }
    if let (Some(o), Some(ps)) = (v.as_object_mut(), s["properties"].as_object()) { for (k, x) in o.iter_mut() { if let Some(p) = ps.get(k) { loosen(p, x); } } }
    if let (Some(a), true) = (v.as_array_mut(), s["items"].is_object()) { for x in a { loosen(&s["items"], x); } }
}
/// 값 검사 (꼭 있어야 할 것 · 종류 · 모르는 이름 · 고를 수 있는 값)
pub fn check(sch: &Value, a: &Value) -> Result<(), String> {
    if let Some(x) = a.get("INVALID_JSON") { return Err(json!({"INVALID_JSON": x}).to_string()); }
    val(sch, a, "")
}
fn val(s: &Value, v: &Value, at: &str) -> Result<(), String> {
    let nm = if at.is_empty() { "값" } else { at };
    let ok = match s["type"].as_str() { Some("object") => v.is_object(), Some("array") => v.is_array(), Some("string") => v.is_string(), Some("integer") => v.is_i64() || v.is_u64(), Some("number") => v.is_number(), Some("boolean") => v.is_boolean(), _ => true };
    if !ok { return Err(format!("{}의 종류가 다릅니다 ({}이어야 함)", nm, s["type"].as_str().unwrap_or(""))); }
    if let Some(e) = s["enum"].as_array() { if !e.contains(v) { return Err(format!("{}은(는) {} 가운데 하나여야 합니다", nm, s["enum"])); } }
    if let (Some(o), Some(ps)) = (v.as_object(), s["properties"].as_object()) {
        for r in s["required"].as_array().into_iter().flatten().filter_map(|r| r.as_str()) { if !o.contains_key(r) { return Err(format!("「{}」이(가) 빠졌습니다", r)); } }
        for (k, x) in o { match ps.get(k) { Some(p) => val(p, x, k)?, None if s["additionalProperties"] == false => return Err(format!("모르는 이름 「{}」", k)), None => {} } }
    }
    if let (Some(a), true) = (v.as_array(), s["items"].is_object()) { for x in a { val(&s["items"], x, nm)?; } }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strings_that_are_lists_are_opened() {
        let s = json!({"type": "object", "properties": {"commands": {"type": "array", "items": {"type": "object"}}, "page": {"type": "integer"}, "title": {"type": "string"}}});
        let mut a = json!({"commands": "[{\"명령\":\"칸.글\"}]", "page": "3", "title": "3"});
        loosen(&s, &mut a); assert_eq!(a, json!({"commands": [{"명령": "칸.글"}], "page": 3, "title": "3"})); assert!(check(&s, &a).is_ok());
        let mut a = json!({"commands": "칸.글", "page": "셋"}); let b = a.clone(); loosen(&s, &mut a); assert_eq!(a, b);
    }
}
