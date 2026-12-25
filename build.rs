//! 윈도우 실행 파일에 아이콘과 버전 정보를 넣음 (탐색기 · 작업 표시줄 · 「속성 > 자세히」 · 「연결 프로그램」 목록에 보임)
//! 버전은 src/bin/pas_web.rs 의 VERSION 글을 읽음 — 올릴 곳은 한 군데 그대로. windres 가 없으면 알리기만 하고 아이콘 없이 만듦
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=배포/아이콘.ico");
    println!("cargo:rerun-if-changed=src/bin/pas_web.rs");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-changed=sian/pkg/pas_sian_bg.wasm");
    // 화면 프로그램(WASM)을 눌러 담음: 실행 파일이 3MB쯤 작아짐
    let raw = fs::read("sian/pkg/pas_sian_bg.wasm").expect("sian/pkg 가 없습니다 — build_wasm.sh 를 먼저");
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("pas_sian.wasm.z"), miniz_oxide::deflate::compress_to_vec(&raw, 9)).unwrap();
    // 화면을 읽는 글(내보내기)도 눌러 담음
    let js = |n: &str| { println!("cargo:rerun-if-changed=src/interop/{n}"); fs::read_to_string(format!("src/interop/{n}")).expect(n) };
    let walk = format!("window.__pasLines === 'pdf' ? {}\n: {}", js("walk_pdf.js"), js("walk.js"));
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("walk.js.z"), miniz_oxide::deflate::compress_to_vec(walk.as_bytes(), 9)).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    if let Err(e) = resource() { println!("cargo:warning=아이콘 · 버전 정보를 넣지 못했습니다: {}", e); }
}
fn resource() -> Result<(), String> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|e| e.to_string())?);
    let src = fs::read_to_string(root.join("src/bin/pas_web.rs")).map_err(|e| e.to_string())?;
    let ver = src.split("const VERSION").nth(1).and_then(|t| t.split('"').nth(1)).and_then(|t| t.split_whitespace().find_map(|w| w.strip_prefix('v'))).ok_or("버전 글을 찾지 못함")?.to_string();
    let mut n: Vec<u16> = ver.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    n.resize(4, 0);
    let nums = n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    fs::copy(root.join("배포/아이콘.ico"), out.join("pas.ico")).map_err(|e| e.to_string())?;
    let rc = format!("#pragma code_page(65001)\n1 ICON \"pas.ico\"\n1 VERSIONINFO\nFILEVERSION {nums}\nPRODUCTVERSION {nums}\nFILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"041204B0\"\n  BEGIN\n   VALUE \"FileDescription\", \"PAS 포트폴리오\"\n   VALUE \"ProductName\", \"Portfolio Agent Service\"\n   VALUE \"FileVersion\", \"{ver}\"\n   VALUE \"ProductVersion\", \"{ver}\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x0412, 0x04B0\n END\nEND\n");
    fs::write(out.join("pas.rc"), rc).map_err(|e| e.to_string())?;
    let gnu = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let tool = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let obj = out.join(if gnu { "pas_res.o" } else { "pas_res.res" });
    let o = Command::new(&tool).current_dir(&out).args(["-c", "65001", "-O", if gnu { "coff" } else { "res" }, "pas.rc", "-o"]).arg(&obj).output().map_err(|e| format!("{}: {}", tool, e))?;
    if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); }
    println!("cargo:rustc-link-arg-bins={}", obj.display());
    Ok(())
}
