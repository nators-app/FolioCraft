//! v2.6.13 프로그램 설정 자리 — 작가님 말씀 「작업소스와 작업결과는 지금처럼 두되, 프로그램 설정 등은 프로그램 제작에 폴더넣어서 구분해줘」
//! `05_프로그램 제작(GUI_EXE)\_System\` 에 칸프리셋 · 규칙_온톨로지 · 설정_쪽배분_기본 · 쪽분류 · 설정.json(포트폴리오 폴더 기억)을 둠.
//! 읽을 때는 _System 을 먼저 보고, 없으면 예전 자리(06 작업소스 · 이 PC의 AppData)를 봄 — 옛 폴더 구성에서도 그대로 돎.
use std::path::{Path, PathBuf};

pub const HOME: &str = "05_프로그램 제작(GUI_EXE)";
pub const SYS: &str = "_System";

/// 어떤 길(작업소스 · 문서 · 실행 파일 자리)에서 위로 올라가며 _System 폴더를 찾음
pub fn find(from: &Path) -> Option<PathBuf> {
    for a in from.ancestors().take(8) {
        if a.file_name().map(|n| n == HOME).unwrap_or(false) && a.join(SYS).is_dir() { return Some(a.join(SYS)); }
        let s = a.join(HOME).join(SYS);
        if s.is_dir() { return Some(s); }
    }
    None
}
/// 실행 파일 자리에서 _System (없으면 None)
pub fn of_exe() -> Option<PathBuf> { std::env::current_exe().ok().and_then(|e| find(&e)) }
/// 작업소스(06) 기준: _System → 그 폴더 차례
pub fn dirs_for(work: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(s) = find(work).or_else(of_exe) { v.push(s); }
    v.push(work.to_path_buf());
    v
}
