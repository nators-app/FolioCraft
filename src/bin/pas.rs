//! PAS — 포트폴리오 도구 한 실행 파일 (v2.6.4)
//!
//!   pas 변환 <파일> [--결과 폴더]                      배치표 · 저장 파일 → PAS 문서(.pas.json) + 그림 폴더
//!   pas 명령 <문서> <명령.json | -> [--누가 CLI|Claude]   명령을 적용해 새 버전으로 저장 (앞 판은 <이름>.판<N>.folc 으로 남김)
//!   pas 검사 <문서> [--json]                           판밖 · 겹침 · 빈칸 · 작은글자 · 넘칠 수 있음
//!   pas 시안 <문서> [--자료소스 ..] [--작업소스 ..] [--결과 ..] [--꼬리 ..]   시안 HTML 만들기 (P-002와 같은 본체)
//!   pas 출력 <문서|시안.html> --pdf <파일> [--범위 all|bundle:<이름>|page:<n>] [--엔진 auto|edge|chrome] [--png <폴더>]
//!   pas 프리셋 목록|보기 <id>|검사                       칸 프리셋 (06\\칸프리셋\\목록.json)
//!   pas 글꼴 [--json]                                   PC에 깔린 글꼴 이름
//!   pas 화면 [--폴더 <포트폴리오 폴더>]               편집 화면(웹)을 켬: PC 안 뒤쪽 처리 + 화면 자동으로 (v2.6.11)
//!   pas mcp [--폴더 <작업폴더>]                         Claude 같은 AI가 부르는 MCP 서버 (표준 입출력)
//!   pas 설치 · pas 지우기                               이 PC에 설치 · MCP 등록 / 등록만 해제
//! 영어 별명: convert · apply · check · build · export · fonts · mcp · install · uninstall · help
use chrono::Local;
use pas_core::{check, cmd, doc, PasDoc};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
pub use pas_tools::preset_io;

#[path = "../pas_cli/export_run.rs"]
mod export;
use pas_tools::fonts;
#[path = "../pas_cli/gate.rs"]
mod gate;
#[path = "../pas_cli/install.rs"]
mod install;
#[path = "../pas_cli/live.rs"]
mod live;
#[path = "../pas_cli/mcp.rs"]
mod mcp;
#[path = "../pas_cli/mcp_mem.rs"]
mod mcp_mem; // v2.6.28
#[path = "../pas_cli/mcp_run.rs"]
mod mcp_run;

pub const VERSION: &str = "PAS v2.6.30";

pub fn stamp() -> String { Local::now().format("%Y%m%d-%H%M%S").to_string() }

// ───────────────────────── 경로 (윈도우 · 시험용 리눅스 둘 다) ─────────────────────────
pub fn env_dir(k: &str) -> Option<PathBuf> { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from) }
pub fn home() -> PathBuf { env_dir("USERPROFILE").or_else(|| env_dir("HOME")).unwrap_or_else(|| PathBuf::from(".")) }
pub fn local_appdata() -> PathBuf { env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join(".local").join("share")) }
pub fn appdata() -> PathBuf { env_dir("APPDATA").unwrap_or_else(|| home().join(".config")) }
pub fn pas_home() -> PathBuf { local_appdata().join("PAS") }

