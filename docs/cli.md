---
id: cli
order: 12
group: 시작하기
description: Tora CLI로 위키 원본을 열고 설정과 링크를 검사합니다. 완성한 문서를 정적 사이트로 빌드하고 브라우저에서 확인하세요.
aliases: [CLI, 터미널, 명령줄, 포트, 설치, 빌드 오류]
symbols:
  - { kind: command, name: "tora check", anchor: check }
  - { kind: command, name: "tora preview", anchor: commands }
  - { kind: option, name: "--port", anchor: port }
  - { kind: option, name: "--out", anchor: paths }
  - { kind: option, name: "--target", anchor: paths }
  - { kind: option, name: "--url", anchor: url }
---

# 설치와 명령어

## 설치 방법 {#install}

[릴리스](https://github.com/kibalab/Tora/releases/tag/v0.15.0)에서 운영체제에 맞는 **Tora CLI** ZIP을 내려받아 `SHA256SUMS`와 대조하고 압축을 푸세요. macOS arm64에서는 `chmod +x ./tora` 후 `./tora --version`으로 확인합니다.

[다운로드](https://tora.kiba.red/downloads/)에서 **Tora Server**를 내려받아 프로젝트 밖의 폴더에 압축을 푸세요. 이 패키지에는 CLI와 정적 서버가 함께 들어 있습니다. CLI만 사용할 때는 서버를 실행할 필요가 없습니다.

- **Windows x64**의 PowerShell에서 `.\tora.exe --version`을 실행하세요.
- **Linux x64**에서는 `chmod +x ./tora`로 실행 권한을 준 뒤 `./tora --version`을 실행하세요.

실행 파일이 있는 폴더를 `PATH`에 추가하면 프로젝트 폴더에서 바로 `tora` 명령을 쓸 수 있습니다. 새 터미널에서 확인하세요.

```sh
tora --version
tora --help
```

## 위키 편집과 빌드 {#project}

`tora.yml`이 있는 폴더에서 `tora edit`을 실행하고 터미널에 표시된 주소를 여세요. 편집기는 `docs/` 아래 Markdown 파일에 변경 사항을 자동 저장합니다.

저장이 끝나면 `Ctrl+C`로 편집기를 종료하고 같은 폴더에서 실행하세요.

```sh
tora check
tora build
tora preview
```

`check`로 설정과 문서 간 링크를 검사한 뒤 `build`로 `dist/`에 [정적 사이트](./publish.md#web)를 만듭니다. `preview`가 표시한 주소에서 결과를 확인하고 `Ctrl+C`로 종료하세요.

## 작업별 명령어 {#commands}

아래 예시는 `manual/`의 상위 폴더에서 실행합니다.

| 작업 | 명령어 | 바뀌는 파일 |
| --- | --- | --- |
| [프로젝트 만들기](./create.md) | `tora create manual` | `manual/tora.yml`과 `manual/docs/` |
| 빈 문서로 시작 | `tora init manual` | `manual/docs/index.md` 한 개 |
| [브라우저에서 작성](./editor.md) | `tora edit manual` | 저장한 문서와 새로 만든 파일 |
| 외부 편집기로 작성 | `tora dev manual` | 저장할 때마다 `manual/dist/` 갱신 |
| 검사 | `tora check manual` | 메모리에서 검사하며 파일을 쓰지 않음 |
| 웹사이트 생성 | `tora build manual` | `manual/dist/` 교체 |
| 빌드 결과 열기 | `tora preview manual` | 변경 없음 |
| [API 문서 갱신](./reference.md) | `tora api manual --from spec.yml --out docs/api.md` | `manual/docs/api.md` |

`edit`는 미리보기에 임시 폴더를 사용합니다. `dev`와 `build`는 기본적으로 같은 `dist/`에 출력합니다.

## 경로와 출력 형식 {#paths}

명령어 뒤에 `tora.yml`과 `docs/`가 있는 폴더를 지정하세요. 생략하면 현재 폴더를 사용합니다. `--out`에 적은 상대 경로는 이 프로젝트 폴더를 기준으로 계산합니다.

```sh
tora build manual --out review
tora preview manual --out review
```

위 두 명령은 같은 `manual/review/`를 사용합니다. `preview`는 빌드하지 않으므로 원본을 수정했다면 먼저 `build`를 다시 실행하세요.

- 웹 서버에 올릴 때는 기본값 `--target web`을 사용합니다. 디렉터리마다 `index.html`을 제공하는 서버가 필요합니다.
- 더블클릭으로 열 도움말은 `--target help`로 만듭니다. 링크가 `index.html`까지 포함하므로 오프라인에서 이동할 수 있습니다.
- `.mdx` 파일을 사용한다면 [MDX 준비](./authoring.md#mdx)를 마친 뒤 `dev`, `edit`, `check`, `build`에 모두 `--mdx`를 붙이세요.

## 배포할 사이트의 URL 지정하기 {#url}

같은 원본을 여러 주소에 배포한다면 `--url`로 해당 실행에서만 `tora.yml`의 `url`을 재정의하세요.

```sh
tora check manual --url https://docs.example.org/recorder
tora build manual --url https://docs.example.org/recorder
```

끝에 `/`를 생략하면 자동으로 붙습니다. 위 명령은 `https://docs.example.org/recorder/`를 기준으로 [대표 주소와 사이트맵](./publish.md#web)을 생성합니다. `--url`은 웹용 `check`와 `build`에서만 사용할 수 있습니다.

## 두 프로젝트를 동시에 열기 {#port}

각각 다른 터미널에서 실행하세요. 첫 번째 터미널이 실행 중인 동안 두 번째 명령은 별도 포트를 사용합니다.

```sh title="터미널 1"
tora dev wiki --port 4173
```

```sh title="터미널 2"
tora edit wiki/plugins/map --port 4174
```

`EADDRINUSE`가 나오면 `--port 0`을 주고 터미널에 표시된 실제 주소를 여세요. 로컬 서버는 `127.0.0.1`에서 연결을 받습니다. 종료하려면 각 터미널에서 `Ctrl+C`를 누르세요.

## 빌드가 멈췄을 때 {#check}

오류가 난 파일과 행 번호를 먼저 확인하세요. 여러 프로젝트를 묶은 경우에는 하위 문서를 수정한 뒤 루트에서 `tora check`를 다시 실행합니다.

| 메시지 | 조치 |
| --- | --- |
| `docs/index.md required` | `docs`의 상위 폴더를 명령에 지정했는지 확인합니다. 기본 언어와 판에 첫 페이지가 필요합니다. |
| `duplicate id or output` | 같은 언어와 판에 중복된 `id` 또는 `slug`가 있는지 찾습니다. `guide.md`와 `guide/index.md`도 같은 주소를 만듭니다. |
| `Output overlaps source` | `--out`이 원본을 포함하거나 문서 트리 안에 있습니다. `--out site`처럼 별도 경로를 사용합니다. |
| `Refusing to replace unmarked directory` | 기존 폴더를 그대로 두고 새 출력 이름을 지정합니다. `.tora-output`을 직접 추가하면 다음 빌드에서 기존 파일이 지워질 수 있습니다. |
| `Run build before preview` | `build`와 `preview`에 같은 프로젝트 경로와 `--out`을 적용합니다. |

`check`는 외부 사이트의 응답이나 실제 앱이 보내는 이벤트까지 검사하지 않습니다. 배포 전에 외부 링크와 앱 도움말 키를 실제 환경에서 확인하세요.
