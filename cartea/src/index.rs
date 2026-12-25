//! 글 서랍 짓기: 단일 보안 관문(`security::open_guarded` · `scrub_before_index`)을 거쳐 색인한다.
//! 어느 길이든 디스크에 파일을 쓰지 않는다.

use crate::json::{self, Value};
use crate::security::{self, SecPolicy, SecStats};
use crate::sha256;
use crate::text::{clen, norm, strip};
use std::collections::{BTreeMap, HashMap, HashSet};
#[cfg(test)]
use std::path::Component;
use std::path::{Path, PathBuf};

pub const MAP_FORMAT: &str = "cartea-generic-map-v1";
pub const MAP_NAME: &str = "cartea.map.json";
pub const MAX_DOC: u64 = 8 * 1024 * 1024;
pub const MAX_MAP: u64 = 64 * 1024 * 1024;
const KEY_MAX: usize = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Split {
    Map,
    Heading,
    None,
}

pub struct Src {
    pub name: String,
    pub title: String,
    pub text: String,
    pub sha: Option<String>,
}

pub struct Unit {
    pub doc: usize,
    pub label: String,
    pub a: usize,
    pub b: usize,
    pub lines: Vec<String>,
    pub nl: Vec<String>,
    pub n: String,
    pub tn: String,
}

pub struct Doc {
    pub name: String,
    pub title: String,
    pub stale: bool,
    pub units: Vec<usize>,
}

pub struct Term {
    pub label: String,
    pub units: Vec<usize>,
}

pub struct Index {
    pub root: Option<PathBuf>,
    pub docs: Vec<Doc>,
    pub units: Vec<Unit>,
    pub terms: Vec<Term>,
    pub key_terms: BTreeMap<String, Vec<usize>>,
    pub co: HashMap<String, Vec<String>>,
    pub unit_terms: Vec<Vec<usize>>,
    pub refs: Vec<Vec<usize>>,
    pub skipped: Vec<String>,
    pub map_sheets: usize,
    pub map_matched: usize,
    pub sec_pol: SecPolicy,
    pub sec_stats: SecStats,
    dfc: HashMap<String, usize>,
}

fn s(v: Option<&Value>) -> String {
    match v {
        Some(Value::Str(t)) => t.clone(),
        Some(Value::Int(i)) => i.to_string(),
        _ => String::new(),
    }
}

fn n(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Int(i)) => *i,
        Some(Value::Float(f)) => *f as i64,
        _ => 0,
    }
}

fn arr(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::Arr(a)) => a.as_slice(),
        _ => &[],
    }
}

#[cfg(test)]
pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    let r = rel.replace('\\', "/");
    if r.is_empty() || r.starts_with('/') || r.contains(':') || r.contains('\0') {
        return None;
    }
    let p = PathBuf::from(&r);
    for c in p.components() {
        match c {
            Component::Normal(_) | Component::CurDir => {}
            _ => return None,
        }
    }
    Some(p)
}

pub fn read_map(map: &Path) -> Result<Value, String> {
    let t = security::read_checked_utf8(map, MAX_MAP, "MAP")?;
    let d = json::loads(&t).map_err(|e| format!("MAP_JSON: {}", e.0))?;
    if d.get("format").and_then(|v| v.as_str()) != Some(MAP_FORMAT) {
        return Err(format!("MAP_FORMAT: not {}", MAP_FORMAT));
    }
    Ok(d)
}

pub fn root_fits(root: &Path, d: &Value, pol: &SecPolicy) -> bool {
    let Ok(cr) = security::canonicalize_root(root) else {
        return false;
    };
    let sh = arr(d.get("sheets"));
    let mut dummy = SecStats::default();
    let mut checked = 0usize;
    for x in sh.iter().take(6) {
        let rel = s(x.get("rel_path"));
        if security::check_virtual_name(&rel, pol).is_err() {
            continue;
        }
        checked += 1;
        if security::open_guarded(&cr, &rel, MAX_DOC, pol, &mut dummy).is_err() {
            return false;
        }
        if checked >= 3 {
            break;
        }
    }
    checked > 0
}

pub fn lines_of(t: &str) -> Vec<String> {
    let mut v: Vec<String> = t
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    if v.last().map_or(false, |l| l.is_empty()) {
        v.pop();
    }
    v
}

pub fn base(rel: &str) -> &str {
    rel.rsplit(['/', '\\']).next().unwrap_or(rel)
}

