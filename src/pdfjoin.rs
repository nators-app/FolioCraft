//! PDF 여러 개를 하나로 — 읽기는 hayro(이미 쓰는 것), 쓰기는 여기서. 글자 · 그림은 다시 그리지 않고 그대로 옮기므로 글자가 살아 있음.
//! 파일마다 책갈피 하나를 붙임. 접근성 꼬리표(문서 안 구조)는 파일마다 번호가 겹쳐 옮기지 않음.
use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Object, ObjectIdentifier};
use hayro::hayro_syntax::Pdf;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

fn name(o: &mut Vec<u8>, n: &[u8]) {
    o.push(b'/');
    for &c in n { if c.is_ascii_alphanumeric() || b"-_.+*:,@$&'!^".contains(&c) { o.push(c) } else { o.extend(format!("#{:02X}", c).bytes()) } }
}
fn hex(o: &mut Vec<u8>, b: &[u8]) { o.push(b'<'); for c in b { o.extend(format!("{:02X}", c).bytes()); } o.push(b'>'); }
fn num(v: f64) -> String { if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { let s = format!("{:.6}", v); s.trim_end_matches('0').trim_end_matches('.').to_string() } }

/// 파일 하나의 옛 번호 → 새 번호. 처음 만난 것은 줄을 세워 나중에 씀
struct Map { ids: HashMap<ObjectIdentifier, usize>, wait: VecDeque<ObjectIdentifier> }
struct Out { body: Vec<u8>, at: Vec<usize> }
impl Out {
    fn new_id(&mut self) -> usize { self.at.push(0); self.at.len() }
    fn begin(&mut self, id: usize) { if let Some(a) = self.at.get_mut(id - 1) { *a = self.body.len(); } self.body.extend(format!("{} 0 obj\n", id).bytes()); }
    fn end(&mut self) { self.body.extend(b"\nendobj\n"); }
    fn refer(&mut self, id: ObjectIdentifier, m: &mut Map) {
        let n = match m.ids.get(&id) { Some(n) => *n, None => { let n = self.new_id(); m.ids.insert(id, n); m.wait.push_back(id); n } };
        self.body.extend(format!("{} 0 R", n).bytes());
    }
    fn maybe(&mut self, v: MaybeRef<Object<'_>>, m: &mut Map, depth: usize) {
        match v { MaybeRef::Ref(r) => self.refer(ObjectIdentifier::new(r.obj_number, r.gen_number), m), MaybeRef::NotRef(o) => self.obj(&o, m, depth) }
    }
    fn obj(&mut self, v: &Object<'_>, m: &mut Map, depth: usize) {
        if depth > 200 { self.body.extend(b"null"); return; }
        match v {
            Object::Null(_) => self.body.extend(b"null"),
            Object::Boolean(b) => self.body.extend(if *b { &b"true"[..] } else { &b"false"[..] }),
            Object::Number(n) => self.body.extend(num(n.as_f64()).bytes()),
            Object::String(s) => hex(&mut self.body, s.as_bytes()),
            Object::Name(n) => name(&mut self.body, n.as_ref()),
            Object::Array(a) => self.array(a, m, depth),
            Object::Dict(d) => self.dict(d, &[], b"", m, depth),
            Object::Stream(s) => {
                let data = s.raw_data();
                self.dict(s.dict(), &[b"Length"], format!("/Length {}", data.len()).as_bytes(), m, depth);
                self.body.extend(b"\nstream\n"); self.body.extend(data.iter()); self.body.extend(b"\nendstream");
            }
        }
    }
    fn array(&mut self, a: &Array<'_>, m: &mut Map, depth: usize) {
        self.body.push(b'[');
        for x in a.raw_iter() { self.maybe(x, m, depth + 1); self.body.push(b' '); }
        self.body.push(b']');
    }
    fn dict(&mut self, d: &Dict<'_>, skip: &[&[u8]], more: &[u8], m: &mut Map, depth: usize) {
        self.body.extend(b"<<");
        for (k, v) in d.entries() {
            let k: &[u8] = k.as_ref();
            if skip.contains(&k) || k == b"StructParent" || k == b"StructParents" { continue; }
            name(&mut self.body, k); self.body.push(b' '); self.maybe(v, m, depth + 1);
        }
        self.body.extend(more); self.body.extend(b">>");
    }
}
/// 페이지에 없고 위에서 물려받은 값
fn inherited<'a>(page: &Dict<'a>, key: &[u8]) -> Option<MaybeRef<Object<'a>>> {
    let mut d = page.clone();
    for _ in 0..64 {
        if let Some(v) = d.get_raw::<Object<'a>>(key) { return Some(v); }
        d = d.get::<Dict<'a>>(b"Parent")?;
    }
    None
}

