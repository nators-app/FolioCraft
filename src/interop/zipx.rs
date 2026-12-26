//! 작은 zip — pptx · idml 이 모두 zip이라 쓰기와 읽기만 (miniz_oxide 로 누름 · 폄)
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use std::collections::BTreeMap;
use std::io::Write;

fn crc(b: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| { let mut t = [0u32; 256]; for (i, x) in t.iter_mut().enumerate() { let mut c = i as u32; for _ in 0..8 { c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } *x = c; } t });
    !b.iter().fold(!0u32, |c, x| t[((c ^ *x as u32) & 255) as usize] ^ (c >> 8))
}
/// 넣은 차례대로 바로 씀 (다 모아 두지 않음 → 그림이 많아도 메모리가 늘지 않음). raw = 누르지 않음 (이미 눌린 그림 · mimetype)
/// 쓰다가 안 된 것은 담아 두었다가 done에서 알림
pub struct ZipW<'a> { w: &'a mut dyn Write, at: u64, dir: Vec<u8>, n: u16, bad: Option<std::io::Error> }
impl<'a> ZipW<'a> {
    pub fn new(w: &'a mut dyn Write) -> Self { ZipW { w, at: 0, dir: vec![], n: 0, bad: None } }
    fn put(&mut self, b: &[u8]) { if self.bad.is_some() { return; } match self.w.write_all(b) { Ok(()) => self.at += b.len() as u64, Err(e) => self.bad = Some(e) } }
    /// 여기까지 쓰지 못했으면 까닭
    pub fn ok(&mut self) -> std::io::Result<()> { self.bad.take().map_or(Ok(()), Err) }
    pub fn add(&mut self, name: &str, data: &[u8], raw: bool) {
        if self.bad.is_some() { return; }
        let body = if raw { std::borrow::Cow::Borrowed(data) } else { compress_to_vec(data, 6).into() };
        // 이 형식은 4GB까지. 넘으면 열리지 않는 파일을 만들지 않고 멈춤
        if self.at + (body.len() + self.dir.len()) as u64 + (1 << 20) > u32::MAX as u64 || data.len() as u64 > u32::MAX as u64 || self.n == u16::MAX { self.bad = Some(std::io::Error::other("파일이 4GB를 넘어 이 형식으로 만들 수 없습니다. 페이지를 나누어 내보내 주세요")); return; }
        let at = self.at as u32;
        let mut h = vec![];
        h.extend_from_slice(&20u16.to_le_bytes());
        h.extend_from_slice(&(if name.is_ascii() { 0u16 } else { 0x800 }).to_le_bytes());
        h.extend_from_slice(&(if raw { 0u16 } else { 8 }).to_le_bytes());
        h.extend_from_slice(&[0, 0, 0x21, 0x58]); // 시각은 늘 같게 (같은 문서 = 같은 파일)
        for v in [crc(data), body.len() as u32, data.len() as u32] { h.extend_from_slice(&v.to_le_bytes()); }
        h.extend_from_slice(&(name.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        for b in [&b"PK\x03\x04"[..], &h, name.as_bytes(), &body] { self.put(b); }
        self.dir.extend_from_slice(b"PK\x01\x02"); self.dir.extend_from_slice(&20u16.to_le_bytes()); self.dir.extend_from_slice(&h);
        self.dir.extend_from_slice(&[0u8; 10]); self.dir.extend_from_slice(&at.to_le_bytes()); self.dir.extend_from_slice(name.as_bytes());
        self.n += 1;
    }
    pub fn done(mut self) -> std::io::Result<()> {
        let (at, len) = (self.at as u32, self.dir.len() as u32); let d = std::mem::take(&mut self.dir); self.put(&d);
        let mut e = b"PK\x05\x06\0\0\0\0".to_vec(); for _ in 0..2 { e.extend_from_slice(&self.n.to_le_bytes()); }
        e.extend_from_slice(&len.to_le_bytes()); e.extend_from_slice(&at.to_le_bytes()); e.extend_from_slice(&[0, 0]); self.put(&e);
        self.ok()?; self.w.flush()
    }
}

const ONE: usize = 400 << 20; // 파일 하나를 폈을 때의 한계 (폭탄 zip 막기)
const ALL: usize = 1500 << 20;
/// zip을 폄: 이름 → 내용. 이름은 「/」로, 폴더와 이상한 이름(..)은 뺌
pub fn read(z: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> { read_max(z, ALL) }
/// 모두 폈을 때의 한계를 정해서 폄. 펼 때도 적힌 크기를 넘지 못함
pub fn read_max(z: &[u8], all: usize) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let bad = || "압축을 풀지 못했습니다. 파일이 깨졌거나 다른 형식입니다".to_string();
    let u2 = |i: usize| z.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(bad);
    let u4 = |i: usize| z.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad);
    let from = z.len().saturating_sub(66_000);
    let end = (from..z.len().saturating_sub(21)).rev().find(|i| &z[*i..*i + 4] == b"PK\x05\x06").ok_or_else(bad)?;
    let (n, mut p) = (u2(end + 10)?, u4(end + 16)?);
    let (mut o, mut total) = (BTreeMap::new(), 0usize);
    for _ in 0..n {
        if z.get(p..p + 4) != Some(b"PK\x01\x02") { return Err(bad()); }
        let (flag, how, len, size, nl, xl, cl, at) = (u2(p + 8)?, u2(p + 10)?, u4(p + 20)?, u4(p + 24)?, u2(p + 28)?, u2(p + 30)?, u2(p + 32)?, u4(p + 42)?);
        let name = String::from_utf8_lossy(z.get(p + 46..p + 46 + nl).ok_or_else(bad)?).replace('\\', "/");
        p += 46 + nl + xl + cl;
        if name.ends_with('/') || name.split('/').any(|x| x == "..") { continue; }
        if flag & 1 == 1 { return Err("암호가 걸린 파일이라 열 수 없습니다".into()); }
        let s = at.checked_add(30).and_then(|v| Some(v + u2(at + 26).ok()? + u2(at + 28).ok()?)).ok_or_else(bad)?;
        let body = s.checked_add(len).and_then(|e| z.get(s..e)).ok_or_else(bad)?;
        total = total.saturating_add(size.max(body.len()));
        if size > ONE || total > all { return Err("파일 안의 내용이 너무 커서 열 수 없습니다".into()); }
        let v = match how { 0 => body.to_vec(), 8 => decompress_to_vec_with_limit(body, size.max(1)).map_err(|_| bad())?, _ => return Err("모르는 방식으로 압축된 파일입니다".into()) };
        o.insert(name.trim_start_matches('/').to_string(), v);
    }
    Ok(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_bad_files() {
        let mut z = vec![]; let mut w = ZipW::new(&mut z); w.add("mimetype", b"x/y", true); w.add("가/나.xml", "글자 글자 글자".as_bytes(), false);
        w.done().unwrap(); let r = read(&z).unwrap();
        assert_eq!(r["mimetype"], b"x/y"); assert_eq!(r["가/나.xml"], "글자 글자 글자".as_bytes());
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert!(read(b"hello").is_err() && read(&z[..z.len() - 30]).is_err());
        for i in 0..z.len() { let mut b = z.clone(); b[i] ^= 0xff; let _ = read(&b); } // 어디가 깨져도 멈추지 않음
    }
    /// 디스크가 가득 차면 다 만든 척하지 않고 까닭을 돌려줌
    #[test]
    fn full_disk_is_told() {
        struct Full(usize); impl Write for Full { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { if self.0 < b.len() { return Err(std::io::ErrorKind::StorageFull.into()); } self.0 -= b.len(); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
        let mut f = Full(50); let mut w = ZipW::new(&mut f); w.add("a", &[0; 100], true); w.add("b", b"1", true); assert!(w.done().unwrap_err().kind() == std::io::ErrorKind::StorageFull);
    }
}
