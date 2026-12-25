#![allow(dead_code)]
//! 데이터 읽고 쓰기 (JSON) — 파이썬 json 과 같은 꼴로.
//! 객체는 넣은 차례를 지킨다 (파이썬 dict 처럼). 내보내기는 json.dumps(ensure_ascii=False) 와 같은 꼴: ", " · ": ".

use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn obj() -> Value {
        Value::Obj(Vec::new())
    }

    /// 객체에 칸 하나를 넣는다 (같은 이름이 있으면 그 자리에서 바꾼다 — 파이썬 dict 처럼).
    pub fn set(&mut self, k: &str, v: impl Into<Value>) -> &mut Self {
        if let Value::Obj(items) = self {
            let v = v.into();
            if let Some(slot) = items.iter_mut().find(|(n, _)| n == k) {
                slot.1 = v;
            } else {
                items.push((k.to_string(), v));
            }
        }
        self
    }

    pub fn get(&self, k: &str) -> Option<&Value> {
        match self {
            Value::Obj(items) => items.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Value::Obj(_))
    }

    /// json.dumps(v, ensure_ascii=False) 와 같은 글.
    pub fn dumps(&self) -> String {
        let mut s = String::new();
        self.write(&mut s, None, 0);
        s
    }

    /// json.dumps(v, ensure_ascii=False, indent=n) 와 같은 글.
    pub fn dumps_indent(&self, indent: usize) -> String {
        let mut s = String::new();
        self.write(&mut s, Some(indent), 0);
        s
    }

    fn write(&self, out: &mut String, indent: Option<usize>, depth: usize) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Int(i) => {
                let _ = write!(out, "{}", i);
            }
            Value::Float(f) => write_float(out, *f),
            Value::Str(s) => write_str(out, s),
            Value::Arr(a) => {
                if a.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                        if indent.is_none() {
                            out.push(' ');
                        }
                    }
                    newline(out, indent, depth + 1);
                    v.write(out, indent, depth + 1);
                }
                newline(out, indent, depth);
                out.push(']');
            }
            Value::Obj(o) => {
                if o.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                        if indent.is_none() {
                            out.push(' ');
                        }
                    }
                    newline(out, indent, depth + 1);
                    write_str(out, k);
                    out.push_str(": ");
                    v.write(out, indent, depth + 1);
                }
                newline(out, indent, depth);
                out.push('}');
            }
        }
    }
}

fn newline(out: &mut String, indent: Option<usize>, depth: usize) {
    if let Some(n) = indent {
        out.push('\n');
        for _ in 0..n * depth {
            out.push(' ');
        }
    }
}

