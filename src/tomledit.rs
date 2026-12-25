//! Codex · Grok 설정(TOML)에서 [mcp_servers.pas] 만 고치기.
//! toml_edit 로 「어디에 있는지」를 읽고, 글은 그 범위만 잘라 넣음 — 주석 · 빈 줄 · 줄바꿈 · 다른 표는 글자 그대로.
use toml_edit::{ImDocument, Item, TableLike, Value};

const SHAPE: &str = "설정 파일 모양이 예상과 달라 건드리지 않았습니다";

fn doc(s: &str) -> Result<ImDocument<&str>, String> {
    ImDocument::parse(s).map_err(|e| {
        let at = e.span().map(|r| r.start).unwrap_or(0);
        format!("{}번째 줄을 읽을 수 없습니다", s.bytes().take(at).filter(|c| *c == b'\n').count() + 1)
    })
}
fn ours<'d>(d: &'d ImDocument<&str>) -> Result<Option<&'d Item>, String> {
    match d.as_item().get("mcp_servers") {
        None => Ok(None),
        Some(m) => m.as_table_like().map(|t| t.get("pas")).ok_or_else(|| SHAPE.into()),
    }
}
/// 지금 등록: (명령, 인자, 꺼 두었는가)
pub fn get(s: &str) -> Result<Option<(String, Vec<String>, bool)>, String> {
    let d = doc(s)?;
    let Some(it) = ours(&d)? else { return Ok(None) };
    let t: &dyn TableLike = it.as_table_like().ok_or(SHAPE)?;
    let cmd = t.get("command").and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let args = t.get("args").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    Ok(Some((cmd, args, t.get("enabled").and_then(|x| x.as_bool()) == Some(false))))
}
fn literal(v: &str) -> String {
    // 작은따옴표 = 글자 그대로 (윈도우 \ 를 고칠 필요 없음)
    if !v.contains('\'') && !v.chars().any(|c| c.is_control()) { format!("'{}'", v) } else { Value::from(v).to_string() }
}
/// 없으면 파일 끝에 표를 더하고, 있으면 command 값만 바꿈
pub fn set(s: &str, command: &str) -> Result<String, String> {
    let d = doc(s)?;
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };
    let out = match ours(&d)? {
        Some(it) => {
            let t = it.as_table_like().ok_or(SHAPE)?;
            let r = t.get("command").and_then(|x| x.span()).ok_or("pas 항목에 command 가 없어 건드리지 않았습니다")?;
            format!("{}{}{}", &s[..r.start], literal(command), &s[r.end..])
        }
        None => {
            let mut o = s.to_string();
            if !o.is_empty() {
                if !o.ends_with('\n') { o.push_str(nl); }
                if !o.ends_with(&format!("{nl}{nl}")) { o.push_str(nl); }
            }
            o.push_str(&format!("[mcp_servers.pas]{nl}command = {}{nl}args = [\"mcp\"]{nl}", literal(command)));
            o
        }
    };
    check(s, &out)?;
    Ok(out)
}
fn lines(s: &str, r: std::ops::Range<usize>) -> (usize, usize) {
    (s[..r.start].rfind('\n').map(|x| x + 1).unwrap_or(0), s[r.end..].find('\n').map(|x| r.end + x + 1).unwrap_or(s.len()))
}
fn ranges(s: &str, it: &Item, out: &mut Vec<(usize, usize)>) -> Result<(), String> {
    let lost = || "이 설정 파일의 적는 방식은 자동으로 지울 수 없습니다. 직접 지워 주세요".to_string();
    match it {
        // 머리([…])가 있는 표: 머리 줄부터 마지막 값 줄까지 (다음 표 위의 주석은 남음)
        Item::Table(t) if !t.is_dotted() && !t.is_implicit() => {
            out.push(lines(s, t.span().ok_or_else(lost)?));
            for (_, v) in t.iter() { if v.is_table() || v.is_array_of_tables() { ranges(s, v, out)?; } }
        }
        Item::Table(t) => { for (_, v) in t.iter() { ranges(s, v, out)?; } }
        Item::ArrayOfTables(a) => { for t in a.iter() { out.push(lines(s, t.span().ok_or_else(lost)?)); } }
        Item::Value(Value::InlineTable(t)) if t.is_dotted() => { for (_, v) in t.iter() { out.push(lines(s, v.span().ok_or_else(lost)?)); } }
        Item::Value(v) => out.push(lines(s, v.span().ok_or_else(lost)?)),
        Item::None => {}
    }
    Ok(())
}
/// pas 표를 뺌 (없으면 None)
pub fn remove(s: &str) -> Result<Option<String>, String> {
    let d = doc(s)?;
    let Some(it) = ours(&d)? else { return Ok(None) };
    let mut r = vec![];
    ranges(s, it, &mut r)?;
    r.sort();
    let mut merged: Vec<(usize, usize)> = vec![];
    for x in r { match merged.last_mut() { Some(l) if x.0 <= l.1 => l.1 = l.1.max(x.1), _ => merged.push(x) } }
    let mut out = s.to_string();
    for (a, b) in merged.into_iter().rev() {
        out.replace_range(a..b, "");
        // 넣을 때 더한 빈 줄
        let (head, rest) = out.split_at(a);
        if rest.is_empty() || rest.starts_with('\n') || rest.starts_with("\r\n") {
            if head.ends_with("\n\r\n") { out.replace_range(a - 2..a, ""); }
            else if head.ends_with("\n\n") { out.replace_range(a - 1..a, ""); }
        }
    }
    check(s, &out)?;
    Ok(Some(out))
}

