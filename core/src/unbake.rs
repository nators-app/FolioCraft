//! v2.6.20 저장한 문서를 다시 펼칠 때 — 「배치표」에 굳혀 둔 자르기를 「편집.view」(보이는 범위)와 원본 그림으로 되돌림
//! 화면에 보일 때만 씀(문서 파일은 그대로). 굳힌 칸에는 「보기」를 붙여 화면이 보이는 범위로 이어받음
use crate::util::fv;
use serde_json::{json, Value};

/// 옛 편집의 칸 이름 → 굳힌 배치표의 (쪽, 칸 번호). 굳힌 순서 = 남은 배치표 칸 다음에 새 칸
fn place(ed: &Value, plan: &Value, k: &str) -> Option<(usize, usize)> {
    let dead = |k: &str| ed["del"][k].as_bool().unwrap_or(false);
    if dead(k) { return None; }
    if let Some(a) = ed["add"].get(k) {
        let p = a["p"].as_u64()? as usize;
        let mine: Vec<&String> = ed["add"].as_object()?.iter().filter(|(x, a)| a["p"].as_u64() == Some(p as u64) && !dead(x)).map(|x| x.0).collect();
        let n = plan["쪽"].get(p)?.get("블록")?.as_array()?.len();
        return Some((p, n.checked_sub(mine.len())? + mine.iter().position(|x| *x == k)?));
    }
    let (p, i) = k.split_once('_')?;
    let (p, i): (usize, usize) = (p.parse().ok()?, i.parse().ok()?);
    Some((p, i.checked_sub((0..i).filter(|j| dead(&format!("{}_{}", p, j))).count())?))
}

/// 굳힌 자르기가 「원본 전체 + 이 보이는 범위」에서 나온 값이 맞는가 (아니면 원본에 따로 자르기가 있던 것 — 그대로 둠)
fn matches(c: &[f64], z: f64, ox: f64, oy: f64, contain: bool) -> bool {
    let (du, dv) = (c[2] - c[0], c[3] - c[1]);
    if du > 0.999 && dv > 0.999 { return true; }
    if z < 0.999 { return false; }
    let tight = if contain { du.min(dv) } else { du.max(dv) };
    let mid = |len: f64, a: f64, b: f64, o: f64| len > 0.999 || ((a + b) / 2.0 - o).abs() < 0.003;
    (tight - 1.0 / z).abs() < 0.003 && mid(du, c[0], c[2], ox) && mid(dv, c[1], c[3], oy)
}

/// 되돌린 칸 수
pub fn restore_views(ed: &Value, plan: &mut Value) -> usize {
    let Some(views) = ed["view"].as_object() else { return 0 };
    let mut n = 0;
    for (k, v) in views {
        if ed["img"][k].as_str() != v["src"].as_str() { continue; }
        let Some((p, i)) = place(ed, plan, k) else { continue };
        let Some(b) = plan["쪽"].get_mut(p).and_then(|pg| pg.get_mut("블록")).and_then(|b| b.get_mut(i)) else { continue };
        let (z, ox, oy, r) = (fv(&v["z"]), fv(&v["ox"]), fv(&v["oy"]), v["r"].as_i64().unwrap_or(0).rem_euclid(4));
        let contain = b["칸꾸밈"]["fit"] == "다 보이기";
        let Some(sp) = b.get_mut("그림").and_then(|s| s.as_object_mut()) else { continue };
        let c: Vec<f64> = sp.get("자르기").and_then(|x| x.as_array()).map(|a| a.iter().map(fv).collect()).unwrap_or(vec![0.0, 0.0, 1.0, 1.0]);
        let rot = sp.get("돌리기").and_then(|x| x.as_i64()).unwrap_or(0);
        if c.len() != 4 || z <= 0.0 || !matches(&c, z, ox, oy, contain) { continue; }
        let orig = (rot + 90 * r).rem_euclid(360);
        if orig == 0 { sp.shift_remove("돌리기"); } else { sp.insert("돌리기".into(), json!(orig)); }
        sp.insert("자르기".into(), json!([0, 0, 1, 1]));
        sp.insert("맞춤".into(), json!("cover"));
        sp.shift_remove("위치");
        b["보기"] = json!({"z": z, "ox": ox, "oy": oy, "r": r});
        n += 1;
    }
    n
}

#[cfg(test)]
mod t {
    use super::*;
    fn doc(c: [f64; 4], z: f64) -> (Value, Value) {
        (json!({"view": {"0_0": {"src": "a1", "z": z, "ox": 0.5, "oy": 0.5}}, "img": {"0_0": "a1"}, "del": {}, "add": {}}),
         json!({"쪽": [{"블록": [{"그림": {"파일": "추가그림/a.jpg", "자르기": c, "맞춤": "cover", "추가": true}}]}]}))
    }
    #[test]
    fn zoomed_crop_comes_back() {
        let (e, mut p) = doc([0.25, 0.3, 0.75, 0.7], 2.0);
        assert_eq!(restore_views(&e, &mut p), 1);
        assert_eq!(p["쪽"][0]["블록"][0]["그림"]["자르기"], json!([0, 0, 1, 1]));
        assert_eq!(p["쪽"][0]["블록"][0]["보기"]["z"], json!(2.0));
    }
    #[test]
    fn own_crop_is_kept() {
        let (e, mut p) = doc([0.0, 0.0, 0.5, 1.0], 1.0);
        assert_eq!(restore_views(&e, &mut p), 0);
    }
}
