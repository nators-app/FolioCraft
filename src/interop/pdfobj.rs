//! PDF 파일의 뼈대 — 번호 붙은 물건들과 차례표(xref). ISO 32000-1만 보고 짬
use std::io::{Read, Seek, SeekFrom, Write};
/// 물건은 만드는 대로 바로 파일로 나감(메모리에 쌓지 않음). at = 물건마다의 자리(0 = 아직 안 씀)
pub struct Pdf<'w> { o: &'w mut dyn Write, n: u64, at: Vec<u64>, bad: Option<std::io::Error> }
/// 짧은 숫자 (소수 넷째 자리까지)
pub fn num(v: f64) -> String { fix(v, 4) }
pub fn fix(v: f64, d: usize) -> String { if !v.is_finite() { return "0".into(); } let s = format!("{:.*}", d, v); let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s }; if s == "-0" || s.is_empty() { "0".into() } else { s.into() } }
/// 사람이 읽을 글 (UTF-16)
pub fn text(s: &str) -> String { format!("<FEFF{}>", s.encode_utf16().map(|u| format!("{:04X}", u)).collect::<String>()) }
/// 주소 (ASCII만 남기고 나머지는 %표기)
pub fn uri(s: &str) -> String { let mut o = String::from("("); for b in s.bytes() { match b { b'(' | b')' | b'\\' => { o.push('\\'); o.push(b as char); } 33..=126 => o.push(b as char), _ => o += &format!("%{:02X}", b) } } o + ")" }
impl<'w> Pdf<'w> {
    pub fn to(o: &'w mut dyn Write) -> Self { let mut p = Pdf { o, n: 0, at: vec![], bad: None }; p.out(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n"); p }
    fn out(&mut self, b: &[u8]) { if self.bad.is_none() { if let Err(e) = self.o.write_all(b) { self.bad = Some(e); } } self.n += b.len() as u64; }
    fn obj(&mut self, id: usize, l: &[&[u8]]) { self.at[id - 1] = self.n; self.out(format!("{} 0 obj\n", id).as_bytes()); for b in l { self.out(b); } self.out(b"\nendobj\n"); }
    /// 이제까지 쓰다가 난 잘못 (디스크가 가득 참 등)
    pub fn fine(&mut self) -> std::io::Result<()> { self.bad.take().map_or(Ok(()), Err) }
    pub fn hold(&mut self) -> usize { self.at.push(0); self.at.len() }
    pub fn set(&mut self, id: usize, s: String) { self.obj(id, &[s.as_bytes()]); }
    pub fn add(&mut self, s: String) -> usize { let i = self.hold(); self.set(i, s); i }
    /// 자료 덩어리. zip = 눌러 담기 (이미 눌린 JPEG는 그대로)
    pub fn stream(&mut self, dict: &str, data: &[u8], zip: bool) -> usize { let id = self.hold(); self.put(id, dict, data, zip); id }
    pub fn put(&mut self, id: usize, dict: &str, data: &[u8], zip: bool) {
        let z; let (d, f) = if zip { z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6); (&z[..], "/Filter/FlateDecode") } else { (data, "") };
        self.obj(id, &[format!("<<{}{}/Length {}>>stream\n", dict, f, d.len()).as_bytes(), d, b"\nendstream"]);
    }
    pub fn done(mut self, root: usize, info: usize) -> std::io::Result<()> {
        for i in 1..=self.at.len() { if self.at[i - 1] == 0 { self.obj(i, &[b"null"]); } }
        let at = std::mem::take(&mut self.at); let x = self.n; let mut o = format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).into_bytes(); for a in &at { o.extend(format!("{:010} 00000 n \n", a).bytes()); }
        let h = |s: u64| at.iter().fold(s, |h, v| (h ^ *v).wrapping_mul(0x100000001b3)); let id = format!("{:016X}{:016X}", h(0xcbf29ce484222325), h(x));
        o.extend(format!("trailer\n<</Size {}/Root {root} 0 R/Info {info} 0 R/ID[<{id}><{id}>]>>\nstartxref\n{x}\n%%EOF\n", at.len() + 1).bytes()); self.out(&o); self.fine()?; self.o.flush()
    }
}
/// 다 쓴 파일을 통째로 올리지 않고 다시 봄: 차례표가 가리키는 자리마다 그 물건이 온전히 있는지 → 페이지마다 (너비, 높이) mm
pub fn reopen<F: Read + Seek>(f: &mut F) -> Result<Vec<(f64, f64)>, String> {
    let bad = |w: &str| format!("만든 PDF가 온전하지 않습니다 ({})", w); let io = |e: std::io::Error| bad(&e.to_string());
    let read = |f: &mut F, a: u64, n: u64| -> std::io::Result<Vec<u8>> { f.seek(SeekFrom::Start(a))?; let mut b = vec![0; n as usize]; f.read_exact(&mut b)?; Ok(b) };
    let len = f.seek(SeekFrom::End(0)).map_err(io)?; let t = read(f, len.saturating_sub(64), len.min(64)).map_err(io)?; let t = String::from_utf8_lossy(&t).to_string();
    let x: u64 = t.strip_suffix("\n%%EOF\n").and_then(|t| t.rsplit_once("startxref\n")).and_then(|x| x.1.parse().ok()).filter(|x| *x < len).ok_or(bad("끝"))?;
    let t = String::from_utf8(read(f, x, len - x).map_err(io)?).map_err(|_| bad("차례표"))?; let mut l = t.lines(); if l.next() != Some("xref") { return Err(bad("차례표")); }
    let n: usize = l.next().and_then(|v| v.strip_prefix("0 ")).and_then(|v| v.parse().ok()).ok_or(bad("차례표"))?;
    let at: Vec<u64> = l.by_ref().take(n).skip(1).map_while(|v| v.get(..10)?.parse().ok()).collect(); if at.len() + 1 != n { return Err(bad("차례표")); }
    let mut ends = at.clone(); ends.push(x); ends.sort_unstable(); let mut ok = 15; // 머리 다음부터 빈틈없이 이어지는지
    for w in ends.windows(2) { if w[0] != ok { return Err(bad("자리")); } ok = w[1]; let t = read(f, w[1] - 8, 8).map_err(io)?; if t != b"\nendobj\n" { return Err(bad("자리")); } }
    for (i, a) in at.iter().enumerate() { let h = format!("{} 0 obj\n", i + 1); if read(f, *a, h.len() as u64).map_err(io)? != h.as_bytes() { return Err(bad(&format!("{}번", i + 1))); } }
    let mut obj = |i: usize| -> Result<String, String> { let a = *i.checked_sub(1).and_then(|i| at.get(i)).ok_or(bad("번호"))?; let e = ends[ends.partition_point(|v| *v <= a)]; Ok(String::from_utf8_lossy(&read(f, a, e - a).map_err(io)?).to_string()) };
    let no = |t: &str, k: &str| t.split_once(k).and_then(|x| x.1.trim_start().split(' ').next()?.parse::<usize>().ok()).ok_or(bad(k));
    let root = no(&t, "/Root ")?; let pages = no(&obj(root)?, "/Pages ")?; let kids = obj(pages)?; let kids = kids.split_once("/Kids[").and_then(|x| x.1.split(']').next()).ok_or(bad("페이지"))?.to_string();
    kids.split(" R").filter_map(|k| k.split_whitespace().next()?.parse::<usize>().ok()).map(|k| { let p = obj(k)?; let v: Vec<f64> = p.split_once("/MediaBox[").and_then(|x| x.1.split(']').next()).map(|x| x.split(' ').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default(); if !p.contains("/Type/Page/") || v.len() != 4 { return Err(bad("페이지")); } let mm = 25.4 / 72.0; Ok(((v[2] - v[0]) * mm, (v[3] - v[1]) * mm)) }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn seen_again_without_loading_it() {
        let mut b = vec![]; let mut p = Pdf::to(&mut b); let (root, tree, one, never) = (p.hold(), p.hold(), p.hold(), p.hold()); let c = p.stream("", b"q Q", true);
        p.set(one, format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 720 360]/Contents {c} 0 R>>")); p.set(tree, format!("<</Type/Pages/Count 1/Kids[{one} 0 R]>>")); p.set(root, format!("<</Type/Catalog/Pages {tree} 0 R>>")); p.done(root, never).unwrap();
        let z = reopen(&mut std::io::Cursor::new(&b)).unwrap(); assert!(z.len() == 1 && (z[0].0 - 254.0).abs() < 1e-6 && (z[0].1 - 127.0).abs() < 1e-6); assert_eq!(crate::pdfr::sizes(b.clone()).unwrap().len(), 1);
        // 잘리거나 가운데가 빠지거나 바뀐 파일은 알아챔
        assert!(reopen(&mut std::io::Cursor::new(&b[..b.len() - 9])).is_err()); let mut q = b.clone(); q.remove(40); assert!(reopen(&mut std::io::Cursor::new(&q)).is_err());
        let i = b.windows(8).position(|w| w == b"\nendobj\n").unwrap(); let mut q = b.clone(); q[i + 3] = b' '; assert!(reopen(&mut std::io::Cursor::new(&q)).is_err());
    }
}
