//! P-004 배치생성 (PAS · Portfolio Agent Service) — Rust
//!
//! 클로드가 배치표를 짜 넣지 않아도, 규칙(온톨로지)과 쪽배분 설정만으로 배치표를 만든다.
//!   자료목록(P-001) ─┐
//!   규칙_온톨로지    ├─▶ 자료역할로 나누기 ─▶ 쪽 종류 점수 매기기 ─▶ 묶음 · 장수대로 쪽 고르기 ─▶ 칸 채우기
//!   설정_쪽배분      ┘                                                         └▶ 생성점검(검증) · AI요청
//!
//! 프로그램이 하는 일(결정론, 토큰 0): 파일 → 자료역할, 선정이유 → 단계 · 결과 · 가점, 쪽 고르기, 칸 배치,
//!   도면 PDF 돌리기 · 표제란 자르기, 감리일지 타임라인, 역할 글, 점검.
//! AI가 하는 일(그림을 보거나 글을 쓰는 일): 그림뿐인 제안서 PDF의 쪽 분류(쪽분류*.json), 글 칸(✎).
//! 작가님이 하는 일: 설정(묶음 · 장수 · 순서 · 선정이유 · 인적사항), 확인 표시(?), DWG → PDF 내보내기.
//!
//! 쓰는 법:
//!   P-004_배치생성.exe --자료소스 <폴더> --작업소스 <06 폴더> --결과 <07 아래 폴더>
//!                      [--설정 <설정_쪽배분*.json>] [--규칙 <규칙_온톨로지*.json>] [--비교 <배치표.json>] [--꼬리 v7]
//!   P-004_배치생성.exe --작업소스 <06 폴더> --쪽분류뽑기 <배치표.json>
//!       → 작가님(또는 AI)이 손본 배치표에서 「보고서 몇 쪽이 무엇인지」를 뽑아 06\쪽분류_*.json으로 남김(다음 생성에 씀)
//! 원본 자료소스는 읽기만 한다. 결과는 언제나 새 이름으로 쓴다.

#[path = "../pdfr.rs"]
mod pdfr;

use chrono::Local;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const VERSION: &str = "P-004 v1.1 (Rust) · PAS v2.6.29";
const DEFAULT_RULES: &str = include_str!("../../규칙/규칙_온톨로지_v1.json");

fn sv(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        x => x.to_string(),
    }
}
fn arr<'a>(v: &'a Value) -> Vec<&'a Value> { v.as_array().map(|a| a.iter().collect()).unwrap_or_default() }
fn strs(v: &Value) -> Vec<String> { arr(v).into_iter().map(sv).collect() }
fn read_json(p: &Path) -> Result<Value, String> {
    let t = fs::read_to_string(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {}", p.display(), e))
}
fn join_rel(root: &Path, rel: &str) -> PathBuf { rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s)) }
fn newest(dirs: &[&Path], prefix: &str, skip: &[&str]) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for d in dirs {
        let Ok(rd) = fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with(prefix) || !n.to_lowercase().ends_with(".json") || skip.iter().any(|s| n.contains(s)) { continue; }
            let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
            if best.as_ref().map(|(t, _)| m > *t).unwrap_or(true) { best = Some((m, e.path())); }
        }
    }
    best.map(|(_, p)| p)
}
fn all_with(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| {
        let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        n.starts_with(prefix) && n.to_lowercase().ends_with(".json")
    }).collect()).unwrap_or_default();
    v.sort();
    v
}

// ───────────────────────── 자료 (Asset) ─────────────────────────
#[derive(Clone, Debug)]
struct Asset {
    role: String,
    src: &'static str, // 파일 · 쪽분류 · DWG
    path: String,
    page: Option<i64>,
    crop: Option<Value>,
    rot: i64,
    fit: String,
    rank: i64,
    name: String,
}
impl Asset {
    fn key(&self) -> String { format!("{}|{:?}|{}", self.path, self.page, self.crop.as_ref().map(|c| c.to_string()).unwrap_or_default()) }
    fn spec(&self) -> Value {
        let mut m = Map::new();
        m.insert("파일".into(), json!(self.path));
        if let Some(p) = self.page { m.insert("쪽".into(), json!(p)); }
        if let Some(c) = &self.crop { m.insert("자르기".into(), c.clone()); }
        if self.rot != 0 { m.insert("돌리기".into(), json!(self.rot)); }
        m.insert("맞춤".into(), json!(self.fit));
        Value::Object(m)
    }
}

struct Proj {
    no: String,
    key: String,
    folder: String,
    name: String,
    reason: String,
    text: String, // 폴더 이름(선정이유를 설정으로 바꿨으면 바뀐 것) — 단계 · 가점을 읽는 글
    marks: BTreeMap<String, String>,
    result: String,
    assets: Vec<Asset>,
    reports: Vec<String>,
    gamri: usize,
    dwg_pdf: usize,
    used: HashMap<String, usize>,
    year: String,
}
impl Proj {
    fn count(&self, role: &str, with_dwg: bool) -> usize {
        self.assets.iter().filter(|a| a.role == role && (with_dwg || a.src != "DWG")).count()
            + if role == "감리기록" { self.gamri } else { 0 }
    }
}

fn phase_marks(rules: &Value, text_main: &str, text_files: &str, reason: &str) -> BTreeMap<String, String> {
    let steps = arr(&rules["단계"]);
    let linear: Vec<String> = steps.iter().filter(|p| p.get("순서").and_then(|v| v.as_bool()).unwrap_or(true)).map(|p| sv(&p["이름"])).collect();
    let mut marks = BTreeMap::new();
    for p in &steps {
        let words = strs(&p["말"]);
        if words.iter().any(|k| text_main.contains(k.as_str())) { marks.insert(sv(&p["이름"]), "●".to_string()); }
        else if words.iter().any(|k| text_files.contains(k.as_str())) { marks.insert(sv(&p["이름"]), "○".to_string()); }
    }
    if reason.contains("까지") {
        let hit: Vec<usize> = linear.iter().enumerate().filter(|(_, n)| marks.get(*n).map(|m| m == "●").unwrap_or(false)).map(|(i, _)| i).collect();
        if hit.len() >= 2 {
            for i in *hit.iter().min().unwrap()..=*hit.iter().max().unwrap() { marks.entry(linear[i].clone()).or_insert("◐".into()); }
        }
    }
    marks
}

// ───────────────────────── 생성 ─────────────────────────
struct Gen<'a> {
    rules: &'a Value,
    src: Option<PathBuf>,
    dims: HashMap<String, (f64, f64)>,
    log: Vec<String>,
    ai: Vec<Value>,
    own: BTreeMap<&'static str, usize>,
}

impl<'a> Gen<'a> {
    fn role_def(&self, role: &str) -> Option<&'a Value> { arr(&self.rules["자료역할"]).into_iter().find(|r| sv(&r["역할"]) == role) }

    fn drawing_rot(&mut self, path: &str) -> (i64, Option<Value>) {
        let rule = &self.rules["도면PDF"];
        let crop = rule.get("자르기").cloned();
        let Some(src) = &self.src else { return (0, crop) };
        let d = match self.dims.get(path) {
            Some(d) => *d,
            None => {
                let d = pdfr::page_mm(&join_rel(src, path), 1).unwrap_or((420.0, 297.0));
                self.dims.insert(path.to_string(), d);
                d
            }
        };
        if d.1 > d.0 * 1.05 { (rule.get("세로면돌리기").and_then(|v| v.as_i64()).unwrap_or(90), crop) } else { (0, crop) }
    }

