# FolioCraft (포폴쿠키)

A layout editor for portfolio documents. Arrange pages cell by cell, edit them, and export print-ready PDF. Written in Rust, with a WebAssembly editing screen. The screens and docs are currently in Korean, and the program still calls itself **PAS** inside.

- The editing screen runs only on your own PC (127.0.0.1).
- Connect AI apps through the `pas` command line or MCP. AI edits arrive as proposals that a person accepts or discards.
- User guide (Korean): [v9/사용법.md](v9/사용법.md)

## License

Source-available, **not open source**: [PolyForm Strict License 1.0.0](LICENSE).

| | |
|---|---|
| Research, study, personal noncommercial use | Allowed |
| Use by schools, nonprofits, public institutions | Allowed |
| Commercial use | Not allowed |
| Selling or redistributing it, changed or not | Not allowed |
| Making modified versions | Not allowed |

This table is a summary; the LICENSE text governs. For anything else, including commercial licensing, ask the copyright holder by opening an issue. Outside code contributions are not accepted for now.

The bundled Pretendard font is not covered by this license. It is under the SIL Open Font License 1.1 ([text](v9/글꼴/LICENSE-Pretendard.txt)). Rust libraries downloaded at build time keep their own licenses.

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

**라이선스:** [PolyForm Strict 1.0.0](LICENSE). 연구 · 공부 · 개인의 비상업 사용과 학교 · 비영리 단체 · 공공기관의 사용은 됩니다. 상업적 이용, 판매, 다시 나눠 주기, 고친 버전 만들기는 되지 않습니다. 정확한 조건은 LICENSE 원문을 따르며, 그 밖의 사용은 이슈로 저작권자에게 문의해 주세요.
