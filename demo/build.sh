#!/bin/bash
# 온라인 체험판 만들기: 지어낸 예시 포트폴리오(examples/sample-portfolio)를 혼자 열리는 HTML 하나로 만들어 target/demo/index.html 에 둠
# 먼저 ./build_wasm.sh 를 돌려 sian/pkg 를 채워 둘 것
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bin p002
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
cp -r examples/sample-portfolio "$T/sample"   # 자른 그림이 예시 폴더에 남지 않게 사본에서 만듦
S="$T/sample"
target/release/p002 --자료소스 "$S/자료소스" --작업소스 "$S/06_단계별_작업소스(jpg_psd_png_etc)" --결과 "$T/out" --배치표 "$S/10_배치표 내보내기/sample.pas.json"
mkdir -p target/demo
python3 - "$T/out/010_PAS-Project_배치시안.html" demo/머리.html target/demo/index.html <<'PY'
import sys
page, head, out = sys.argv[1:]
s = open(page, encoding="utf-8").read()
assert s.count("<head>") >= 1, "화면 HTML에 <head> 가 없음"
open(out, "w", encoding="utf-8").write(s.replace("<head>", "<head>" + open(head, encoding="utf-8").read(), 1))
PY
ls -la target/demo
