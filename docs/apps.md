---
id: apps
order: 6
group: 시작하기
description: Editor로 위키 원본을 편집하고 Server로 빌드한 사이트를 엽니다. 오프라인 설명서는 Reader에 담아 전달할 수 있습니다.
aliases: [오프라인, 다운로드, 설명서, 배포, Windows, Linux, macOS, 리더, 편집기, 프로젝트 ZIP, Rust, GPU]
---

# Tora 앱과 서버 사용하기

[앱과 서버 다운로드](https://tora.kiba.red/downloads/)

| 하고 싶은 일 | 받을 파일 | 실행 환경 |
| --- | --- | --- |
| 위키 원본 폴더를 열어 Markdown 편집하기 | Tora Editor | Windows x64 · Linux x64 · macOS arm64 (실험판) |
| CLI로 위키 빌드 또는 정적 사이트 제공 | Tora Server | Windows x64, Linux x64 |
| 설명서를 오프라인으로 읽고 배포하기 | Tora Reader | Windows x64 · Linux x64 · macOS arm64 (실험판) |

Linux와 Apple Silicon용 앱은 [릴리스](https://github.com/kibalab/Tora/releases/tag/v0.15.0)에서 `tar.gz`를 받아 압축을 푸세요. 풀린 폴더에서 `./tora-reader` 또는 `./tora-editor`를 실행합니다. Linux에서는 OpenGL과 X11 또는 Wayland, 한글 글꼴이 필요합니다. macOS 실행 파일은 서명과 공증을 거치지 않았습니다.

설치 없이 위키를 만들어 보려면 [브라우저에서 Studio](./studio.md)를 여세요. 컴퓨터에 있는 원본은 [Editor](#editor)나 [로컬 웹 편집기](./editor.md#open)에서 직접 편집할 수 있습니다.

## 앱과 CLI 실행하기 {#start}

1. 필요한 ZIP을 내려받아 각각 다른 빈 폴더에 **모두 압축 풀기**를 실행합니다. 다운로드 페이지에서 파일별 SHA-256을 확인할 수 있습니다.
2. Windows에서는 `tora-editor.exe` 또는 `tora-reader.exe`를 실행합니다. 두 앱은 GPU로 화면을 그립니다. 웹 전용 기능은 [빌드한 사이트](#server)에서 확인하세요.
3. Tora Server에는 [CLI](./cli.md#install)와 [정적 서버](#server)가 들어 있습니다. 위키를 빌드할 때는 `tora`를, 완성한 사이트를 제공할 때는 `tora-server`를 실행합니다.

Reader와 Editor의 창 버튼은 상단 도구 모음 오른쪽에 있습니다. 도구 모음의 빈 곳을 끌면 창이 움직이고, 두 번 클릭하면 최대화와 이전 크기 사이를 전환합니다. 창 크기는 가장자리나 모서리를 끌어 조절하세요.

Reader는 **더보기(…) → 애니메이션**, Editor는 **화면 테마 → 애니메이션**에서 전환 효과를 조절합니다. **자동**은 Windows 설정을 따릅니다. **켬** 또는 **끔**을 선택하면 이 창에 바로 적용되고 다음에 여는 두 앱에도 적용됩니다.

## Editor에서 원본 폴더 열기 {#editor}

**폴더 열기**에서 `tora.yml`이 있는 폴더를 선택하거나 Editor 창에 끌어 놓으세요. **프로젝트 → 원본 폴더 열기**를 누르면 같은 폴더가 파일 탐색기에 열립니다.

처음 시작할 때는 **새 위키 만들기**에서 템플릿, 이름, 문서 언어를 정하고 **위키 만들기**를 누르세요. `tora.yml`과 `docs/`가 없는 폴더를 선택합니다. 이미 작성한 문서가 있다면 [Markdown 가져오기](./create.md#import)를 참고하세요.

1. 첫 문서인 `docs/index.md`를 수정합니다. 문서 목록의 **+**를 눌러 `docs/install.md`를 추가하고, 첫 문서에서 `[설치 방법](./install.md)`로 연결해 보세요.
2. **라이브**에서 제목이나 문단을 눌러 그 부분만 고칩니다. `Tab`과 `Shift+Tab`으로 다음 블록과 이전 블록을 오가세요. `Ctrl+Enter` 또는 `Esc`로 편집을 마치고, `Ctrl+Z`로 변경을 되돌립니다. **미리보기**에서 링크를 확인하세요.

Windows용 Editor에서는 `Ctrl+1`로 **편집**, `Ctrl+2`로 **나란히**, `Ctrl+3`으로 **라이브**, `Ctrl+4`로 **미리보기**를 엽니다. `Ctrl+\`로 문서 목록을 접고 펼 수 있습니다. 여러 제품을 함께 관리하려면 [프로젝트 관리](./projects.md)를 사용하세요.

입력을 0.75초 동안 멈추면 원본 파일에 자동 저장됩니다. `Ctrl+S`로 바로 저장할 수도 있습니다. 문서를 바꾸거나 앱을 닫을 때도 남은 변경 사항을 저장합니다. 다른 앱이 같은 파일을 먼저 수정하면 저장이 중단됩니다. 이때는 초안을 따로 복사하고 최신 파일과 합치세요.

[CLI](./cli.md#install)를 설치했다면 원본 폴더에서 아래 명령으로 문서를 검사하고 사이트를 빌드할 수 있습니다.

```sh
tora check
tora build
```

원본은 그대로 남고 [웹사이트 파일](./publish.md#web)은 `dist/`에 생성됩니다.

## Server로 사이트 제공하기 {#server}

아래 예시에서는 위키 폴더 `manual/`과 Tora Server 폴더가 나란히 있습니다. Tora Server 폴더에서 실행하면 `manual/dist/`에 사이트를 빌드하고 `http://127.0.0.1:8080/`에서 제공합니다. 종료하려면 `Ctrl+C`를 누르세요.

```powershell title="Windows PowerShell"
.\tora.exe build ..\manual
.\tora-server.exe --root ..\manual\dist
```

```sh title="Linux x64"
chmod +x ./tora ./tora-server
./tora build ../manual
./tora-server --root ../manual/dist
```

`--root`에는 [웹 빌드 결과](./publish.md#web)만 지정하세요. 옵션 없이 `tora-server`를 실행하면 실행 파일 옆 `dist/`의 기본 안내서와 `/studio/`의 웹 편집기가 열립니다. 내 사이트에도 편집기를 제공하려면 `--studio ./studio`를 추가하세요. Studio는 방문자의 브라우저에만 저장하며 서버의 문서 원본은 바꾸지 않습니다.

다른 기기에서 접근하도록 설정할 때는 `--bind 0.0.0.0:8080`으로 모든 인터페이스에서 수신할 수 있습니다. 공개 사이트의 HTTPS는 앞단 프록시에서 설정하세요. 서버가 실행 중일 때 다른 터미널에서 `./tora-server --healthcheck`로 상태를 확인할 수 있습니다. 포트나 리비전을 변경했다면 상태 확인 명령에도 같은 값을 지정하세요. 대표 주소와 검색 설정은 [웹 배포](./publish.md#web)를 참고하세요.

## 파일로 전달하거나 백업하기 {#export}

파일을 따로 전달하려면 상단 **프로젝트** 메뉴를 여세요. 저장할 위치에 같은 이름의 ZIP이 있다면 새 이름을 지정하세요.

| 버튼 | 기본 이름 | 사용 방법 |
| --- | --- | --- |
| 프로젝트 ZIP | `Tora-project.zip` | 원본과 설정을 보관합니다. 압축을 풀어 [Reader에 담거나](#reader) Editor에서 작업을 이어 갑니다. |
| 웹 사이트 ZIP | `Tora-site.zip` | 생성된 HTML과 정적 파일이 들어 있습니다. 압축을 풀고 `index.html`이 있는 폴더를 서버에 지정합니다. |

편집을 계속하려면 `tora.yml`과 `docs/`가 있는 원본 폴더를 보관하세요.

## Reader에 설명서 담아 배포하기 {#reader}

Reader는 항상 `tora-reader.exe` 옆의 `docs/`를 엽니다. 바로가기나 다른 폴더에서 실행해도 같은 설명서가 열립니다.

1. 텍스트 편집기로 기본 `docs/index.md`를 열고 첫 페이지를 UTF-8로 작성하세요. 다른 문서와 그림도 `docs/` 안에 넣고 `[설치](./install.md)`, `![화면](./images/start.png)`처럼 상대 경로로 연결합니다.
2. `tora-reader.exe`를 실행해 문서와 링크를 확인합니다. 파일을 수정한 뒤에는 `F5`로 다시 읽으세요. Reader는 원본을 변경하지 않습니다.
3. `docs/`, `LICENSES/`와 실행 파일이 들어 있는 **Reader 폴더 전체**를 압축해 전달하세요. 받는 사람은 압축을 모두 풀고 `tora-reader.exe`만 실행하면 됩니다.

**기존 위키를 전달할 때**는 첫 단계에서 `tora.yml`과 `docs/`, 번역과 하위 프로젝트 등 위키에 필요한 파일만 Reader의 빈 `docs/`에 복사하세요. `docs/tora.yml`과 `docs/docs/index.md`가 보여야 합니다.

### 일반 Markdown 폴더 {#markdown}

Tora 설정이 없는 폴더는 임시 사본으로 읽습니다. UTF-8로 작성한 `.md` 파일을 사용하세요. 제목은 첫 번째 `#` 제목에서 가져오며, 제목이 없으면 파일 이름을 사용합니다. 루트에 `index.md`가 없으면 문서 목록을 만듭니다.

- `[[설치]]`나 `[[설치|시작하기]]`는 `설치.md`가 한 개일 때 연결됩니다. 이름이 겹치면 `[설치](./앱/설치.md)`처럼 경로를 지정하세요.
- 기존 메모 앱의 속성이나 플러그인은 적용되지 않습니다. 숨김 파일과 심볼릭 링크는 건너뜁니다.
- 일반 Markdown 폴더에서 읽어 들이는 문서와 첨부 파일의 합계는 512 MiB까지입니다.