/// 지난번에 쓴 자료소스 · 작업소스 (다음에 안 적어도 되게)
pub fn remembered() -> Value { fs::read_to_string(pas_home().join("경로.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({})) }
pub fn remember(k: &str, v: &str) {
    let mut m = remembered();
    if m[k].as_str() == Some(v) { return; }
    m[k] = json!(v);
    let _ = fs::create_dir_all(pas_home());
    let _ = fs::write(pas_home().join("경로.json"), serde_json::to_string_pretty(&m).unwrap());
}

// ───────────────────────── 문서 읽기 · 쓰기 ─────────────────────────
pub fn read_doc(p: &Path) -> Result<PasDoc, String> {
    let t = fs::read_to_string(p).map_err(|e| format!("{}: 읽지 못했습니다 ({})", p.display(), e))?;
    let (src, dir) = (PathBuf::from(remembered()["자료소스"].as_str().unwrap_or("")), p.parent().map(|d| d.to_path_buf()).unwrap_or_default());
    let l = doc::load_str_with(&t, &stamp(), &|g, sp| pas_tools::sian_build::ratio(g, &src, &dir, sp)).map_err(|e| format!("{}: {}", p.display(), e))?;
    if l.source != doc::Source::Pas { return Err(format!("{}: PAS 문서(.folc · .pas.json)가 아닙니다 — 먼저 `pas 변환 \"{}\"` 로 바꿔 주세요", p.display(), p.display())); }
    Ok(l.doc)
}
/// 파일 이름에서 .folc / .pas.json / .json 을 뗀 줄기
pub fn stem_of(p: &Path) -> String {
    let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    pas_core::docname::stem(&n).to_string()
}
/// 있으면 꼬리를 붙여 새 이름 (덮어쓰지 않음)
pub fn fresh_path(p: PathBuf) -> PathBuf {
    if !p.exists() { return p; }
    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let n = p.file_name().unwrap().to_string_lossy().to_string();
    let (base, ext) = if let Some(e) = pas_core::docname::ext_of(&n) { (pas_core::docname::stem(&n).to_string(), e.to_string()) } else { match n.rfind('.') { Some(i) => (n[..i].to_string(), n[i..].to_string()), None => (n.clone(), String::new()) } };
    for i in 0.. {
        let c = dir.join(format!("{}_{}{}{}", base, stamp(), if i == 0 { String::new() } else { format!("_{}", i) }, ext));
        if !c.exists() { return c; }
    }
    unreachable!()
}
/// 새 버전으로 저장: 앞 판은 <이름>.판<N>.folc 으로 남기고 문서 파일에 새 버전을 씀
pub fn save_new_version(p: &Path, d: &mut PasDoc) -> Result<PathBuf, String> {
    let old_no = d.version_no();
    let dir = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
    let backup = fresh_path(dir.join(format!("{}.판{}{}", stem_of(p), old_no, pas_core::docname::ext_of(&p.to_string_lossy()).unwrap_or(pas_core::docname::EXT))));
    if p.exists() { fs::copy(p, &backup).map_err(|e| format!("앞 판을 남기지 못해 멈춥니다: {} ({})", backup.display(), e))?; }
    d.v["판번호"] = json!(old_no + 1);
    let tmp = dir.join(format!(".{}.쓰는중", stem_of(p)));
    fs::write(&tmp, d.to_pretty()).map_err(|e| format!("{}: 쓰지 못했습니다 ({})", tmp.display(), e))?;
    fs::rename(&tmp, p).map_err(|e| format!("{}: 바꾸지 못했습니다 ({})", p.display(), e))?;
    Ok(backup)
}

/// 변환: 배치표 · 저장 파일 → .folc + 그림 폴더. 돌려줌: (문서 경로, 알림들)
pub fn convert(input: &Path, out_dir: Option<&Path>) -> Result<(PathBuf, Vec<String>), String> {
    let t = fs::read_to_string(input).map_err(|e| format!("{}: 읽지 못했습니다 ({})", input.display(), e))?;
    let l = doc::load_str(&t, &stamp()).map_err(|e| format!("{}: {}", input.display(), e))?;
    let in_dir = input.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let out_dir = out_dir.map(|d| d.to_path_buf()).unwrap_or(in_dir.clone());
    fs::create_dir_all(&out_dir).map_err(|e| format!("{}: 폴더를 만들지 못했습니다 ({})", out_dir.display(), e))?;
    let mut notes = vec![];
    let mut d = l.doc;
    d.v["원본파일"] = json!(input.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    let (files, warn) = doc::externalize_images(&mut d, &l.images);
    notes.extend(warn);
    let write_img = |rel: &str, bytes: &[u8], notes: &mut Vec<String>| -> Option<String> {
        let mut dst = join_rel(&out_dir, rel);
        if dst.exists() {
            if fs::read(&dst).map(|b| b == bytes).unwrap_or(false) { return Some(rel.to_string()); }
            dst = fresh_path(dst);
        }
        if let Some(pd) = dst.parent() { let _ = fs::create_dir_all(pd); }
        match fs::write(&dst, bytes) { Ok(_) => Some(dst.strip_prefix(&out_dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or(rel.to_string())), Err(e) => { notes.push(format!("그림을 쓰지 못함 {}: {}", dst.display(), e)); None } }
    };
    for (rel, bytes) in &files {
        let key = d.v["그림"].as_object().and_then(|o| o.iter().find(|(_, v)| v.as_str() == Some(rel)).map(|(k, _)| k.clone()));
        if let (Some(k), Some(w)) = (key, write_img(rel, bytes, &mut notes)) { d.v["그림"][k] = json!(w); }
    }
    // 저장 파일에 안 담긴 추가 그림 → 원본 옆 추가그림\ 에서 가져옴
    let mut missing = 0;
    for rel in doc::added_image_paths(d.plan()) {
        if d.v["그림"].get(&rel).is_some() { continue; }
        let src = join_rel(&in_dir, &rel);
        match fs::read(&src) {
            Ok(b) => { let name = format!("그림/{}", doc::safe_name(rel.rsplit('/').next().unwrap_or(&rel))); if let Some(w) = write_img(&name, &b, &mut notes) { d.v["그림"][&rel] = json!(w); } }
            Err(_) => { missing += 1; notes.push(format!("추가 그림을 찾지 못함: {} (원본 옆에 없음)", rel)); }
        }
    }
    let n_img = d.v["그림"].as_object().map(|o| o.len()).unwrap_or(0);
    notes.insert(0, format!("그림 {}장을 그림 폴더로{}", n_img, if missing > 0 { format!(" · {}장 못 찾음", missing) } else { String::new() }));
    let outp = fresh_path(out_dir.join(format!("{}{}", stem_of(input), pas_core::docname::EXT)));
    fs::write(&outp, d.to_pretty()).map_err(|e| format!("{}: 쓰지 못했습니다 ({})", outp.display(), e))?;
    Ok((outp, notes))
}
pub fn join_rel(root: &Path, rel: &str) -> PathBuf { rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s)) }

/// 문서 → 시안 HTML. 자료소스 · 작업소스: 준 것 > 지난번 것 > 문서 옆에서 짐작
/// 기억한 포트폴리오 폴더들: MCP --폴더 · 05\_System\설정.json · AppData 경로.json
pub fn portfolio_roots() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(r) = MCP_ROOT.get() { v.push(r.clone()); }
    if let Some(r) = pas_tools::web::remembered_root() { v.push(r); }
    if let Some(r) = remembered()["포트폴리오"].as_str() { v.push(PathBuf::from(r)); }
    v
}
pub static MCP_ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn build_sian(docp: &Path, src: Option<String>, work: Option<String>, out: Option<String>, tail: Option<String>) -> Result<pas_tools::sian_build::Out, String> {
    let mem = remembered();
    let dir = docp.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let guess = |names: &[&str]| -> Option<String> {
        // 문서 둘레 → 그래도 없으면 기억한 포트폴리오 폴더 (문서가 임시 폴더에 있어도 찾게, v2.6.13)
        let mut bases = vec![dir.clone(), dir.parent().map(|p| p.to_path_buf()).unwrap_or_default(), dir.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default()];
        bases.extend(portfolio_roots());
        for base in bases {
            for n in names { let c = base.join(n); if c.exists() { return Some(c.to_string_lossy().to_string()); } }
        }
        None
    };
    let work = work.or_else(|| mem["작업소스"].as_str().map(|s| s.to_string())).or_else(|| guess(&["06_단계별_작업소스(jpg_psd_png_etc)"]))
        .ok_or("작업소스(06 폴더, 자료목록.json이 있는 곳)를 --작업소스 로 알려 주세요")?;
    let src = src.or_else(|| mem["자료소스"].as_str().map(|s| s.to_string())).or_else(|| guess(&["자료소스"]))
        .ok_or("자료소스 폴더를 --자료소스 로 알려 주세요")?;
    if !Path::new(&work).join("자료목록.json").exists() { return Err(format!("작업소스에 자료목록.json이 없습니다: {}", work)); }
    remember("작업소스", &work);
    remember("자료소스", &src);
    let out = out.map(PathBuf::from).unwrap_or(dir.join("시안"));
    let d = read_doc(docp)?;
    let tail = tail.unwrap_or_else(|| format!("_{}_판{}_{}", stem_of(docp), d.version_no(), stamp()));
    pas_tools::sian_build::build(Path::new(&src), Path::new(&work), &out, &docp.to_string_lossy(), &tail, None)
}

// ───────────────────────── 명령줄 ─────────────────────────
struct Args { pos: Vec<String>, opt: HashMap<String, String>, flags: Vec<String> }
fn parse(args: &[String]) -> Args {
    let mut a = Args { pos: vec![], opt: HashMap::new(), flags: vec![] };
    let takes = ["결과", "누가", "자료소스", "작업소스", "꼬리", "pdf", "pptx", "idml", "svg", "범위", "엔진", "png", "폴더", "dpi", "대기", "비교", "out", "who", "range", "engine", "프리셋", "presets", "찾기", "허락", "형식", "문서", "쪽", "열", "줄", "여백", "이름", "내용", "답", "맞은답", "보임"];
    let mut i = 0;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") {
            let (k, inline) = match k.split_once('=') { Some((a, b)) => (a.to_string(), Some(b.to_string())), None => (k.to_string(), None) };
            if let Some(v) = inline { a.opt.insert(k, v); }
            else if takes.contains(&k.as_str()) && i + 1 < args.len() { a.opt.insert(k, args[i + 1].clone()); i += 1; }
            else { a.flags.push(k); }
        } else { a.pos.push(args[i].clone()); }
        i += 1;
    }
    a
}
impl Args {
    fn get(&self, ks: &[&str]) -> Option<String> { ks.iter().find_map(|k| self.opt.get(*k).cloned()) }
    fn has(&self, ks: &[&str]) -> bool { ks.iter().any(|k| self.flags.iter().any(|f| f == k)) }
}

