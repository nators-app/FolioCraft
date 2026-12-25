//! 레이어 줄을 끌어 놓았을 때의 앞뒤 차례 셈 (화면과 상관없는 계산만)
//! 앞뒤는 칸 꾸밈 z(클수록 앞)이고, z가 같으면 문서에 적힌 차례가 뒤인 것이 앞. 되도록 옮긴 칸의 z만 바꾸고, 자리가 없을 때만 이웃을 한 칸씩 밀어 냄

/// 쌓인 칸 하나: 지금 z · 문서 차례 · 이번에 옮긴 칸인지 · z를 바꿔도 되는 칸인지(잠기지 않음)
#[derive(Clone, Copy, Debug)]
pub struct It { pub z: i64, pub dom: usize, pub moved: bool, pub free: bool }

/// 놓을 자리
#[derive(Clone, Debug, PartialEq)]
pub enum At { Above(String), Below(String), Bottom }

/// 새 차례 (아래 → 위). 옮기는 칸끼리의 차례는 그대로. 놓을 곳이 옮기는 칸 자신이면 지금 차례에서 그 자리
pub fn reorder(stack: &[String], moved: &[String], at: &At) -> Vec<String> {
    let mv: Vec<String> = stack.iter().filter(|k| moved.contains(k)).cloned().collect();
    let mut v: Vec<String> = stack.iter().filter(|k| !moved.contains(k)).cloned().collect();
    let i = match at {
        At::Bottom => 0,
        At::Above(k) | At::Below(k) => {
            let Some(p) = stack.iter().position(|x| x == k) else { return stack.to_vec() };
            let under = stack[..p].iter().filter(|x| !moved.contains(x)).count();
            under + usize::from(matches!(at, At::Above(_)) && !moved.contains(k))
        }
    };
    let i = i.min(v.len());
    v.splice(i..i, mv);
    v
}
/// 아래에서 위로 훑으며 필요한 만큼만 올림. 잠긴 칸을 건드려야 하면 None
fn raise(v: &[It]) -> Option<Vec<i64>> {
    let mut z: Vec<i64> = v.iter().map(|x| x.z).collect();
    let step = |a: usize, b: usize| i64::from(v[b].dom < v[a].dom); // b가 a 바로 위일 때 더 벌릴 만큼
    if v.first().map(|x| x.moved).unwrap_or(false) {
        if let Some(j) = v.iter().position(|x| !x.moved) { z[0] = v[j].z - (0..j).map(|i| step(i, i + 1)).sum::<i64>(); }
    }
    for i in 1..v.len() {
        let need = z[i - 1] + step(i - 1, i);
        if v[i].moved { z[i] = need; } else if z[i] < need { if !v[i].free { return None; } z[i] = need; }
    }
    Some(z)
}
/// 새 차례대로 놓인 칸들의 새 z (잠긴 칸 때문에 안 되면 None)
pub fn restack(v: &[It]) -> Option<Vec<i64>> {
    // 위에서 아래로 훑는 것은 뒤집어서 같은 셈으로
    let n = v.iter().map(|x| x.dom).max().unwrap_or(0);
    let r: Vec<It> = v.iter().rev().map(|x| It { z: -x.z, dom: n - x.dom, ..*x }).collect();
    let down = raise(&r).map(|z| z.into_iter().rev().map(|x| -x).collect::<Vec<i64>>());
    let cost = |z: &Vec<i64>| z.iter().zip(v).filter(|(z, x)| **z != x.z && !x.moved).count();
    match (raise(v), down) { (Some(a), Some(b)) => Some(if cost(&b) < cost(&a) { b } else { a }), (a, b) => a.or(b) }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn s(x: &[&str]) -> Vec<String> { x.iter().map(|s| s.to_string()).collect() }
    fn sorted(v: &[It], z: &[i64]) -> bool { (1..v.len()).all(|i| (z[i - 1], v[i - 1].dom) < (z[i], v[i].dom)) }
    fn it(z: i64, dom: usize, moved: bool) -> It { It { z, dom, moved, free: true } }
    #[test] fn places() {
        let st = s(&["가", "나", "다", "라"]);
        assert_eq!(reorder(&st, &s(&["가"]), &At::Above("다".into())), s(&["나", "다", "가", "라"]));
        assert_eq!(reorder(&st, &s(&["라"]), &At::Below("나".into())), s(&["가", "라", "나", "다"]));
        assert_eq!(reorder(&st, &s(&["다", "가"]), &At::Bottom), s(&["가", "다", "나", "라"]));
        assert_eq!(reorder(&st, &s(&["나"]), &At::Above("나".into())), st);
        assert_eq!(reorder(&st, &s(&["나"]), &At::Below("없음".into())), st);
    }
    #[test] fn only_moved_changes_when_it_can() {
        // 모두 z 0: 문서 0번을 맨 위로 → 그 칸만 1
        let v = [it(0, 1, false), it(0, 2, false), it(0, 0, true)];
        assert_eq!(restack(&v), Some(vec![0, 0, 1]));
        // 문서 2번을 맨 아래로 → 그 칸만 -1
        let v = [it(0, 2, true), it(0, 0, false), it(0, 1, false)];
        assert_eq!(restack(&v), Some(vec![-1, 0, 0]));
    }
    #[test] fn pushes_neighbours_only_if_needed() {
        // 문서 3번을 0번과 1번 사이로: 틈이 없어 이웃을 민다
        let v = [it(0, 0, false), it(0, 3, true), it(0, 1, false), it(0, 2, false)];
        let z = restack(&v).unwrap();
        assert!(sorted(&v, &z), "{:?}", z);
        assert_eq!(z, vec![-1, -1, 0, 0]); // 옮긴 칸과 그 아래 이웃 하나만
    }
    #[test] fn locked_stays() {
        let mut v = [it(0, 0, false), it(0, 3, true), it(0, 1, false)];
        v[0].free = false;
        let z = restack(&v).unwrap();
        assert_eq!(z[0], 0); assert!(sorted(&v, &z));
        v[2].free = false;
        assert_eq!(restack(&v), None);
    }
    #[test] fn many_cases_hold() {
        // 온갖 z · 문서 차례에서 옮겨도 늘 새 차례대로
        let mut r = 7u64;
        let mut n = |m: u64| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 33) % m };
        for _ in 0..3000 {
            let len = 2 + n(8) as usize;
            let mut st: Vec<It> = (0..len).map(|i| it(n(4) as i64 - 1, i, n(3) == 0)).collect();
            st.sort_by_key(|x| (x.z, x.dom));
            let names: Vec<String> = (0..len).map(|i| i.to_string()).collect();
            let mv: Vec<String> = names.iter().zip(&st).filter(|(_, x)| x.moved).map(|(k, _)| k.clone()).collect();
            let to = n(len as u64).to_string();
            let at = match n(3) { 0 => At::Above(to), 1 => At::Below(to), _ => At::Bottom };
            let v: Vec<It> = reorder(&names, &mv, &at).iter().map(|k| st[k.parse::<usize>().unwrap()]).collect();
            let z = restack(&v).unwrap();
            assert!(sorted(&v, &z), "{:?} {:?}", v, z);
        }
    }
}
