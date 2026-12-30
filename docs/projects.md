---
id: projects
group: 문서 구성
order: 22
description: 웹 편집기에서 프로젝트를 추가하고 순서를 바꾸거나 목록에서 삭제하세요. 하나의 문서 사이트에서 프로젝트별로 목차와 검색 범위를 나눌 수 있습니다.
aliases: [프로젝트 관리, 프로젝트 추가, 프로젝트 삭제, 순서 변경, 기존 폴더 연결, 프로젝트 목록, 프로젝트 전환, 여러 위키, 모노레포, 멀티 프로젝트]
symbols:
  - {kind: option, name: projects, anchor: config}
  - {kind: option, name: projects.slug, anchor: paths}
  - {kind: option, name: projectPosition, anchor: config}
---

# 여러 프로젝트 구성

서버 위키에서 **프로젝트 → 지도 플러그인**을 선택하면 플러그인 설명서가 열립니다. 모바일에서는 **더보기 → 프로젝트**에서 이동합니다. 프로젝트가 하나면 메뉴가 보이지 않습니다.

같은 제품의 사용자 문서와 개발자 문서가 검색 결과를 공유해야 한다면 [목차 영역](./pages.md#areas)을 사용하세요. 같은 페이지의 번역이나 과거 버전은 [언어와 판](./publish.md#versions)으로 묶습니다.

## 웹 편집기에서 관리하기 {#editor}

`tora edit`을 위키 최상위 폴더에서 실행하고 [웹 편집기](./editor.md#open)의 **문서 목록 → 프로젝트 관리**를 여세요. 프로젝트 하나로 시작해도 관리 버튼이 보입니다. 변경할 때마다 위키의 `tora.yml`이 자동 저장됩니다.

1. **프로젝트 추가**를 누르고 이름을 `지도 플러그인`으로 입력합니다. 이름에 맞춰 주소와 폴더 경로가 채워집니다. 주소를 `map`으로 바꾸면 기본 폴더는 `projects/map`이 됩니다.
2. 템플릿에서 **게임 플러그인**을 선택하고 **추가**를 누릅니다. 예제 없이 시작하려면 기본값인 **빈 문서**를 사용하세요. 프로젝트 목록에서 **지도 플러그인**을 열어 새 문서를 편집하세요.
3. **프로젝트 관리**에서 왼쪽 손잡이를 끌거나 위아래 화살표 버튼을 눌러 표시 순서를 바꿉니다. 루트도 이동할 수 있습니다. 순서를 바꿔도 주소는 유지됩니다.

| 하려는 일 | 방법 |
| --- | --- |
| 기존 프로젝트 연결 | **기존 폴더 연결**에서 문서 폴더를 고릅니다. 목록에 없으면 `plugins/map`처럼 최상위 폴더 기준 경로를 입력하세요. `docs`를 포함하는 폴더를 지정합니다. |
| 메뉴 이름 변경 | 연필 버튼을 눌러 이름을 바꿉니다. 비워 두면 해당 프로젝트의 제목을 따릅니다. |
| 주소 변경 | 연필 버튼을 눌러 주소를 수정합니다. 기존 링크는 이전 주소를 사용하므로 배포 전에 확인하세요. |
| 목록에서 삭제 | 휴지통 버튼을 누르고 대상 폴더를 확인한 뒤 **목록에서 삭제**를 누릅니다. 원본 파일은 남아 있어 다시 연결할 수 있습니다. 루트는 삭제할 수 없습니다. |

다른 창에서 설정을 먼저 저장했다면 **다시 불러오기**를 누르고 변경을 다시 적용하세요. 목록의 내용은 저장 즉시 로컬 미리보기에 반영됩니다. 공개 사이트를 갱신하려면 [다시 빌드하고 배포](#build)하세요.

## 명령줄로 폴더 만들기 {#folders}

기존 위키가 있다면 그 폴더를 `wiki/`로 보고 하위 프로젝트만 추가하세요. 새로 시작할 때는 `wiki/`를 만들 상위 폴더에서 다음 명령을 실행합니다.

```sh
tora create wiki --title "서버 위키"
tora create wiki/plugins/map --template game --title "지도 플러그인"
```

```text
wiki/
  tora.yml
  docs/
    index.md
  plugins/
    map/
      tora.yml
      docs/
        index.md
```

각 `docs/index.md`의 첫 제목과 본문을 제품에 맞게 바꾸세요. 기존 프로젝트를 옮길 때는 이미지, 설정과 번역을 포함한 프로젝트 폴더 전체를 가져옵니다.

## 루트 설정에 등록하기 {#config}

설정 파일로 관리할 때는 `wiki/tora.yml`의 `projects`에 하위 프로젝트만 표시 순서대로 적습니다. 루트 위키는 기본적으로 맨 앞에 옵니다. `projectPosition`은 루트 앞에 표시할 프로젝트 수입니다. 예를 들어 `projectPosition: 1`을 최상위에 지정하면 루트가 두 번째에 표시됩니다. 이 설정을 쓸 때는 빌드 환경에서도 Tora 0.8.0 이상을 사용하세요.

```yaml title="wiki/tora.yml"
schema: 1
id: server-wiki
title: 서버 위키
locale: ko
url: https://docs.example.org/wiki/
projects:
  - path: plugins/map
    slug: map
```

플러그인 쪽 `tora.yml`에는 고유한 `id: map-plugin`을 추가하세요. 기존 `title`, `locale`, `axes`는 그대로 둡니다. 제목을 변경해도 같은 `id`를 유지하면 독자가 저장한 문서와 선택값을 계속 사용할 수 있습니다.

## 폴더 이름과 공개 주소 {#paths}

| 설정 | 사용처 | 생략하면 |
| --- | --- | --- |
| `path` | 루트 기준 원본 경로. 위 예에서는 `wiki/plugins/map/` | 필수 |
| `slug` | 공개 주소에 붙는 한 단계의 경로 | `path`의 마지막 폴더 이름 |
| `label` | 프로젝트 메뉴에 표시할 이름 | 해당 프로젝트의 `title` 또는 첫 페이지 제목 |

배포 결과는 다음과 같습니다. 위키를 다른 경로에 올릴 때는 루트 `url`만 바꾸면 됩니다.

| 원본 | 웹 주소 | 오프라인 파일 |
| --- | --- | --- |
| `wiki/docs/index.md` | `/wiki/` | `index.html` |
| `wiki/plugins/map/docs/index.md` | `/wiki/map/` | `map/index.html` |
| `wiki/plugins/map/docs/commands.md` | `/wiki/map/commands/` | `map/commands/index.html` |

두 번째 플러그인을 추가할 때는 같은 목록에 한 줄 더 적습니다. 아래에서는 폴더를 이전해도 기존 주소 `/wiki/map/`을 유지하고, 긴 제품명은 메뉴에서만 줄여 표시합니다.

```yaml
projects:
  - {path: plugins/world-map, slug: map, label: 지도}
  - {path: plugins/chat, slug: chat, label: 채팅}
```

## 확인하고 배포하기 {#build}

```sh
tora check wiki
tora dev wiki
```

터미널에 표시된 주소에서 두 프로젝트를 오가며 확인하세요. 다른 프로젝트에 지금 읽는 언어의 첫 페이지가 있으면 그 번역을 엽니다. 없으면 해당 프로젝트의 기본 언어로 이동합니다. 검색, 저장한 문서와 실습 진행률은 프로젝트별로 구분됩니다.

`dev`를 종료한 뒤 웹과 오프라인 결과를 서로 다른 폴더에 만드세요.

```sh
tora build wiki
tora build wiki --target help --out help
```

- 웹에는 `wiki/dist/` 전체를 올리세요. 루트 `url`을 지정하면 `sitemap.xml`에 모든 프로젝트의 페이지가 들어갑니다.
- 앱에는 `wiki/help/` 전체를 넣으세요. 지도 플러그인의 도움말 키는 `map/help-map.json`에서 조회하고, 반환된 파일 경로는 `map/` 아래에서 찾습니다.
- 전체 목록을 관리하려면 `tora edit wiki`를 실행하세요. 플러그인만 독립적으로 열려면 `tora edit wiki/plugins/map`을 실행하세요.

## 등록이 안 될 때 {#errors}

| 메시지 | 확인할 내용 |
| --- | --- |
| `Expected a local project directory` | `path`의 대소문자와 실제 폴더를 확인하세요. `..`, 절대 경로, 심볼릭 링크는 사용할 수 없습니다. |
| `duplicate project id` | 두 설정의 `id`를 구분하세요. `id`가 없으면 제목으로 계산합니다. |
| `duplicate project label` | 목록에 같은 이름이 있으면 한쪽에 `label`을 추가하세요. |
| `Project slug conflicts` | 루트 문서, 번역 폴더 또는 리디렉션이 이미 사용하는 주소입니다. 다른 `slug`를 지정하세요. |

설정 파일의 프로젝트 항목이 YAML 앵커나 별칭을 공유하면 편집기가 저장을 중단합니다. 해당 항목을 독립적인 값으로 풀어서 사용하세요.

등록을 해제하고 배포할 때는 정적 서버의 출력 폴더 전체를 교체해야 이전 페이지가 남지 않습니다.
