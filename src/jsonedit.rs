//! 남의 설정 파일(JSON · 주석 든 JSON)을 「우리 자리만」 고치기.
//! 파일 전체를 다시 쓰지 않고, 넣거나 빼는 글자 범위만 바꿈 — 주석 · 끝 쉼표 · 들여쓰기 · 큰 수 · 줄바꿈이 그대로 남음.
use serde_json::Value;

const SHAPE: &str = "설정 파일 모양이 예상과 달라 건드리지 않았습니다";

pub struct Node { pub start: usize, pub end: usize, pub kind: Kind }
pub enum Kind { Obj(Vec<Member>), Arr(Vec<Node>), Scalar }
pub struct Member { pub key: String, pub key_start: usize, pub val: Node, pub comma: Option<usize> }

struct P<'a> { s: &'a str, b: &'a [u8], i: usize, depth: usize }
impl P<'_> {
    fn fail<T>(&self) -> Result<T, usize> { Err(self.i) }
    fn peek(&self) -> u8 { self.b.get(self.i).copied().unwrap_or(0) }
    fn ws(&mut self) -> Result<(), usize> {
        loop {
            match (self.peek(), self.b.get(self.i + 1).copied().unwrap_or(0)) {
                (b' ' | b'\t' | b'\r' | b'\n', _) => self.i += 1,
                (b'/', b'/') => while self.i < self.b.len() && self.peek() != b'\n' { self.i += 1 },
                (b'/', b'*') => match self.s.get(self.i + 2..).and_then(|r| r.find("*/")) { Some(n) => self.i += n + 4, None => return self.fail() },
                _ => return Ok(()),
            }
        }
    }
    fn string(&mut self) -> Result<String, usize> {
        let a = self.i;
        if self.peek() != b'"' { return self.fail(); }
        self.i += 1;
        loop {
            match self.peek() {
                b'"' => break,
                b'\\' => self.i += 2,
                0..=0x1f => return self.fail(),
                _ => self.i += 1,
            }
            if self.i >= self.b.len() { return self.fail(); }
        }
        self.i += 1;
        serde_json::from_str::<String>(self.s.get(a..self.i).ok_or(a)?).map_err(|_| a)
    }
    fn value(&mut self) -> Result<Node, usize> {
        let start = self.i;
        self.depth += 1;
        if self.depth > 128 { return self.fail(); }
        let kind = match self.peek() {
            b'{' => {
                self.i += 1;
                let mut m: Vec<Member> = vec![];
                loop {
                    self.ws()?;
                    if self.peek() == b'}' { self.i += 1; break; }
                    if m.last().map(|x| x.comma.is_none()).unwrap_or(false) { return self.fail(); }
                    let key_start = self.i;
                    let key = self.string()?;
                    self.ws()?;
                    if self.peek() != b':' { return self.fail(); }
                    self.i += 1;
                    self.ws()?;
                    let val = self.value()?;
                    self.ws()?;
                    let comma = if self.peek() == b',' { self.i += 1; Some(self.i - 1) } else { None };
                    m.push(Member { key, key_start, val, comma });
                }
                Kind::Obj(m)
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                let mut comma = true;
                loop {
                    self.ws()?;
                    if self.peek() == b']' { self.i += 1; break; }
                    if !comma { return self.fail(); }
                    a.push(self.value()?);
                    self.ws()?;
                    comma = self.peek() == b',';
                    if comma { self.i += 1; }
                }
                Kind::Arr(a)
            }
            b'"' => { self.string()?; Kind::Scalar }
            _ => {
                while matches!(self.peek(), b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'+' | b'.') { self.i += 1; }
                let t = self.s.get(start..self.i).unwrap_or("");
                let num = t.starts_with(|c: char| c == '-' || c.is_ascii_digit()) && t.parse::<f64>().is_ok();
                if !(num || matches!(t, "true" | "false" | "null")) { self.i = start; return self.fail(); }
                Kind::Scalar
            }
        };
        self.depth -= 1;
        Ok(Node { start, end: self.i, kind })
    }
}

/// 읽지 못하면 몇 번째 줄인지
pub fn parse(s: &str) -> Result<Node, String> {
    let mut p = P { s, b: s.as_bytes(), i: 0, depth: 0 };
    let r = (|| -> Result<Node, usize> {
        p.ws()?;
        let n = p.value()?;
        p.ws()?;
        if p.i < p.b.len() { return Err(p.i); }
        Ok(n)
    })();
    r.map_err(|i| format!("{}번째 줄을 읽을 수 없습니다", s.bytes().take(i).filter(|c| *c == b'\n').count() + 1))
}

