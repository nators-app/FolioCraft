//! 조각으로 오는 답 → 한 줄씩. 바이트로 모았다가 줄이 끝날 때만 글로 바꾸므로 한글이 조각 사이에서 잘려도 깨지지 않음.

#[derive(Default)]
pub struct Lines { buf: Vec<u8> }
impl Lines {
    pub fn push(&mut self, b: &[u8], mut f: impl FnMut(&str)) {
        self.buf.extend_from_slice(b);
        let mut s = 0;
        while let Some(i) = self.buf[s..].iter().position(|c| *c == b'\n') {
            let l = &self.buf[s..s + i];
            f(String::from_utf8_lossy(l.strip_suffix(b"\r").unwrap_or(l)).as_ref());
            s += i + 1;
        }
        self.buf.drain(..s);
    }
    /// 줄바꿈 없이 끝난 마지막 줄
    pub fn end(&mut self, mut f: impl FnMut(&str)) { if !self.buf.is_empty() { let b = std::mem::take(&mut self.buf); f(String::from_utf8_lossy(&b).trim_end()); } }
}

/// SSE: 「data:」 여러 줄은 줄바꿈으로 잇고 빈 줄에서 한 건
#[derive(Default)]
pub struct Sse { data: Option<String> }
impl Sse {
    pub fn line(&mut self, l: &str) -> Option<String> {
        if l.is_empty() { return self.data.take(); }
        if let Some(d) = l.strip_prefix("data:") {
            let d = d.strip_prefix(' ').unwrap_or(d);
            match &mut self.data { Some(x) => { x.push('\n'); x.push_str(d); } None => self.data = Some(d.into()) }
        }
        None
    }
    pub fn end(&mut self) -> Option<String> { self.data.take() }
}