    fn collect(&mut self, pj: &Value, setting: &Value, pageclass: &[Value]) -> Proj {
        let no = sv(&pj["연번"]);
        let folder = sv(&pj["폴더"]);
        let reason_set = sv(&setting["선정이유"]);
        let reason = if reason_set.is_empty() { sv(&pj["선정이유"]) } else { reason_set.clone() };
        let text = if reason_set.is_empty() { folder.clone() } else { format!("{} ({})", sv(&pj["프로젝트명"]), reason_set) };
        let files = arr(&pj["파일"]);
        let tfiles = files.iter().map(|x| sv(&x["이름"])).collect::<Vec<_>>().join(" ");
        let marks = phase_marks(&self.rules["단계규칙"], &text, &tfiles, &reason);
        let mut result = String::new();
        for r in arr(&self.rules["결과말"]) {
            if strs(&r["말"]).iter().any(|w| text.contains(w.as_str())) { result = sv(&r["결과"]); break; }
        }
        let mut assets = vec![];
        let mut reports = vec![];
        let mut gamri = 0;
        let mut dwg_pdf = 0;
        let mut year = String::new();
        let roles = arr(&self.rules["자료역할"]);
        for f in &files {
            let kind = sv(&f["종류"]);
            let path = sv(&f["경로"]);
            let fname = sv(&f["이름"]);
            let sub = sv(&f["도면"]);
            let y = sv(&f["수정일"]).chars().take(4).collect::<String>();
            if y > year { year = y; }
            match kind.as_str() {
                "감리일지" => { gamri += 1; continue; }
                "제안서·설명서PDF" | "색채계획PDF" => { reports.push(path.clone()); continue; }
                _ => {}
            }
            if kind == "도면PDF" { dwg_pdf += 1; }
            for r in &roles {
                let role = sv(&r["역할"]);
                let by_kind = strs(&r["종류"]).contains(&kind);
                let by_dwg = !sub.is_empty() && strs(&r["도면"]).contains(&sub) && (kind == "도면PDF" || kind == "도면DWG");
                if !(by_kind || by_dwg) { continue; }
                let namew = strs(&r["이름말"]);
                if !namew.is_empty() && !namew.iter().any(|w| fname.contains(w.as_str())) { continue; }
                let pri = strs(&r["우선말"]);
                let avoid = strs(&r["피할말"]);
                let mut rank = pri.iter().position(|w| fname.contains(w.as_str())).map(|i| i as i64).unwrap_or(50);
                if avoid.iter().any(|w| fname.contains(w.as_str())) { rank += 100; }
                let fit = r.get("맞춤").map(sv).unwrap_or("cover".into());
                if kind == "도면DWG" {
                    assets.push(Asset { role, src: "DWG", path: path.clone(), page: None, crop: None, rot: 0, fit, rank: rank + 1000, name: fname.clone() });
                } else if kind == "도면PDF" {
                    let (rot, crop) = self.drawing_rot(&path);
                    assets.push(Asset { role, src: "파일", path: path.clone(), page: Some(1), crop, rot, fit, rank, name: fname.clone() });
                } else {
                    assets.push(Asset { role, src: "파일", path: path.clone(), page: None, crop: None, rot: 0, fit, rank, name: fname.clone() });
                }
            }
        }
        // AI(또는 작가님)가 분류해 둔 보고서 쪽
        for (i, e) in pageclass.iter().enumerate() {
            let path = sv(&e["파일"]);
            if !path.starts_with(&format!("{}/", folder)) { continue; }
            let role = sv(&e["역할"]);
            let fit = e.get("맞춤").map(sv).filter(|s| !s.is_empty())
                .or_else(|| self.role_def(&role).and_then(|r| r.get("맞춤")).map(sv)).unwrap_or("contain".into());
            assets.push(Asset { role, src: "쪽분류", path, page: e.get("쪽").and_then(|v| v.as_i64()), crop: e.get("자르기").cloned().filter(|v| v.is_array()),
                rot: e.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0), fit, rank: 200 + i as i64, name: sv(&e["이름"]) });
        }
        assets.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.path.cmp(&b.path)));
        let name = sv(&setting["이름"]);
        Proj {
            key: format!("P{}", no), no, folder,
            name: if name.is_empty() { sv(&pj["프로젝트명"]) } else { name },
            reason, text, marks, result, assets, reports, gamri, dwg_pdf, used: HashMap::new(),
            year: if sv(&setting["연도"]).is_empty() { year } else { sv(&setting["연도"]) },
        }
    }

    /// 역할 → 자료 고르기 (같은 쪽에서 안 겹치게, 덜 쓴 것부터, 순위대로; 없으면 「역할대신」)
    fn pick(&self, p: &Proj, role: &str, on_page: &HashSet<String>, hint: &str) -> Option<(Asset, bool)> {
        let hw: Vec<&str> = hint.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 2).collect();
        let mut chain = vec![(role.to_string(), false)];
        for r in strs(&self.rules["역할대신"][role]) { chain.push((r, true)); }
        for allow_dwg in [false, true] {
            for (r, alt) in &chain {
                let mut c: Vec<&Asset> = p.assets.iter().filter(|a| &a.role == r && (allow_dwg || a.src != "DWG") && !on_page.contains(&a.key())).collect();
                c.sort_by_key(|a| (p.used.get(&a.key()).cloned().unwrap_or(0), if hw.iter().any(|w| a.name.contains(w)) { 0 } else { 1 }, a.rank));
                if let Some(a) = c.first() { return Some(((*a).clone(), *alt)); }
            }
        }
        None
    }

    /// 쪽 종류 조건 · 점수
    fn score(&self, p: &Proj, t: &Value) -> (bool, f64, Vec<String>) {
        let cond = &t["조건"];
        let mut why = vec![];
        let mut ok = true;
        let has = |ph: &str| p.marks.contains_key(ph);
        for ph in strs(&cond["단계"]) {
            if has(&ph) { why.push(format!("단계 {} {}", ph, p.marks[&ph])); } else { ok = false; why.push(format!("단계 {} 없음", ph)); }
        }
        for alt in strs(&cond["단계모두"]) {
            let hit = alt.split('|').find(|a| has(a));
            match hit { Some(h) => why.push(format!("단계 {} {}", h, p.marks[h])), None => { ok = false; why.push(format!("단계 {} 없음", alt)); } }
        }
        if let Some(o) = cond["자료"].as_object() {
            for (role, n) in o {
                let need = n.as_u64().unwrap_or(1) as usize;
                let (real, all) = (p.count(role, false), p.count(role, true));
                if real >= need { why.push(format!("{} {}개", role, real)); }
                else if all >= need { why.push(format!("{} DWG만 {}개", role, all)); }
                else { ok = false; why.push(format!("{} 없음", role)); }
            }
        }
        if let Some(o) = cond["자료합"].as_object() {
            let sum: usize = o.keys().map(|r| p.count(r, true)).sum();
            let need = cond.get("최소").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
            if sum >= need { why.push(format!("{} 합 {}개", o.keys().cloned().collect::<Vec<_>>().join("+"), sum)); } else { ok = false; why.push(format!("{} 합 {}개 < {}", o.keys().cloned().collect::<Vec<_>>().join("+"), sum, need)); }
        }
        if let Some(n) = cond.get("도면PDF").and_then(|v| v.as_u64()) {
            if p.dwg_pdf as u64 >= n { why.push(format!("도면PDF {}장", p.dwg_pdf)); } else { ok = false; why.push(format!("도면PDF {}장 < {}", p.dwg_pdf, n)); }
        }
        let mut s = t.get("기본점수").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if let Some(o) = t["선정이유가점"].as_object() {
            for (w, v) in o {
                if p.text.contains(w.as_str()) { s += v.as_f64().unwrap_or(0.0); why.push(format!("선정이유 「{}」 +{}", w, v)); }
            }
        }
        // 채움률: 칸에 진짜 자료가 들어가는 정도(그대로 1 · 대신 0.5 · DWG만 0.25)
        let mut tot = 0.0;
        let mut got = 0.0;
        for slot in arr(&t["칸"]) {
            let role = sv(&slot["역할"]);
            if role.is_empty() { continue; }
            tot += 1.0;
            if let Some((a, alt)) = self.pick(p, &role, &HashSet::new(), "") {
                got += if a.src == "DWG" { 0.25 } else if alt { 0.5 } else { 1.0 };
            }
        }
        if tot > 0.0 {
            let fr = got / tot;
            s += 30.0 * fr;
            why.push(format!("채움률 {:.0}% +{:.0}", fr * 100.0, 30.0 * fr));
        }
        (ok, s, why)
    }

    fn text_slot(&mut self, b: &mut Map<String, Value>, g: &Value, n_proj: usize, refs: &[String]) {
        let who = sv(&g["누가"]);
        let order = sv(&g["지시"]).replace("{N}", &n_proj.to_string());
        b.insert("text".into(), json!(format!("[{}] {}", who, if order.is_empty() { "글" } else { &order })));
        let mut gs = json!({"누가": who, "자수": g["자수"].clone(), "지시": order});
        if !refs.is_empty() { gs["참고"] = json!(refs); }
        b.insert("글슬롯".into(), gs);
        *self.own.entry(if who == "작가" { "작가 글" } else { "AI 글" }).or_insert(0) += 1;
    }

    /// 칸 채우기
    #[allow(clippy::too_many_arguments)]
    fn fill_page(&mut self, t: &Value, p: Option<&mut Proj>, projs_all: &[Proj], info: &Value, author: &Value, sec: &str, extra: &mut Vec<Value>) -> Value {
        let n_proj = projs_all.len();
        let mut blocks = vec![];
        let mut on_page: HashSet<String> = HashSet::new();
        let mut p = p;
        let mut slot_log = vec![];
        for slot in arr(&t["칸"]) {
            let mut b = Map::new();
            for k in ["k", "label", "c", "n", "r", "m"] { b.insert(k.into(), slot[k].clone()); }
            if let Some(x) = slot.get("확인") { b.insert("확인".into(), x.clone()); }
            let label = sv(&slot["label"]);
            // 특수 블록
            let sp = sv(&slot["특수"]);
            if !sp.is_empty() {
                b.insert("특수".into(), json!(sp));
                if let Some(pp) = p.as_deref() { if sp == "감리타임라인" || sp == "도면목록" { b.insert("연번".into(), json!(pp.no)); } }
                if sp == "감리타임라인" && p.as_deref().map(|x| x.gamri == 0).unwrap_or(true) {
                    // 감리일지가 없는 프로젝트의 쪽(분야별계획에서 빌려 온 경우 등)
                    b.remove("특수");
                    b.insert("준비".into(), json!("감리일지 없음"));
                }
                slot_log.push(format!("    ▣ {} ← 프로그램(특수 {})", label, sp));
                *self.own.entry("프로그램 칸").or_insert(0) += 1;
                blocks.push(Value::Object(b));
                continue;
            }
            // 프로그램이 쓰는 글
            let pg = sv(&slot["프로그램글"]);
            if pg == "역할" {
                if let Some(pp) = p.as_deref() {
                    let mut ph: Vec<String> = phase_order(self.rules).into_iter().filter(|k| pp.marks.get(k).map(|m| m != "○").unwrap_or(false)).collect();
                    if !pp.result.is_empty() && pp.result != "턴키" { ph.push(pp.result.clone()); }
                    b.insert("text".into(), json!(ph.join(" · ")));
                    b.insert("확인".into(), json!("역할 범위 · 결과 표기 (선정이유에서 읽음)"));
                    slot_log.push(format!("    ▣ {} ← 프로그램(단계 · 결과)", label));
                    *self.own.entry("프로그램 칸").or_insert(0) += 1;
                }
            } else if pg == "표지" {
                let mut lines = vec![sv(&author["이름"]), sv(&author["부제"]), sv(&author["기간"]), String::new()];
                for q in projs_all { lines.push(format!("{} {}", q.no, sv(&info[&q.key]["짧은이름"]))); }
                b.insert("text".into(), json!(lines.join("\n")));
                slot_log.push(format!("    ▣ {} ← 프로그램(인적사항 · 프로젝트 목록)", label));
                *self.own.entry("프로그램 칸").or_insert(0) += 1;
            }
            // 인적사항
            let ak = sv(&slot["작가정보"]);
            if !ak.is_empty() {
                let v = sv(&author[&ak]);
                if !v.is_empty() {
                    b.insert("text".into(), json!(v));
                    b.insert("작가정보".into(), json!(ak));
                    slot_log.push(format!("    ✓ {} ← 인적사항 「{}」", label, ak));
                    *self.own.entry("인적사항").or_insert(0) += 1;
                } else if let Some(g) = slot.get("없으면글") {
                    b.insert("작가정보".into(), json!(ak));
                    self.text_slot(&mut b, g, n_proj, &[]);
                    slot_log.push(format!("    ✎ {} ← 인적사항 「{}」 비어 있음 → AI 글", label, ak));
                } else {
                    b.insert("작가정보".into(), json!(ak));
                    b.insert("준비".into(), json!(format!("인적사항 「{}」을 통합정보 탭에서 적어 주세요", ak)));
                    slot_log.push(format!("    ○ {} ← 인적사항 「{}」 비어 있음", label, ak));
                    *self.own.entry("작가 글").or_insert(0) += 1;
                }
            }
            // 그림 역할
            let role = sv(&slot["역할"]);
            let mut filled = false;
            if !role.is_empty() {
                let cur_key = p.as_deref().map(|x| x.key.clone()).unwrap_or_default();
                let (tkey, rr): (String, String) = if let Some(i) = role.strip_prefix("프로젝트대표그림:") {
                    (projs_all.get(i.parse::<usize>().unwrap_or(1).saturating_sub(1)).map(|x| x.key.clone()).unwrap_or_default(), "대표그림".into())
                } else if role == "첫프로젝트대표그림" {
                    (projs_all.first().map(|x| x.key.clone()).unwrap_or_default(), "대표그림".into())
                } else {
                    (cur_key.clone(), role.clone())
                };
                let found = {
                    let q: Option<&Proj> = if !cur_key.is_empty() && tkey == cur_key { p.as_deref() } else { projs_all.iter().find(|x| x.key == tkey) };
                    q.map(|q| (self.pick(q, &rr, &on_page, &label), q.reports.clone()))
                };
                if let Some((got, reports)) = found {
                    match got {
                        Some((a, alt)) if a.src != "DWG" => {
                            b.insert("그림".into(), a.spec());
                            on_page.insert(a.key());
                            if a.src == "쪽분류" && a.crop.is_none() { b.insert("확인".into(), json!("보고서 쪽 통째 — 「그림 손보기」로 범위 잡기")); }
                            if a.src == "파일" && a.page.is_some() { b.insert("확인".into(), json!("도면 돌림 · 표제란 자르기를 규칙으로 함 — 맞는지")); }
                            slot_log.push(format!("    ● {} ← {}{} [{}{}]", label, a.name, a.page.map(|x| format!(" p{}", x)).unwrap_or_default(), if a.src == "쪽분류" { "쪽분류 · " } else { "파일 · " }, if alt { format!("{} 대신 {}", rr, a.role) } else { rr.clone() }));
                            *self.own.entry(if a.src == "쪽분류" { "AI 분류 그림" } else { "프로그램 그림" }).or_insert(0) += 1;
                            filled = true;
                            if tkey == cur_key { if let Some(pp) = p.as_deref_mut() { *pp.used.entry(a.key()).or_insert(0) += 1; } }
                        }
                        Some((a, _)) => {
                            b.insert("후보".into(), json!([a.path]));
                            b.insert("메모".into(), json!("DWG만 있음 → CAD에서 PDF로 내보내 자료소스에 두면 다음 생성에서 자동으로 들어감"));
                            on_page.insert(a.key());
                            slot_log.push(format!("    ◐ {} ← DWG만 ({})", label, a.name));
                            *self.own.entry("작가 준비").or_insert(0) += 1;
                            filled = true;
                        }
                        None => {}
                    }
                    if !filled && !reports.is_empty() && slot.get("없으면글").is_none() {
                        b.insert("후보".into(), json!(reports.clone()));
                        b.insert("메모".into(), json!(format!("「{}」 자료 없음 — 보고서 쪽 분류(AI)가 필요: AI요청 참고", rr)));
                        slot_log.push(format!("    ◐ {} ← {} 없음, 보고서 쪽 분류 필요", label, rr));
                        *self.own.entry("AI 분류 대기").or_insert(0) += 1;
                        extra.push(json!({"일": "보고서 쪽 분류", "구역": sec, "칸": label, "역할": rr, "보고서": reports}));
                        filled = true;
                    }
                }
                if !filled {
                    if let Some(g) = slot.get("없으면글") {
                        let refs = p.as_deref().map(|x| x.reports.clone()).unwrap_or_default();
                        self.text_slot(&mut b, g, n_proj, &refs);
                        slot_log.push(format!("    ✎ {} ← {} 없음 → 글 칸", label, rr_name(&role)));
                    } else {
                        b.insert("준비".into(), json!(format!("자료 없음: {}", rr_name(&role))));
                        slot_log.push(format!("    ○ {} ← {} 없음", label, rr_name(&role)));
                        *self.own.entry("작가 준비").or_insert(0) += 1;
                    }
                }
            }
            if let Some(g) = slot.get("글") {
                let refs = p.as_deref().map(|x| x.reports.clone()).unwrap_or_default();
                self.text_slot(&mut b, g, n_proj, &refs);
                if !b.contains_key("그림") { slot_log.push(format!("    ✎ {} ← {} 글", label, sv(&g["누가"]))); }
            }
            blocks.push(Value::Object(b));
        }
        // 프로젝트 카드 자리
        if let Some(cz) = t.get("카드자리").filter(|v| v.is_object()) {
            let (c0, n0, r0, m0) = (cz["c"].as_i64().unwrap_or(6), cz["n"].as_i64().unwrap_or(6), cz["r"].as_i64().unwrap_or(0), cz["m"].as_i64().unwrap_or(12));
            let cols = cz["열"].as_i64().unwrap_or(2).max(1);
            let rows = ((n_proj as i64) + cols - 1) / cols.max(1);
            let (cw, rh) = (n0 / cols, if rows > 0 { m0 / rows } else { m0 });
            for (i, q) in projs_all.iter().enumerate() {
                let (ci, ri) = (i as i64 % cols, i as i64 / cols);
                blocks.push(json!({"k": "img", "label": "", "c": c0 + ci * cw, "n": cw, "r": r0 + ri * rh, "m": rh, "pc": q.key, "특수": "프로젝트카드"}));
            }
            slot_log.push(format!("    ▣ 프로젝트 카드 {}장 ← 프로그램({}열 × {}줄)", n_proj, cols, rows));
            *self.own.entry("프로그램 칸").or_insert(0) += 1;
        }
        self.log.extend(slot_log);
        Value::Array(blocks)
    }
}
fn phase_order(rules: &Value) -> Vec<String> { arr(&rules["단계규칙"]["단계"]).iter().map(|p| sv(&p["이름"])).collect() }
fn rr_name(r: &str) -> String { r.replace("프로젝트대표그림:", "프로젝트 대표그림 ").replace("첫프로젝트대표그림", "첫 프로젝트 대표그림") }


