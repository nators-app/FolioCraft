//! 찾기 — 낱말 다발 → 마디(소제목 줄 범위) 점수.
//! Cartea 기본 찾기 셈: 줄 점수 · 마디 점수 · 지도 낱말 · 드문 낱말 · 물음 마디마다 — 다섯 길의 차례를 합친다(RRF).
//! AI 를 부르지 않는다.

use crate::index::Index;
use crate::text::{clen, is_digit_u, is_hangul, is_space, norm, strip, take};
use std::collections::{HashMap, HashSet};

const MAP_COMMON: f64 = 0.3;
const RARE_DF: usize = 3;
const DEPTH: usize = 30;
const NEAR_TERM_MAX: usize = 5;

// ───────── 물음 → 낱말 ─────────
const PARTICLES: [&str; 29] = [
    "으로", "에서", "에게", "한테", "까지", "부터", "처럼", "이나", "하고", "이랑", "랑", "은", "는", "이", "가", "을", "를", "에", "의", "도", "로", "와", "과", "만", "야", "지", "고", "서", "요",
];
const ENDINGS: [&str; 45] = [
    "했었지", "했었어", "했었", "했지", "했어", "했던", "했다", "했고", "하는", "하면", "하고", "하려", "하게", "해야", "해서", "이었지", "이었어", "이었", "였지", "였어", "였던", "였", "었지", "었어", "었던", "었", "됐어", "됐지", "됐던", "되는",
    "되면", "인가", "일까", "이라고", "라고", "이야", "이에요", "어요", "에요", "예요", "니까", "는지", "은지", "던", "된",
];
const STOP: [&str; 30] = [
    "그리고", "그럼", "근데", "어떻게", "무슨", "뭐야", "뭐였지", "뭐였어", "몇이었지", "있었지", "했지", "했어", "있어", "거야", "거였지", "이거", "그거", "저거", "우리", "내가", "네가", "작가", "얼마", "언제", "어디", "누가", "했잖아", "있잖아", "말이", "이제",
];
const STOP_EN: [&str; 24] = ["the", "and", "for", "with", "what", "where", "which", "how", "does", "did", "is", "are", "was", "were", "this", "that", "from", "into", "about", "when", "who", "why", "can", "of"];

fn is_stop(w: &str) -> bool {
    STOP.contains(&w) || STOP_EN.contains(&w.to_lowercase().as_str())
}

/// 맨 왼쪽에서 시작해 끝까지 닿는 꼬리 하나를 뗌
fn cut_tail(w: &str, set: &[&str]) -> String {
    for (i, _) in w.char_indices() {
        let t = &w[i..];
        if set.iter().any(|x| *x == t) {
            return w[..i].to_string();
        }
    }
    w.to_string()
}

fn has_hangul(w: &str) -> bool {
    w.chars().any(is_hangul)
}

fn ends_hangul(w: &str) -> bool {
    w.chars().last().map_or(false, is_hangul)
}

