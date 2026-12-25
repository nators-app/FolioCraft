//! P-002 배치조립 (PAS-Project · 포트폴리오) — Rust 판
//!
//! 배치표(어느 그림을 어느 쪽 어느 칸에, 어떻게 잘라서)와 자료목록(P-001 결과)을 받아
//!   1) 배치시안.html            — 브라우저로 열어 보고 · 직접 손보는 쪽별 시안 (인쇄하면 A4 가로)
//!   2) 편집기v1.1_불러오기.json — 레이아웃 편집기 v1.1의 「불러오기 JSON…」용
//!   3) 배치점검.txt             — 칸마다 채워졌는지 · 자료는 있는데 안 넣었는지 · 자료가 없는지
//! 를 만든다. 그림 자르기 · 배치 · 점검은 모두 규칙대로 돌아가는 결정론 작업이다(AI 없음).
//! PDF 쪽은 순수 Rust(hayro)로 그린다 — v2.4부터 poppler가 필요 없다.
//!
//! 쓰는 법:
//!   P-002_배치조립.exe --자료소스 "C:\Dev\포트폴리오\자료소스"
//!                      --작업소스 "C:\Dev\포트폴리오\06_단계별_작업소스(jpg_psd_png_etc)"
//!                      --결과 "C:\Dev\포트폴리오\07_단계별_작업결과(jpg_psd_png_etc)\010_P-002_배치시안_v3"
//!                      [--배치표 배치표_v2.json | "C:\Dev\포트폴리오\10_배치표 내보내기\배치표_손봄_….json"]
//!                      [--꼬리 v3]
//! --배치표를 빼면 작업소스의 배치표*.json과 내보내기 폴더(기본: 작업소스 옆 「10_배치표 내보내기」, --내보내기로 바꿈)의
//! 배치표 가운데 가장 최근에 저장된 것을 이어받는다 — 시안에서 손본 것이 다음 판에 그대로 남게.
//! 시안에서 작가님이 넣은 그림(「추가」: true)은 배치표 파일 옆의 추가그림\ 폴더에서 읽는다.
//! 원본 자료소스는 읽기만 한다.

use pas_tools::sian_build::{build, newest_plan, VERSION};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opt: HashMap<String, String> = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") {
            let v = args.get(i + 1).cloned().unwrap_or_default();
            opt.insert(k.to_string(), v);
            i += 2;
        } else {
            i += 1;
        }
    }
    let need = |k: &str| -> String {
        opt.get(k).cloned().unwrap_or_else(|| {
            eprintln!("{}\n--{} 가 필요합니다.\n쓰는 법: P-002_배치조립.exe --자료소스 <폴더> --작업소스 <06 폴더> --결과 <07 아래 폴더> [--배치표 <파일>] [--내보내기 <폴더>] [--꼬리 <말>]\n(--배치표를 빼면 가장 최근에 저장된 배치표를 이어받습니다)", VERSION, k);
            std::process::exit(2)
        })
    };
    let (src, work, out) = (need("자료소스"), need("작업소스"), need("결과"));
    // --배치표를 안 주면: 작업소스의 배치표*.json과 내보내기 폴더의 배치표_손봄_*.json 가운데 가장 최근에 저장된 것을 이어받음
    let exp_dir = opt.get("내보내기").map(PathBuf::from)
        .unwrap_or_else(|| Path::new(&work).parent().map(|p| p.join("10_배치표 내보내기")).unwrap_or_default());
    let plan = match opt.get("배치표") {
        Some(p) => p.clone(),
        None => match newest_plan(Path::new(&work), &exp_dir) {
            Some(p) => { println!("[{}] 바탕 배치표(가장 최근 저장): {}", VERSION, p.display()); p.to_string_lossy().to_string() }
            None => "배치표.json".into(),
        },
    };
    let tail = opt.get("꼬리").cloned().unwrap_or_default();
    let poppler = opt.get("poppler").map(PathBuf::from);
    match build(Path::new(&src), Path::new(&work), Path::new(&out), &plan, &tail, poppler) {
        Ok(o) => {
            println!("[{}] {}", VERSION, o.summary.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(" · "));
            for p in [o.html, o.json, o.txt] { println!("저장: {}", p.display()); }
        }
        Err(e) => {
            eprintln!("[{}] 멈춤: {}", VERSION, e);
            std::process::exit(1);
        }
    }
}
