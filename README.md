# FolioCraft (포폴쿠키)

A layout editor for portfolio documents. Arrange pages cell by cell, edit them, and export print-ready PDF. Written in Rust, with a WebAssembly editing screen. The screens and docs are currently in Korean, and the program still calls itself **PAS** inside.

- The editing screen runs only on your own PC (127.0.0.1).
- Connect AI apps through the `pas` command line or MCP. AI edits arrive as proposals that a person accepts or discards.
- User guide (Korean): [v9/사용법.md](v9/사용법.md)

## License

Open source under the [Apache License 2.0](LICENSE). You may use, change, redistribute and sell it. If you distribute it, changed or not, you must:

- include a copy of the license,
- keep the copyright notices and the attribution in [NOTICE](NOTICE),
- state which files you changed.

This is a summary; the LICENSE text governs. The license does not grant rights to the FolioCraft or 포폴쿠키 names beyond describing where the software came from.

The bundled Pretendard font is under the SIL Open Font License 1.1 ([text](v9/글꼴/LICENSE-Pretendard.txt)). Rust libraries downloaded at build time keep their own licenses.

## Build

Needs Rust, the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.100, and `wasm-opt` from npm `binaryen`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
WASM_OPT=/path/to/wasm-opt ./build_wasm.sh   # editing screen; NOOPT=1 ./build_wasm.sh skips size optimization
cargo build --release                        # executables
cargo test -p pas_core
```

`pas_web` is the editor and `pas` is the command line and MCP server. It is mainly used on Windows. Cell presets, sample portfolios, prebuilt executables and screen tests that need real documents are not included.

---

## 한국어

**포폴쿠키**는 포트폴리오 문서를 칸 단위로 짜고, 고치고, 인쇄용 PDF로 뽑는 편집 도구입니다. 해외 이름은 FolioCraft이고, 프로그램 안에는 아직 옛 이름 PAS로 나옵니다.

**라이선스:** [Apache License 2.0](LICENSE). 누구나 쓰고, 고치고, 다시 나눠 주고, 판매할 수 있습니다. 나눠 줄 때는 라이선스 사본을 함께 넣고, 저작권 표시와 [NOTICE](NOTICE)의 출처를 남기고, 고친 파일에는 고쳤다고 적어야 합니다. 정확한 조건은 LICENSE 원문을 따릅니다.