/// 칸이 판 안에 있고 서로 겹치지 않는지
fn grid_check(blocks: &[Value]) -> Vec<String> {
    let mut errs = vec![];
    let r = |b: &Value, k: &str| b[k].as_i64().unwrap_or(0);
    for (i, b) in blocks.iter().enumerate() {
        if r(b, "c") < 0 || r(b, "r") < 0 || r(b, "c") + r(b, "n") > 12 || r(b, "r") + r(b, "m") > 12 || r(b, "n") < 1 || r(b, "m") < 1 {
            errs.push(format!("「{}」 판 밖", sv(&b["label"])));
        }
        for b2 in &blocks[i + 1..] {
            let ox = r(b, "c") < r(b2, "c") + r(b2, "n") && r(b2, "c") < r(b, "c") + r(b, "n");
            let oy = r(b, "r") < r(b2, "r") + r(b2, "m") && r(b2, "r") < r(b, "r") + r(b, "m");
            if ox && oy { errs.push(format!("「{}」 · 「{}」 겹침", sv(&b["label"]), sv(&b2["label"]))); }
        }
    }
    errs
}

fn type_of_name(rules: &Value, name: &str, tpl: &str) -> String {
    if tpl == "P9" { return "단계비교".into(); }
    for w in arr(&rules["비교이름말"]) {
        let a = strs(w);
        if a.len() == 2 && name.contains(a[0].as_str()) { return a[1].clone(); }
    }
    format!("?{}", name)
}