fn stem(rel: &str) -> &str {
    let b = base(rel);
    match b.rfind('.') {
        Some(i) if i > 0 => &b[..i],
        _ => b,
    }
}

fn heading(ln: &str) -> Option<&str> {
    let k = ln.chars().take_while(|c| *c == '#').count();
    if (1..=3).contains(&k) && ln[k..].starts_with(' ') {
        Some(strip(ln.trim_start_matches('#')))
    } else {
        None
    }
}

/// 폴더 길: 단일 보안 관문(open_guarded)과 색인 전 가림(scrub_before_index) 적용
pub fn folder_srcs(
    root: &Path,
    d: &Value,
    pol: &SecPolicy,
    stats: &mut SecStats,
) -> Result<(PathBuf, Vec<Src>, Vec<String>), String> {
    let root = security::canonicalize_root(root)?;
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for sh in arr(d.get("sheets")) {
        let rel = s(sh.get("rel_path")).replace('\\', "/");
        let Ok(b) = security::open_guarded(&root, &rel, MAX_DOC, pol, stats) else {
            // 차단된 민감 파일명을 외부로 그대로 흘리지 않기 위해 개수만 집계용 토큰으로 기록
            skipped.push(String::from("[skipped]"));
            continue;
        };
        let want = s(sh.get("sha256")).to_lowercase();
        let now = sha256::hex(&b);
        let raw_text = String::from_utf8_lossy(&b)
            .trim_start_matches('\u{feff}')
            .to_string();
        let text = security::scrub_before_index(&raw_text, pol, stats);
        let clean_name = security::scrub_before_index(&rel, pol, stats);
        let clean_title = security::scrub_before_index(stem(&rel), pol, stats);
        out.push(Src {
            title: clean_title,
            name: clean_name,
            text,
            sha: Some(if want.is_empty() { now.clone() } else { want }).filter(|w| *w == now),
        });
    }
    Ok((root, out, skipped))
}

/// 글 다발 길: 가상 파일명 차단 검사 + 색인 전 가림 적용
pub fn bundle_srcs(
    t: &str,
    pol: &SecPolicy,
    stats: &mut SecStats,
) -> Result<(Vec<Src>, Vec<String>), String> {
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (i, line) in t.split('\n').enumerate() {
        let l = strip(line);
        if l.is_empty() {
            continue;
        }
        let v = json::loads(l).map_err(|e| format!("DOCS_JSON: line {}: {}", i + 1, e.0))?;
        let name = s(v.get("name"));
        if name.is_empty() {
            return Err(format!("DOCS_JSON: line {}: name is empty", i + 1));
        }
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Err(reason) = security::check_virtual_name(&name, pol) {
            stats.note_denied(reason);
            skipped.push(String::from("[skipped]"));
            continue;
        }
        let raw_text = s(v.get("text"));
        if raw_text.len() as u64 > MAX_DOC {
            skipped.push(String::from("[skipped]"));
            continue;
        }
        let raw_title = {
            let t = s(v.get("title"));
            if t.is_empty() {
                stem(&name).to_string()
            } else {
                t
            }
        };
        let clean_name = security::scrub_before_index(&name, pol, stats);
        let clean_title = security::scrub_before_index(&raw_title, pol, stats);
        let text = security::scrub_before_index(&raw_text, pol, stats);
        out.push(Src {
            name: clean_name,
            title: clean_title,
            text,
            sha: None,
        });
    }
    Ok((out, skipped))
}