/// 같은 이름이 두 번이면 뒤의 것 (프로그램들이 읽는 방식)
fn member<'n>(n: &'n Node, key: &str) -> Option<&'n Member> {
    match &n.kind { Kind::Obj(m) => m.iter().rev().find(|x| x.key == key), _ => None }
}
pub fn find<'n>(root: &'n Node, path: &[&str]) -> Option<&'n Node> {
    path.iter().try_fold(root, |n, k| member(n, k).map(|m| &m.val))
}
/// 그 자리의 값 (주석을 뺀 보통 값)
fn value_of(s: &str, n: &Node) -> Value {
    match &n.kind {
        Kind::Obj(m) => Value::Object(m.iter().map(|x| (x.key.clone(), value_of(s, &x.val))).collect()),
        Kind::Arr(a) => Value::Array(a.iter().map(|x| value_of(s, x)).collect()),
        Kind::Scalar => serde_json::from_str(&s[n.start..n.end]).unwrap_or(Value::Null),
    }
}
pub fn get(s: &str, path: &[&str]) -> Result<Option<Value>, String> {
    let r = parse(s)?;
    Ok(find(&r, path).map(|n| value_of(s, n)))
}

/// 내용 비교용: 수는 적힌 글자 그대로, `skip` 자리는 빼고, 비어 있게 된 첫 그릇(skip[0])도 뺌
pub fn canon(s: &str, skip: &[&str]) -> Result<String, String> {
    fn go(s: &str, n: &Node, at: &[&str], out: &mut String) {
        match &n.kind {
            Kind::Obj(m) => {
                let mut v: Vec<(&str, String)> = vec![];
                for x in m {
                    if at.len() == 1 && x.key == at[0] { continue; }
                    let inside = at.len() > 1 && x.key == at[0];
                    let mut o = String::new();
                    go(s, &x.val, if inside { &at[1..] } else { &[] }, &mut o);
                    if inside && o == "{}" { continue; }
                    v.push((x.key.as_str(), o));
                }
                v.sort_by(|a, b| a.0.cmp(b.0));
                out.push('{');
                for (k, o) in v { out.push_str(&format!("{:?}:{},", k, o)); }
                out.push('}');
            }
            Kind::Arr(a) => { out.push('['); for x in a { go(s, x, &[], out); out.push(','); } out.push(']'); }
            Kind::Scalar => out.push_str(&s[n.start..n.end]),
        }
    }
    let r = parse(s)?;
    let mut o = String::new();
    go(s, &r, skip, &mut o);
    Ok(o)
}

fn newline(s: &str) -> &'static str { if s.contains("\r\n") { "\r\n" } else { "\n" } }
/// 그 자리가 있는 줄의 들여쓰기
fn indent_at(s: &str, i: usize) -> &str {
    let a = s[..i].rfind('\n').map(|x| x + 1).unwrap_or(0);
    let n = s[a..].bytes().take_while(|c| *c == b' ' || *c == b'\t').count();
    &s[a..a + n]
}
/// 그 파일이 한 단에 쓰는 들여쓰기
fn unit(s: &str) -> String {
    s.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('*'))
        .map(|l| &l[..l.len() - l.trim_start_matches([' ', '\t']).len()])
        .filter(|i| !i.is_empty()).min_by_key(|i| i.len()).unwrap_or("  ").to_string()
}
/// 값을 그 파일의 들여쓰기로 적기
fn render(v: &Value, base: &str, unit: &str, nl: &str) -> String {
    let p = serde_json::to_string_pretty(v).unwrap_or_default();
    let mut out = vec![];
    for (i, l) in p.lines().enumerate() {
        let t = l.trim_start_matches(' ');
        out.push(format!("{}{}{}", if i == 0 { "" } else { base }, unit.repeat((l.len() - t.len()) / 2), t));
    }
    out.join(nl)
}

