<img src="./tora-wordmark.png" width="180" alt="TORA">

# Tora for VS Code

Tora 문서 폴더에서 Markdown을 편집할 때 선택 항목, 상대 경로, 제목 ID를 자동 완성하고 잘못된 링크를 문제 패널에 표시합니다. 확장에 포함된 Rust 분석기가 WebAssembly로 실행되므로 자동 완성과 실시간 진단에는 추가 설치가 필요 없습니다.

## 설치와 사용

1. VS Code의 확장 보기에서 **VSIX에서 설치**를 선택하고 릴리스의 `tora-<버전>.vsix`를 엽니다.
2. 신뢰하는 로컬 프로젝트에서 `tora.yml` 또는 `docs/index.md`가 있는 프로젝트 루트를 엽니다.
3. `docs/*.md` 문서에 `:::`, `:::choice `, `::case `, `[링크](`, `[링크](./index.md#`를 입력해 보세요. 제안이 닫혔으면 **제안 트리거** 명령을 실행하세요.

언어와 문서판별로 색인을 분리하며 열어 둔 탭의 수정 사항도 반영합니다. 한 폴더에서 최대 5,000개 항목, 500개 문서, 원문 8 MiB를 읽습니다. 512 KiB를 넘는 파일의 본문과 심볼릭 링크는 건너뜁니다.

## 프로젝트 검사와 편집

Tora CLI를 설치한 뒤 문서를 저장하고 명령 팔레트를 여세요. 사용자 설정 `tora.cliPath`로 실행 파일의 절대 경로를 지정하거나 시스템 경로에 `tora`를 추가하세요. 확장은 작업 영역 설정에서 실행 파일 경로를 가져오지 않습니다.

- **Tora: 프로젝트 검사**는 `tora check`를 실행합니다. 결과와 오류 위치는 작업 터미널에 표시됩니다.
- **Tora: 브라우저에서 편집**은 `tora edit`로 로컬 서버를 시작하고 현재 문서를 엽니다. 사용자 설정에서 `tora.openEditorInBrowser`를 끄면 출력 패널에 주소만 표시합니다.
- **Tora: 편집 서버 중지**는 이 확장이 실행한 편집 서버를 닫습니다.

## 소스에서 패키지 만들기

저장소 루트에서 Rust 도구 모음으로 실행합니다.

```sh
rustup target add wasm32-unknown-unknown
cargo test --manifest-path native/Cargo.toml -p tora-vscode
cargo build --manifest-path native/Cargo.toml --release -p tora-vscode --lib --target wasm32-unknown-unknown
cargo run --manifest-path native/Cargo.toml --release -p tora-vscode --bin package-vsix
```

Rust 워크스페이스 버전을 따라 `test-results/vscode/tora-<버전>.vsix`를 만듭니다. 다른 폴더를 지정하려면 마지막 명령 끝에 `-- 경로`를 추가하세요. 확장에 포함된 라이브러리의 라이선스는 `ThirdPartyNotices.txt`와 `LICENSES/`에서 확인할 수 있습니다.

## 실제 VS Code 호스트 검사

VSIX를 테스트용 폴더의 `unpacked/`에 압축 해제합니다. 아래 경로를 실제 절대 경로로 바꿔 실행하세요. 검사 중에 편집 탭의 내용을 교체하므로 테스트 전용 프로젝트와 격리된 사용자 프로필을 사용하세요.

```sh
tora create /tmp/tora-test/desktop --template desktop
code --user-data-dir /tmp/tora-test/profile --extensions-dir /tmp/tora-test/extensions \
  --disable-extensions --disable-telemetry /tmp/tora-test/desktop
```

직접 만든 예제를 확인하고 이 프로필에서 해당 폴더를 신뢰한 다음 창을 닫으세요. 같은 프로필로 확장 호스트 검사를 실행합니다.

```sh
code --user-data-dir /tmp/tora-test/profile --extensions-dir /tmp/tora-test/extensions \
  --extensionDevelopmentPath=/tmp/tora-test/unpacked/extension \
  --extensionTestsPath=/path/to/Tora/editors/vscode/test/host.cjs \
  --disable-extensions --disable-telemetry /tmp/tora-test/desktop
```

명령 등록, 자동 완성, 진단 위치를 검사합니다. 프로젝트 검사, 편집 서버 HTTP 응답, 서버 종료까지 검증하려면 격리 프로필의 사용자 설정에 `tora.cliPath` 절대 경로와 `tora.openEditorInBrowser` 값 `false`를 지정하세요.