// ───────────────────────── 설정 ─────────────────────────
fn default_setting(manifest: &Value, prev: Option<&Value>, rules: &Value) -> Value {
    let projs = arr(&manifest["프로젝트"]);
    let mut bundles = vec![json!({"종류": "공통", "장수": 3})];
    for p in &projs { bundles.push(json!({"종류": "프로젝트", "연번": sv(&p["연번"]), "장수": null})); }
    bundles.push(json!({"종류": "마무리", "장수": 1}));
    let mut author = Map::new();
    for kv in arr(&rules["작가정보칸"]) { author.insert(sv(&kv[0]), json!("")); }
    let mut pinfo = Map::new();
    let mut from = String::new();
    // 이전 배치표가 있으면: 작가님이 확인한 이름 · 인적사항 글을 처음 한 번 옮겨 옴 (이후로는 설정 파일이 원본)
    if let Some(pl) = prev {
        from = sv(&pl["버전"]);
        let pr = &pl["프로젝트"];
        author.insert("이름".into(), pr["C"]["이름"].clone());
        for p in &projs {
            let k = format!("P{}", sv(&p["연번"]));
            if pr[&k].is_object() {
                pinfo.insert(sv(&p["연번"]), json!({"이름": pr[&k]["이름"], "짧은이름": pr[&k]["짧은이름"], "연도": pr[&k]["연도"], "결과": pr[&k]["결과"]}));
            }
        }
        let map = [("한 줄 소개", "한줄소개"), ("프로필", "프로필"), ("강점 1", "강점1"), ("강점 2", "강점2"), ("강점 3", "강점3"), ("경력 흐름", "경력흐름"),
            ("그 밖의 주요 업무", "그밖업무"), ("다루는 도구", "도구"), ("현상설계 · 제안서", "기타현상"), ("실무 · 기타", "기타실무")];
        for pg in arr(&pl["쪽"]) {
            for b in arr(&pg["블록"]) {
                let l = sv(&b["label"]);
                let t = sv(&b["text"]);
                if t.is_empty() { continue; }
                for (w, k) in map { if l.starts_with(w) && sv(&author[k]).is_empty() { author.insert(k.into(), json!(t)); } }
                if l == "PORTFOLIO" {
                    let ls: Vec<&str> = t.lines().collect();
                    if ls.len() >= 3 { author.insert("부제".into(), json!(ls[1])); author.insert("기간".into(), json!(ls[2])); }
                }
            }
        }
    }
    for p in &projs {
        let k = sv(&p["연번"]);
        let mut o = pinfo.get(&k).cloned().unwrap_or(json!({}));
        o["연번"] = json!(k);
        o["선정이유"] = json!("");
        pinfo.insert(k, o);
    }
    json!({
        "설명": "P-004 배치생성 설정. 「묶음」 차례가 곧 쪽 차례이고 시안 둘째 탭줄. 장수 null = 남은 쪽을 점수대로 나눔. 선정이유를 적으면 폴더 이름 대신 그 말로 단계 · 가점을 읽음. 시안의 통합정보 탭에서 고치고 「설정 내보내기」를 누르면 새 설정 파일이 생김.",
        "총쪽수": 27,
        "배분": "점수순",
        "최소점수": 50,
        "묶음": bundles,
        "프로젝트정보": Value::Object(pinfo),
        "인적사항": Value::Object(author),
        "가져온곳": if from.is_empty() { "자료목록(폴더 이름)".to_string() } else { format!("이름 · 인적사항 글은 이전 배치표({})에서 한 번 옮겨 옴", from) }
    })
}

// ───────────────────────── 쪽분류 뽑기 ─────────────────────────
fn harvest(work: &Path, plan_path: &Path, rules: &Value) -> Result<PathBuf, String> {
    let plan = read_json(plan_path)?;
    let manifest = read_json(&work.join("자료목록.json"))?;
    let mut kind: HashMap<String, String> = HashMap::new();
    for p in arr(&manifest["프로젝트"]) { for f in arr(&p["파일"]) { kind.insert(sv(&f["경로"]), sv(&f["종류"])); } }
    let words: Vec<(String, String)> = arr(&rules["보고서쪽분류"]["이름말→역할"]).iter().map(|w| (sv(&w[0]), sv(&w[1]))).collect();
    let mut seen = HashSet::new();
    let mut out = vec![];
    for pg in arr(&plan["쪽"]) {
        for b in arr(&pg["블록"]) {
            let Some(g) = b.get("그림").filter(|v| v.is_object()) else { continue };
            let f = sv(&g["파일"]);
            let k = kind.get(&f).cloned().unwrap_or_default();
            if !(k == "제안서·설명서PDF" || k == "색채계획PDF") { continue; }
            let key = format!("{}|{}|{}", f, sv(&g["쪽"]), g["자르기"]);
            if !seen.insert(key) { continue; }
            let label = sv(&b["label"]);
            let role = words.iter().find(|(w, _)| label.contains(w.as_str())).map(|(_, r)| r.clone()).unwrap_or_else(|| match sv(&b["k"]).as_str() {
                "img" => "투시도".into(), "tbl" => "개요표".into(), _ => "개념도".into(),
            });
            let mut e = json!({"파일": f, "쪽": g["쪽"], "역할": role, "이름": label, "맞춤": g["맞춤"]});
            if g["자르기"].is_array() { e["자르기"] = g["자르기"].clone(); }
            if g.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0) != 0 { e["돌리기"] = g["돌리기"].clone(); }
            out.push(e);
        }
    }
    let stem = plan_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let op = work.join(format!("쪽분류_{}에서.json", stem));
    let doc = json!({"설명": "보고서(그림뿐인 PDF) 쪽마다 무엇이 있는지. P-004가 자료역할로 씀. 이 파일은 손본 배치표에서 뽑은 것 — 칸 이름(label)을 규칙 「보고서쪽분류 · 이름말→역할」로 역할에 붙임.",
        "누가": format!("{} 의 칸에서 뽑음 ({})", stem, VERSION), "만든때": Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), "쪽": out});
    if op.exists() { return Err(format!("{} 가 이미 있어 덮어쓰지 않습니다", op.display())); }
    fs::write(&op, serde_json::to_string_pretty(&doc).unwrap()).map_err(|e| e.to_string())?;
    Ok(op)
}

