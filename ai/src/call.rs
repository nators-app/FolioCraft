//! 한 번 부르기: 보내고 · 읽고 · 안 되면 다시 해 봄
use crate::key::Secret;
use crate::net::*;
use crate::prov::*;
use crate::types::*;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Tries { pub max: u32, pub first_ms: u64, pub cap_ms: u64, pub idle: Duration }
impl Default for Tries { fn default() -> Self { Tries { max: 3, first_ms: 1000, cap_ms: 60_000, idle: Duration::from_secs(180) } } }

/// lost = 끊긴 시도에서 이미 쓴 것으로 알려진 양 (돈 셈에 넣음)
pub struct Done { pub turn: Turn, pub lost: Usage }
pub struct Failed { pub why: Fail, pub lost: Usage }

pub struct Client<'a> { pub kind: Kind, pub base: String, pub net: &'a dyn Net, pub key: Option<&'a Secret>, pub tries: Tries }
impl Client<'_> {
    /// again(지금까지 잃은 양) = 다시 해 봐도 되는가 — 상한을 다시 셈하는 자리
    pub fn call(&self, r: &Req, cancel: &Cancel, again: &mut dyn FnMut(&Usage) -> bool, ev: &mut dyn FnMut(Ev)) -> Result<Done, Failed> { now(self.call_on(&Wait(self.net), r, cancel, again, ev)) }
    /// 웹과 설치판이 함께 쓰는 몸통 (net 대신 w 로 보냄)
    pub async fn call_on(&self, w: &dyn Wire, r: &Req, cancel: &Cancel, again: &mut dyn FnMut(&Usage) -> bool, ev: &mut dyn FnMut(Ev)) -> Result<Done, Failed> {
        let mut lost = Usage::default();
        if self.kind.needs_key() && self.key.is_none() { return Err(Failed { why: Fail::Key, lost }); }
        let body = self.kind.body(r).to_string().into_bytes();
        let hs = self.kind.headers(&r.model, self.key.map(|k| k.get()).unwrap_or(""));
        let mut n = 0;
        loop {
            if cancel.on() { return Err(Failed { why: Fail::Stopped, lost }); }
            let mut rd = self.kind.reader(&r.model);
            let (mut seen, mut any) = (0u64, false);
            let res = w.post(&self.base, &self.kind.path(&r.model), &hs, &body, self.tries.idle, cancel, &mut |b| { any = true; rd.push(b, &mut |e| { if let Ev::Text(t) = &e { seen += crate::price::est_text(t); } ev(e) }) }).await;
            // 끊긴 답도 돈은 나감. 제공자가 양을 알려 주기 전에 끊겼으면 보낸 것과 받은 글로 어림
            let mut u = rd.usage();
            if any { if u.all_in() == 0 { u.input = crate::price::est_req(r); } u.output = u.output.max(seen); }
            let f = match res {
                Ok(x) if x.status == 200 => match rd.finish(ev) { Ok(t) => return Ok(Done { turn: t, lost }), Err(f) => f },
                Ok(x) => of_status(x.status, x.retry_after, &serde_json::from_slice::<Value>(&x.err).unwrap_or(Value::Null)),
                // 끝 표시를 이미 받았으면 그 뒤의 끊김은 상관없음
                Err(f) if f != Fail::Stopped && rd.ended() && rd.failed().is_none() => match rd.finish(ev) { Ok(t) => return Ok(Done { turn: t, lost }), Err(_) => f },
                Err(f) => f,
            };
            lost.add(&u);
            n += 1;
            let f = self.clean(f);
            if !f.retry() || n > self.tries.max || !again(&lost) { return Err(Failed { why: f, lost }); }
            // 두 배씩 + 시각으로 흩기. 제공자가 기다릴 초를 알려 주면 그만큼 (1분 넘게 기다리라면 그만두고 알림)
            let back = (self.tries.first_ms << (n - 1)).min(self.tries.cap_ms);
            let jit = w.jitter(back / 4 + 1);
            let wait = match f { Fail::Busy { wait_s: Some(s) } => { if s * 1000 > self.tries.cap_ms { return Err(Failed { why: f, lost }); } s * 1000 + jit } _ => back + jit };
            ev(Ev::Retry { n, wait_ms: wait, why: f.say() });
            if !w.sleep(wait, cancel).await { return Err(Failed { why: Fail::Stopped, lost }); }
        }
    }
    fn clean(&self, f: Fail) -> Fail {
        let c = |s: String| self.key.map(|k| k.scrub(&s)).unwrap_or(s);
        match f { Fail::Net(s) => Fail::Net(c(s)), Fail::Bad(s) => Fail::Bad(c(s)), Fail::Broken(s) => Fail::Broken(c(s)), f => f }
    }
}