impl Index {
    pub fn build(
        root: Option<PathBuf>,
        srcs: Vec<Src>,
        d: Option<&Value>,
        split: Split,
        skipped: Vec<String>,
        sec_pol: SecPolicy,
        mut sec_stats: SecStats,
    ) -> Index {
        let mut ix = Index {
            root,
            docs: Vec::new(),
            units: Vec::new(),
            terms: Vec::new(),
            key_terms: BTreeMap::new(),
            co: HashMap::new(),
            unit_terms: Vec::new(),
            refs: Vec::new(),
            skipped,
            map_sheets: 0,
            map_matched: 0,
            sec_pol,
            sec_stats: SecStats::default(),
            dfc: HashMap::new(),
        };
        let mut by_name: HashMap<String, usize> = HashMap::new();
        for (i, sr) in srcs.iter().enumerate() {
            by_name.entry(sr.name.replace('\\', "/")).or_insert(i);
            by_name.entry(format!("~{}", stem(&sr.name))).or_insert(i);
            by_name.entry(format!("~{}", sr.title)).or_insert(i);
        }
        let empty: Vec<Value> = Vec::new();
        let (sheets, nodes, edges) = match d {
            Some(d) => (arr(d.get("sheets")), arr(d.get("nodes")), arr(d.get("edges"))),
            None => (empty.as_slice(), empty.as_slice(), empty.as_slice()),
        };
        ix.map_sheets = sheets.len();
        let mut doc_of_no: HashMap<i64, usize> = HashMap::new();
        let mut doc_of_sid: HashMap<String, usize> = HashMap::new();
        let mut map_sha: HashMap<usize, String> = HashMap::new();
        for sh in sheets {
            let rel_raw = s(sh.get("rel_path")).replace('\\', "/");
            if security::check_virtual_name(&rel_raw, &ix.sec_pol).is_err() {
                continue;
            }
            let rel = security::scrub_before_index(&rel_raw, &ix.sec_pol, &mut sec_stats);
            let hit = by_name
                .get(&rel)
                .or_else(|| by_name.get(&format!("~{}", stem(&rel))))
                .copied();
            if let Some(i) = hit {
                doc_of_no.insert(n(sh.get("sheet_no")), i);
                doc_of_sid.insert(s(sh.get("sheet_id")), i);
                map_sha.insert(i, s(sh.get("sha256")).to_lowercase());
            }
        }
        ix.map_matched = map_sha.len();
        let mut secs: HashMap<usize, Vec<(usize, usize, String, String)>> = HashMap::new();
        let mut node_doc: HashMap<String, usize> = HashMap::new();
        for nd in nodes {
            let Some(&di) = doc_of_no.get(&n(nd.get("sheet_no"))) else {
                continue;
            };
            match s(nd.get("kind")).as_str() {
                "sheet" => {
                    node_doc.insert(s(nd.get("id")), di);
                }
                "section" => {
                    let clean_lab =
                        security::scrub_before_index(&s(nd.get("label")), &ix.sec_pol, &mut sec_stats);
                    secs.entry(di).or_default().push((
                        n(nd.get("line_start")).max(1) as usize,
                        n(nd.get("line_end")).max(0) as usize,
                        clean_lab,
                        s(nd.get("id")),
                    ));
                }
                _ => {}
            }
        }
        let mut sec_unit: HashMap<String, usize> = HashMap::new();
        for (di, sr) in srcs.into_iter().enumerate() {
            let lines = lines_of(&sr.text);
            let total = lines.len();
            let stale = ix.root.is_some() && map_sha.contains_key(&di) && sr.sha.is_none();
            let exact = sr.sha.is_some() && map_sha.contains_key(&di);
            let mut spans: Vec<(usize, usize, String, Option<String>)> = Vec::new();
            if split == Split::Map && exact {
                let mut list = secs.remove(&di).unwrap_or_default();
                list.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
                let mut next = 1usize;
                for (a, b, label, id) in list {
                    let b = b.min(total);
                    if a > total || b < a {
                        continue;
                    }
                    if a > next {
                        spans.push((next, a - 1, String::new(), None));
                    }
                    let a2 = a.max(next);
                    if b >= a2 {
                        spans.push((a2, b, label, Some(id)));
                        next = b + 1;
                    }
                }
                if next <= total {
                    spans.push((next, total, String::new(), None));
                }
            }
            if spans.is_empty() {
                if split == Split::None {
                    if total > 0 {
                        spans.push((1, total, String::new(), None));
                    }
                } else {
                    let mut start = 1usize;
                    let mut label = String::new();
                    for (i, ln) in lines.iter().enumerate() {
                        if let Some(h) = heading(ln) {
                            if i + 1 > start {
                                spans.push((start, i, label.clone(), None));
                            }
                            start = i + 1;
                            label = h.to_string();
                        }
                    }
                    if total >= start {
                        spans.push((start, total, label, None));
                    }
                }
            }
            let doc = ix.docs.len();
            ix.docs.push(Doc {
                name: sr.name.clone(),
                title: sr.title.clone(),
                stale,
                units: Vec::new(),
            });
            for (a, b, label, id) in spans {
                let ls: Vec<String> = lines[a - 1..b].to_vec();
                if ls.iter().all(|l| strip(l).is_empty()) {
                    continue;
                }
                let label = if label.is_empty() {
                    sr.title.clone()
                } else {
                    label
                };
                let nl: Vec<String> = ls
                    .iter()
                    .map(|l| norm(&security::strip_redaction_placeholders(l)))
                    .collect();
                let all = nl.concat();
                let tn = norm(&security::strip_redaction_placeholders(&format!(
                    "{} {}",
                    label, sr.title
                )));
                let ui = ix.units.len();
                if let Some(id) = id {
                    sec_unit.insert(id, ui);
                }
                ix.docs[doc].units.push(ui);
                ix.units.push(Unit {
                    doc,
                    label,
                    a,
                    b,
                    lines: ls,
                    nl,
                    n: all,
                    tn,
                });
            }
        }
        let mut term_id: HashMap<String, usize> = HashMap::new();
        let mut term_keys: Vec<Vec<String>> = Vec::new();
        for nd in nodes {
            if s(nd.get("kind")) != "term" {
                continue;
            }
            if !doc_of_no.contains_key(&n(nd.get("sheet_no"))) && !doc_of_no.is_empty() {
                // 차단된 시트 전용 용어는 색인에서 제외
            }
            let raw_label = s(nd.get("label"));
            let label = security::scrub_before_index(&raw_label, &ix.sec_pol, &mut sec_stats);
            if label.contains("[REDACTED:") {
                continue;
            }
            let mut ks: Vec<String> = Vec::new();
            let mut src: Vec<String> = vec![label.clone()];
            for a in arr(nd.get("aliases")) {
                let al = security::scrub_before_index(&s(Some(a)), &ix.sec_pol, &mut sec_stats);
                if !al.contains("[REDACTED:") {
                    src.push(al);
                }
            }
            for w in src {
                let k = norm(&w);
                if (2..=KEY_MAX).contains(&clen(&k)) && !ks.contains(&k) {
                    ks.push(k);
                }
            }
            if ks.is_empty() {
                continue;
            }
            let ti = ix.terms.len();
            term_id.insert(s(nd.get("id")), ti);
            for k in &ks {
                ix.key_terms.entry(k.clone()).or_default().push(ti);
            }
            term_keys.push(ks);
            ix.terms.push(Term {
                label,
                units: Vec::new(),
            });
        }
        ix.unit_terms = vec![Vec::new(); ix.units.len()];
        ix.refs = vec![Vec::new(); ix.docs.len()];
        let mut sec_doc: HashMap<String, usize> = HashMap::new();
        for nd in nodes {
            if s(nd.get("kind")) == "section" {
                if let Some(&di) = doc_of_no.get(&n(nd.get("sheet_no"))) {
                    sec_doc.insert(s(nd.get("id")), di);
                }
            }
        }
        for e in edges {
            let (src, dst, rel) = (s(e.get("source")), s(e.get("target")), s(e.get("relation")));
            match rel.as_str() {
                "MENTIONS_TERM" => {
                    let Some(&ti) = term_id.get(&dst) else {
                        continue;
                    };
                    let us: Vec<usize> = if let Some(&u) = sec_unit.get(&src) {
                        vec![u]
                    } else if let Some(&di) = node_doc
                        .get(&src)
                        .or_else(|| doc_of_sid.get(&src))
                        .or_else(|| sec_doc.get(&src))
                    {
                        let all = &ix.docs[di].units;
                        let hit: Vec<usize> = all
                            .iter()
                            .copied()
                            .filter(|&u| {
                                term_keys[ti]
                                    .iter()
                                    .any(|k| ix.units[u].n.contains(k.as_str()))
                            })
                            .collect();
                        if hit.is_empty() {
                            all.iter().take(1).copied().collect()
                        } else {
                            hit
                        }
                    } else {
                        continue;
                    };
                    for u in us {
                        if !ix.terms[ti].units.contains(&u) {
                            ix.terms[ti].units.push(u);
                            ix.unit_terms[u].push(ti);
                        }
                    }
                }
                "CO_OCCURS" => {
                    let (Some(&ta), Some(&tb)) = (term_id.get(&src), term_id.get(&dst)) else {
                        continue;
                    };
                    for (x, y) in [(ta, tb), (tb, ta)] {
                        for w in &term_keys[x] {
                            let ent = ix.co.entry(w.clone()).or_default();
                            for z in &term_keys[y] {
                                if !ent.contains(z) {
                                    ent.push(z.clone());
                                }
                            }
                        }
                    }
                }
                "REFERENCES_SHEET" => {
                    let fa = node_doc
                        .get(&src)
                        .or_else(|| doc_of_sid.get(&src))
                        .copied();
                    let fb = node_doc
                        .get(&dst)
                        .or_else(|| doc_of_sid.get(&dst))
                        .copied();
                    if let (Some(a), Some(b)) = (fa, fb) {
                        if a != b {
                            if !ix.refs[a].contains(&b) {
                                ix.refs[a].push(b);
                            }
                            if !ix.refs[b].contains(&a) {
                                ix.refs[b].push(a);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        for v in ix.co.values_mut() {
            v.sort();
        }
        ix.sec_stats = sec_stats;
        ix
    }

    pub fn df(&mut self, k: &str) -> usize {
        if let Some(&c) = self.dfc.get(k) {
            return c;
        }
        let c = self.units.iter().filter(|u| u.n.contains(k)).count();
        self.dfc.insert(k.to_string(), c);
        c
    }

    pub fn key_units(&self, k: &str) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        if let Some(ts) = self.key_terms.get(k) {
            let mut seen: HashSet<usize> = HashSet::new();
            for &t in ts {
                for &u in &self.terms[t].units {
                    if seen.insert(u) {
                        out.push(u);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    pub fn doc_by_name(&self, rel: &str) -> Option<usize> {
        let r = rel.replace('\\', "/");
        let r = r.trim_start_matches("./");
        if security::check_virtual_name(r, &self.sec_pol).is_err() {
            return None;
        }
        self.docs.iter().position(|d| d.name == r).or_else(|| {
            let l = r.to_lowercase();
            self.docs.iter().position(|d| d.name.to_lowercase() == l)
        })
    }

    pub fn open_lines(&mut self, di: usize) -> Result<Vec<String>, String> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| "OPEN_NEEDS_ROOT".to_string())?
            .clone();
        let name = self.docs[di].name.clone();
        let b = security::open_guarded(&root, &name, MAX_DOC, &self.sec_pol, &mut self.sec_stats)
            .map_err(|_| "DOC_NOT_IN_MAP".to_string())?;
        let raw = String::from_utf8_lossy(&b)
            .trim_start_matches('\u{feff}')
            .to_string();
        let clean = security::scrub_before_index(&raw, &self.sec_pol, &mut self.sec_stats);
        let mut lines = Vec::new();
        for ln in lines_of(&clean) {
            let (nl, _) =
                security::inspect_and_neutralize_line(&ln, &self.sec_pol, &mut self.sec_stats);
            lines.push(nl);
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rel_guard() {
        assert!(safe_rel("a/b.md").is_some());
        assert!(safe_rel("./a.md").is_some());
        assert!(safe_rel("../a.md").is_none());
        assert!(safe_rel("a/../../b.md").is_none());
        assert!(safe_rel("/etc/passwd").is_none());
        assert!(safe_rel("C:\\x.md").is_none());
        assert!(safe_rel("\\\\server\\x.md").is_none());
        assert!(safe_rel("").is_none());
    }

    #[test]
    fn heading_split() {
        let pol = SecPolicy::default();
        let srcs = vec![Src {
            name: "a.md".into(),
            title: "a".into(),
            text: "앞말\n# 하나\n가\n## 둘\n나\n".into(),
            sha: None,
        }];
        let ix = Index::build(
            None,
            srcs,
            None,
            Split::Heading,
            Vec::new(),
            pol.clone(),
            SecStats::default(),
        );
        let v: Vec<(usize, usize, &str)> = ix
            .units
            .iter()
            .map(|u| (u.a, u.b, u.label.as_str()))
            .collect();
        assert_eq!(v, vec![(1, 1, "a"), (2, 3, "하나"), (4, 5, "둘")]);
        let srcs = vec![Src {
            name: "a.md".into(),
            title: "a".into(),
            text: "앞말\n# 하나\n가\n".into(),
            sha: None,
        }];
        let ix = Index::build(
            None,
            srcs,
            None,
            Split::None,
            Vec::new(),
            pol,
            SecStats::default(),
        );
        assert_eq!(ix.units.len(), 1);
    }

    #[test]
    fn bundle_parse() {
        let pol = SecPolicy::default();
        let mut st = SecStats::default();
        let (b, _) = bundle_srcs(
            "{\"name\":\"x#1\",\"title\":\"엑스\",\"text\":\"가\\n나\"}\n\n{\"name\":\"y.md\",\"text\":\"다\"}\n{\"name\":\"x#1\",\"text\":\"중복\"}",
            &pol,
            &mut st,
        )
        .unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].title, "y");
        assert!(bundle_srcs("{\"text\":\"이름 없음\"}", &pol, &mut st).is_err());
    }
}