// ───────────────────────── 쪽 목록 그림 (AI가 보고서 쪽을 분류할 때 보는 것) ─────────────────────────
fn contact_sheet(src: &Path, rel: &str, out_dir: &Path, stem: &str) -> Result<(usize, Vec<String>), String> {
    let path = join_rel(src, rel);
    let n = pdfr::page_count(&path)?;
    let (tw, th, cols, per) = (300u32, 212u32, 6u32, 48usize);
    let mut names = vec![];
    for (si, start) in (0..n).step_by(per).enumerate() {
        let end = (start + per).min(n);
        let name = if n > per { format!("{}_{:02}.jpg", stem, si + 1) } else { format!("{}.jpg", stem) };
        let k = (end - start) as u32;
        let rows = (k + cols - 1) / cols;
        let mut sheet = image::RgbImage::from_pixel(cols * (tw + 10) + 10, rows * (th + 30) + 10, image::Rgb([240, 240, 240]));
        for i in start..end {
            let j = (i - start) as u32;
            let png = pdfr::render_png(&path, i + 1, 20.0)?;
            let im = image::load_from_memory(&png).map_err(|e| e.to_string())?.thumbnail(tw, th).to_rgb8();
            let (x, y) = (10 + (j % cols) * (tw + 10), 30 + (j / cols) * (th + 30));
            image::imageops::overlay(&mut sheet, &im, x as i64, y as i64);
            draw_num(&mut sheet, x, y - 22, i + 1);
        }
        sheet.save(out_dir.join(&name)).map_err(|e| e.to_string())?;
        names.push(name);
    }
    Ok((n, names))
}
fn draw_num(im: &mut image::RgbImage, x: u32, y: u32, n: usize) {
    const F: [[u8; 5]; 10] = [[7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1], [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 1, 1], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7]];
    for (di, ch) in n.to_string().chars().enumerate() {
        let d = ch.to_digit(10).unwrap() as usize;
        for (ry, row) in F[d].iter().enumerate() {
            for cx in 0..3 {
                if row & (4 >> cx) != 0 {
                    for sy in 0..4 { for sx in 0..4 {
                        let (px, py) = (x + di as u32 * 16 + cx * 4 + sx, y + ry as u32 * 4 + sy);
                        if px < im.width() && py < im.height() { im.put_pixel(px, py, image::Rgb([200, 40, 40])); }
                    } }
                }
            }
        }
    }
}

// ───────────────────────── main ─────────────────────────
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opt: HashMap<String, String> = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") { opt.insert(k.to_string(), args.get(i + 1).cloned().unwrap_or_default()); i += 2; } else { i += 1; }
    }
    if let Err(e) = run(&opt) {
        eprintln!("[{}] 멈춤: {}", VERSION, e);
        std::process::exit(1);
    }
}

