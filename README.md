# FolioCraft

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

**A free, open-source layout editor for architecture and design portfolios.** Drag pictures, drawings and text around a page grid, then export the whole portfolio to PDF.

![Resizing a picture on the grid, moving a text cell, dropping in a drawing, and exporting to PDF](docs/demo.gif)

[Try it with the sample portfolio](#try-it) · [What it does](#what-it-does) · [Working with AI](#working-with-ai)

> **Early release.** The menus and the user guide are in Korean for now, and the program still calls itself **PAS** on screen. The author works in architecture and builds it for real portfolio work.

## What it does

- **A start screen and a new-document window.** Pick up where you left off, open a recent document, or set the page size, margins and number of pages for a new one.
- **Grid layout that stays tidy.** Cells snap to the page grid while you drag. Turn snapping down, or off, when you want to place something freely.
- **Pictures, drawings, text and tables** in one page, with your own cell styles and color presets.
- **A command line inside the editor**, like in CAD: select a cell, then type `M` and Enter to move it, or `C` and Enter to copy it. Copy offers four ways: plain, same place, evenly spaced, or from a base point. You can change the shortcuts in a text file.
- **PDF export** with real, searchable text by default. The editor writes the PDF itself, with the fonts embedded and no browser printing. Its output window follows the page you are editing and can add crop marks or put several pages on one sheet. This writer is new and has not been confirmed on a Windows PC yet. Export one page, one project or the whole portfolio.
- **PowerPoint, InDesign and SVG export** (`.pptx`, `.idml`, `.svg`) with text you can keep editing. Tables stay real tables in PowerPoint and InDesign. So far the files have been checked only in LibreOffice and Scribus, not in PowerPoint, InDesign or Illustrator. Importing these formats is not supported yet.
- **Autosave and packaging.** The last ten autosaves are kept apart from the files you save yourself. You can also collect the document, PDF, pictures, text and font list in one folder, or export everything as a single HTML file.
- **A shape editor.** Open one cell in a full window to draw lines, shapes, points and callouts over a drawing or photo. You can save the cell as an SVG file and drag it back in later.
- **Reusable cells that stay linked.** Save a cell as a sample and use it on many pages. Change one copy, update the sample, and the other copies follow. FolioCraft shows how many places will change first.
- **Layouts from a picture.** Drop in an image of a page you like and FolioCraft splits it into cells you can adjust, place or save as a preset.
- **Skins and your own theme.** Put on one of three built-in skins, or give each panel its own color, pattern and picture, moving ones included. A skin is a zip file you can edit and share. Only the editor changes, never your pages or PDFs.
- **Panels that detach.** Open the right panel or the left toolbar in its own window, for example to keep it on a second monitor. Each one remembers its place.
- **Your files stay on your PC.** The editor opens in your browser but is served only from your own computer (127.0.0.1). There is no account and no upload. The one exception is the optional AI chat below, which stays off until you set it up.

![The editor with the built-in “Evening train” skin](docs/skin-evening-train.png)

## Working with AI

FolioCraft includes an MCP server, so an AI app such as Claude can read your document and suggest changes. By default its edits arrive as a proposal that you accept or discard, and one undo takes an accepted proposal back. An AI app can also ask to save directly, but not while the editor has that folder open.

![An AI proposal with accept and discard buttons next to the page](docs/ai-proposal.png)

There is also a chat panel inside the editor. It works with your own API key for Claude and other AI companies, or with a model on your own PC. When you use a company's AI, the page text and pictures it needs are sent to that company, and the editor tells you so first. On Windows, API keys are kept in the Windows Credential Manager, not in your document or settings folder.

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

This command uses Chrome, Edge or Chromium in the background to lay out the pages, then FolioCraft writes the PDF itself. It falls back to browser printing only if that fails.

The author uses it mainly on Windows. The steps above were also checked on Linux. macOS has not been tested.

For a smaller editing screen, install `binaryen` from npm and run `WASM_OPT=/path/to/wasm-opt ./build_wasm.sh` instead of the `NOOPT=1` line.

## How it is built

Rust throughout. `core` holds the document model and the commands, `sian` is the editing screen compiled to WebAssembly, and `src` has the local server (`pas_web`) and the command line and MCP server (`pas`). The editor, the command line and the AI tools share the same set of commands. Run the core tests with `cargo test -p pas_core`.

The [user guide](v9/사용법.md) is in Korean. Questions, bug reports and translation help are welcome in [Issues](https://github.com/nators-app/FolioCraft/issues). If FolioCraft looks useful to you, a star helps other people find it.

## License

[Apache License 2.0](LICENSE). You may use, change, share and sell it. If you distribute it, include the license, keep the copyright notices and the attribution in [NOTICE](NOTICE), and say which files you changed. This is a summary, and the LICENSE text governs. It does not grant rights to the FolioCraft name beyond saying where the software came from.

The bundled Pretendard font is under the [SIL Open Font License 1.1](v9/글꼴/LICENSE-Pretendard.txt). The built-in search engine, cartea-find, is under the [MIT License](cartea/LICENSE). Rust libraries downloaded at build time keep their own licenses.
