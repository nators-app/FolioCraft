#!/bin/bash
# 화면(WASM) 다시 만들기 — sian/pkg 를 새로 채움. 그 다음 cargo build 로 실행 파일을 만듦
set -e
cd "$(dirname "$0")/sian"
cargo build --release --target wasm32-unknown-unknown --target-dir ../target/wasm
wasm-bindgen --target no-modules --no-typescript --out-dir pkg ../target/wasm/wasm32-unknown-unknown/release/pas_sian.wasm
# 옛 wasm-opt(108)는 표(table) 크기를 묶어 화면이 켜지지 않는 파일을 만듦 → npm binaryen 의 새 wasm-opt 를 WASM_OPT 로 알려 줌
[ -n "$NOOPT" ] || { "${WASM_OPT:?새 wasm-opt 길을 WASM_OPT 에 넣어 주세요 (npm i binaryen)}" -Os --mvp-features --enable-bulk-memory --enable-bulk-memory-opt --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --enable-call-indirect-overlong pkg/pas_sian_bg.wasm -o pkg/o.wasm && mv pkg/o.wasm pkg/pas_sian_bg.wasm; }
ls -la pkg