fn run(opt: &HashMap<String, String>) -> Result<(), String> {
    let usage = "쓰는 법: P-004_배치생성.exe --자료소스 <폴더> --작업소스 <06 폴더> --결과 <07 아래 폴더> [--설정 <파일>] [--규칙 <파일>] [--비교 <배치표>] [--꼬리 <말>]\n          P-004_배치생성.exe --작업소스 <06 폴더> --쪽분류뽑기 <배치표>";
    let work = PathBuf::from(opt.get("작업소스").ok_or(format!("--작업소스 가 필요합니다\n{}", usage))?);
    let exp = opt.get("내보내기").map(PathBuf::from).unwrap_or_else(|| work.parent().map(|p| p.join("10_배치표 내보내기")).unwrap_or_default());
    // 규칙: --규칙 > 06의 규칙_온톨로지*.json(가장 최근) > 안에 넣어 둔 기본 (기본은 06에 한 번 써 둠 — 작가님이 고칠 수 있게)
    // v2.6.13 프로그램 설정은 05\_System 을 먼저 봄 (없으면 06)
    let sd = pas_tools::sysdir::dirs_for(&work);
    let sdr: Vec<&Path> = sd.iter().map(|p| p.as_path()).collect();
    let (rules, rules_name) = match opt.get("규칙").map(PathBuf::from).or_else(|| newest(&sdr, "규칙_온톨로지", &[])) {
        Some(p) => (read_json(&p)?, p.file_name().unwrap().to_string_lossy().to_string()),
        None => {
            let p = work.join("규칙_온톨로지_v1.json");
            let _ = fs::write(&p, DEFAULT_RULES);
            println!("규칙 파일을 처음 만들었습니다: {}", p.display());
            (serde_json::from_str(DEFAULT_RULES).unwrap(), "규칙_온톨로지_v1.json (기본)".into())
        }
    };
    if let Some(pp) = opt.get("쪽분류뽑기") {
        let p = harvest(&work, Path::new(pp), &rules)?;
        println!("[{}] 쪽분류 저장: {}", VERSION, p.display());
        return Ok(());
    }
    let out = PathBuf::from(opt.get("결과").ok_or(format!("--결과 가 필요합니다\n{}", usage))?);
    let src = opt.get("자료소스").map(PathBuf::from);
    let manifest = read_json(&work.join("자료목록.json"))?;
    // 이전 배치표(사람이 만든 것 · 비교 기준) — 자동 생성분은 뺌
    let prev_path = opt.get("비교").map(PathBuf::from).or_else(|| newest(&[&work, &exp], "배치표", &["자동"]));
    let prev = prev_path.as_ref().and_then(|p| read_json(p).ok());
    // 설정: --설정 > 06 · 10의 설정_쪽배분*.json(가장 최근) > 새로 만들어 06에 씀
    let mut sde = sdr.clone(); sde.push(&exp);
    let (setting, set_name) = match opt.get("설정").map(PathBuf::from).or_else(|| newest(&sde, "설정_쪽배분", &[])) {
        Some(p) => (read_json(&p)?, p.file_name().unwrap().to_string_lossy().to_string()),
        None => {
            let s = default_setting(&manifest, prev.as_ref(), &rules);
            let p = work.join("설정_쪽배분_기본.json");
            fs::write(&p, serde_json::to_string_pretty(&s).unwrap()).map_err(|e| e.to_string())?;
            println!("쪽배분 설정을 처음 만들었습니다: {}", p.display());
            (s, "설정_쪽배분_기본.json (처음 만듦)".into())
        }
    };
    // 쪽분류(보고서 쪽 → 역할): 06의 쪽분류*.json 모두
    let mut pageclass: Vec<Value> = vec![];
    let mut pc_names = vec![];
    let mut pcs: Vec<PathBuf> = vec![];
    for d in &sd { for p in all_with(d, "쪽분류") { if !pcs.iter().any(|q| q.file_name() == p.file_name()) { pcs.push(p); } } }
    for p in pcs {
        if let Ok(v) = read_json(&p) { pageclass.extend(arr(&v["쪽"]).into_iter().cloned()); pc_names.push(p.file_name().unwrap().to_string_lossy().to_string()); }
    }
    let now = Local::now();
    let stamp = now.format("%Y%m%d-%H%M%S").to_string(); // v2.6.3: 초 단위 (같은 분에 다시 돌려도 덮어쓰지 않음)
    let mut g = Gen { rules: &rules, src: src.clone(), dims: HashMap::new(), log: vec![], ai: vec![], own: BTreeMap::new() };

    // 1) 묶음 읽기 · 쓸 프로젝트
    let bundles: Vec<Value> = arr(&setting["묶음"]).into_iter().cloned().collect();
    let by_no: HashMap<String, &Value> = arr(&manifest["프로젝트"]).into_iter().map(|p| (sv(&p["연번"]), p)).collect();
    let mut projs: Vec<Proj> = vec![];
    for b in &bundles {
        if sv(&b["종류"]) != "프로젝트" { continue; }
        let no = sv(&b["연번"]);
        let Some(pj) = by_no.get(&no) else { g.log.push(format!("! 묶음의 프로젝트 {} 가 자료목록에 없음", no)); continue };
        let st = &setting["프로젝트정보"][&no];
        projs.push(g.collect(pj, st, &pageclass));
    }
    // 프로젝트 정보(머리글 · 카드)
    let palette = strs(&rules["색"]);
    let author = &setting["인적사항"];
    let mut info = Map::new();
    info.insert("C".into(), json!({"연번": "", "이름": sv(&author["이름"]), "짧은이름": "", "연도": "", "역할": "", "선정이유": "", "색": sv(&rules["작가색"])}));
    for (i, p) in projs.iter().enumerate() {
        let st = &setting["프로젝트정보"][&p.no];
        let pick = |k: &str, d: String| { let v = sv(&st[k]); if v.is_empty() { d } else { v } };
        let roles: Vec<String> = phase_order(&rules).into_iter().filter(|k| p.marks.get(k).map(|m| m != "○").unwrap_or(false)).map(|k| k.replace(" · ", "·")).collect();
        info.insert(p.key.clone(), json!({"연번": p.no, "이름": p.name, "짧은이름": pick("짧은이름", p.name.clone()), "연도": p.year,
            "역할": roles.join(" · "), "결과": pick("결과", p.result.clone()), "선정이유": p.reason, "색": palette.get(i % palette.len().max(1)).cloned().unwrap_or("#333".into())}));
    }
    let info = Value::Object(info);

    // 2) 프로젝트마다 쪽 종류 점수
    let types: Vec<&Value> = arr(&rules["쪽종류"]);
    let mut cands: Vec<Vec<(usize, f64, bool, Vec<String>)>> = vec![];
    g.log.push(format!("[1] 프로젝트마다 쪽 종류 점수 (조건 ✓/✗ · 기본점수 + 선정이유 가점 + 채움률×30)"));
    for p in &projs {
        g.log.push(format!("\n  ■ {} {} — 선정이유 「{}」 · 결과 「{}」", p.no, p.name, p.reason, p.result));
        g.log.push(format!("    단계: {}", phase_order(&rules).iter().filter_map(|k| p.marks.get(k).map(|v| format!("{}{}", k, v))).collect::<Vec<_>>().join(" · ")));
        let mut rc: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for a in &p.assets { let e = rc.entry(a.role.clone()).or_insert((0, 0)); if a.src == "DWG" { e.1 += 1 } else { e.0 += 1 } }
        g.log.push(format!("    자료역할: {}{}", rc.iter().map(|(k, (a, d))| format!("{} {}{}", k, a, if *d > 0 { format!("(+DWG {})", d) } else { String::new() })).collect::<Vec<_>>().join(" · "),
            if p.gamri > 0 { format!(" · 감리기록 {}", p.gamri) } else { String::new() }));
        let mut v = vec![];
        for (ti, t) in types.iter().enumerate() {
            let (ok, s, why) = g.score(p, t);
            g.log.push(format!("    {} {:<6} {:>5.1}점  {}", if ok { "✓" } else { "✗" }, sv(&t["id"]), s, why.join(" · ")));
            v.push((ti, s, ok, why));
        }
        cands.push(v);
    }

    // 3) 장수 나누기
    let total = setting["총쪽수"].as_u64().unwrap_or(27) as usize;
    let min_score = setting["최소점수"].as_f64().unwrap_or(50.0);
    let fixed_n = |b: &Value| b["장수"].as_u64().map(|x| x as usize);
    let mut fixed_sum = 0;
    let mut auto_projs = vec![];
    for b in &bundles {
        match fixed_n(b) { Some(n) => fixed_sum += n, None => if sv(&b["종류"]) == "프로젝트" { auto_projs.push(sv(&b["연번"])); fixed_sum += 1 } else { fixed_sum += 1 } }
    }
    let mut spare = total.saturating_sub(fixed_sum);
    let opening = types.iter().position(|t| t["필수"].as_bool().unwrap_or(false)).unwrap_or(0);
    // 프로젝트별 고른 쪽 종류
    let mut chosen: HashMap<String, Vec<(usize, f64)>> = HashMap::new();
    for (pi, p) in projs.iter().enumerate() {
        let b = bundles.iter().find(|b| sv(&b["종류"]) == "프로젝트" && sv(&b["연번"]) == p.no).unwrap();
        let want = fixed_n(b).unwrap_or(1).max(1);
        let mut list = vec![(opening, cands[pi][opening].1)];
        let mut rest: Vec<&(usize, f64, bool, Vec<String>)> = cands[pi].iter().filter(|c| c.2 && c.0 != opening).collect();
        rest.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        for c in rest.iter().take(want - 1) { list.push((c.0, c.1)); }
        chosen.insert(p.no.clone(), list);
    }
    // 장수를 비운(자동) 프로젝트: 남은 쪽을 점수순으로 (한 쪽 더 받을 때마다 0.8배)
    let mode = sv(&setting["배분"]);
    loop {
        if spare == 0 { break; }
        let mut best: Option<(String, usize, f64)> = None;
        for (pi, p) in projs.iter().enumerate() {
            if !auto_projs.contains(&p.no) { continue; }
            let have = &chosen[&p.no];
            let decay = 0.8f64.powi(have.len() as i32 - 1);
            for c in &cands[pi] {
                if !c.2 || c.0 == opening || have.iter().any(|h| h.0 == c.0) || c.1 < min_score { continue; }
                let s = if mode == "돌아가며" { 1000.0 - have.len() as f64 * 100.0 + c.1 / 10.0 } else { c.1 * decay };
                if best.as_ref().map(|b| s > b.2).unwrap_or(true) { best = Some((p.no.clone(), c.0, s)); }
            }
        }
        let Some((no, ti, s)) = best else { break };
        let raw = cands[projs.iter().position(|p| p.no == no).unwrap()][ti].1;
        chosen.get_mut(&no).unwrap().push((ti, raw));
        g.log.push(format!("  + {} 에 「{}」 (점수 {:.1} → 나눌 때 {:.1})", no, sv(&types[ti]["id"]), raw, s));
        spare -= 1;
    }
    // 차례: 쪽 종류 「순서」대로
    for v in chosen.values_mut() { v.sort_by_key(|(ti, _)| types[*ti]["순서"].as_i64().unwrap_or(99)); }

    // 4) 쪽 만들기 (묶음 차례대로)
    let fixed: Vec<&Value> = arr(&rules["고정쪽"]);
    let fixed_by = |id: &str| fixed.iter().find(|t| sv(&t["id"]) == id).cloned();
    let mut pages: Vec<Value> = vec![];
    let mut tabs: Vec<Value> = vec![];
    let mut grid_errs = vec![];
    let mut extra = vec![];
    let n_proj = projs.len();
    let mut proj_no_in_tabs = 0;
    let used_types: HashSet<(String, usize)> = chosen.iter().flat_map(|(no, v)| v.iter().map(move |(ti, _)| (no.clone(), *ti))).collect();
    g.log.push("\n[2] 묶음 · 쪽 차례".into());
    for b in &bundles {
        let kind = sv(&b["종류"]);
        let start = pages.len();
        let tab_name;
        match kind.as_str() {
            "프로젝트" => {
                let no = sv(&b["연번"]);
                let Some(pi) = projs.iter().position(|p| p.no == no) else { continue };
                proj_no_in_tabs += 1;
                tab_name = format!("프로젝트{} · {}", proj_no_in_tabs, sv(&info[&projs[pi].key]["짧은이름"]));
                let list = chosen[&no].clone();
                for (ti, s) in list {
                    let t = types[ti];
                    g.log.push(format!("\n  [{}] {} · {} (점수 {:.1})", pages.len() + 1, no, sv(&t["이름"]), s));
                    let key = projs[pi].key.clone();
                    let (head, ttl_slot, ttl_src) = title_of(t, &projs[pi]);
                    let mut pr = std::mem::replace(&mut projs[pi], dummy());
                    let others = projs_ref(&projs, pi, &pr);
                    let blocks = g.fill_page(t, Some(&mut pr), &others, &info, author, &key, &mut extra);
                    projs[pi] = pr;
                    if let Some(e) = grid_err(&blocks, pages.len() + 1) { grid_errs.push(e); }
                    if ttl_slot { g.ai.push(json!({"일": "대제목", "구역": key, "쪽": pages.len() + 1, "지시": sv(&t["대제목"]["지시"]), "자수": t["대제목"]["자수"]})); *g.own.entry("AI 글").or_insert(0) += 1; }
                    let mut pg = json!({"구역": key, "이름": sv(&t["이름"]), "틀": sv(&t["틀"]), "대제목": head, "묶음": tab_name, "쪽종류": sv(&t["id"]),
                        "메모": format!("P-004: 쪽 종류 「{}」 점수 {:.1}", sv(&t["id"]), s), "블록": blocks});
                    if ttl_slot { pg["대제목슬롯"] = json!(true); }
                    if !ttl_src.is_empty() { pg["대제목출처"] = json!(ttl_src); }
                    pages.push(pg);
                }
            }
            "분야별계획" => {
                tab_name = sv(&b["이름"]).chars().next().map(|_| sv(&b["이름"])).unwrap_or("분야별계획".into());
                let n = fixed_n(b).unwrap_or(1);
                let order = strs(&rules["묶음종류"]["분야별계획"]["분야순서"]);
                let mut pool: Vec<(usize, usize, f64)> = vec![]; // (프로젝트, 쪽종류, 점수)
                for (pi, p) in projs.iter().enumerate() {
                    for c in &cands[pi] {
                        let fe = sv(&types[c.0]["분야"]);
                        if !c.2 || c.0 == opening || fe.is_empty() || used_types.contains(&(p.no.clone(), c.0)) { continue; }
                        pool.push((pi, c.0, c.1));
                    }
                }
                pool.sort_by(|a, b| {
                    let fa = order.iter().position(|x| *x == sv(&types[a.1]["분야"])).unwrap_or(99);
                    let fb = order.iter().position(|x| *x == sv(&types[b.1]["분야"])).unwrap_or(99);
                    b.2.partial_cmp(&a.2).unwrap().then(fa.cmp(&fb))
                });
                let mut take: Vec<(usize, usize, f64)> = pool.into_iter().take(n).collect();
                take.sort_by_key(|x| (order.iter().position(|o| *o == sv(&types[x.1]["분야"])).unwrap_or(99), x.0));
                for (pi, ti, s) in take {
                    let t = types[ti];
                    let key = projs[pi].key.clone();
                    g.log.push(format!("\n  [{}] 분야별계획 · {} · {} (점수 {:.1})", pages.len() + 1, sv(&t["분야"]), projs[pi].no, s));
                    let (head, ttl_slot, ttl_src) = title_of(t, &projs[pi]);
                    let mut pr = std::mem::replace(&mut projs[pi], dummy());
                    let others = projs_ref(&projs, pi, &pr);
                    let blocks = g.fill_page(t, Some(&mut pr), &others, &info, author, &key, &mut extra);
                    projs[pi] = pr;
                    if let Some(e) = grid_err(&blocks, pages.len() + 1) { grid_errs.push(e); }
                    let mut pg = json!({"구역": key, "이름": format!("{} — {}", sv(&t["분야"]), sv(&t["이름"])), "틀": sv(&t["틀"]), "대제목": head, "묶음": tab_name, "쪽종류": sv(&t["id"]),
                        "메모": format!("P-004: 분야별계획 「{}」 점수 {:.1}", sv(&t["분야"]), s), "블록": blocks});
                    if ttl_slot { pg["대제목슬롯"] = json!(true); }
                    if !ttl_src.is_empty() { pg["대제목출처"] = json!(ttl_src); }
                    pages.push(pg);
                }
            }
            _ => {
                // 공통 · 개념정리 · 마무리: 고정쪽을 차례로
                tab_name = if sv(&b["이름"]).is_empty() { kind.clone() } else { sv(&b["이름"]) };
                let ids = strs(&rules["묶음종류"][&kind]["쪽"]);
                if ids.is_empty() { g.log.push(format!("! 묶음 종류 「{}」 를 규칙에서 못 찾음", kind)); continue; }
                let n = fixed_n(b).unwrap_or(ids.len().min(1));
                for k in 0..n {
                    let Some(t) = fixed_by(&ids[k % ids.len()]) else { continue };
                    let sec = { let s = sv(&t["구역"]); if s.is_empty() { if kind == "마무리" { "E".to_string() } else { "C".to_string() } } else { s } };
                    g.log.push(format!("\n  [{}] {} · {}", pages.len() + 1, tab_name, sv(&t["이름"])));
                    let mut head = match &t["대제목"] { Value::Object(o) => format!("[{}] {}", sv(&o["누가"]), sv(&o["지시"])), v => sv(v) };
                    head = head.replace("{N}", &n_proj.to_string());
                    let slot = matches!(&t["대제목"], Value::Object(o) if sv(&o["누가"]) == "AI");
                    let blocks = g.fill_page(t, None, &projs, &info, author, &sec, &mut extra);
                    if let Some(e) = grid_err(&blocks, pages.len() + 1) { grid_errs.push(e); }
                    let mut pg = json!({"구역": sec, "이름": sv(&t["이름"]), "틀": sv(&t["틀"]), "대제목": head, "묶음": tab_name, "쪽종류": sv(&t["id"]), "블록": blocks});
                    if t.get("헤더").and_then(|v| v.as_bool()) == Some(false) { pg["헤더"] = json!(false); }
                    if slot { pg["대제목슬롯"] = json!(true); }
                    pages.push(pg);
                }
            }
        }
        let cnt = pages.len() - start;
        if cnt > 0 { tabs.push(json!({"이름": tab_name, "종류": kind, "쪽": cnt})); }
        g.log.push(format!("  → 묶음 「{}」 {}장", tab_name, cnt));
    }

    // 5) 비교 (사람이 만든 배치표와)
    let mut cmp_lines = vec![];
    if let Some(pl) = &prev {
        cmp_lines.push(format!("\n[4] 비교 — 사람이 만든 배치표 「{}」 ({}) 와", prev_path.as_ref().unwrap().file_name().unwrap().to_string_lossy(), sv(&pl["버전"])));
        let mut hand: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for pg in arr(&pl["쪽"]) { hand.entry(sv(&pg["구역"])).or_default().push(type_of_name(&rules, &sv(&pg["이름"]), &sv(&pg["틀"]))); }
        let mut auto: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for pg in &pages { auto.entry(sv(&pg["구역"])).or_default().push(sv(&pg["쪽종류"])); }
        let (mut same, mut tot_h) = (0usize, 0usize);
        let keys: HashSet<String> = hand.keys().chain(auto.keys()).cloned().collect();
        let mut keys: Vec<String> = keys.into_iter().collect();
        keys.sort();
        for k in keys {
            let h = hand.get(&k).cloned().unwrap_or_default();
            let a = auto.get(&k).cloned().unwrap_or_default();
            let mut aa = a.clone();
            let mut hit = 0;
            for x in &h { if let Some(i) = aa.iter().position(|y| y == x) { aa.remove(i); hit += 1; } }
            same += hit;
            tot_h += h.len();
            cmp_lines.push(format!("  {:<4} 사람 {}장 [{}]\n       자동 {}장 [{}]  → 같은 종류 {}장", k, h.len(), h.join(", "), a.len(), a.join(", "), hit));
        }
        cmp_lines.push(format!("  합계: 사람 {}장 · 자동 {}장 · 같은 종류 {}장 ({:.0}%)", tot_h, pages.len(), same, if tot_h > 0 { same as f64 / tot_h as f64 * 100.0 } else { 0.0 }));
    }

    // 6) 쓰기
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let auto_dir = work.join("자동생성");
    fs::create_dir_all(&auto_dir).map_err(|e| e.to_string())?;
    let tail = opt.get("꼬리").cloned().unwrap_or_default();
    let plan_name = format!("배치표_자동_{}{}.json", stamp, if tail.is_empty() { String::new() } else { format!("_{}", tail) });
    let plan_path = auto_dir.join(&plan_name);
    let own_txt = g.own.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(" · ");
    let plan = json!({
        "버전": format!("자동 {} ({})", stamp, VERSION),
        "설명": format!("P-004가 규칙 「{}」 · 설정 「{}」 · 쪽분류 {}개 파일로 만든 배치표. 클로드가 짜 넣지 않음.", rules_name, set_name, pc_names.len()),
        "판": rules["판"], "글자위계": rules["글자위계"], "단계규칙": rules["단계규칙"],
        "프로젝트": info, "쪽": pages, "손본내역": [],
        "묶음": tabs,
        "쪽배분설정": setting,
        "인적사항칸": rules["작가정보칸"],
        "생성근거": {"규칙": rules_name, "설정": set_name, "쪽분류": pc_names, "몫": g.own, "판 점검": if grid_errs.is_empty() { json!("칸이 모두 판 안 · 겹침 없음") } else { json!(grid_errs) }}
    });
    let mut plan = plan;
    // 글답*.json(AI가 채운 글)을 같은 쪽 · 같은 칸 이름에 넣음
    let mut answered = 0;
    for ap in all_with(&work, "글답") {
        let Ok(a) = read_json(&ap) else { continue };
        for e in arr(&a["답"]) {
            for pg in plan["쪽"].as_array_mut().unwrap() {
                if sv(&pg["구역"]) != sv(&e["구역"]) || sv(&pg["쪽종류"]) != sv(&e["쪽종류"]) { continue; }
                if sv(&e["칸"]) == "대제목" { pg["대제목"] = e["text"].clone(); pg.as_object_mut().unwrap().remove("대제목슬롯"); answered += 1; continue; }
                for b in pg["블록"].as_array_mut().unwrap() {
                    if sv(&b["label"]) == sv(&e["칸"]) && b.get("글슬롯").is_some() { b["text"] = e["text"].clone(); b["글슬롯"]["채움"] = json!(true); answered += 1; }
                }
            }
        }
    }
    fs::write(&plan_path, serde_json::to_string_pretty(&plan).unwrap()).map_err(|e| e.to_string())?;
    // AI요청: 글 칸 목록 + 보고서 쪽 분류(쪽 목록 그림)
    let mut ai_list = g.ai.clone();
    for pg in arr(&plan["쪽"]) {
        for b in arr(&pg["블록"]) {
            if let Some(gs) = b.get("글슬롯") {
                if sv(&gs["누가"]) == "AI" && gs.get("채움").is_none() {
                    ai_list.push(json!({"일": "글", "구역": pg["구역"], "쪽종류": pg["쪽종류"], "칸": b["label"], "자수": gs["자수"], "지시": gs["지시"], "참고": gs["참고"]}));
                }
            }
        }
    }
    let classified: HashSet<String> = pageclass.iter().map(|e| sv(&e["파일"])).collect();
    let mut sheets = vec![];
    if let Some(s) = &src {
        for p in &projs {
            for r in &p.reports {
                if classified.contains(r) { continue; }
                let stem = format!("보고서쪽목록_{}_{}", p.no, Path::new(r).file_stem().unwrap().to_string_lossy());
                match contact_sheet(s, r, &out, &stem) {
                    Ok((n, names)) => { sheets.push(format!("{} ({}쪽, 그림 {}장)", stem, n, names.len())); ai_list.push(json!({"일": "보고서 쪽 분류", "파일": r, "쪽목록그림": names, "쪽수": n})); }
                    Err(e) => sheets.push(format!("{}: 만들지 못함 — {}", r, e)),
                }
            }
        }
    }
    let ai_doc = json!({"설명": "AI(그림을 보거나 글을 쓰는 일)에 맡길 것. ① 글: 답은 06\\글답_*.json 에 {\"답\":[{\"구역\",\"쪽종류\",\"칸\",\"text\"}]} 로 두면 다음 생성에 들어감. ② 보고서 쪽 분류: 쪽 목록 그림을 보고 06\\쪽분류_*.json 에 {\"쪽\":[{\"파일\",\"쪽\",\"역할\",\"이름\",\"자르기\"?}]} 로. 역할 이름은 규칙의 자료역할에서.",
        "역할목록": arr(&rules["자료역할"]).iter().map(|r| r["역할"].clone()).collect::<Vec<_>>(), "요청": ai_list.clone(), "이어받은 쪽": extra});
    let ai_path = out.join(format!("AI요청_{}.json", stamp));
    fs::write(&ai_path, serde_json::to_string_pretty(&ai_doc).unwrap()).map_err(|e| e.to_string())?;
    // 생성점검
    let mut lines = vec![
        format!("[{}] {} — 배치 생성 점검", VERSION, now.format("%Y-%m-%d %H:%M")),
        format!("규칙: {} · 설정: {} · 쪽분류: {}", rules_name, set_name, if pc_names.is_empty() { "없음".into() } else { pc_names.join(", ") }),
        format!("결과: {}쪽 (설정 총쪽수 {}) · 묶음 {}", plan["쪽"].as_array().unwrap().len(), total, tabs.iter().map(|t| format!("{} {}", sv(&t["이름"]), sv(&t["쪽"]))).collect::<Vec<_>>().join(" / ")),
        format!("누가 채웠나: {}", own_txt),
        format!("판 점검: {}", if grid_errs.is_empty() { "칸이 모두 12×12 판 안 · 겹침 없음".to_string() } else { grid_errs.join(" / ") }),
        format!("AI요청: 글 {}칸 · 대제목 {} · 보고서 쪽 분류 {}건 · 글답에서 넣은 것 {}", ai_list.iter().filter(|x| sv(&x["일"]) == "글").count(), g.ai.len(), ai_list.iter().filter(|x| sv(&x["일"]) == "보고서 쪽 분류").count(), answered),
        "기호: ● 그림(파일 · 쪽분류) · ◐ 자료는 있음(DWG · 보고서) · ○ 자료 없음 · ✎ 글 칸(AI/작가) · ✓ 인적사항 · ▣ 프로그램이 만든 칸".into(),
        String::new(),
    ];
    if spare > 0 { lines.push(format!("! 남은 쪽 {}장 — 점수 {} 넘는 쪽 종류가 더 없음(자료가 더 있거나 최소점수를 낮추면 채워짐)", spare, min_score)); }
    lines.extend(g.log.clone());
    lines.extend(cmp_lines);
    if !sheets.is_empty() { lines.push(format!("\n[5] 보고서 쪽 목록 그림 (AI가 쪽 분류할 때 봄): {}", sheets.join(", "))); }
    let chk = out.join(format!("생성점검_{}.txt", stamp));
    fs::write(&chk, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    println!("[{}] {}쪽 · {}", VERSION, plan["쪽"].as_array().unwrap().len(), own_txt);
    println!("배치표: {}", plan_path.display());
    println!("점검: {}", chk.display());
    println!("AI요청: {}", ai_path.display());
    // 바로 다음 P-002가 쓸 수 있게 경로를 남김
    let _ = fs::write(auto_dir.join("마지막_자동배치표.txt"), plan_path.to_string_lossy().as_bytes());
    Ok(())
}

fn title_of(t: &Value, p: &Proj) -> (String, bool, String) {
    match &t["대제목"] {
        Value::Object(o) if sv(&o["누가"]) == "프로그램" => (sv(&o["틀"]).replace("{감리기록}", &p.gamri.to_string()), false, "감리일지 파일 수에서 자동".into()),
        Value::Object(o) => (format!("[{}] {}", sv(&o["누가"]), sv(&o["지시"])), true, String::new()),
        v => (sv(v), false, String::new()),
    }
}
fn grid_err(blocks: &Value, n: usize) -> Option<String> {
    let e = grid_check(blocks.as_array().unwrap());
    if e.is_empty() { None } else { Some(format!("{}쪽: {}", n, e.join(", "))) }
}
fn dummy() -> Proj {
    Proj { no: String::new(), key: String::new(), folder: String::new(), name: String::new(), reason: String::new(), text: String::new(), marks: BTreeMap::new(), result: String::new(),
        assets: vec![], reports: vec![], gamri: 0, dwg_pdf: 0, used: HashMap::new(), year: String::new() }
}
/// 칸을 채울 때 다른 프로젝트(대표그림 등)를 볼 수 있도록 — 지금 쪽의 프로젝트는 꺼내 둔 것으로 바꿔 끼움
fn projs_ref(projs: &[Proj], pi: usize, cur: &Proj) -> Vec<Proj> {
    projs.iter().enumerate().map(|(i, p)| if i == pi { clone_proj(cur) } else { clone_proj(p) }).collect()
}
fn clone_proj(p: &Proj) -> Proj {
    Proj { no: p.no.clone(), key: p.key.clone(), folder: p.folder.clone(), name: p.name.clone(), reason: p.reason.clone(), text: p.text.clone(), marks: p.marks.clone(), result: p.result.clone(),
        assets: p.assets.clone(), reports: p.reports.clone(), gamri: p.gamri, dwg_pdf: p.dwg_pdf, used: p.used.clone(), year: p.year.clone() }
}
