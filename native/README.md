# Tora 네이티브 앱

Reader와 Editor는 Windows, macOS, Linux에서 같은 Rust 엔진을 호출하고 egui와 OpenGL로 화면을 그립니다. WebView나 로컬 웹 서버 없이 실행됩니다. Server ZIP에는 Windows x64와 Linux x64용 CLI와 서버 실행 파일, 세 언어의 안내서, 브라우저에서 사용하는 WebAssembly 편집기가 들어갑니다.

## 압축을 푼 뒤 실행하기

| 앱 | Windows | macOS · Linux |
| --- | --- | --- |
| Reader | `tora-reader.exe` | `./tora-reader` |
| Editor | `tora-editor.exe` | `./tora-editor` |

Reader는 **실행 파일 옆의 `docs/`**만 읽습니다. 시작한 폴더와 명령줄 인수는 설명서 선택에 영향을 주지 않습니다. `docs/`는 실제 폴더여야 합니다. 일반 Markdown 설명서는 `docs/index.md`를 수정하세요. Tora 프로젝트는 `docs/tora.yml`과 `docs/docs/index.md`가 보이도록 풀면 됩니다. 저장 후 F5로 다시 읽습니다. macOS에서는 Cmd+R도 사용할 수 있습니다.

Editor에서 프로젝트 폴더를 선택하거나 `./tora-editor /path/to/project`처럼 실행하세요. 저장은 Ctrl+S, 라이브 편집은 Ctrl+3입니다. macOS에서는 Ctrl 대신 Cmd를 사용합니다. 최근 프로젝트, 북마크, 접은 목차와 애니메이션 설정은 아래 사용자별 폴더에 저장됩니다.

| 운영체제 | 설정 경로 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Tora` |
| macOS | `~/Library/Application Support/Tora` |
| Linux | `$XDG_DATA_HOME/Tora`, 미설정 시 `~/.local/share/Tora` |

## macOS와 Linux에서 빌드하기

각 배포 대상에서 최신 안정 Rust 툴체인과 Bash를 준비합니다. 처음 빌드할 때는 의존성을 내려받을 네트워크가 필요합니다. macOS에는 Xcode Command Line Tools가 필요합니다. Linux에서는 X11 또는 Wayland, OpenGL, 한글과 일본어 글꼴, `xdg-open`이 필요합니다. 파일 대화 상자는 데스크톱에 맞는 XDG Desktop Portal 백엔드를 사용합니다. 확인 대화 상자와 파일 선택 대체 수단으로 Zenity를 설치하세요.

Debian과 Ubuntu에서 GTK 기반 데스크톱을 사용할 때의 설치 예입니다.

```sh
sudo apt-get install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libx11-dev libxrandr2 libxi6 libxcursor1 libxkbcommon-x11-0 libxinerama1 \
  libgl1-mesa-dri libgl1 libegl1 fonts-noto-cjk fonts-dejavu-core \
  xdg-utils xdg-desktop-portal-gtk zenity unzip
```

저장소 루트에서 다음 명령을 실행합니다.

```sh
bash scripts/portable-desktop.sh --smoke
```

스크립트는 `native/Cargo.lock`에 고정된 의존성으로 데스크톱 테스트를 실행하고 Reader와 Editor를 빌드합니다. `test-results/portable/`에 실행 파일, 사용 안내, 라이선스를 담은 앱별 `.tar.gz`와 `SHA256SUMS`가 생깁니다. 현재 호스트에 따라 `linux-x64`, `linux-arm64`, `macos-x64`, `macos-arm64` 중 하나가 파일명에 붙습니다. macOS 패키지는 터미널에서 실행하는 바이너리입니다. 코드 서명과 공증은 수행하지 않습니다.

- `--smoke`는 방금 만든 압축 파일을 풀고 두 앱을 실행합니다. 화면의 픽셀과 한글·일본어 표시, Reader의 설명서 선택, 원본 보존을 검사합니다. 그래픽 세션 없이 빌드하려면 옵션을 생략하세요.
- `--cli`는 Apple Silicon macOS와 Linux x64에서 CLI ZIP도 생성하고, 압축을 풀어 실행 파일의 버전을 확인합니다. 두 옵션을 함께 쓸 수 있습니다.
- Linux CI에서는 `xvfb`와 `xauth`를 추가로 설치하고 Mesa 소프트웨어 렌더러로 창을 검사합니다.

```sh
LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a bash scripts/portable-desktop.sh --smoke
```

## Windows에서 전체 패키지 빌드하기

OpenGL을 지원하는 Windows x64 세션에 PowerShell 7.4 이상, Visual Studio Build Tools의 C++ 데스크톱 개발 도구, Windows SDK를 준비하세요. `rustc -vV`의 host가 `x86_64-pc-windows-msvc`인지 확인합니다. 스크립트가 `wasm32-unknown-unknown` 표준 라이브러리를 추가합니다.

Linux용 CLI와 서버는 같은 소스의 루트 Dockerfile에서 `server-artifact` 단계로 빌드합니다. Docker가 로컬 Linux 컨테이너를 실행할 수 있어야 합니다. 브라우저 테스트에 사용할 Chromium의 절대 경로를 `TORA_CHROMIUM`에 지정하세요. 생략하면 설치된 Chrome과 Edge의 기본 경로를 확인합니다.

```powershell
pwsh -NoProfile -File ./scripts/release-native.ps1
```

스크립트는 Windows 앱, CLI, 서버, Studio와 VS Code 확장을 빌드하고 웹 UI를 임시 Chromium 프로필에서 검증합니다. 압축을 푼 앱을 실행해 GPU 화면과 원본 보존도 확인합니다. 그래픽 세션이 없는 CI에서는 `-Headless`로 창 검사를 생략할 수 있습니다. 같은 커밋에서 만든 Linux 바이너리가 `test-results/linux-rust/`에 있으면 `-UseLinuxArtifacts`를 사용합니다.

`test-results/releases/<버전>/`에 CLI, VSIX, 오프라인 도움말, 편집용 원본과 안내서가 포함된 Reader가 저장됩니다. `downloads/`에는 Windows용 Reader·Editor와 서버 ZIP, 다운로드 페이지, `SHA256SUMS.txt`가 들어갑니다. 빌드 스크립트는 로컬 파일만 생성합니다.
