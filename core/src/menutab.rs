//! v2.6.21 메뉴표 읽기 — 메뉴바 · 아이콘줄 · 단축키가 함께 쓰는 표 하나 (v9/PAS_메뉴표.txt)
//! 이름 · 자리 · 단축키 · 조건은 표에서, 일은 화면의 acts.rs가. 여기는 읽기만 함.
use std::collections::HashMap;

pub static TABLE: &str = include_str!("../../v9/PAS_메뉴표.txt");

/// 단축키 하나 (글쇠, 글을 쓰는 중에도 되는지)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key { pub k: &'static str, pub typing: bool }
#[derive(Clone, Debug)]
pub struct Act {
    pub id: &'static str, pub name: &'static str,
    /// 하는 일: 첫 낱말 · 나머지
    pub verb: &'static str, pub arg: &'static str,
    pub keys: Vec<Key>, pub need: Vec<&'static str>, pub icon: &'static str,
    /// (여럿 가운데 하나인지, 상태 이름)
    pub mark: Option<(bool, &'static str)>,
    pub desc: &'static str,
    /// 아직 창이 없어 메뉴에 안 나옴
    pub off: bool,
}
impl Act { pub fn label(&self) -> &'static str { self.name.trim_end_matches('…') } }
#[derive(Clone, Debug)]
pub enum Item { Line, Sub(&'static str, Vec<Item>), Act(&'static str), Tabs, Mine, Slot(&'static str) }
#[derive(Clone, Debug)]
pub struct Menu { pub name: &'static str, pub key: char, pub items: Vec<Item> }
/// 오른쪽 클릭 메뉴의 영역 하나 (이름 · 밝은 화면 색 · 어두운 화면 색)
#[derive(Clone, Debug)]
pub struct Zone { pub key: &'static str, pub name: &'static str, pub color: &'static str, pub dark: &'static str, pub items: Vec<Item> }
/// 아이콘줄 묶음 하나. `els` = (단추 자리, 동작 번호)
#[derive(Clone, Debug)]
pub struct Group { pub name: &'static str, pub ord: i32, pub right: bool, pub els: Vec<(&'static str, &'static str)> }
#[derive(Clone, Debug, Default)]
pub struct Table { pub why: HashMap<&'static str, &'static str>, pub acts: Vec<Act>, pub menus: Vec<Menu>, pub bar: Vec<Group>, pub zones: Vec<Zone>, pub bad: Vec<String>, /** 메뉴 줄의 글자 (동작 번호나 하위 메뉴 이름 → 글자) */ pub letters: HashMap<&'static str, char> }

impl Table {
    pub fn zone(&self, key: &str) -> Option<&Zone> { self.zones.iter().find(|z| z.key == key) }
    pub fn letter(&self, row: &str) -> Option<char> { self.letters.get(row).copied() }
    pub fn act(&self, id: &str) -> Option<&Act> { self.acts.iter().find(|a| a.id == id) }
    pub fn by_key(&self, k: &str) -> Option<(&Act, bool)> { self.acts.iter().filter(|a| !a.off).find_map(|a| a.keys.iter().find(|x| x.k == k).map(|x| (a, x.typing))) }
}
fn put(to: &mut Vec<Item>, depth: usize, it: Item) -> bool {
    if depth == 0 { to.push(it); return true; }
    match to.last_mut() { Some(Item::Sub(_, v)) => put(v, depth - 1, it), _ => false }
}
/// 꺼진 줄을 빼고, 줄표가 겹치거나 끝에 남지 않게 · 빈 하위 메뉴는 없앰
pub fn tidy(v: Vec<Item>, off: &[&str]) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for i in v {
        match i {
            Item::Act(id) if off.contains(&id) => {}
            Item::Line => if !out.is_empty() && !matches!(out.last(), Some(Item::Line)) { out.push(Item::Line) },
            Item::Sub(n, x) => { let x = tidy(x, off); if x.iter().any(|i| !matches!(i, Item::Mine)) { out.push(Item::Sub(n, x)); } }
            i => out.push(i),
        }
    }
    if matches!(out.last(), Some(Item::Line)) { out.pop(); }
    out
}
/// 메뉴 한 줄: 줄표 · 저절로 채우는 자리(@) · 하위 메뉴(>) · 동작 번호
fn row_of(s: &'static str) -> Item {
    if s == "-" { Item::Line } else if s == "@탭" { Item::Tabs } else if s == "@내 것" { Item::Mine } else if let Some(x) = s.strip_prefix('@') { Item::Slot(x) } else if let Some(x) = s.strip_prefix('>') { Item::Sub(x.trim(), vec![]) } else { Item::Act(s) }
}
pub fn parse(text: &'static str) -> Table {
    let mut t = Table::default();
    let (mut sec, mut right) = ("", false);
    for (n, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let l = raw.trim_end();
        let s = l.trim();
        if s.is_empty() || s.starts_with(';') { continue; }
        if let Some(x) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) { sec = x; continue; }
        let f: Vec<&'static str> = l.split('|').map(|x| x.trim()).collect();
        let g = |i: usize| f.get(i).copied().unwrap_or("");
        let ok = match sec {
            "까닭" => { t.why.insert(g(0), g(1)); f.len() == 2 }
            "동작" => {
                let (off, id) = match g(0).strip_prefix('-') { Some(x) => (true, x), None => (false, g(0)) };
                let (verb, arg) = g(2).split_once(' ').unwrap_or((g(2), ""));
                let keys = g(3).split(", ").map(|k| k.trim()).filter(|k| !k.is_empty()).map(|k| match k.strip_suffix('!') { Some(x) if !x.is_empty() => Key { k: x, typing: true }, _ => Key { k, typing: false } }).collect();
                let mark = match g(6).split_once(' ') { Some(("켬", x)) => Some((false, x)), Some(("하나", x)) => Some((true, x)), _ => None };
                let ok = f.len() == 8 && t.act(id).is_none() && (g(6).is_empty() || mark.is_some());
                t.acts.push(Act { id, name: g(1), verb, arg, keys, need: g(4).split('+').filter(|x| !x.is_empty()).collect(), icon: g(5), mark, desc: g(7), off });
                ok
            }
            "메뉴" => {
                let d = (l.len() - l.trim_start().len()) / 2;
                if d == 0 {
                    match s.rsplit_once(' ').and_then(|(a, k)| k.chars().next().map(|k| (a, k))) { Some((name, key)) => { t.menus.push(Menu { name, key, items: vec![] }); true } None => false }
                } else {
                    // 줄 끝의 「=N」 = 메뉴를 편 동안 누르는 글자
                    let s = match s.rsplit_once(" =") { Some((a, k)) if k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase() => { t.letters.insert(a.trim_start_matches('>').trim(), k.as_bytes()[0] as char); a.trim_end() } _ => s };
                    t.menus.last_mut().map(|m| put(&mut m.items, d - 1, row_of(s))).unwrap_or(false)
                }
            }
            "오른쪽 클릭" => match (l.len() - l.trim_start().len()) / 2 {
                0 => { t.zones.push(Zone { key: g(0), name: g(1), color: g(2), dark: g(3), items: vec![] }); f.len() == 4 && [g(2), g(3)].iter().all(|c| c.starts_with('#')) }
                d => t.zones.last_mut().map(|z| put(&mut z.items, d - 1, row_of(s))).unwrap_or(false),
            },
            "아이콘줄" => if s == "~" { right = true; true } else {
                let els = g(2).split_whitespace().filter(|x| x.starts_with('#')).map(|x| x.split_once('=').unwrap_or((x, ""))).collect();
                t.bar.push(Group { name: g(0), ord: g(1).parse().unwrap_or(0), right, els });
                f.len() == 3
            },
            _ => false,
        };
        if !ok { t.bad.push(format!("{}번째 줄: {}", n + 1, s)); }
    }
    let off: Vec<&str> = t.acts.iter().filter(|a| a.off).map(|a| a.id).collect();
    for m in &mut t.menus { m.items = tidy(std::mem::take(&mut m.items), &off); }
    t
}

#[cfg(test)]
mod t {
    use super::*;
    const ACTS: &str = include_str!("../../sian/src/acts.rs");
    const LOOK: &str = include_str!("../../sian/src/look.rs");
    const CMDS: &str = include_str!("../../v9/PAS_명령어표.txt");
    fn walk(v: &[Item], out: &mut Vec<&'static str>) { for i in v { match i { Item::Act(a) => out.push(a), Item::Sub(_, x) => walk(x, out), _ => {} } } }
    fn in_menu(t: &Table) -> Vec<&'static str> { let mut v = vec![]; for m in &t.menus { walk(&m.items, &mut v); } v }
    #[test] fn table_is_clean() {
        let t = parse(TABLE);
        assert!(t.bad.is_empty(), "{:?}", t.bad);
        assert!(t.acts.len() > 200 && t.menus.len() == 9);
        let v = in_menu(&t);
        for id in &v { assert!(t.act(id).is_some(), "동작이 없음 {}", id); assert_eq!(v.iter().filter(|x| x == &id).count(), 1, "두 곳에 있음 {}", id); }
        for a in &t.acts { if !a.off { assert!(v.contains(&a.id) || a.id.starts_with("b.") || a.id.starts_with("info.") || a.id == "v.dark", "메뉴에 자리가 없음 {}", a.id); } for n in &a.need { assert!(t.why.contains_key(n), "까닭이 없음 {}", n); } }
        assert_eq!(["file.new", "file.open", "file.openas", "file.smart", "최근 파일 열기"].map(|r| t.letter(r)), [Some('N'), Some('O'), Some('A'), Some('S'), Some('R')]); // 작가가 정한 글자
        for id in ["file.reset", "info.reset"] { assert!(t.act(id).is_none(), "뺀 동작이 남음 {}", id); }
        for m in &t.menus { let v: Vec<char> = m.items.iter().filter_map(|i| match i { Item::Act(a) => t.letter(a), Item::Sub(n, _) => t.letter(n), _ => None }).collect(); for c in &v { assert_eq!(v.iter().filter(|x| x == &c).count(), 1, "{} 메뉴의 글자가 겹침 {}", m.name, c); } }
        for g in &t.bar { for (_, a) in &g.els { assert!(a.is_empty() || t.act(a).is_some(), "{}", a); } }
        let keys: Vec<char> = t.menus.iter().map(|m| m.key).collect();
        for k in &keys { assert_eq!(keys.iter().filter(|x| x == &k).count(), 1); assert!(!['L', 'T'].contains(k)); } // Alt+L · Alt+T는 글자 · 문단 모양
    }
    #[test] fn shortcuts_are_one_to_one() {
        let t = parse(TABLE);
        let v: Vec<&str> = t.acts.iter().flat_map(|a| a.keys.iter().map(|k| k.k)).collect();
        for k in &v { assert_eq!(v.iter().filter(|x| x == &k).count(), 1, "단축키 겹침 {}", k); }
        for k in ["Ctrl+S", "Ctrl+Shift+S", "Ctrl+O", "Ctrl+Z", "Ctrl+Y", "Ctrl+Shift+Z", "Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+Shift+V", "Ctrl+D", "Ctrl+H", "Ctrl+F", "Ctrl+G", "Ctrl+Alt+G", "Ctrl+Shift+G", "Ctrl+Alt+C", "Ctrl+Alt+V", "Delete", "Ctrl+]", "Ctrl+[", "Ctrl+Shift+]", "Ctrl+Shift+[", "Alt+L", "Alt+T", "Ctrl+B", "Ctrl+I", "Ctrl+U", "F1", "F2", "F4", "F9", "Ctrl+0", "Ctrl++", "Ctrl+-", "Ctrl+Alt+Z", "Ctrl+Alt+Shift+Z", "Ctrl+Alt+H"] { assert!(v.contains(&k), "빠진 단축키 {}", k); }
        assert_eq!(t.by_key("Ctrl+F").map(|x| (x.0.id, x.1)), Some(("edit.find", true)));
        assert_eq!(t.by_key("Ctrl+,").map(|x| (x.0.id, x.1)), Some(("file.set", true)));
    }
    #[test] fn right_click_zones() {
        let t = parse(TABLE);
        assert_eq!(t.zones.iter().map(|z| z.key).collect::<Vec<_>>(), ["머리", "꼬리", "여백", "칸"]);
        for z in &t.zones {
            let mut v = vec![]; walk(&z.items, &mut v);
            for id in &v { assert!(t.act(id).is_some(), "동작이 없음 {}", id); assert_eq!(v.iter().filter(|x| x == &id).count(), 1, "{} 메뉴에 두 번 {}", z.name, id); }
            assert!(z.items.iter().filter(|i| !matches!(i, Item::Line)).count() <= 17, "첫 단이 김 {}", z.name);
        }
        // 예전 오른쪽 클릭 메뉴에 있던 것은 칸 메뉴에 모두 있음
        let mut v = vec![]; walk(&t.zone("칸").unwrap().items, &mut v);
        for id in ["pn.all", "tx.font", "tx.para", "edit.cut", "edit.copy", "edit.lookc", "edit.lookp", "edit.paste", "edit.del", "or.f", "or.u", "or.d", "or.b", "im.l", "im.r", "im.180", "gp.do", "gp.un", "in.reg", "pg.up", "pg.down", "pg.new", "pg.dup", "pg.del", "pg.list"] { assert!(v.contains(&id), "빠진 항목 {}", id); }
    }
    /// 표에 적힌 일 · 조건 · 상태 · 그림이 코드에 모두 있는지
    #[test] fn code_has_everything() {
        let t = parse(TABLE);
        let has = |s: &str| ACTS.contains(&format!("\"{}\"", s));
        for a in &t.acts {
            if a.id.starts_with("b.") { continue; }
            assert!(a.off || has(a.verb), "하는 일이 없음 {}", a.verb);
            if a.verb == "do" && !a.off { assert!(has(a.arg), "do {}", a.arg); }
            for n in &a.need { assert!(has(n), "조건이 없음 {}", n); }
            if let (Some((one, s)), false) = (a.mark, a.off) { assert!(has(if one { s.rsplit_once(':').unwrap().0 } else { s }), "상태가 없음 {}", s); }
            assert!(a.icon.is_empty() || LOOK.contains(&format!("    (\"{}\", r#", a.icon)), "그림이 없음 {}", a.icon);
        }
    }
    /// 명령어 창의 명령은 모두 메뉴에도 자리가 있음
    #[test] fn every_command_has_a_place() {
        let t = parse(TABLE);
        let other = [("COPYCLIP", "act copy"), ("CUTCLIP", "act cut"), ("PASTE", "act paste"), ("ERASE", "act del"), ("ORDER", "act front"), ("SNAP", "snap t"), ("MATCH", "act lookc"), ("MATCHPASTE", "act lookp"), ("FONT", "act font"), ("PARA", "act para"), ("BOLD", "rt b"), ("ITALIC", "rt i"), ("UNDERLINE", "rt u"),
            ("UNDO", "do undo"), ("REDO", "do redo"), ("AGAIN", "do again"), ("PASTEINPLACE", "do place"), ("FIND", "do find"), ("GROUP", "act group"), ("EXPLODE", "act ungroup"), ("COMPONENT", "act reg"), ("SPREAD", "click #b2"), ("TOOLBAR", "do ltb"), ("CHECK", "click #bChk"), ("OPEN", "click #bLoad"), ("SAVE", "do save"), ("EXPORT", "click #bOut")];
        for l in CMDS.lines() {
            let Some(id) = l.split(';').next().and_then(|b| b.split(',').nth(1)).and_then(|x| x.trim().strip_prefix('*')) else { continue };
            let ok = t.acts.iter().any(|a| if let Some(o) = other.iter().find(|o| o.0 == id) { format!("{} {}", a.verb, a.arg) == o.1 } else { a.verb == "cmd" && a.arg.split(' ').next() == Some(id) });
            assert!(ok, "메뉴에 없는 명령 {}", id);
        }
    }
    #[test] fn off_rows_and_lines() {
        let t = parse("[동작]\na.x | 가 | do x | | | | |\n-a.y | 나 | do y | Ctrl+Q | | | |\n[메뉴]\n메뉴 M\n  -\n  a.x\n  -\n  > 속\n    a.y\n  -\n  a.y\n");
        assert!(t.bad.is_empty());
        assert!(matches!(t.menus[0].items[..], [Item::Act("a.x")]), "{:?}", t.menus[0].items);
        assert!(t.by_key("Ctrl+Q").is_none());
    }
}