/// 객체 끝에 항목 하나 넣기
fn insert(s: &str, obj: &Node, key: &str, val: &Value) -> Result<String, String> {
    let Kind::Obj(m) = &obj.kind else { return Err(SHAPE.into()) };
    let (nl, un) = (newline(s), unit(s));
    let (open, close) = (obj.start + 1, obj.end - 1);
    let key_s = Value::from(key).to_string();
    let mut out = s.to_string();
    let Some(last) = m.last() else {
        let outer = indent_at(s, obj.start).to_string();
        let ind = format!("{}{}", outer, un);
        let mut chunk = format!("{}{}{}: {}", nl, ind, key_s, render(val, &ind, &un, nl));
        if !s[open..close].contains('\n') { chunk.push_str(nl); chunk.push_str(&outer); }
        out.insert_str(open, &chunk);
        return Ok(out);
    };
    if !s[obj.start..obj.end].contains('\n') {
        let item = format!("{}: {}", key_s, val);
        match last.comma {
            Some(c) => out.insert_str(c + 1, &format!(" {},", item)),
            None => out.insert_str(last.val.end, &format!(", {}", item)),
        }
        return Ok(out);
    }
    let ind = indent_at(s, last.key_start).to_string();
    let item = format!("{}: {}", key_s, render(val, &ind, &un, nl));
    // 마지막 항목의 쉼표 자리(없으면 만들 자리) 뒤, 같은 줄의 주석은 앞 항목에 남김
    let after = last.comma.map(|c| c + 1).unwrap_or(last.val.end);
    let b = s.as_bytes();
    let mut i = after;
    let at = loop {
        while matches!(b.get(i), Some(b' ' | b'\t')) { i += 1; }
        match (b.get(i), b.get(i + 1)) {
            (Some(b'\r' | b'\n'), _) => break Some(i),
            (Some(b'/'), Some(b'/')) => break s[i..].find('\n').map(|n| { let e = i + n; if b.get(e - 1) == Some(&b'\r') { e - 1 } else { e } }),
            (Some(b'/'), Some(b'*')) => match s[i + 2..].find("*/") { Some(n) if !s[i..i + 2 + n].contains('\n') => i += n + 4, _ => break None },
            _ => break None,
        }
    };
    let trail = if last.comma.is_some() { "," } else { "" };
    out.insert_str(at.unwrap_or(after), &format!("{}{}{}{}", nl, ind, item, trail));
    if last.comma.is_none() { out.insert(last.val.end, ','); }
    Ok(out)
}

/// path 자리에 값을 둠: 있으면 그 값만 바꾸고, 없으면 있는 곳까지 따라가 넣음
pub fn set(s: &str, path: &[&str], val: &Value) -> Result<String, String> {
    let root = parse(s)?;
    let mut node = &root;
    for (i, k) in path.iter().enumerate() {
        if !matches!(node.kind, Kind::Obj(_)) { return Err(SHAPE.into()); }
        match member(node, k) {
            Some(m) if i + 1 == path.len() => return Ok(format!("{}{}{}", &s[..m.val.start], val, &s[m.val.end..])),
            Some(m) => node = &m.val,
            None => {
                let v = path[i + 1..].iter().rev().fold(val.clone(), |v, k| serde_json::json!({ *k: v }));
                return insert(s, node, k, &v);
            }
        }
    }
    Err(SHAPE.into())
}