/// 파이썬 float repr 과 같게: 가장 짧게 되돌아오는 꼴 · 정수면 ".0" · 지수는 1e+16 꼴.
fn write_float(out: &mut String, f: f64) {
    if f.is_nan() {
        out.push_str("NaN");
        return;
    }
    if f.is_infinite() {
        out.push_str(if f > 0.0 { "Infinity" } else { "-Infinity" });
        return;
    }
    let a = f.abs();
    if a != 0.0 && (a >= 1e16 || a < 1e-4) {
        // 러스트의 {:e} 는 "1e16" · "1.5e-5" — 파이썬은 "1e+16" · "1.5e-05"
        let s = format!("{:e}", f);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let (sign, digits) = if let Some(d) = e.strip_prefix('-') { ('-', d) } else { ('+', e) };
        let digits = if digits.len() < 2 { format!("0{}", digits) } else { digits.to_string() };
        let _ = write!(out, "{}e{}{}", m, sign, digits);
    } else {
        let s = format!("{}", f);
        out.push_str(&s);
        if !s.contains('.') {
            out.push_str(".0");
        }
    }
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Str(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Str(s)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}
impl From<i64> for Value {
    fn from(i: i64) -> Value {
        Value::Int(i)
    }
}
impl From<usize> for Value {
    fn from(i: usize) -> Value {
        Value::Int(i as i64)
    }
}
impl From<f64> for Value {
    fn from(f: f64) -> Value {
        Value::Float(f)
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(o: Option<T>) -> Value {
        match o {
            Some(v) => v.into(),
            None => Value::Null,
        }
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::Arr(v)
    }
}

// ───────── 읽기 ─────────

#[derive(Debug)]
pub struct ParseError(pub String);

/// json.loads 와 같게 읽는다. 앞뒤 빈칸은 괜찮고, 그 밖의 남는 글은 잘못.
pub fn loads(s: &str) -> Result<Value, ParseError> {
    let mut p = Parser { b: s.as_bytes(), i: 0, depth: 0 };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(ParseError(format!("남는 글 ({}째 바이트)", p.i)));
    }
    Ok(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: usize,
}

const MAX_DEPTH: usize = 900; // 파이썬의 재귀 한도 근처 — 너무 깊은 글로 멈추지 않게

impl<'a> Parser<'a> {
    fn err<T>(&self, m: &str) -> Result<T, ParseError> {
        Err(ParseError(format!("{} ({}째 바이트)", m, self.i)))
    }

    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.b[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        if self.i >= self.b.len() {
            return self.err("글이 끝났습니다");
        }
        let c = self.b[self.i];
        for (lit, v) in [
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("null", Value::Null),
            ("NaN", Value::Float(f64::NAN)),
            ("Infinity", Value::Float(f64::INFINITY)),
            ("-Infinity", Value::Float(f64::NEG_INFINITY)),
        ] {
            if self.eat(lit) {
                return Ok(v);
            }
        }
        match c {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => Ok(Value::Str(self.string()?)),
            b'-' | b'0'..=b'9' => self.number(),
            _ => self.err("읽을 수 없는 글자"),
        }
    }

    fn object(&mut self) -> Result<Value, ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("너무 깊습니다");
        }
        self.i += 1;
        let mut items: Vec<(String, Value)> = Vec::new();
        self.ws();
        if self.i < self.b.len() && self.b[self.i] == b'}' {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Obj(items));
        }
        loop {
            self.ws();
            if self.i >= self.b.len() || self.b[self.i] != b'"' {
                return self.err("이름이 와야 합니다");
            }
            let k = self.string()?;
            self.ws();
            if !self.eat(":") {
                return self.err("「:」 가 와야 합니다");
            }
            self.ws();
            let v = self.value()?;
            // 파이썬 json 은 같은 이름이 두 번이면 뒤의 것 — 자리는 앞의 것
            if let Some(slot) = items.iter_mut().find(|(n, _)| *n == k) {
                slot.1 = v;
            } else {
                items.push((k, v));
            }
            self.ws();
            if self.eat(",") {
                continue;
            }
            if self.eat("}") {
                break;
            }
            return self.err("「,」 나 「}」 가 와야 합니다");
        }
        self.depth -= 1;
        Ok(Value::Obj(items))
    }

    fn array(&mut self) -> Result<Value, ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("너무 깊습니다");
        }
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.i < self.b.len() && self.b[self.i] == b']' {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Arr(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            if self.eat(",") {
                continue;
            }
            if self.eat("]") {
                break;
            }
            return self.err("「,」 나 「]」 가 와야 합니다");
        }
        self.depth -= 1;
        Ok(Value::Arr(items))
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        if self.i + 4 > self.b.len() {
            return self.err("\\u 뒤가 모자랍니다");
        }
        let h = std::str::from_utf8(&self.b[self.i..self.i + 4]).map_err(|_| ParseError("\\u".into()))?;
        let v = u32::from_str_radix(h, 16).map_err(|_| ParseError(format!("\\u{} 를 읽지 못함", h)))?;
        self.i += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.i += 1; // 여는 "
        let mut out = String::new();
        loop {
            let start = self.i;
            while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' && self.b[self.i] >= 0x20 {
                self.i += 1;
            }
            out.push_str(std::str::from_utf8(&self.b[start..self.i]).map_err(|_| ParseError("UTF-8 이 아닌 글".into()))?);
            if self.i >= self.b.len() {
                return self.err("글이 닫히지 않았습니다");
            }
            match self.b[self.i] {
                b'"' => {
                    self.i += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.i += 1;
                    if self.i >= self.b.len() {
                        return self.err("\\ 뒤가 없습니다");
                    }
                    let c = self.b[self.i];
                    self.i += 1;
                    match c {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) && self.b[self.i..].starts_with(b"\\u") {
                                let save = self.i;
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                                } else {
                                    self.i = save;
                                    hi
                                }
                            } else {
                                hi
                            };
                            // 짝 없는 반쪽은 파이썬처럼 글자 하나로 두지 못하므로 대체 글자로
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.err("모르는 \\ 글자"),
                    }
                }
                _ => return self.err("글 안에 제어 글자"),
            }
        }
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.i;
        if self.b[self.i] == b'-' {
            self.i += 1;
        }
        let digits = |p: &mut Parser| {
            let s = p.i;
            while p.i < p.b.len() && p.b[p.i].is_ascii_digit() {
                p.i += 1;
            }
            p.i - s
        };
        if digits(self) == 0 {
            return self.err("숫자가 와야 합니다");
        }
        let mut float = false;
        if self.i < self.b.len() && self.b[self.i] == b'.' {
            self.i += 1;
            float = true;
            if digits(self) == 0 {
                return self.err("소수점 뒤에 숫자가 와야 합니다");
            }
        }
        if self.i < self.b.len() && matches!(self.b[self.i], b'e' | b'E') {
            self.i += 1;
            float = true;
            if self.i < self.b.len() && matches!(self.b[self.i], b'+' | b'-') {
                self.i += 1;
            }
            if digits(self) == 0 {
                return self.err("지수 뒤에 숫자가 와야 합니다");
            }
        }
        let t = std::str::from_utf8(&self.b[start..self.i]).unwrap();
        if float {
            t.parse::<f64>().map(Value::Float).map_err(|_| ParseError(format!("숫자 {}", t)))
        } else {
            match t.parse::<i64>() {
                Ok(i) => Ok(Value::Int(i)),
                Err(_) => t.parse::<f64>().map(Value::Float).map_err(|_| ParseError(format!("숫자 {}", t))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_korean_and_order() {
        let s = r#"{"b": 1, "a": [true, null, "카르테아 \"따옴\"\n"], "c": {"x": 1.5, "y": -2}}"#;
        let v = loads(s).unwrap();
        assert_eq!(v.dumps(), s);
    }

    #[test]
    fn python_float_repr() {
        assert_eq!(Value::Float(1.0).dumps(), "1.0");
        assert_eq!(Value::Float(1e16).dumps(), "1e+16");
        assert_eq!(Value::Float(0.00001).dumps(), "1e-05");
        assert_eq!(Value::Float(0.1).dumps(), "0.1");
    }

    #[test]
    fn surrogate_pair() {
        let v = loads(r#""\ud83d\ude00""#).unwrap();
        assert_eq!(v.as_str().unwrap(), "😀");
    }

    #[test]
    fn indent_like_python() {
        let v = loads(r#"{"a": [1, 2], "b": {}}"#).unwrap();
        assert_eq!(v.dumps_indent(2), "{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": {}\n}");
    }

    #[test]
    fn rejects_trailing() {
        assert!(loads("{} x").is_err());
        assert!(loads("[1,]").is_err());
    }
}
