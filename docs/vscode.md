---
id: vscode
group: 시작하기
order: 18
description: VSIX 파일로 Tora 확장을 설치하고 VS Code에서 조건별 본문과 문서 링크를 자동 완성하세요. 명령 팔레트에서 프로젝트를 검사하고 웹 편집기를 열 수 있습니다.
aliases: [VS Code, Visual Studio Code, VSIX, 자동 완성, 진단, 명령 팔레트]
symbols:
  - { kind: setting, name: tora.cliPath, anchor: troubleshoot }
  - { kind: setting, name: tora.openEditorInBrowser, anchor: commands }
---

# VS Code 확장

## 확장 설치하기 {#install}

[VSIX 다운로드](https://github.com/kibalab/Tora/releases/download/v0.15.0/tora-0.15.0.vsix) · [릴리스 및 체크섬](https://github.com/kibalab/Tora/releases/tag/v0.15.0)

1. VS Code 1.90 이상에서 **확장 → … → VSIX에서 설치**를 선택하세요. 배포 파일 중 `tora-<버전>.vsix`를 지정합니다.
2. **폴더 열기**에서 `tora.yml` 또는 `docs/index.md`가 들어 있는 프로젝트 루트를 선택하세요. 신뢰하는 로컬 작업 영역에서만 확장이 실행됩니다.
3. `docs/index.md`를 열고 명령 팔레트에서 `Tora`를 검색합니다. **프로젝트 검사**와 **브라우저에서 편집** 명령이 표시되는지 확인하세요.

VSIX를 직접 만들려면 Rust 도구 모음을 설치하고 **Tora 소스 저장소 루트**에서 다음 명령을 실행하세요. 결과물은 `test-results/vscode/`에 생깁니다.

```sh
rustup target add wasm32-unknown-unknown
cargo build --manifest-path native/Cargo.toml --release -p tora-vscode --lib --target wasm32-unknown-unknown
cargo run --manifest-path native/Cargo.toml --release -p tora-vscode --bin package-vsix
```

## 선택 블록 작성하기 {#choices}

[데스크톱 앱 템플릿](./create.md#templates)에 들어 있는 `os` 축을 사용해 보겠습니다. Markdown 문서의 빈 줄 맨 앞에 `:::`를 입력하고 `:::choice os`를 고르세요. 제안 목록이 닫히면 명령 팔레트에서 **제안 트리거**를 실행하세요.

Tab 키로 본문 자리 사이를 이동하며 두 운영체제의 설명을 채우면 다음과 같은 블록을 만들 수 있습니다.

```md
:::choice os required
::case windows
설정에서 **앱 → 설치된 앱**을 여세요.
::case macos
Finder에서 **응용 프로그램**을 여세요.
:::
```

| 커서를 둘 위치 | 제안 내용 |
| --- | --- |
| 문서 첫 줄의 `---` 아래에서 `des` 입력 | 아직 지정하지 않은 `description` 같은 문서 정보 |
| `:::choice` 뒤에 공백 입력 | `tora.yml`의 [선택 축](./choices.md) |
| 선택 블록 안에서 `::case` 뒤에 공백 입력 | 같은 블록에서 아직 쓰지 않은 값 |
| `:::snippet` 뒤에 공백 입력 | 현재 문서 아래 `snippets/`의 코드 파일 |
| `:::settings` 또는 `:::openapi` 뒤에 공백 입력 | 현재 문서 폴더와 하위 폴더의 YAML·JSON 파일 |

이 제안에는 `required`가 붙습니다. 선택 항목을 빠뜨리면 **문제** 패널에서 누락된 값을 알려 줍니다. 일부 항목만 쓸 때는 `:::choice` 제안으로 축을 직접 지정하세요. 코드 블록 안에서는 지시문을 완성하지 않습니다.

## 링크 연결하고 확인하기 {#links}

1. `docs/install.md`에 `## 첫 실행 {#launch}`를 추가합니다.
2. `docs/index.md`에 `[첫 실행](`까지 쓰고 `./install.md`를 선택합니다. 같은 언어와 문서판의 파일만 제안됩니다.
3. `#`을 입력하고 `launch`를 선택한 뒤 닫는 괄호를 확인합니다. 완성된 링크는 `[첫 실행](./install.md#launch)`입니다.

현재 문서를 연결할 때는 `[위로](#`처럼 바로 시작하세요. 열어 둔 탭의 [제목과 섹션 이름](./pages.md#links)은 저장 전에도 제안에 반영됩니다.

**문제** 패널에서 출처가 **Tora**인 메시지를 선택하면 원인이 된 줄로 이동합니다. 누락된 파일과 섹션, 중복된 항목, 닫히지 않은 선택 블록 및 `required`에서 빠진 항목을 확인하세요.

## 프로젝트 검사와 브라우저 편집 {#commands}

자동 완성과 실시간 진단은 확장만 설치하면 동작합니다. 프로젝트 전체 검사와 브라우저 편집에는 [Tora CLI](./cli.md#install)가 필요합니다. 확장은 사용자 설정에 지정한 경로가 없으면 `PATH`에서 `tora`를 찾습니다.

**모두 저장** 후 Markdown 문서나 `tora.yml`을 연 상태에서 명령 팔레트를 사용하세요.

| 명령 | 동작 |
| --- | --- |
| Tora: 프로젝트 검사 | 저장된 파일로 `tora check`를 실행합니다. **출력 → Tora**에 완료 여부가 표시되고 자세한 결과는 작업 터미널에 표시됩니다. |
| Tora: 브라우저에서 편집 | `edit`를 지원하는 CLI의 로컬 서버를 빈 포트로 시작하고 브라우저에 현재 문서를 엽니다. |
| Tora: 편집 서버 중지 | 이 확장이 시작한 편집 서버를 종료합니다. |

**브라우저에서 편집**을 다시 실행하면 앞서 연 서버가 종료됩니다. 브라우저 초안을 먼저 저장하세요. 확장을 종료할 때도 서버가 중지됩니다. 주소만 복사하려면 사용자 설정에서 `tora.openEditorInBrowser`를 끄세요. **출력** 패널에 로컬 주소가 표시됩니다.

## 검사가 실행되지 않을 때 {#troubleshoot}

| 증상 | 조치 |
| --- | --- |
| 로컬 CLI를 찾지 못합니다. | 터미널에서 `tora --version`을 실행하세요. 명령을 찾지 못하면 [CLI 설치 방법](./cli.md#install)을 확인하세요. `PATH`를 바꿨다면 VS Code를 완전히 종료했다가 다시 여세요. |
| 터미널과 확장에서 서로 다른 버전이 실행됩니다. | PowerShell은 `(Get-Command tora).Source`, macOS와 Linux는 `command -v tora`로 위치를 확인하세요. 원하는 실행 파일의 절대 경로를 VS Code **사용자 설정**의 `tora.cliPath`에 넣으세요. |
| MDX 문서가 검사에서 빠집니다. | `.mdx` 파일을 연 상태에서 명령을 실행하면 `--mdx`가 추가됩니다. [정적 MDX 설정](./authoring.md)도 확인하세요. |
| 편집 중에는 괜찮았는데 전체 검사가 실패합니다. | **모두 저장** 후 **터미널** 패널의 프로젝트 검사 작업에서 실패한 파일과 줄 번호를 확인하세요. 빌드할 때 생성되는 내용은 편집 중에 모두 검사할 수 없습니다. |

확장은 문서 폴더마다 최대 500개 페이지, 원문 약 8 MiB까지 색인합니다. 512 KiB를 넘는 파일의 본문과 심볼릭 링크는 건너뜁니다. **문제** 패널에는 열린 파일별로 최대 100건이 표시됩니다.
