//! 값 표 (100만 토큰에 몇 달러). 2026-12-24에 공식 문서에서 읽은 값 — 값은 바뀌므로 배포 때 다시 확인할 것.
use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price { pub input: f64, pub cached: f64, pub write: f64, pub output: f64, /** 넣는 글이 이보다 길면 */ pub over: u64, /** 넣기 배수 */ pub x_in: f64, /** 내기 배수 */ pub x_out: f64 }
const fn p(input: f64, cached: f64, write: f64, output: f64) -> Price { Price { input, cached, write, output, over: u64::MAX, x_in: 1.0, x_out: 1.0 } }
const fn t(input: f64, cached: f64, write: f64, output: f64, over: u64, x_in: f64, x_out: f64) -> Price { Price { input, cached, write, output, over, x_in, x_out } }

/// (제공자, 모델, 값, 화면 이름)
pub const TABLE: &[(&str, &str, Price, &str)] = &[
    ("claude", "claude-opus-5-6", p(4.0, 0.20, 5.0, 20.0), "Claude Opus 5.6"),
    ("claude", "claude-sonnet-5-6", p(2.0, 0.10, 2.5, 10.0), "Claude Sonnet 5.6"),
    ("claude", "claude-haiku-5-5", t(0.10, 0.01, 0.125, 0.50, 100_000, 5.0, 5.0), "Claude Haiku 5.5"),
    ("openai", "gpt-6.3-astra", t(8.0, 0.40, 10.0, 40.0, 272_000, 2.0, 1.5), "GPT-6.3 Astra"),
    ("openai", "gpt-6.2-sol", t(2.0, 0.10, 2.5, 10.0, 272_000, 2.0, 1.5), "GPT-6.2 Sol"),
    ("openai", "gpt-6.1-terra", t(1.0, 0.05, 1.25, 5.0, 272_000, 2.0, 1.5), "GPT-6.1 Terra"),
    ("openai", "gpt-6-luna", t(0.10, 0.01, 0.125, 0.50, 272_000, 2.0, 1.5), "GPT-6 Luna"),
    ("grok", "grok-4.7", t(2.0, 0.50, 2.0, 6.0, 200_000, 2.0, 2.0), "Grok 4.7"),
    ("gemini", "gemini-4-carbon", p(4.0, 0.20, 4.0, 20.0), "Gemini 4 Carbon"),
    ("gemini", "gemini-4-neon", p(3.0, 0.15, 3.0, 15.0), "Gemini 4 Neon"),
    ("gemini", "gemini-4-hydrogen", p(1.5, 0.075, 1.5, 7.5), "Gemini 4 Hydrogen"),
];
pub fn find(prov: &str, model: &str) -> Option<Price> {
    if ["ollama", "lmstudio"].contains(&prov) { return Some(p(0.0, 0.0, 0.0, 0.0)); }
    TABLE.iter().find(|x| x.0 == prov && x.1 == model).map(|x| x.2)
}
impl Price {
    pub fn cost(&self, u: &Usage) -> f64 {
        let (i, o) = if u.all_in() > self.over { (self.x_in, self.x_out) } else { (1.0, 1.0) };
        ((u.input as f64 * self.input + u.cached as f64 * self.cached + u.cache_write as f64 * self.write) * i + u.output as f64 * self.output * o) / 1e6
    }
    /// 다음 한 번이 아무리 비싸도 이만큼 (캐시가 하나도 안 맞고 답이 끝까지 길 때)
    pub fn worst(&self, est_in: u64, max_out: u64) -> f64 {
        let u = Usage { cache_write: est_in, output: max_out, ..Default::default() };
        let v = Usage { input: est_in, output: max_out, ..Default::default() };
        self.cost(&u).max(self.cost(&v))
    }
}

/// 넣는 글의 토큰 어림. 한글은 한 글자에 1.5, 나머지는 세 글자에 1, 그림은 제공자가 받는 가장 큰 값으로 넉넉히 셈
/// (정확한 수는 답의 usage 로 알게 되고, 그 뒤로는 그 값에 새로 붙은 것만 더함)
pub fn est_text(s: &str) -> u64 { let (mut h, mut e) = (0u64, 0u64); for c in s.chars() { if (c as u32) > 0x2E80 { h += 1 } else { e += 1 } } h * 3 / 2 + e / 3 + 1 }
pub const IMG_TOK: u64 = 4784;
pub fn est_parts(v: &[Part]) -> u64 {
    v.iter().map(|p| match p {
        Part::Text(s) => est_text(s), Part::Image { .. } => IMG_TOK,
        Part::Call { name, args, .. } => est_text(name) + est_text(&args.to_string()) + 20,
        Part::Result { parts, .. } => est_parts(parts) + 20,
    }).sum()
}
pub fn est_req(r: &Req) -> u64 {
    est_text(&r.system) + r.tools.iter().map(|t| est_text(&t.desc) + est_text(&t.schema.to_string()) + 30).sum::<u64>()
        + r.msgs.iter().map(|m| match m { Msg::User(p) => est_parts(p), Msg::Assistant { parts, raw } => est_parts(parts).max(raw.as_ref().map(|r| est_text(&r.v.to_string())).unwrap_or(0)) }).sum::<u64>()
}
