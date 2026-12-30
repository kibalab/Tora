---
id: create
group: 시작하기
order: 14
description: tora create로 앱, 게임 플러그인, SDK에 맞는 문서 템플릿을 선택하거나 기존 README와 연결된 Markdown 파일을 새 프로젝트로 가져옵니다.
aliases: [새 프로젝트, 시작 마법사, 템플릿, 가져오기, 마이그레이션, README]
symbols:
  - { kind: command, name: "tora create", anchor: wizard }
  - { kind: command, name: "tora init", anchor: init }
  - { kind: option, name: "--template", anchor: templates }
  - { kind: option, name: "--from", anchor: import }
  - { kind: option, name: "--wizard", anchor: automation }
  - { kind: option, name: "--yes", anchor: automation }
---

# 새 프로젝트 만들기

## 마법사로 시작하기 {#wizard}

[Tora CLI](./cli.md#install)를 준비한 뒤 터미널에서 문서를 둘 상위 폴더를 엽니다. 실행 파일의 위치에 따라 아래 명령 중 하나를 선택하세요.

| 실행 위치 | 마법사 시작 명령 |
| --- | --- |
| `tora.exe`가 있는 폴더에서 PowerShell 사용 | `.\tora.exe create` |
| `tora`가 있는 폴더에서 macOS 또는 Linux 터미널 사용 | `./tora create` |
| `tora` 명령을 바로 쓸 수 있는 터미널 | `tora create` |

1. 템플릿 번호나 이름을 입력하세요. 기존 문서가 있으면 **가져오기**를 고르고 원본 경로를 입력하세요.
2. 새 프로젝트 폴더, 사이트 이름, 기본 언어를 입력하세요. 대괄호 안의 값을 쓰려면 Enter를 누르세요.
3. 경로를 확인하고 Enter를 누르세요. `n`을 입력하면 파일을 만들지 않습니다.

예를 들어 **데스크톱 앱**을 선택하고 나머지는 기본값으로 두면 프로젝트 구조는 다음과 같습니다. `.gitignore`는 빌드한 `/dist/`를 Git에서 제외합니다.

```text
manual/
├── .gitignore
├── tora.yml
└── docs/
    └── index.md
```

`manual/tora.yml`의 `title`은 사이트 이름이고 `manual/docs/index.md`의 첫 `#` 제목은 페이지 이름입니다. 두 값을 각각 바꾸고 처음 명령을 실행한 폴더에서 확인하세요.

```sh
tora check manual
tora dev manual
```

검사가 성공하면 `Tora · 1 pages checked`가 출력됩니다. `dev`가 표시한 주소를 열고 Windows에서 x64와 ARM64를 번갈아 고르세요. macOS에서는 Universal만 허용되어 프로세서 메뉴가 사라집니다. 이 조건은 `tora.yml`의 [선택 설정](./choices.md)에서 변경할 수 있습니다. 종료할 때는 `Ctrl+C`를 누르세요.

## 프로젝트별 템플릿 {#templates}

| 이름 | 생성되는 문서 | 선택 항목과 설정 키 |
| --- | --- | --- |
| `plain` | 회의실 안내문 한 장 | 없음 |
| `web` | 작업 공간 초대와 `roles.md` 권한 표 | 구성원 또는 관리자 · `audience` |
| `desktop` | 설치 파일 선택과 첫 실행 | 운영체제 · `os`, 프로세서 · `cpu` |
| `game` | 거점 귀환 명령어와 권한 | 플레이어 또는 서버 운영자 · `audience` |
| `sdk` | 미완료 작업을 출력하는 코드 | JavaScript 또는 Python · `example` |
| `interactive` | 샘플 수와 해상도를 조절하는 실습 | 입력 범위와 계산식 · `frame-inspector` |

`tora create lab --template interactive --locale ko`를 실행하면 `lab/docs/index.md`의 실습과 `lab/components/frame-inspector.yml`의 입력 설정을 함께 만듭니다. `tora edit lab`으로 열거나 [브라우저에서 같은 예제](./studio.md#interactive)를 바로 사용하세요.

예를 들어 다음 명령은 `camp` 폴더에 한국어 게임 플러그인 문서를 만듭니다.

```sh
tora create camp --template game --title "별빛 캠프" --locale ko
tora check camp
```

`camp/docs/index.md`에서 `/home` 명령이나 `camp.home` 권한을 바꾸면 본문 위 `symbols`의 `name`도 함께 바꾸세요. [검색](./search.md)에서 새 권한을 선택했을 때 **서버 운영자**용 권한 설정이 열리는지 확인합니다.

`--locale ko`와 `--locale ko-KR`은 한국어 본문을 만듭니다. `interactive`는 `--locale ja`로 일본어 실습도 제공합니다. 템플릿에 해당 언어가 없으면 영어 본문을 사용합니다. 언어가 하나면 언어 메뉴는 숨겨집니다.

## 기존 Markdown 가져오기 {#import}

`handbook`의 문서를 새 `guide` 폴더로 가져와서 확인하려면 다음처럼 실행하세요.

```sh
tora create guide --from ./handbook --title "팀 안내서"
tora dev guide
```

폴더를 지정하면 하위 폴더의 `.md`도 가져옵니다. 첫 페이지는 최상위 `index.md`, `README.md` 순으로 찾습니다. 둘 다 없을 때는 전체 문서가 한 장이고 그 파일이 최상위에 있을 때만 첫 페이지로 씁니다. 나머지 경우에는 문서 목록을 `docs/index.md`로 만듭니다.

특정 파일과 연결된 문서만 가져오려면 파일을 지정하세요.

```sh
tora create reference --from ./handbook/start.md
```

`start.md`가 `[설치](./setup/install.md)`를, 설치 문서가 `[처음으로](../start.md)`를 포함한다고 가정합니다. 결과는 다음과 같습니다.

| 원본 | 복사된 파일 | 반영되는 내용 |
| --- | --- | --- |
| `handbook/start.md` | `reference/docs/index.md` | 설치 문서로 가는 링크를 유지 |
| `handbook/setup/install.md` | `reference/docs/setup/install.md` | 돌아오는 링크를 `../index.md`로 변경 |
| `handbook/draft.md` | 복사되지 않음 | 위 두 문서에서 연결하지 않은 파일 |

원본은 그대로 남습니다. 터미널의 **가져온 문서**와 **연결된 자료** 개수를 확인한 뒤 `tora check reference`로 링크를 검사하세요.

- 폴더를 지정하면 그 폴더, 파일을 지정하면 파일이 있는 폴더가 가져오기 범위입니다. 파일이 범위 밖에 있다면 공통 상위 폴더를 지정하세요. 숨김 경로와 `node_modules`는 탐색에서 제외합니다. 심볼릭 링크를 만나면 가져오기를 중단합니다.
- 이미지와 문서 링크는 파일 이름과 확장자까지 적으세요. 외부 웹 링크는 유지합니다. 외부 이미지는 미리 문서 폴더에 저장하고 상대 경로로 연결하세요.
- Tora의 조건부 본문을 옮길 때는 `--template desktop`처럼 같은 선택 항목을 쓰는 템플릿을 함께 지정할 수 있습니다. 사이트 설정과 다른 언어·문서판은 별도로 옮기세요.

## 기존 프로젝트와 자동화 {#automation}

현재 폴더에 `docs/`와 `tora.yml`이 없다면 다른 파일을 유지한 채 두 경로를 추가할 수 있습니다.

```sh
tora create . --template sdk --title "My SDK" --locale en
```

| 실행 방식 | 결과 |
| --- | --- |
| `tora create manual --template desktop --wizard` | 템플릿과 경로를 고정하고 이름과 언어를 물어봅니다. |
| `tora create manual --yes` | 폴더 이름을 제목으로 쓰고 `plain`, `ko`를 적용합니다. |
| `tora create manual --from ./handbook` | 가져온 문서에 새 설정 파일을 붙입니다. |

`--template`, `--from`, `--title`, `--locale` 중 하나를 지정하면 기본적으로 질문을 건너뜁니다. `--yes` 또는 `-y`는 `--wizard`보다 우선합니다. **질문을 건너뛸 때 폴더를 생략하면 현재 폴더에 생성합니다.** 자동화 스크립트에서는 대상 폴더를 명시하세요.

파일을 만들기 전에 임시 폴더에서 빌드와 링크 검사를 합니다. 대상에 `docs/` 또는 `tora.yml`이 이미 있으면 중단합니다. 기존 문서와 합치려면 먼저 다른 폴더로 가져온 뒤 필요한 파일만 옮기세요.

## 빈 페이지 한 장만 만들기 {#init}

```sh
tora init notes
```

`notes/docs/index.md`에 제목과 안내 문장만 적힌 페이지 한 장을 만듭니다. 같은 경로에 파일이 있으면 중단합니다. 설정 파일까지 만들려면 처음부터 `tora init notes --wizard`를 사용하세요. 이미 `init`을 마쳤다면 `notes/tora.yml`을 직접 추가할 수 있습니다.

```yaml title="notes/tora.yml"
schema: 1
title: 운영 기록
locale: ko
```

두 번째 페이지를 추가하고 순서를 정하는 방법은 [페이지와 목차](./pages.md)에 있습니다.