/// (책갈피 이름, PDF 내용) 여럿 → 하나. 돌려줌 = (내용, 페이지 수)
pub fn join(parts: &[(String, Vec<u8>)]) -> Result<(Vec<u8>, usize), String> {
    let mut o = Out { body: b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![] };
    let (cat, tree) = (o.new_id(), o.new_id());
    let mut kids: Vec<usize> = vec![];
    let mut marks: Vec<(String, usize)> = vec![];
    for (title, data) in parts {
        let pdf = Pdf::new(data.clone()).map_err(|_| format!("「{}」을 PDF로 읽지 못했습니다 (암호가 걸렸거나 깨진 파일)", title))?;
        let pages = pdf.pages();
        if pages.is_empty() { return Err(format!("「{}」에 페이지가 없습니다", title)); }
        let mut m = Map { ids: HashMap::new(), wait: VecDeque::new() };
        // 페이지 번호부터 정해 둠 (문서 안 연결이 새 페이지를 가리키게)
        let ids: Vec<usize> = pages.iter().map(|p| { let n = o.new_id(); if let Some(i) = p.raw().obj_id() { m.ids.insert(i, n); } n }).collect();
        if let Some(f) = ids.first() { marks.push((title.clone(), *f)); }
        for (p, id) in pages.iter().zip(&ids) {
            o.begin(*id);
            let d = p.raw();
            const UP: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];
            let mut skip: Vec<&[u8]> = vec![b"Parent", b"Tabs"];
            skip.extend(UP);
            o.body.extend(b"<<");
            for k in UP { if let Some(v) = inherited(d, k) { name(&mut o.body, k); o.body.push(b' '); o.maybe(v, &mut m, 1); } }
            for (k, v) in d.entries() {
                let k: &[u8] = k.as_ref();
                if skip.contains(&k) || k == b"StructParents" { continue; }
                name(&mut o.body, k); o.body.push(b' '); o.maybe(v, &mut m, 1);
            }
            o.body.extend(format!("/Parent {} 0 R>>", tree).bytes());
            o.end();
            kids.push(*id);
        }
        while let Some(old) = m.wait.pop_front() {
            let Some(id) = m.ids.get(&old).copied() else { continue };
            o.begin(id);
            match pdf.xref().get::<Object<'_>>(old) {
                // 옛 페이지 묶음 · 구조를 따라가지 않음
                Some(Object::Dict(d)) if d.get::<hayro::hayro_syntax::object::Name<'_>>(b"Type").map(|t| { let t: &[u8] = t.as_ref(); t == b"Pages" || t == b"StructElem" || t == b"StructTreeRoot" }).unwrap_or(false) => o.body.extend(b"null"),
                Some(v) => o.obj(&v, &mut m, 0),
                None => o.body.extend(b"null"),
            }
            o.end();
        }
    }
    if kids.is_empty() { return Err("합칠 페이지가 없습니다".into()); }
    let mut outline = String::new();
    if marks.len() > 1 {
        let root = o.new_id();
        let ids: Vec<usize> = marks.iter().map(|_| o.new_id()).collect();
        for (i, (t, page)) in marks.iter().enumerate() {
            o.begin(ids[i]);
            o.body.extend(b"<</Title ");
            let mut u = vec![0xFE, 0xFF]; u.extend(t.encode_utf16().flat_map(|c| c.to_be_bytes()));
            hex(&mut o.body, &u);
            o.body.extend(format!("/Parent {} 0 R/Dest[{} 0 R /Fit]", root, page).bytes());
            if i > 0 { o.body.extend(format!("/Prev {} 0 R", ids[i - 1]).bytes()); }
            if let Some(n) = ids.get(i + 1) { o.body.extend(format!("/Next {} 0 R", n).bytes()); }
            o.body.extend(b">>"); o.end();
        }
        o.begin(root);
        if let (Some(a), Some(b)) = (ids.first(), ids.last()) { o.body.extend(format!("<</Type/Outlines/First {} 0 R/Last {} 0 R/Count {}>>", a, b, ids.len()).bytes()); }
        o.end();
        outline = format!("/Outlines {} 0 R", root);
    }
    o.begin(tree);
    let l: Vec<String> = kids.iter().map(|k| format!("{} 0 R", k)).collect();
    o.body.extend(format!("<</Type/Pages/Count {}/Kids[{}]>>", kids.len(), l.join(" ")).bytes()); o.end();
    o.begin(cat); o.body.extend(format!("<</Type/Catalog/Pages {} 0 R{}>>", tree, outline).bytes()); o.end();
    let x = o.body.len();
    let mut t = format!("xref\n0 {}\n0000000000 65535 f \n", o.at.len() + 1);
    for a in &o.at { t += &format!("{:010} 00000 n \n", a); }
    t += &format!("trailer\n<</Size {}/Root {} 0 R/Info<</Producer(PAS)>>>>\nstartxref\n{}\n%%EOF\n", o.at.len() + 1, cat, x);
    let mut b = o.body; b.extend(t.bytes());
    Ok((b, kids.len()))
}
pub fn join_files(files: &[(String, PathBuf)]) -> Result<(Vec<u8>, usize), String> {
    let l = files.iter().map(|(n, p)| std::fs::read(p as &Path).map(|b| (n.clone(), b)).map_err(|e| crate::fsname::why(&e, p))).collect::<Result<Vec<_>, _>>()?;
    join(&l)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 아주 작은 PDF: 쪽 크기를 위(Pages)에서 물려받음
    fn small(w: u32, n: usize) -> Vec<u8> {
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + i)).collect();
        let mut objs = vec!["<</Type/Catalog/Pages 2 0 R>>".to_string(), format!("<</Type/Pages/Count {}/Kids[{}]/MediaBox[0 0 {} 100]/Resources<<>>>>", n, kids.join(" "), w), "<</Length 11>>\nstream\n0 0 5 5 re f\nendstream".replace("11", "12")];
        for _ in 0..n { objs.push("<</Type/Page/Parent 2 0 R/Contents 3 0 R>>".into()); }
        let mut b = String::from("%PDF-1.4\n"); let mut at = vec![];
        for (i, o) in objs.iter().enumerate() { at.push(b.len()); b += &format!("{} 0 obj\n{}\nendobj\n", i + 1, o); }
        let x = b.len();
        b += &format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1); for a in at { b += &format!("{:010} 00000 n \n", a); }
        b += &format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{}\n%%EOF", objs.len() + 1, x);
        b.into_bytes()
    }
    #[test]
    fn joins_in_order_with_inherited_size() {
        let (b, n) = join(&[("가 나".into(), small(200, 2)), ("b".into(), small(300, 1))]).unwrap();
        assert_eq!(n, 3);
        let p = Pdf::new(b.clone()).unwrap();
        let w: Vec<f32> = p.pages().iter().map(|x| x.render_dimensions().0).collect();
        assert_eq!(w, [200.0, 200.0, 300.0]);
        assert!(String::from_utf8_lossy(&b).contains("/Outlines"));
        assert!(join(&[("x".into(), b"no".to_vec())]).unwrap_err().contains("읽지 못했습니다"));
    }
}
