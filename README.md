# FolioCraft

**A free, open-source layout editor for architecture and design portfolios.** Drag pictures, drawings and text around a page grid, then export the whole portfolio to PDF.

![Resizing a picture on the grid, moving a text cell, dropping in a drawing, and exporting to PDF](docs/demo.gif)

[Try it with the sample portfolio](#try-it) · [What it does](#what-it-does) · [Working with AI](#working-with-ai) · [한국어](#한국어)

> **Early release.** The menus and the user guide are in Korean for now, and the program still calls itself **PAS** on screen. The author works in architecture and builds it for real portfolio work.

## What it does

- **Grid layout that stays tidy.** Cells snap to the page grid while you drag. Turn snapping down, or off, when you want to place something freely.
- **Pictures, drawings, text and tables** in one page, with your own cell styles and color presets.
- **A command line inside the editor**, like in CAD: select a cell, then type `M` and Enter to move it, or `CO` and Enter to copy it. You can change the shortcuts in a text file.
- **PDF export** with real, searchable text by default. Export one page, one project or the whole portfolio.
- **Layouts from a picture.** Drop in an image of a page you like and FolioCraft splits it into cells you can adjust, place or save as a preset.
- **Your files stay on your PC.** The editor opens in your browser but is served only from your own computer (127.0.0.1). There is no account and no upload. The one exception is the optional AI chat below, which stays off until you set it up.

## Working with AI

FolioCraft includes an MCP server, so an AI app such as Claude can read your document and suggest changes. By default its edits arrive as a proposal that you accept or discard, and one undo takes an accepted proposal back. An AI app can also ask to save directly, but not while the editor has that folder open.

![An AI proposal with accept and discard buttons next to the page](docs/ai-proposal.png)

There is also a chat panel inside the editor. It works with your own API key for Claude and other AI companies, or with a model on your own PC. When you use a company's AI, the page text and pictures it needs are sent to that company, and the editor tells you so first.

[Build it first](#try-it), then set this as the MCP server command in your AI app:

```sh
/full/path/to/FolioCraft/target/release/pas mcp --폴더 /full/path/to/FolioCraft/examples/sample-portfolio
```

`--폴더` means "folder". The `mcp` command accepts only the Korean spelling for now.

You can also lock a cell in the editor. The `pas` command and connected AI apps then cannot edit or unlock it, although captions filled in from shared project details may still update. If you connect an AI app, that app may send what it reads to its own service.

## Try it

There is no download yet, so you build it once. You need [Rust](https://rustup.rs) and Chrome, Edge or Chromium.

```sh
git clone https://github.com/nators-app/FolioCraft
cd FolioCraft
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
NOOPT=1 ./build_wasm.sh        # the editing screen
cargo build --release          # the programs

./target/release/pas_web --folder examples/sample-portfolio
```

On Windows, run `build_wasm.sh` from Git Bash. If no window opens, go to the `http://127.0.0.1:…` address it prints.

The sample portfolio shows three made-up projects. Click **01 Harbor**, then **칸** (cells) in the toolbar, and start dragging.

To export it from the command line, open a second terminal in the FolioCraft folder and run:

```sh
cd examples/sample-portfolio
../../target/release/pas export "10_배치표 내보내기/sample.pas.json" --pdf sample.pdf
```

The author uses it mainly on Windows. The steps above were also checked on Linux. macOS has not been tested.

For a smaller editing screen, install `binaryen` from npm and run `WASM_OPT=/path/to/wasm-opt ./build_wasm.sh` instead of the `NOOPT=1` line.

## How it is built

Rust throughout. `core` holds the document model and the commands, `sian` is the editing screen compiled to WebAssembly, and `src` has the local server (`pas_web`) and the command line and MCP server (`pas`). The editor, the command line and the AI tools share the same set of commands. Run the core tests with `cargo test -p pas_core`.

The [user guide](v9/사용법.md) is in Korean. Questions, bug reports and translation help are welcome in [Issues](https://github.com/nators-app/FolioCraft/issues). If FolioCraft looks useful to you, a star helps other people find it.

## License

[Apache License 2.0](LICENSE). You may use, change, share and sell it. If you distribute it, include the license, keep the copyright notices and the attribution in [NOTICE](NOTICE), and say which files you changed. This is a summary, and the LICENSE text governs. It does not grant rights to the FolioCraft or 포폴쿠키 names beyond saying where the software came from.

The bundled Pretendard font is under the [SIL Open Font License 1.1](v9/글꼴/LICENSE-Pretendard.txt). Rust libraries downloaded at build time keep their own licenses.

---

## 한국어

**포폴쿠키**는 건축 · 디자인 포트폴리오를 짜는 무료 공개 편집 도구입니다. 그림과 도면, 글을 페이지 그리드 위에서 끌어 놓고, 책 전체를 PDF로 뽑습니다. 해외 이름은 FolioCraft이고, 프로그램 화면에는 아직 옛 이름 PAS로 나옵니다.

- **그리드에 맞는 배치:** 칸을 끌면 그리드에 붙습니다. 붙는 세기를 줄이거나 끌 수 있습니다.
- **명령어 창:** 캐드처럼 `M`(이동), `CO`(복사)를 적어 씁니다. 글쇠는 메모장으로 바꿀 수 있습니다.
- **AI 제안:** Claude 같은 AI 앱을 연결하면 AI가 고친 것이 제안으로 들어옵니다. 받거나 버리는 것은 사람이 정합니다.
- **그림에서 칸 나누기:** 마음에 드는 페이지 그림을 넣으면 칸으로 나눠 줍니다. 고쳐서 바로 놓거나 프리셋으로 저장합니다.
- **내 PC에서만:** 계정도 업로드도 없습니다. 화면은 내 컴퓨터 안에서만 열립니다. 다만 AI 앱을 연결하거나 편집 화면의 「AI와 대화」에 회사 AI를 켜면, 그 AI가 읽은 글과 그림은 그 회사로 갑니다.

아직 내려받는 실행 파일이 없어 직접 빌드해야 합니다. 차례는 위의 [Try it](#try-it)과 같고, 지어낸 프로젝트 세 개가 든 예시 포트폴리오로 바로 해 볼 수 있습니다. 자세한 쓰는 법은 [사용법](v9/사용법.md)에 있습니다.

**라이선스:** [Apache License 2.0](LICENSE). 누구나 쓰고, 고치고, 나눠 주고, 판매할 수 있습니다. 나눠 줄 때는 라이선스 사본을 넣고, 저작권 표시와 [NOTICE](NOTICE)의 출처를 남기고, 고친 파일을 밝혀야 합니다. 정확한 조건은 LICENSE 원문을 따릅니다.