/// [가-힣A-Za-z0-9_\-\.]+
fn words(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in q.chars() {
        if is_hangul(c) || c.is_alphanumeric() || c == '_' || c == '-' || c == '.' {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn drop_last(w: &str) -> String {
    take(w, clen(w).saturating_sub(1))
}

pub struct Terms {
    pub terms: Vec<String>,
    pub unknown: Vec<String>,
}

pub fn terms_from(q: &str, ix: &mut Index) -> Terms {
    let raw: Vec<String> = words(q).into_iter().map(|w| w.trim_matches(['.', '-']).to_string()).collect();
    let mut base = Vec::new();
    for w in raw {
        let mut w2 = if has_hangul(&w) { cut_tail(&w, &PARTICLES) } else { w.clone() };
        if has_hangul(&w2) {
            let w3 = cut_tail(&w2, &ENDINGS);
            if clen(&w3) >= 2 {
                w2 = w3;
            }
        }
        base.push(w2);
    }
    let mut stems = Vec::new();
    for w in &base {
        if ends_hangul(w) && clen(w) >= 2 {
            let last = w.chars().last().unwrap();
            let c = last as u32 - 0xAC00;
            let jong = c % 28;
            if w.ends_with('해') {
                stems.push(format!("{}하", drop_last(w)));
            } else if matches!(jong, 4 | 8 | 16 | 17) {
                stems.push(format!("{}{}", drop_last(w), char::from_u32(0xAC00 + c - jong).unwrap()));
            } else if "아어기지고는은을서".contains(last) && clen(w) >= 3 {
                stems.push(drop_last(w));
            }
        }
    }
    let mut unknown = Vec::new();
    for w in &base {
        if clen(w) >= 2 && !is_stop(w) && ix.df(&norm(w)) == 0 && !unknown.contains(w) {
            unknown.push(w.clone());
        }
    }
    let mut out: Vec<String> = Vec::new();
    let put = |t: String, out: &mut Vec<String>| {
        if clen(&t) >= 2 && !is_stop(&t) && !out.contains(&t) {
            out.push(t);
        }
    };
    for w in &base {
        let mut w = w.clone();
        if clen(&w) >= 3 && ends_hangul(&w) && ix.df(&norm(&w)) == 0 {
            for l in (2..clen(&w)).rev() {
                let pre = take(&w, l);
                if ix.df(&norm(&pre)) > 0 {
                    w = pre;
                    break;
                }
            }
        }
        put(w, &mut out);
    }
    for w in stems {
        if clen(&w) >= 2 && ix.df(&norm(&w)) > 0 {
            put(w, &mut out);
        }
    }
    for i in 0..base.len().saturating_sub(1) {
        let (a, b) = (&base[i], &base[i + 1]);
        if !a.is_empty() && !b.is_empty() && !is_stop(a) && !is_stop(b) {
            let ab = format!("{}{}", a, b);
            if ix.df(&norm(&ab)) > 0 {
                put(ab, &mut out);
            }
        }
    }
    for i in 0..base.len().saturating_sub(2) {
        let (a, b, c) = (&base[i], &base[i + 1], &base[i + 2]);
        if ![a, b, c].iter().any(|x| x.is_empty() || is_stop(x)) {
            let abc = format!("{}{}{}", a, b, c);
            if clen(&abc) >= 4 && ix.df(&norm(&abc)) > 0 {
                put(abc, &mut out);
            }
        }
    }
    Terms { terms: out, unknown }
}

fn bigrams(s: &str) -> HashSet<(char, char)> {
    let cs: Vec<char> = s.chars().collect();
    cs.windows(2).map(|w| (w[0], w[1])).collect()
}

/// 마디마다 점수 — line: 가장 좋은 세 줄 창 / 그 밖: 마디 전체
fn ranked(ix: &mut Index, terms: &[String], line_mode: bool, top: usize, num_q: bool) -> Vec<usize> {
    let mut keys: Vec<String> = Vec::new();
    for t in terms {
        let k = norm(t);
        if clen(&k) >= 2 && !keys.contains(&k) {
            keys.push(k);
        }
    }
    if keys.is_empty() {
        return Vec::new();
    }
    let n = ix.units.len();
    let idf: Vec<(f64, usize)> = keys
        .iter()
        .map(|k| {
            let df = ix.df(k);
            (((n + 1) as f64 / (df as f64 + 0.5)).ln(), df)
        })
        .collect();
    let mut kb: Vec<Option<HashSet<(char, char)>>> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        kb.push(if clen(k) >= 4 && idf[i].1 == 0 { Some(bigrams(k)) } else { None });
    }
    let mut scores: Vec<(f64, usize)> = Vec::new();
    for (ui, u) in ix.units.iter().enumerate() {
        let (mut sc, mut hit) = (0.0f64, 0usize);
        let mut ubg: Option<HashSet<(char, char)>> = None;
        for (ki, k) in keys.iter().enumerate() {
            let (w, _) = idf[ki];
            let c = u.n.matches(k.as_str()).count();
            if c > 0 {
                sc += w * (1.0 + (c as f64).ln());
                hit += 1;
                if u.tn.contains(k.as_str()) {
                    sc += w;
                }
            } else if let Some(b) = &kb[ki] {
                let ub = ubg.get_or_insert_with(|| bigrams(&u.n));
                let r = b.iter().filter(|x| ub.contains(x)).count() as f64 / b.len().max(1) as f64;
                if r >= 0.75 {
                    sc += 0.4 * r * ((n + 1) as f64).ln();
                }
            }
        }
        if sc <= 0.0 {
            continue;
        }
        if line_mode {
            let present: Vec<(&String, f64)> = keys.iter().enumerate().filter(|(_, k)| u.n.contains(k.as_str())).map(|(i, k)| (k, idf[i].0)).collect();
            let mut best = 0.0f64;
            let l = &u.nl;
            for i in 0..l.len() {
                if !present.iter().any(|(k, _)| l[i].contains(k.as_str())) {
                    continue;
                }
                let mut win = String::new();
                if i > 0 {
                    win.push_str(&l[i - 1]);
                }
                win.push_str(&l[i]);
                if i + 1 < l.len() {
                    win.push_str(&l[i + 1]);
                }
                let got: Vec<f64> = present.iter().filter(|(k, _)| win.contains(k.as_str())).map(|(_, w)| *w).collect();
                let mut v = got.iter().sum::<f64>() * (1.0 + 0.5 * got.len() as f64);
                if num_q && win.chars().any(is_digit_u) {
                    v *= 1.25;
                }
                if v > best {
                    best = v;
                }
            }
            scores.push((best + 0.15 * sc, ui));
        } else {
            scores.push((sc * (1.0 + 0.35 * hit as f64), ui));
        }
    }
    scores.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    scores.truncate(top);
    scores.into_iter().map(|x| x.1).collect()
}

fn rare_round(ix: &mut Index, terms: &[String], top: usize) -> Vec<usize> {
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for t in terms {
        let k = norm(t);
        if clen(&k) < 2 {
            continue;
        }
        let df = ix.df(&k);
        if (1..=RARE_DF).contains(&df) {
            for (ui, u) in ix.units.iter().enumerate() {
                if u.n.contains(k.as_str()) {
                    match hits.iter_mut().find(|x| x.0 == ui) {
                        Some(x) => x.1 += 1,
                        None => hits.push((ui, 1)),
                    }
                }
            }
        }
    }
    hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    hits.truncate(top);
    hits.into_iter().map(|x| x.0).collect()
}

pub fn map_cap(ix: &Index) -> usize {
    3usize.max((ix.units.len() as f64 * MAP_COMMON) as usize)
}

/// 지도 길 — 물음에 지도 낱말이 있으면 그 말이 나온 마디(드문 말일수록 무겁게), 같이 나온 말의 마디(절반 무게)
fn map_round(ix: &Index, question: &str, terms: &[String]) -> Vec<usize> {
    if ix.key_terms.is_empty() {
        return Vec::new();
    }
    let nq = norm(question);
    let qs: HashSet<String> = terms.iter().map(|t| norm(t)).collect();
    let cap = map_cap(ix);
    let mut hit: Vec<(String, Vec<usize>)> = Vec::new();
    for k in ix.key_terms.keys() {
        if clen(k) >= 2 && (qs.contains(k) || (clen(k) >= 3 && nq.contains(k.as_str()))) {
            let us = ix.key_units(k);
            if !us.is_empty() && us.len() <= cap {
                hit.push((k.clone(), us));
            }
        }
    }
    if hit.is_empty() {
        return Vec::new();
    }
    let mut sc: HashMap<usize, f64> = HashMap::new();
    for (_, us) in &hit {
        for &u in us {
            *sc.entry(u).or_default() += 1.0 / us.len() as f64;
        }
    }
    let hit_words: HashSet<&String> = hit.iter().map(|x| &x.0).collect();
    for (k, _) in &hit {
        let Some(cw) = ix.co.get(k) else { continue };
        for w in cw {
            if hit_words.contains(w) {
                continue;
            }
            let us = ix.key_units(w);
            if us.is_empty() || us.len() > cap {
                continue;
            }
            for &u in &us {
                *sc.entry(u).or_default() += 0.5 / us.len() as f64 / cw.len().max(1) as f64;
            }
        }
    }
    let mut v: Vec<(usize, f64)> = sc.into_iter().collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    v.into_iter().take(DEPTH).map(|x| x.0).collect()
}

/// 물음을 마디로: [?？.!,] · 「그리고 · 그럼 · 그런데 · 근데 · 또 · 아니면」 · 「면서 」 · 「는데 」
fn clauses(q: &str) -> Vec<String> {
    let cs: Vec<char> = q.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    let at = |i: usize, s: &str| -> bool {
        let p: Vec<char> = s.chars().collect();
        i + p.len() <= cs.len() && cs[i..i + p.len()] == p[..]
    };
    while i < cs.len() {
        let c = cs[i];
        let mut m = 0;
        if "?？.!,".contains(c) {
            m = 1;
        } else if is_space(c) {
            for w in ["그리고", "그럼", "그런데", "근데", "또", "아니면"] {
                let l = w.chars().count();
                if at(i + 1, w) && i + 1 + l < cs.len() && is_space(cs[i + 1 + l]) {
                    m = l + 2;
                    break;
                }
            }
        } else if (at(i, "면서") || at(i, "는데")) && i + 2 < cs.len() && is_space(cs[i + 2]) {
            m = 3;
        }
        if m > 0 {
            out.push(std::mem::take(&mut cur));
            i += m;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    out.push(cur);
    out
}

pub struct Found {
    pub order: Vec<(usize, f64)>,
    pub terms: Vec<String>,
    pub unknown: Vec<String>,
}

/// 다섯 길을 합침 (RRF)
pub fn find(ix: &mut Index, question: &str, n: usize) -> Found {
    let t = terms_from(question, ix);
    let num_q = question.contains('몇') || question.contains("얼마") || question.to_lowercase().contains("how many");
    let mut lists: Vec<Vec<usize>> = vec![ranked(ix, &t.terms, true, DEPTH, num_q), ranked(ix, &t.terms, false, DEPTH, num_q)];
    let ml = map_round(ix, question, &t.terms);
    if !ml.is_empty() {
        lists.push(ml);
    }
    let rare: Vec<String> = t.terms.iter().filter(|w| (1..=RARE_DF).contains(&ix.df(&norm(w)))).cloned().collect();
    if !rare.is_empty() {
        lists.push(rare_round(ix, &rare, DEPTH));
    }
    let parts: Vec<String> = clauses(question).into_iter().filter(|p| clen(strip(p)) >= 6).collect();
    if parts.len() >= 2 {
        for p in &parts {
            let pt = terms_from(p, ix).terms;
            if pt.len() >= 2 {
                lists.push(ranked(ix, &pt, true, 12, num_q));
            }
        }
    }
    let mut sc: HashMap<usize, f64> = HashMap::new();
    for l in &lists {
        for (r, &u) in l.iter().enumerate() {
            *sc.entry(u).or_default() += 1.0 / (8 + r) as f64;
        }
    }
    let mut v: Vec<(usize, f64)> = sc.into_iter().collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    v.truncate(n);
    Found { order: v, terms: t.terms, unknown: t.unknown }
}

/// 마디에 든 물음 낱말
pub fn matched(ix: &Index, u: usize, terms: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in terms {
        let k = norm(t);
        if clen(&k) >= 2 && ix.units[u].n.contains(k.as_str()) && !out.contains(t) {
            out.push(t.clone());
        }
    }
    out
}

pub enum Via {
    Ref,
    Term(String),
}

/// 이웃 — 키워드가 직접 없어도 같이 볼 마디 (다른 문서만):
///  ① 문서가 서로 가리킴 — 그 문서에서 물음 낱말이 든 마디가 있을 때만
///  ② 드문 지도 낱말(마디 NEAR_TERM_MAX 곳 안)을 같이 가짐
pub fn near(ix: &Index, u: usize, hits: &HashSet<usize>, terms: &[String], k: usize) -> Vec<(usize, Via)> {
    if k == 0 {
        return Vec::new();
    }
    let mut out: Vec<(usize, Via)> = Vec::new();
    let mut used: HashSet<usize> = hits.clone();
    let f = ix.units[u].doc;
    let keys: Vec<String> = terms.iter().map(|t| norm(t)).filter(|k| clen(k) >= 2).collect();
    let mut refs = ix.refs[f].clone();
    refs.sort_unstable();
    for r in refs {
        let best = ix.docs[r]
            .units
            .iter()
            .copied()
            .filter(|x| !used.contains(x))
            .map(|x| (keys.iter().filter(|k| ix.units[x].n.contains(k.as_str())).count(), x))
            .filter(|(c, _)| *c > 0)
            .max_by_key(|&(c, x)| (c, std::cmp::Reverse(x)));
        if let Some((_, b)) = best {
            used.insert(b);
            out.push((b, Via::Ref));
            if out.len() >= k {
                return out;
            }
        }
    }
    // ② 드문 지도 낱말: 같이 가진 낱말이 둘 넘거나, 그 낱말이 물음에 든 말일 때만 (흔한 말 하나로 잇지 않음)
    let mut sc: HashMap<usize, (f64, usize, usize, bool)> = HashMap::new();
    for &t in &ix.unit_terms[u] {
        let us = &ix.terms[t].units;
        let lab = strip(&ix.terms[t].label);
        if us.len() < 2 || us.len() > NEAR_TERM_MAX || lab.starts_with('#') || clen(lab) > 40 {
            continue;
        }
        let ln = norm(lab);
        let in_q = keys.iter().any(|k| ln.contains(k.as_str()) || k.contains(ln.as_str()));
        for &x in us {
            if used.contains(&x) || ix.units[x].doc == f {
                continue;
            }
            let e = sc.entry(x).or_insert((0.0, t, 0, false));
            e.0 += 1.0 / us.len() as f64 + if in_q { 1.0 } else { 0.0 };
            e.2 += 1;
            if in_q && !e.3 {
                e.1 = t;
                e.3 = true;
            } else if !e.3 && ix.terms[t].units.len() < ix.terms[e.1].units.len() {
                e.1 = t;
            }
        }
    }
    let mut v: Vec<(usize, (f64, usize, usize, bool))> = sc.into_iter().filter(|(_, e)| e.2 >= 2 || e.3).collect();
    v.sort_by(|a, b| b.1 .0.partial_cmp(&a.1 .0).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    for (x, (_, t, _, _)) in v {
        if out.len() >= k {
            break;
        }
        out.push((x, Via::Term(ix.terms[t].label.clone())));
    }
    out
}

/// 마디 안에서 물음 낱말이 가장 많이 든 줄 (넷까지 · 차례대로) — 기본 발췌 셈
pub fn best_lines(ix: &Index, u: usize, terms: &[String], n: usize) -> Vec<usize> {
    let keys: Vec<String> = terms.iter().map(|t| norm(t)).filter(|k| clen(k) >= 2).collect();
    let un = &ix.units[u];
    let mut cand: Vec<(usize, usize)> = Vec::new();
    for (i, nl) in un.nl.iter().enumerate() {
        let c = keys.iter().filter(|k| nl.contains(k.as_str())).count();
        if c > 0 {
            cand.push((c, i));
        }
    }
    cand.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut v: Vec<usize> = cand.into_iter().take(n).map(|x| x.1).collect();
    v.sort_unstable();
    if v.is_empty() && !un.lines.is_empty() {
        v.push(0);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tails_and_clauses() {
        assert_eq!(cut_tail("환불규정은", &PARTICLES), "환불규정");
        assert_eq!(cut_tail("만들었지", &ENDINGS), "만들");
        assert_eq!(words("환불 규정, Cartea-find v0.1!"), vec!["환불", "규정", "Cartea-find", "v0.1"]);
        assert_eq!(clauses("가나다라마바, 사아자차카타"), vec!["가나다라마바", " 사아자차카타"]);
    }
}