const HELP: &str = "PAS v2.6.30 — 포트폴리오 도구

쓰는 법:
  pas 변환 <배치표 또는 저장 파일> [--결과 <폴더>]     → <이름>.folc + 그림 폴더
  pas 명령 <문서.folc> <명령.json | -> [--누가 CLI|Claude] [--json] [--프리셋 <폴더>]
        명령 파일은 {\"명령\":\"칸.글\",\"칸\":\"3_2\",\"글\":\"…\"} 하나 또는 [ … ] 목록. - 이면 표준 입력.
        새 버전으로 저장하고 앞 판은 <이름>.판<N>.folc 으로 남깁니다.
        페이지 차례: {\"명령\":\"쪽.차례\",\"할일\":\"옮기기|새 페이지|복제|빼기\",\"쪽\":3,\"자리\":5} (0부터). 다른 명령과 섞지 않고 따로.
  pas 명령 --목록                                        모든 명령의 모양
  pas 검사 <문서> [--json]
  pas 고친과정 <문서> <칸 | #도장번호>                    작가가 그 칸을 어떻게 고쳤는지: 달라진 것 · 차례 · 쓴 스타일
  pas 도장차례 <문서> [도장번호 …]                        찍힌 도장과 메모. 많으면 6,000자씩 나눈 차례표와 이번 차만
  pas 시안 <문서> [--자료소스 <폴더>] [--작업소스 <06 폴더>] [--결과 <폴더>] [--꼬리 <말>]
  pas 출력 <문서 또는 시안.html> --pdf <파일.pdf> [--범위 all|bundle:<묶음>|page:3,5-8] [--엔진 auto|edge|chrome] [--png <폴더> --dpi 110 --형식 png|jpg]
          [--비교 끔] [--대기 <초, 기본 20>]
          [--pptx <파일.pptx>] [--idml <파일.idml>] [--svg <폴더>]   파워포인트 · 인디자인 · SVG (글은 고칠 수 있는 글로 나감)
          [--원본그림]   위 세 형식에 칸에서 잘린 그림의 원본도 넣음 (없으면 보이는 만큼만)
  pas 프리셋 목록 [--칸만] [--찾기 <말>] [--json] [--폴더 <06 또는 칸프리셋 폴더>]   참고 레이아웃에서 뽑은 칸 프리셋
  pas 프리셋 보기 <id> · pas 프리셋 검사
        칸에 넣기: pas 명령 <문서> 명령.json  — {\"명령\":\"칸.프리셋\",\"칸\":\"3_2\",\"id\":\"sample-cmp-rows\",\"값\":{\"열\":4}}
        (새 칸이면 \"칸\" 대신 \"쪽\":3,\"자리\":[0,6,0,8]. 프리셋 폴더는 --프리셋 <폴더>, 없으면 지난 작업소스 · 문서 둘레에서 찾음)
  pas 그림칸 <그림.jpg|칸.json> [--열 12 --줄 24] [--문서 <문서>] [--여백 문서] [--이름 <저장할 이름> --프리셋 <폴더>]   레이아웃 그림을 칸으로 나눔 (AI 없이)
        칸 채우기: --문서 <문서> --쪽 <0부터> [--내용 <말>] --보임 부탁 → AI에게 줄 짧은 글, 답을 받아 --답 <답.json> [--맞은답 <앞 결과.json>] → 틀린 칸만 다시 묻는 글 또는 명령 (--보임 명령)
  pas 글꼴 [--json]
  pas 화면 [--폴더 <포트폴리오 폴더>]                     편집 화면(웹) 켜기 — 저장 · 열기 · AI 제안 받기를 PC 안에서 처리
  pas mcp [--폴더 <작업폴더>] [--허락 \"<폴더>;<폴더>\"]   AI(Claude 등)가 부르는 MCP 서버 (AI는 포트폴리오 폴더와 허락한 폴더 안만 씀)
  pas 설치 · pas 지우기(등록만 해제) · pas 사용법 · pas 라이선스
쪽 번호: 칸 이름 「3_2」의 3은 0부터 센 쪽(=4번째 쪽). 출력 범위 page:<n>은 1부터 센 페이지 번호(여러 장은 page:3,5-8).";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // 윈도우 명령 창에서 한국어가 깨지지 않게 (MCP는 창이 없으니 건너뜀)
    #[cfg(windows)]
    if argv.first().map(|s| s != "mcp").unwrap_or(true) { let _ = std::process::Command::new("cmd").args(["/c", "chcp 65001 >nul"]).status(); } // 같은 창을 써야 하므로 숨기지 않음
    if argv.is_empty() { install::menu(); return; }
    let sub = argv[0].as_str();
    let a = parse(&argv[1..]);
    let r = match sub {
        "변환" | "convert" => run_convert(&a),
        "명령" | "apply" => run_apply(&a),
        "검사" | "check" => run_check(&a),
        "고친과정" | "edits" => run_edits(&a),
        "도장차례" | "stamps" => run_turns(&a),
        "시안" | "build" => run_build(&a),
        "출력" | "export" => export::run(&a.pos, &a.opt, &a.flags),
        "프리셋" | "presets" => run_presets(&a),
        "그림칸" | "layout" => pas_tools::imgcut::run(&a.pos, &|k| a.get(&[k]), &|| preset_dir(a.get(&["프리셋", "presets"]), a.get(&["문서"]).as_deref().map(Path::new).or(Some(Path::new(".")))), &read_doc),
        "글꼴" | "fonts" => { let f = fonts::list(); if a.has(&["json"]) { println!("{}", serde_json::to_string_pretty(&f).unwrap()); } else { println!("글꼴 {}개", f.as_array().map(|x| x.len()).unwrap_or(0)); for x in f.as_array().unwrap() { println!("  {}", x["이름"].as_str().unwrap_or("")); } } Ok(()) }
        "화면" | "web" | "screen" => pas_tools::web::run(a.get(&["폴더", "folder"]).map(PathBuf::from), a.get(&["시안"]).map(PathBuf::from), VERSION),
        "mcp" => {
            if let Some(w) = a.get(&["작업소스"]) { remember("작업소스", &w); }
            if let Some(w) = a.get(&["자료소스"]) { remember("자료소스", &w); }
            if let Some(l) = a.get(&["허락"]) { let _ = gate::MORE.set(l.split(';').map(|s| s.trim()).filter(|s| !s.is_empty()).map(PathBuf::from).collect()); }
            mcp::serve(a.get(&["폴더"]).map(PathBuf::from).or_else(|| remembered()["포트폴리오"].as_str().map(PathBuf::from)).or_else(pas_tools::web::remembered_root)); pas_tools::ext::close(); Ok(()) }
        "설치" | "install" => install::install(),
        "지우기" | "uninstall" => install::uninstall(),
        "사용법" | "도움말" | "help" | "--help" | "-h" => { println!("{}", HELP); Ok(()) }
        "라이선스" | "license" => { println!("Cartea 찾기 엔진 (cartea-find {} · https://github.com/nators-app/pioneer)\n\n{}", cartea::VERSION, cartea::LICENSE); Ok(()) }
        "--version" | "판" => { println!("{} ({})", VERSION, pas_core::CORE_VERSION); Ok(()) }
        _ => Err(format!("모르는 일입니다: {}\n\n{}", sub, HELP)),
    };
    if let Err(e) = r { eprintln!("[{}] 멈춤: {}", VERSION, e); std::process::exit(1); }
}

fn run_convert(a: &Args) -> Result<(), String> {
    let input = a.pos.first().ok_or("변환할 파일을 주세요: pas 변환 <파일>")?;
    let (p, notes) = convert(Path::new(input), a.get(&["결과", "out"]).as_deref().map(Path::new))?;
    println!("[{}] 변환했습니다: {}", VERSION, p.display());
    for n in notes { println!("  · {}", n); }
    Ok(())
}

fn run_apply(a: &Args) -> Result<(), String> {
    if a.has(&["목록", "list"]) { println!("{}", serde_json::to_string_pretty(&cmd::schema()).unwrap()); return Ok(()); }
    let docp = PathBuf::from(a.pos.first().ok_or("문서를 주세요: pas 명령 <문서> <명령.json>")?);
    let src = a.pos.get(1).ok_or("명령 파일(또는 - )을 주세요")?;
    let text = if src == "-" { let mut s = String::new(); std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?; s } else { fs::read_to_string(src).map_err(|e| format!("{}: {}", src, e))? };
    let cmds: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("명령을 JSON으로 읽지 못했습니다: {}", e))?;
    let who = a.get(&["누가", "who"]).unwrap_or("CLI".into());
    if !["CLI", "Claude"].contains(&who.as_str()) { return Err("--누가 는 CLI 또는 Claude".into()); }
    let pdir = preset_dir(a.get(&["프리셋", "presets"]), Some(&docp));
    let cmds = pas_tools::preset_io::resolve_cmds(&cmds, pdir.as_deref())?;
    let (d, backup, done) = gate::edit(&docp, |d| cmd::apply_all(d, &cmds, &who, &stamp()))?;
    if pas_tools::openmark::open(&docp) { eprintln!("  ! PAS 화면이 이 폴더를 열고 있습니다. 화면에서 이 문서를 다시 열지 않고 저장하면 방금 고친 것이 새 저장본에 들어가지 않습니다."); }
    let checks = check::check(&d, None);
    if a.has(&["json"]) {
        println!("{}", serde_json::to_string_pretty(&json!({"판번호": d.version_no(), "문서": docp, "앞판": backup,
            "결과": done.iter().map(|x| json!({"말": x.said, "값": x.result})).collect::<Vec<_>>(),
            "되돌리기": done.iter().rev().map(|x| x.inverse.clone()).collect::<Vec<_>>(), "검사": checks})).unwrap());
    } else {
        println!("[{}] 명령 {}개 적용 → {}판 ({})", VERSION, done.len(), d.version_no(), docp.display());
        for x in &done { println!("  · {}{}", x.said, if x.result.is_null() { String::new() } else { format!("  {}", x.result) }); }
        println!("  앞 판: {}", backup.display());
        print!("{}", check::to_text(&checks));
    }
    Ok(())
}

/// 칸프리셋 폴더: --프리셋 → 지난번 작업소스 → 문서 둘레
pub fn preset_dir(explicit: Option<String>, doc: Option<&Path>) -> Option<PathBuf> {
    let work = remembered()["작업소스"].as_str().map(PathBuf::from);
    pas_tools::preset_io::locate(explicit.as_deref().map(Path::new), work.as_deref(), doc)
}

fn run_presets(a: &Args) -> Result<(), String> {
    let what = a.pos.first().map(|s| s.as_str()).unwrap_or("목록");
    let near = a.pos.get(if what == "보기" { 2 } else { 1 }).map(PathBuf::from);
    let dir = preset_dir(a.get(&["폴더", "프리셋"]), near.as_deref().or(Some(Path::new(".")))).ok_or("칸프리셋 폴더를 찾지 못했습니다 — --폴더 <06 작업소스 또는 칸프리셋 폴더> 를 주세요")?;
    match what {
        "목록" | "list" => {
            let r = pas_tools::preset_io::summary(&dir, a.has(&["칸만"]), &a.get(&["찾기"]).unwrap_or_default())?;
            if a.has(&["json"]) { println!("{}", serde_json::to_string_pretty(&r).unwrap()); return Ok(()); }
            println!("[{}] 칸 프리셋 {}개 — {}", VERSION, r["개수"], dir.display());
            let mut last = String::new();
            for p in r["프리셋"].as_array().unwrap() {
                let b = p["묶음"].as_str().unwrap_or("").to_string();
                if b != last { println!("\n■ {}", b); last = b; }
                let vals: Vec<String> = p["값"].as_array().map(|v| v.iter().map(|x| format!("{}={}", x["키"].as_str().unwrap_or(""), x["기본"].to_string().trim_matches('"'))).collect()).unwrap_or_default();
                println!("  {:<28} [{}] {} · {}  {}", p["id"].as_str().unwrap_or(""), p["종류"].as_str().unwrap_or(""), p["분류"].as_str().unwrap_or(""), p["이름"].as_str().unwrap_or(""), if vals.is_empty() { String::new() } else { format!("({})", vals.join(" ")) });
            }
            for n in r["알림"].as_array().unwrap() { println!("  ! {}", n.as_str().unwrap_or("")); }
            Ok(())
        }
        "보기" | "show" => {
            let id = a.pos.get(1).ok_or("프리셋 id를 주세요: pas 프리셋 보기 <id>")?;
            let p = pas_tools::preset_io::find(&dir, id)?;
            println!("{}", serde_json::to_string_pretty(&p).unwrap());
            Ok(())
        }
        "검사" | "check" => {
            let l = pas_tools::preset_io::load(&dir, true)?;
            println!("[{}] 읽은 프리셋 {}개 · 묶음 {}개 — {}", VERSION, l.items.len(), l.bundles.len(), dir.display());
            if l.notes.is_empty() { println!("  고칠 점 없음"); } else { for n in &l.notes { println!("  ! {}", n); } }
            Ok(())
        }
        _ => Err("pas 프리셋 목록 | 보기 <id> | 검사".into()),
    }
}

fn run_check(a: &Args) -> Result<(), String> {
    let docp = a.pos.first().ok_or("문서를 주세요: pas 검사 <문서>")?;
    let d = read_doc(Path::new(docp))?;
    let r = check::check(&d, None);
    if a.has(&["json"]) { println!("{}", serde_json::to_string_pretty(&r).unwrap()); } else { print!("{}", check::to_text(&r)); }
    Ok(())
}

fn run_edits(a: &Args) -> Result<(), String> {
    let docp = a.pos.first().ok_or("문서를 주세요: pas 고친과정 <문서> <칸 또는 #도장번호>")?;
    let who = a.pos.get(1).ok_or("칸 이름(이름표)이나 #도장번호를 주세요")?;
    let d = read_doc(Path::new(docp))?;
    let k = if who.starts_with('#') { pas_core::refer::target(&d, &Value::Null, &json!(who))? } else { pas_core::refer::target(&d, &json!(who), &Value::Null)? };
    println!("{}\n\n{}", pas_core::trace::NOTE, pas_core::trace::report(&d, &k, pas_core::trace::FULL));
    Ok(())
}

/// 도장을 6,000자씩 나눈 차례표와 이번 차 (MCP list_stamps와 같은 것)
fn run_turns(a: &Args) -> Result<(), String> {
    let docp = Path::new(a.pos.first().ok_or("문서를 주세요: pas 도장차례 <문서> [도장번호 …]")?);
    let want: Vec<u64> = a.pos.iter().skip(1).flat_map(|s| s.split([',', '·'])).map(|s| s.trim().trim_start_matches('#').parse().map_err(|_| format!("도장 번호가 아닙니다: {}", s))).collect::<Result<_, _>>()?;
    let d = read_doc(docp)?;
    let l = pas_core::stamp::listing(&d);
    if l.is_empty() { println!("도장이 없습니다"); return Ok(()); }
    let g = pas_core::turns::give(&d, &l, &want, &pas_core::turns::proposed(&d, &mcp::props_of(docp, &d)));
    println!("{}", serde_json::to_string_pretty(&g.note.unwrap_or(json!(g.here))).unwrap());
    Ok(())
}

fn run_build(a: &Args) -> Result<(), String> {
    let docp = a.pos.first().ok_or("문서를 주세요: pas 시안 <문서>")?;
    let o = build_sian(Path::new(docp), a.get(&["자료소스"]), a.get(&["작업소스"]), a.get(&["결과", "out"]), a.get(&["꼬리"]))?;
    println!("[{}] {}", VERSION, o.summary.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(" · "));
    for p in [o.html, o.json, o.txt] { println!("저장: {}", p.display()); }
    Ok(())
}
