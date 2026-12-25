//! 작은 zip — pptx · idml 이 모두 zip이라 쓰기와 읽기만 (miniz_oxide 로 누름 · 폄)
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use std::collections::BTreeMap;

fn crc(b: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| { let mut t = [0u32; 256]; for (i, x) in t.iter_mut().enumerate() { let mut c = i as u32; for _ in 0..8 { c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } *x = c; } t });
    !b.iter().fold(!0u32, |c, x| t[((c ^ *x as u32) & 255) as usize] ^ (c >> 8))
}
/// 넣은 차례대로 담음. raw = 누르지 않음 (이미 눌린 그림 · mimetype)
#[derive(Default)]
pub struct ZipW { out: Vec<u8>, dir: Vec<u8>, n: u16 }
impl ZipW {
    pub fn add(&mut self, name: &str, data: &[u8], raw: bool) {
        let body = if raw { data.to_vec() } else { compress_to_vec(data, 6) };
        let at = self.out.len() as u32;
        let mut h = vec![];
        h.extend_from_slice(&20u16.to_le_bytes());
        h.extend_from_slice(&(if name.is_ascii() { 0u16 } else { 0x800 }).to_le_bytes());
        h.extend_from_slice(&(if raw { 0u16 } else { 8 }).to_le_bytes());
        h.extend_from_slice(&[0, 0, 0x21, 0x58]); // 시각은 늘 같게 (같은 문서 = 같은 파일)
        for v in [crc(data), body.len() as u32, data.len() as u32] { h.extend_from_slice(&v.to_le_bytes()); }
        h.extend_from_slice(&(name.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        self.out.extend_from_slice(b"PK\x03\x04"); self.out.extend_from_slice(&h); self.out.extend_from_slice(name.as_bytes()); self.out.extend_from_slice(&body);
        self.dir.extend_from_slice(b"PK\x01\x02"); self.dir.extend_from_slice(&20u16.to_le_bytes()); self.dir.extend_from_slice(&h);
        self.dir.extend_from_slice(&[0u8; 10]); self.dir.extend_from_slice(&at.to_le_bytes()); self.dir.extend_from_slice(name.as_bytes());
        self.n += 1;
    }
    pub fn done(mut self) -> Vec<u8> {
        let (at, len) = (self.out.len() as u32, self.dir.len() as u32);
        self.out.append(&mut self.dir);
        self.out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        self.out.extend_from_slice(&self.n.to_le_bytes()); self.out.extend_from_slice(&self.n.to_le_bytes());
        self.out.extend_from_slice(&len.to_le_bytes()); self.out.extend_from_slice(&at.to_le_bytes()); self.out.extend_from_slice(&[0, 0]);
        self.out
    }
}

const ONE: usize = 400 << 20; // 파일 하나를 폈을 때의 한계 (폭탄 zip 막기)
const ALL: usize = 1500 << 20;
/// zip을 폄: 이름 → 내용. 이름은 「/」로, 폴더와 이상한 이름(..)은 뺌
pub fn read(z: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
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
        total += size;
        if size > ONE || total > ALL { return Err("파일 안의 내용이 너무 커서 열 수 없습니다".into()); }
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
        let mut w = ZipW::default(); w.add("mimetype", b"x/y", true); w.add("가/나.xml", "글자 글자 글자".as_bytes(), false);
        let z = w.done(); let r = read(&z).unwrap();
        assert_eq!(r["mimetype"], b"x/y"); assert_eq!(r["가/나.xml"], "글자 글자 글자".as_bytes());
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert!(read(b"hello").is_err() && read(&z[..z.len() - 30]).is_err());
        for i in 0..z.len() { let mut b = z.clone(); b[i] ^= 0xff; let _ = read(&b); } // 어디가 깨져도 멈추지 않음
    }
}
