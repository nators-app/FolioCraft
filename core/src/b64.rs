//! base64 풀기 · 만들기 (바깥 의존 없이)
const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn decode(s: &str) -> Result<Vec<u8>, String> {
    let s = s.split_once(',').map(|x| x.1).unwrap_or(s); // data:...;base64, 앞부분은 버림
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut n) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err("그림 데이터가 깨졌습니다(base64 아님)".into()),
        } as u32;
        buf = (buf << 6) | v;
        n += 6;
        if n >= 8 { n -= 8; out.push((buf >> n) as u8); buf &= (1 << n) - 1; }
    }
    Ok(out)
}
pub fn encode(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for ch in b.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}
/// data URL의 그림 종류 → 확장자
pub fn ext_of_data_url(s: &str) -> Option<&'static str> {
    let head = s.split(',').next()?;
    Some(if head.contains("image/png") { "png" } else if head.contains("image/jpeg") || head.contains("image/jpg") { "jpg" } else if head.contains("image/webp") { "webp" } else if head.contains("image/gif") { "gif" } else { return None })
}

#[cfg(test)]
mod t {
    #[test]
    fn round() {
        for s in ["", "a", "ab", "abc", "한글 그림"] {
            assert_eq!(super::decode(&super::encode(s.as_bytes())).unwrap(), s.as_bytes());
        }
        assert_eq!(super::decode("data:image/png;base64,aGk=").unwrap(), b"hi");
    }
}
