//! PDF 파일의 뼈대 — 번호 붙은 물건들과 차례표(xref). ISO 32000-1만 보고 짬
#[derive(Default)]
pub struct Pdf { objs: Vec<Vec<u8>> }
/// 짧은 숫자 (소수 넷째 자리까지)
pub fn num(v: f64) -> String { fix(v, 4) }
pub fn fix(v: f64, d: usize) -> String { if !v.is_finite() { return "0".into(); } let s = format!("{:.*}", d, v); let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s }; if s == "-0" || s.is_empty() { "0".into() } else { s.into() } }
/// 사람이 읽을 글 (UTF-16)
pub fn text(s: &str) -> String { format!("<FEFF{}>", s.encode_utf16().map(|u| format!("{:04X}", u)).collect::<String>()) }
/// 주소 (ASCII만 남기고 나머지는 %표기)
pub fn uri(s: &str) -> String { let mut o = String::from("("); for b in s.bytes() { match b { b'(' | b')' | b'\\' => { o.push('\\'); o.push(b as char); } 33..=126 => o.push(b as char), _ => o += &format!("%{:02X}", b) } } o + ")" }
impl Pdf {
    pub fn hold(&mut self) -> usize { self.objs.push(vec![]); self.objs.len() }
    pub fn set(&mut self, id: usize, s: String) { self.objs[id - 1] = s.into_bytes(); }
    pub fn add(&mut self, s: String) -> usize { self.objs.push(s.into_bytes()); self.objs.len() }
    /// 자료 덩어리. zip = 눌러 담기 (이미 눌린 JPEG는 그대로)
    pub fn stream(&mut self, dict: &str, data: &[u8], zip: bool) -> usize { let id = self.hold(); self.put(id, dict, data, zip); id }
    pub fn put(&mut self, id: usize, dict: &str, data: &[u8], zip: bool) {
        let z; let (d, f) = if zip { z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6); (&z[..], "/Filter/FlateDecode") } else { (data, "") };
        let mut o = format!("<<{}{}/Length {}>>stream\n", dict, f, d.len()).into_bytes(); o.extend(d); o.extend(b"\nendstream"); self.objs[id - 1] = o;
    }
    pub fn done(self, root: usize, info: usize) -> Vec<u8> {
        let mut o = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec(); let mut at = vec![];
        for (i, b) in self.objs.iter().enumerate() { at.push(o.len()); o.extend(format!("{} 0 obj\n", i + 1).bytes()); o.extend(b); o.extend(b"\nendobj\n"); }
        let x = o.len(); o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes()); for a in &at { o.extend(format!("{:010} 00000 n \n", a).bytes()); }
        let h = |s: u64| at.iter().fold(s, |h, v| (h ^ *v as u64).wrapping_mul(0x100000001b3)); let id = format!("{:016X}{:016X}", h(0xcbf29ce484222325), h(o.len() as u64));
        o.extend(format!("trailer\n<</Size {}/Root {root} 0 R/Info {info} 0 R/ID[<{id}><{id}>]>>\nstartxref\n{x}\n%%EOF\n", at.len() + 1).bytes()); o
    }
}
