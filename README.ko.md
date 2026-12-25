# FolioCraft

[English](README.md) · **한국어** · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

**건축 · 디자인 포트폴리오를 짜는 무료 오픈소스 편집 도구입니다.** 그림과 도면, 글을 페이지 그리드 위에서 끌어 놓고, 포트폴리오 전체를 PDF로 뽑습니다.

![그리드 위에서 그림 크기를 바꾸고, 글 칸을 옮기고, 도면을 넣고, PDF로 뽑는 모습](docs/demo.gif)

[예시로 해 보기](#예시로-해-보기) · [할 수 있는 일](#할-수-있는-일) · [AI와 함께 쓰기](#ai와-함께-쓰기)

> **초기 버전입니다.** 메뉴와 사용법은 아직 한국어로만 되어 있고, 프로그램 화면에는 옛 이름 **PAS**로 나옵니다. 건축 일을 하는 사람이 실제 포트폴리오를 만들면서 개발하고 있습니다.

## 할 수 있는 일

- **흐트러지지 않는 그리드 배치.** 칸을 끌면 페이지 그리드에 붙습니다. 자유롭게 놓고 싶을 때는 붙는 세기를 줄이거나 끕니다.
- **그림, 도면, 글, 표**를 한 페이지에 넣고, 칸 스타일과 색 프리셋을 직접 만들어 씁니다.
- **캐드처럼 쓰는 명령어 창.** 칸을 고르고 `M`과 Enter를 누르면 이동, `C`와 Enter를 누르면 복사입니다. 복사는 그냥 · 같은 자리 · 등간격 · 기준점 네 가지입니다. 단축 명령은 텍스트 파일에서 바꿀 수 있습니다.
- **PDF 내보내기.** 기본 설정에서는 글자가 검색되는 진짜 글자로 들어갑니다. 편집 화면이 브라우저 인쇄를 거치지 않고 글꼴까지 넣어 PDF를 직접 만듭니다. 출력 창은 편집 중인 용지를 그대로 따르고, 모아찍기와 재단선도 넣을 수 있습니다. 새로 만든 기능이라 실제 윈도우 PC에서는 아직 확인하지 못했습니다. 한 페이지, 한 프로젝트, 전체 가운데 골라 뽑습니다.
- **파워포인트 · 인디자인 · SVG 내보내기**(`.pptx`, `.idml`, `.svg`). 글은 받는 프로그램에서 이어서 고칠 수 있고, 파워포인트와 인디자인 파일에서는 표도 표로 남습니다. 지금까지는 LibreOffice와 Scribus에서만 열어 보았고, 실제 파워포인트 · 인디자인 · 일러스트레이터에서는 아직 확인하지 못했습니다. 이 형식들을 들여오는 기능은 아직 없습니다.
- **그림에서 레이아웃 만들기.** 마음에 드는 페이지 그림을 넣으면 칸으로 나눠 줍니다. 고쳐서 바로 놓거나 프리셋으로 저장합니다.
- **나만의 테마.** 패널마다 색과 밝기, 무늬를 따로 줍니다. 편집 화면만 바뀌고 페이지와 PDF는 그대로입니다.
- **떼어 내는 도구창.** 오른쪽 도구창과 왼쪽 도구 모음을 따로 뜨는 창으로 떼어 낼 수 있어, 두 번째 모니터에 두고 쓰기 좋습니다. 다시 켜도 자리를 기억합니다.
- **파일은 내 PC에 그대로.** 편집 화면은 브라우저로 열리지만 내 컴퓨터(127.0.0.1) 안에서만 돌아갑니다. 계정도 업로드도 없습니다. 예외는 아래의 AI 대화 하나이고, 직접 설정하기 전에는 꺼져 있습니다.

## AI와 함께 쓰기

FolioCraft에는 MCP 서버가 들어 있어, Claude 같은 AI 앱이 문서를 읽고 고칠 점을 제안할 수 있습니다. 기본 설정에서는 AI가 고친 것이 제안으로 들어오고, 받을지 버릴지는 사람이 정합니다. 받은 제안은 되돌리기 한 번으로 취소됩니다. AI 앱이 바로 저장을 요청할 수도 있지만, 편집 화면에서 그 폴더를 열어 둔 동안에는 되지 않습니다.

![페이지 옆에 받기와 버리기 단추가 있는 AI 제안](docs/ai-proposal.png)

편집 화면 안에도 AI 대화 창이 있습니다. Claude를 비롯한 AI 회사의 API 키를 넣거나, 내 PC에 있는 모델로 씁니다. 회사 AI를 쓰면 필요한 페이지의 글과 그림이 그 회사로 전송되며, 편집 화면이 먼저 알려 줍니다.

[먼저 빌드한 뒤](#예시로-해-보기), AI 앱의 MCP 서버 명령에 아래 줄을 넣습니다.

```sh
/full/path/to/FolioCraft/target/release/pas mcp --폴더 /full/path/to/FolioCraft/examples/sample-portfolio
```

편집 화면에서 칸을 잠글 수도 있습니다. 그러면 `pas` 명령과 연결된 AI 앱은 그 칸을 고치거나 잠금을 풀 수 없습니다. 다만 프로젝트 공통 정보로 채워지는 설명 글은 바뀔 수 있습니다. AI 앱을 연결하면 그 앱이 읽은 내용을 자기 회사 서비스로 보낼 수 있습니다.

## 예시로 해 보기

아직 내려받는 실행 파일이 없어 한 번 빌드해야 합니다. [Rust](https://rustup.rs)와 Chrome, Edge, Chromium 가운데 하나가 필요합니다.

```sh
git clone https://github.com/nators-app/FolioCraft
cd FolioCraft
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
NOOPT=1 ./build_wasm.sh        # 편집 화면
cargo build --release          # 프로그램

./target/release/pas_web --folder examples/sample-portfolio
```

윈도우에서는 `build_wasm.sh`를 Git Bash에서 실행합니다. 창이 열리지 않으면 화면에 나온 `http://127.0.0.1:…` 주소로 들어갑니다.

예시 포트폴리오에는 지어낸 프로젝트 세 개가 들어 있습니다. **01 Harbor**를 누르고 도구 줄의 **칸**을 누른 다음 끌어 보세요.

명령줄에서 PDF로 뽑으려면 FolioCraft 폴더에서 터미널을 하나 더 열고 아래를 실행합니다.

```sh
cd examples/sample-portfolio
../../target/release/pas export "10_배치표 내보내기/sample.pas.json" --pdf sample.pdf
```

이 명령은 페이지를 펼치려고 Chrome, Edge, Chromium 가운데 하나를 뒤에서 켜고, PDF는 FolioCraft가 직접 만듭니다. 실패할 때만 브라우저 인쇄로 넘어갑니다.

주로 윈도우에서 쓰고 있고, 위 차례는 리눅스에서도 확인했습니다. macOS에서는 아직 시험하지 않았습니다.

편집 화면 파일을 더 작게 만들려면 npm에서 `binaryen`을 설치하고, `NOOPT=1` 줄 대신 `WASM_OPT=/path/to/wasm-opt ./build_wasm.sh`를 실행합니다.

## 만든 방식

전부 Rust입니다. `core`에는 문서 구조와 명령이, `sian`에는 WebAssembly로 빌드하는 편집 화면이, `src`에는 로컬 서버(`pas_web`)와 명령줄 · MCP 서버(`pas`)가 있습니다. 편집 화면과 명령줄, AI 도구가 같은 명령을 씁니다. 코어 테스트는 `cargo test -p pas_core`로 돌립니다.

자세한 쓰는 법은 [사용법](v9/사용법.md)에 있습니다. 질문과 오류 제보, 번역 도움은 [Issues](https://github.com/nators-app/FolioCraft/issues)에 남겨 주세요. FolioCraft가 쓸모 있어 보인다면 별을 눌러 주세요. 다른 사람들이 찾는 데 도움이 됩니다.

## 라이선스

[Apache License 2.0](LICENSE). 누구나 쓰고, 고치고, 나눠 주고, 판매할 수 있습니다. 나눠 줄 때는 라이선스 사본을 넣고, 저작권 표시와 [NOTICE](NOTICE)의 출처를 남기고, 고친 파일을 밝혀야 합니다. 이 글은 요약이며 정확한 조건은 LICENSE 원문을 따릅니다. 출처를 밝히는 경우 말고는 FolioCraft라는 이름을 쓸 권리를 주지 않습니다.

함께 든 Pretendard 글꼴은 [SIL Open Font License 1.1](v9/글꼴/LICENSE-Pretendard.txt)을 따릅니다. 안에 든 찾기 엔진 cartea-find는 [MIT 라이선스](cartea/LICENSE)를 따릅니다. 빌드할 때 내려받는 Rust 라이브러리는 각자의 라이선스를 따릅니다.
