---
id: publish
group: 배포하기
order: 60
description: 다국어 문서와 이전 버전을 정적 웹사이트로 배포하고, 앱에서 오프라인 도움말의 특정 문단을 여는 방법을 알아봅니다.
aliases: [배포, 오프라인, 앱 도움말, 다국어, 번역, 버전, 업그레이드, 롤백]
symbols:
  - {kind: command, name: "tora build", anchor: web}
  - {kind: file, name: "help-map.json", anchor: help}
  - {kind: setting, name: locales, anchor: versions}
  - {kind: setting, name: editions, anchor: versions}
help:
  guide.publish: web
  guide.offline: help
---

# 웹과 오프라인 도움말

## 웹 배포 {#web}

[첫 위키](./index.md#create)를 만들었다면 `manual`의 상위 폴더에서 실행하세요. 다른 환경에서 빌드할 때도 `tora.yml`과 `docs/`를 그대로 사용합니다. 이미지와 첨부 파일, 번역, 이전 판, 하위 프로젝트가 있다면 원래 경로에 함께 두세요.

```sh
tora check manual
tora build manual
```

두 명령은 사용자 입력 없이 실행됩니다. 오류가 있으면 0이 아닌 종료 코드를 반환합니다. 모두 성공했을 때 **`manual/dist/`의 내용만** 정적 웹 서버에 올리세요. 출력 위치는 [`--out`](./cli.md#paths)으로 지정할 수 있습니다.

예를 들어 `https://docs.example.org/recorder/`에서 제공하려면 서버의 `recorder/index.html`이 첫 페이지여야 합니다. 공개 주소가 고정되어 있으면 설정에 추가하세요.

```yaml title="manual/tora.yml에 추가"
url: https://docs.example.org/recorder/
```

빌드마다 주소가 달라지면 `tora build manual --url https://docs.example.org/recorder/`를 사용하세요. 이 값은 이번 빌드에만 적용되며 `tora.yml`은 그대로 유지됩니다.

`url`은 대표 주소, 언어별 대체 링크와 `sitemap.xml`의 기준입니다. 끝의 `/`를 포함하세요. 페이지와 이미지 사이에는 상대 경로를 사용하므로 로컬 미리보기에서도 이동할 수 있습니다.

배포할 때는 새 출력 폴더를 통째로 교체하세요. 이전 파일에 덮어쓰기만 하면 삭제한 문서와 검색 색인이 서버에 남을 수 있습니다. 첫 페이지, 하위 페이지 직접 접속, 없는 주소의 404 응답을 차례로 확인하세요.

## Git으로 게시하기 {#git}

`tora.yml`, `docs/`, 번역과 예제 원본을 커밋하세요. 빈 폴더에서 `tora create`로 만든 위키는 `dist/`를 Git에서 제외합니다. 기존 저장소에서는 제외 규칙을 확인하세요.

- [GitHub Pages 예제](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/pages.yml)를 `.github/workflows/pages.yml`로 복사하고 Settings → Pages에서 GitHub Actions를 선택합니다. main에 푸시하면 문서를 검사하고 사이트 주소에 맞춰 빌드합니다.
- [Jenkins 예제](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/Jenkinsfile)를 사용하려면 Linux 에이전트의 PATH에 CLI를 추가하세요. 검사와 빌드 후 `dist/`가 보관됩니다. 운영 반영은 승인된 별도 작업에서 진행하세요.

웹과 오프라인 출력에는 `assets/tora-license.txt`를 유지하세요. [배포 조건](https://github.com/kibalab/Tora/blob/v0.15.0/NOTICE.md)을 참조하세요.

## 검색엔진과 AI 도구에 문서 알리기 {#seo}

검색 결과에서 독자가 문서를 구분할 수 있도록 제목에 작업 대상을 적고, 각 파일의 `description`에 그 작업으로 얻을 결과를 한두 문장으로 설명하세요. 설명을 생략하면 Tora는 조건별 예시와 코드 블록을 건너뛰고 첫 일반 문단에서 요약을 가져옵니다.

```md title="manual/docs/export.md"
---
description: 녹음 파일을 WAV 또는 MP3로 내보내고 저장 폴더를 선택합니다.
---
# 녹음 파일 내보내기
```

`url`을 설정해 웹용으로 빌드하면 각 페이지의 대표 주소와 같은 버전의 번역 링크가 HTML과 `sitemap.xml`에 함께 기록됩니다. `llms.txt`는 이를 읽는 AI 도구에 언어와 버전별 문서 링크와 요약을 제공합니다. 오프라인 도움말에는 이 파일들이 포함되지 않습니다.

- 도메인 루트에 배포하면 Tora가 `robots.txt`에 사이트맵 위치를 적습니다. 서버에 기존 규칙이 있다면 두 파일의 내용을 확인하고 필요한 규칙을 유지하세요.
- 위 예시처럼 하위 경로에 배포하면 호스트의 기존 `/robots.txt`에 `Sitemap: https://docs.example.org/recorder/sitemap.xml`을 추가하세요.
- 배포 후 로그아웃한 상태로 사이트맵과 문서를 열어 보세요. [Google Search Console](https://search.google.com/search-console/)에서 사이트 소유권을 확인한 뒤 사이트맵을 제출하고 URL 검사로 색인 상태를 확인할 수 있습니다.

## 앱에서 특정 절 열기 {#help}

녹화 앱의 **저장 폴더** 옆 도움말 버튼을 누르면 바로 해당 설명이 열리도록 해 보겠습니다. 문서에 `help`를 추가하고 값으로 고정 섹션 ID를 지정합니다.

```md title="manual/docs/settings.md"
---
id: settings
help:
  settings.save.location: location
---

# 녹화 설정

## 저장 폴더 {#location}

저장 경로를 변경해도 이전 녹화 파일은 원래 폴더에 남습니다.
```

```sh
tora build manual --target help --out help
```

앱에 `manual/help/` 전체를 포함합니다. 기본 언어와 판만 있고 위 키를 한 개 등록했다면 `help/help-map.json`의 내용은 다음과 같습니다.

```json
{
  "fallback": "index.html",
  "topics": {
    "settings.save.location": "settings/index.html#location"
  }
}
```

1. 앱에서 `help-map.json`을 읽고 `topics`에서 `settings.save.location`을 찾습니다.
2. 키가 있으면 해당 경로를, 없으면 `fallback`을 엽니다. 두 경로 모두 이 JSON이 있는 폴더 기준입니다.
3. 배포 전에 네트워크를 끈 상태로 `help/index.html`을 열고 검색과 페이지 이동을 확인하세요. 앱이 파일을 여는 방식에 따라 `#location`을 별도의 URL 조각으로 전달해야 합니다.

도움말 키는 같은 판과 언어 안에서 고유해야 합니다. 페이지를 이동해도 키를 유지하면 앱의 호출 코드를 바꿀 필요가 없습니다. [여러 프로젝트](./projects.md#build)를 함께 빌드한 경우 각 프로젝트 폴더에 별도 지도가 생깁니다.

## 번역과 이전 판 {#versions}

이 안내서의 문서판 ID는 `0.15.0`입니다. 현재 판의 주소 접두사를 비워 두어 한국어는 `/docs/`, 영어는 `/docs/en/`, 일본어는 `/docs/ja/`에서 열립니다. 문서 제목 위에 판이 표시되며 같은 페이지에 여러 판이 있을 때만 판 선택 메뉴가 나타납니다.

기존 문서에 처음 버전을 붙일 때는 해당 판에 `storageId: current`를 지정하면 이전 북마크와 실습 기록을 유지할 수 있습니다. 이 안내서도 그렇게 설정했습니다. 다음 판을 만들 때는 이 값을 복사하지 마세요. 각 판의 저장 ID는 고유해야 합니다.

아래 예제 프로젝트는 한국어를 기본 언어로 사용하고 2.x와 1.x를 함께 제공합니다. `tora.yml`에 기존 `locale`이 있다면 수정하세요.

```yaml title="manual/tora.yml"
locale: ko
locales:
  ko: { label: 한국어, prefix: "" }
  en: { label: English, prefix: en }
  ja: { label: 日本語, prefix: ja }
edition: v2
editions:
  v2: { label: "2.x", prefix: v2 }
  v1: { label: "1.x", prefix: v1 }
```

| 첫 페이지 원본 | 사이트 안의 경로 | `settings.save.location`의 조회 키 |
| --- | --- | --- |
| `docs/index.md` | `/v2/` | `settings.save.location` |
| `translations/en/index.md` | `/v2/en/` | `v2/en/settings.save.location` |
| `translations/ja/index.md` | `/v2/ja/` | `v2/ja/settings.save.location` |
| `editions/v1/docs/index.md` | `/v1/` | `v1/ko/settings.save.location` |
| `editions/v1/translations/en/index.md` | `/v1/en/` | `v1/en/settings.save.location` |

표의 키는 각 폴더의 설정 문서에 같은 `help` 항목을 넣었을 때 생성됩니다. 기본 판에 `prefix: v2`를 지정했으므로 루트의 `index.html`은 `v2/index.html`로 이동합니다.

- 번역한 문서의 파일명이 달라도 원본과 같은 `id`를 지정하면 전환 메뉴에서 연결됩니다.
- 대응하는 번역이나 판이 없는 페이지에서는 해당 선택지가 표시되지 않습니다. 번역이 일부만 있다면 탐색 목록에 기본 언어 문서도 언어 이름과 함께 표시됩니다.
- 주소를 공유할 절은 번역본에서도 `{#location}`처럼 같은 앵커를 지정하세요.
- 새 판으로 전환할 때는 기존 `docs/`와 `translations/`를 먼저 `editions/<기존 판 ID>/` 아래에 복사하세요. 이전 판의 경로 접두사를 정하고 `edition`을 새 판 ID로 바꾼 뒤 최상위 폴더의 문서를 수정합니다.

## 기존 프로젝트 업데이트 {#upgrade}

1. 기존 `tora.yml`, 문서 원본, CLI 실행 파일과 배포 결과를 보관합니다. 이전 버전의 별도 예제 빌드 명령을 사용했다면 [프로젝트 등록](./projects.md#config) 후 `tora build`로 교체하세요.
2. [새 CLI](./cli.md#install)를 준비하고 문서 프로젝트 루트에서 버전을 확인하세요. 출력 폴더는 비어 있어야 합니다.

```sh
tora --version
tora check
tora build --out site-next
tora build --target help --out help-next
tora preview --out site-next
```

3. 이전 결과와 새 폴더의 `pages.json`에서 문서 ID와 경로를, `help-map.json`에서 앱이 사용하는 키를 비교합니다. 앱에서 [튜토리얼 이벤트](./tutorial.md#host)도 확인하세요.
4. 확인을 마치면 배포 경로를 새 폴더로 바꿉니다. 문제가 생기면 보관한 배포 폴더로 전환하고 문서 원본과 CLI도 같은 시점의 버전으로 복원하세요.

브라우저에 저장한 문서와 실습 진행률은 같은 사이트 주소와 프로젝트 ID를 기준으로 다시 찾습니다. 도메인이나 저장 키가 바뀌면 이전 값이 자동으로 옮겨지지 않습니다.
