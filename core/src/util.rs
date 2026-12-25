//! 작은 도움 함수 · 격자 계산 (화면 sian/src/lib.rs 의 G와 같은 식)
use serde_json::{json, Value};

pub fn sv(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}
pub fn fv(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
/// 배치표에서 온 칸 이름인지 (「쪽_칸」 숫자 둘)
pub fn is_orig(k: &str) -> bool {
    let mut it = k.split('_');
    matches!((it.next(), it.next(), it.next()), (Some(a), Some(b), None) if a.parse::<usize>().is_ok() && b.parse::<usize>().is_ok())
}
/// 「쪽_칸」 → (쪽, 칸)
pub fn split_key(k: &str) -> Option<(usize, usize)> {
    if !is_orig(k) { return None; }
    let mut it = k.split('_');
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

/// 격자 — 칸 너비 = (판 너비 − 여백 − 간격×(열−1)) ÷ 열
#[derive(Clone, Debug)]
pub struct Grid { pub w: f64, pub h: f64, pub ml: f64, pub mr: f64, pub mt: f64, pub mb: f64, pub gut: f64, pub rgut: f64, pub cols: i64, pub rows: i64, pub cw: f64, pub rh: f64 }
impl Grid {
    pub fn new(g: &Value) -> Grid {
        let (cols, rows) = (g["cols"].as_i64().unwrap_or(12).max(1), g["rows"].as_i64().unwrap_or(12).max(1));
        let cw = (fv(&g["w"]) - fv(&g["ml"]) - fv(&g["mr"]) - (cols as f64 - 1.0) * fv(&g["gut"])) / cols as f64;
        let rh = (fv(&g["h"]) - fv(&g["mt"]) - fv(&g["mb"]) - (rows as f64 - 1.0) * fv(&g["rgut"])) / rows as f64;
        Grid { w: fv(&g["w"]), h: fv(&g["h"]), ml: fv(&g["ml"]), mr: fv(&g["mr"]), mt: fv(&g["mt"]), mb: fv(&g["mb"]), gut: fv(&g["gut"]), rgut: fv(&g["rgut"]), cols, rows, cw, rh }
    }
    pub fn x(&self, c: i64) -> f64 { self.ml + c as f64 * (self.cw + self.gut) }
    pub fn y(&self, r: i64) -> f64 { self.mt + r as f64 * (self.rh + self.rgut) }
    pub fn ww(&self, n: i64) -> f64 { n as f64 * self.cw + (n as f64 - 1.0) * self.gut }
    pub fn hh(&self, m: i64) -> f64 { m as f64 * self.rh + (m as f64 - 1.0) * self.rgut }
    /// mm 자리 [x, y, 너비, 높이] → 가장 가까운 격자 자리 [열, 열수, 줄, 줄수] (판 안으로) — v2.6.9 「격자에 맞추기」
    pub fn snap(&self, m: [f64; 4]) -> [i64; 4] {
        let c = ((m[0] - self.ml) / (self.cw + self.gut)).round().clamp(0.0, (self.cols - 1) as f64) as i64;
        let r = ((m[1] - self.mt) / (self.rh + self.rgut)).round().clamp(0.0, (self.rows - 1) as f64) as i64;
        let n = ((m[2] + self.gut) / (self.cw + self.gut)).round().clamp(1.0, (self.cols - c) as f64) as i64;
        let h = ((m[3] + self.rgut) / (self.rh + self.rgut)).round().clamp(1.0, (self.rows - r) as f64) as i64;
        [c, n, r, h]
    }
}

/// JSON 길(키 목록)으로 값 읽기
pub fn get_path<'a>(v: &'a Value, path: &[String]) -> Option<&'a Value> {
    let mut cur = v;
    for p in path {
        cur = match cur {
            Value::Object(o) => o.get(p)?,
            Value::Array(a) => a.get(p.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}
/// JSON 길에 값 넣기 (None = 지움). 가는 길의 빈 곳은 {}로 만듦
pub fn set_path(v: &mut Value, path: &[String], val: Option<Value>) {
    if path.is_empty() { if let Some(x) = val { *v = x; } return; }
    let mut cur = v;
    for p in &path[..path.len() - 1] {
        if !cur.is_object() && !cur.is_array() { *cur = Value::Object(Default::default()); }
        cur = match cur {
            Value::Array(a) => { let i = p.parse::<usize>().unwrap_or(usize::MAX); if i >= a.len() { return; } &mut a[i] }
            Value::Object(o) => o.entry(p.clone()).or_insert(Value::Object(Default::default())),
            _ => return,
        };
    }
    let last = path.last().unwrap();
    if !cur.is_object() && !cur.is_array() { *cur = Value::Object(Default::default()); }
    match cur {
        Value::Object(o) => match val { Some(x) => { o.insert(last.clone(), x); } None => { o.shift_remove(last); } },
        Value::Array(a) => { if let (Ok(i), Some(x)) = (last.parse::<usize>(), val) { if i < a.len() { a[i] = x; } } }
        _ => {}
    }
}
pub fn path(parts: &[&str]) -> Vec<String> { parts.iter().map(|s| s.to_string()).collect() }

/// 바탕 배치표의 쪽 · 칸 모양 지문 — 화면(save.rs base_sig)과 같은 계산
pub fn base_sig(plan: &Value) -> String {
    let s = serde_json::to_string(&plan["쪽"]).unwrap_or_default();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}

/// 「돌림」 값(시계 방향 도) → 90°를 몇 번 (0~3) — v2.6.16
pub fn turn_num(v: &Value) -> Result<i64, String> {
    v.as_i64().filter(|d| d % 90 == 0).map(|d| (d / 90).rem_euclid(4)).ok_or("「돌림」은 0 · 90 · 180 · 270 (시계 방향)".into())
}
/// 화면에서 시계 방향으로 r번(90°) 돌린 그림을 그림 지정에 굳힘.
/// 「돌리기」는 반시계 각도, 「자르기」는 돌린 뒤의 좌표라서 자르기도 함께 돌림
pub fn turn_spec(o: &mut serde_json::Map<String, Value>, r: i64) {
    let r = r.rem_euclid(4);
    if r == 0 { return; }
    let rot = (o.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0) - 90 * r).rem_euclid(360);
    if rot == 0 { o.shift_remove("돌리기"); } else { o.insert("돌리기".into(), json!(rot)); }
    if let Some(mut c) = o.get("자르기").and_then(|x| x.as_array()).map(|a| a.iter().map(fv).collect::<Vec<f64>>()).filter(|c| c.len() == 4) {
        for _ in 0..r { c = vec![1.0 - c[3], c[0], 1.0 - c[1], c[2]]; }
        o.insert("자르기".into(), json!(c.iter().map(|x| (x * 1e6).round() / 1e6).collect::<Vec<_>>()));
    }
}
#[cfg(test)]
mod turn_tests {
    use super::*;
    #[test]
    fn four_turns_is_same() {
        let a = json!({"파일": "x.jpg", "돌리기": 90, "자르기": [0.1, 0.2, 0.5, 0.9]});
        let mut o = a.as_object().unwrap().clone();
        turn_spec(&mut o, 1);
        assert!(o.get("돌리기").is_none());
        assert_eq!(o["자르기"], json!([0.1, 0.1, 0.8, 0.5]));
        turn_spec(&mut o, 3);
        assert_eq!(Value::Object(o), a);
        assert_eq!(turn_num(&json!(-90)).unwrap(), 3);
        assert!(turn_num(&json!(45)).is_err());
    }
}