fn canon_value(v: &Value, o: &mut String) {
    match v {
        Value::String(x) => o.push_str(&format!("{:?}", x.value())),
        Value::Integer(x) => o.push_str(&x.value().to_string()),
        Value::Float(x) => o.push_str(&format!("f{}", x.value().to_bits())),
        Value::Boolean(x) => o.push_str(&x.value().to_string()),
        Value::Datetime(x) => o.push_str(&x.value().to_string()),
        Value::Array(a) => { o.push('['); for x in a.iter() { canon_value(x, o); o.push(','); } o.push(']'); }
        Value::InlineTable(t) => canon_table(t, &[], o),
    }
}
fn canon_table(t: &dyn TableLike, skip: &[&str], o: &mut String) {
    let mut v: Vec<(String, String)> = vec![];
    for (k, it) in t.iter() {
        if skip.len() == 1 && k == skip[0] { continue; }
        let inside = skip.len() > 1 && k == skip[0];
        let sub: &[&str] = if inside { &skip[1..] } else { &[] };
        let mut x = String::new();
        match it {
            Item::Value(Value::InlineTable(t)) => canon_table(t, sub, &mut x),
            Item::Value(val) => canon_value(val, &mut x),
            Item::Table(t) => canon_table(t, sub, &mut x),
            Item::ArrayOfTables(a) => { for t in a.iter() { canon_table(t, &[], &mut x); } }
            Item::None => continue,
        }
        if inside && x == "{}" { continue; }
        v.push((k.to_string(), x));
    }
    v.sort();
    o.push('{');
    for (k, x) in v { o.push_str(&format!("{:?}:{},", k, x)); }
    o.push('}');
}
/// 우리 것을 뺀 나머지 내용 (비교용)
pub fn canon(s: &str) -> Result<String, String> {
    let d = doc(s)?;
    let mut o = String::new();
    canon_table(d.as_table(), &["mcp_servers", "pas"], &mut o);
    Ok(o)
}
/// 새 글이 읽히고, 우리 것 말고는 내용이 같은가
fn check(old: &str, new: &str) -> Result<(), String> {
    match (canon(old), canon(new)) {
        (Ok(a), Ok(b)) if a == b => Ok(()),
        _ => Err("이 설정 파일의 적는 방식은 자동으로 고칠 수 없습니다. 「넣을 글 복사」로 직접 넣어 주세요".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: &str = "C:\\Users\\김 작가\\AppData\\Local\\PAS\\pas.exe";
    #[test]
    fn add_then_remove_is_identity() {
        for s in ["", "model = \"x\"\n", "a = 1\r\nb = 2\r\n", "# 메모\n[mcp_servers.other]\ncommand=\"o\"\n# 끝 메모\n",
            "instructions = \"\"\"\n[mcp_servers.pas]\n이 글은 내 지침\n\"\"\"\nx = 1\n", "[[profiles]]\nn=1\n", "[mcp_servers]\n", "[mcp_servers.other]\ncommand=\"o\"\n[tail]\n"] {
            let a = set(s, P).unwrap_or_else(|e| panic!("{e}: {s:?}"));
            assert!(a.starts_with(s), "앞 글은 그대로: {a:?}");
            assert_eq!(get(&a).unwrap().unwrap().0, P);
            assert_eq!(remove(&a).unwrap().unwrap(), s, "넣은 것 {a:?}");
        }
    }
    #[test]
    fn every_spelling_changes_only_command() {
        for s in ["[mcp_servers.pas] # 내가 넣음\ncommand = \"old\"\n", "[ mcp_servers.pas ]\ncommand = \"old\"\n", "mcp_servers.pas.command = \"old\"\n",
            "[mcp_servers]\npas = { command = \"old\" }\n", "[mcp_servers.'pas']\ncommand=\"old\"\n",
            "[mcp_servers.pas]\r\ncommand = \"old\"\r\nargs = [\"mcp\", \"--폴더\", \"D:/내폴더\"]\r\nstartup_timeout_sec = 60\r\nenabled = false\r\n"] {
            let a = set(s, P).unwrap_or_else(|e| panic!("{e}: {s:?}"));
            assert_eq!(a, s.replace("\"old\"", &literal(P)), "command 값만 바뀜");
            assert_eq!(get(&a).unwrap().unwrap().0, P);
        }
    }
    #[test]
    fn remove_keeps_neighbours() {
        let s = "[mcp_servers.pas]\ncommand=\"old\"\n\n# 아래는 내 중요한 메모\n# 지우지 말 것\n[mcp_servers.other]\ncommand=\"o\"\n";
        let r = remove(s).unwrap().unwrap();
        assert!(r.contains("# 아래는 내 중요한 메모\n# 지우지 말 것\n[mcp_servers.other]"), "{r:?}");
        for s in ["mcp_servers.pas.command = \"old\"\nmcp_servers.pas.args = [\"mcp\"]\nx=1\n", "[mcp_servers]\npas = { command = \"old\" }\n", "[mcp_servers.pas]\ncommand=\"o\"\n[mcp_servers.pas.env]\nA=\"1\"\n[[t]]\nn=1\n"] {
            let r = remove(s).unwrap().unwrap();
            assert!(get(&r).unwrap().is_none(), "{r:?}");
        }
    }
    #[test]
    fn refuses_what_it_cannot_edit() {
        assert!(set("mcp_servers = { other = { command = \"o\" } }\n", P).is_err());
        assert!(set("x = \n", P).unwrap_err().contains("1번째 줄"));
        assert!(set("[mcp_servers.pas]\nargs=[]\n", P).is_err());
    }
}