/// path 자리를 뺌 (없으면 None) — insert 를 거꾸로
pub fn remove(s: &str, path: &[&str]) -> Result<Option<String>, String> {
    let root = parse(s)?;
    let Some((key, parent)) = path.split_last() else { return Ok(None) };
    let Some(obj) = find(&root, parent) else { return Ok(None) };
    let Kind::Obj(m) = &obj.kind else { return Ok(None) };
    let Some(i) = m.iter().rposition(|x| x.key == *key) else { return Ok(None) };
    let t = &m[i];
    let b = s.as_bytes();
    let mut a = t.key_start;
    while a > obj.start + 1 && matches!(b[a - 1], b' ' | b'\t' | b'\r' | b'\n') { a -= 1; }
    let end = t.comma.map(|c| c + 1).unwrap_or(t.val.end);
    let mut out = format!("{}{}", &s[..a], &s[end..]);
    // 앞이 // 주석이었으면 줄을 지켜야 뒤 글이 주석에 먹히지 않음
    let line_a = s[..a].rfind('\n').map(|x| x + 1).unwrap_or(0);
    if s[line_a..a].contains("//") && !matches!(out.as_bytes().get(a), Some(b'\r' | b'\n')) { out.insert_str(a, newline(s)); }
    if t.comma.is_none() && i > 0 {
        if let Some(c) = m[i - 1].comma { out.remove(c); }
    }
    if m.len() == 1 {
        let r = parse(&out)?;
        if let Some(o) = find(&r, parent) {
            if out[o.start + 1..o.end - 1].trim().is_empty() { out.replace_range(o.start + 1..o.end - 1, ""); }
        }
    }
    parse(&out)?;
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const P: [&str; 2] = ["mcpServers", "pas"];
    fn round(s: &str) {
        let v = json!({"command": "C:\\한 글\\pas.exe", "args": ["mcp"]});
        let a = set(s, &P, &v).unwrap_or_else(|e| panic!("{e}: {s:?}"));
        assert_eq!(get(&a, &P).unwrap(), Some(v), "{s:?} -> {a:?}");
        assert_eq!(canon(&a, &P).unwrap(), canon(s, &P).unwrap(), "{s:?} -> {a:?}");
        if s.contains("\r\n") { assert_eq!(a.matches('\n').count(), a.matches("\r\n").count(), "{a:?}"); }
        for c in ["// c1", "// c2", "/* c3 */"] { assert_eq!(a.contains(c), s.contains(c), "{a:?}"); }
        let mut back = remove(&a, &P).unwrap().unwrap();
        if get(s, &["mcpServers"]).unwrap().is_none() { back = remove(&back, &["mcpServers"]).unwrap().unwrap(); }
        assert_eq!(back, s, "넣었다 빼면 그대로여야 함; 넣은 것 {a:?}");
    }
    #[test]
    fn insert_then_remove_is_identity() {
        for s in [
            "{}", "{}\n", "{\"mcpServers\":{}}", "{\n  \"mcpServers\": {}\n}\n",
            "{\"a\":1}", "{\"mcpServers\":{\"o\":{\"command\":\"x\"}},\"t\":\"d\"}",
            "{\n  \"mcpServers\": {\n    \"o\": {\n      \"command\": \"x\"\n    }\n  }\n}\n",
            "{\r\n    \"mcpServers\": {\r\n        \"o\": {}\r\n    },\r\n    \"big\": 123456789012345678901234567890,\r\n    \"f\": 1.00,\r\n    \"e\": \"\\uac00\\/\",\r\n    \"d\": 1, \"d\": 2\r\n}\r\n",
            "{\n\t\"mcpServers\": {\n\t\t\"o\": {},\n\t},\n}\n",
            "// c1\n{\n  \"mcpServers\": {\n    \"o\": {} // c2\n  }\n}\n",
            "{\n  \"mcpServers\": {\n    \"o\": {}, // c2\n  }\n}\n",
            "{\n  \"mcpServers\": {\n    \"o\": {} /* c3 */\n  }\n}",
            "{\n  \"a\": 1\n}",
            "{\n  \"mcpServers\": {\"o\": {}}\n}\n",
            "{\n  \"mcpServers\": {\n    \"o\": {}}\n}\n",
        ] { round(s); }
    }
    #[test]
    fn empty_with_newline_or_comment_keeps_content() {
        for s in ["{\n  \"mcpServers\": {\n  }\n}\n", "{\n  \"mcpServers\": {\n    // c1\n  }\n}\n", "{ \"mcpServers\": { /* c3 */ } }"] {
            let a = set(s, &P, &json!({"command": "p"})).unwrap();
            let b = remove(&a, &P).unwrap().unwrap();
            parse(&b).unwrap();
            for c in ["// c1", "/* c3 */"] { assert_eq!(b.contains(c), s.contains(c), "{b:?}"); }
        }
    }
    #[test]
    fn remove_from_middle_and_after_comment() {
        let s = "{\"mcpServers\":{\n// c1\n\"pas\":{}, \"b\":{}}}";
        let r = remove(s, &P).unwrap().unwrap();
        assert_eq!(get(&r, &["mcpServers"]).unwrap(), Some(json!({"b": {}})));
        assert!(r.contains("// c1"));
        assert!(remove("{}", &P).unwrap().is_none());
    }
    #[test]
    fn rejects_broken() {
        for s in ["", "{", "{\"a\" 1}", "{\"a\":1 \"b\":2}", "[1 2]", "{\"a\":tru}", "{}x", "/* {}", "\"\\", "{\"가"] { assert!(parse(s).is_err(), "{s:?}"); }
        assert!(set("[1]", &P, &json!(1)).is_err());
        assert!(set("{\"mcpServers\":\"oops\"}", &P, &json!(1)).is_err());
    }
}
