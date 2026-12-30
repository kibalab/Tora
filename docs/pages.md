---
id: pages
group: [문서 구성, 페이지와 탐색]
order: 20
description: Markdown 페이지를 추가하고 목차 순서와 위키·개발자 문서 영역을 정합니다. 파일을 옮긴 뒤에도 기존 링크가 열리도록 주소를 설정하세요.
aliases: [메뉴, 페이지 순서, 머리말, 섹션 ID, 파일 이동, 로고]
symbols:
  - { kind: setting, name: sidebar, anchor: add }
  - { kind: setting, name: toc, anchor: add }
  - { kind: setting, name: slug, anchor: paths }
  - { kind: setting, name: redirects, anchor: paths }
  - { kind: setting, name: nav.yml, anchor: nav }
  - { kind: setting, name: docsLabel, anchor: label }
  - { kind: setting, name: logo, anchor: logo }
  - { kind: setting, name: areas, anchor: areas }
  - { kind: directive, name: ":::directory", anchor: directory }
---

# 페이지와 목차

## 문서 추가하기 {#add}

첫 화면은 `docs/index.md`입니다. 같은 폴더에 `install.md`를 추가하면 기본 설정에서 `/install/`로 열립니다. 아래 예시의 두 `---` 사이가 YAML 머리말입니다.

```md title="docs/install.md"
---
id: install
group: 사용법
order: 10
description: 캡처 파일의 기본 저장 폴더를 지정합니다.
---

# 설치와 설정

## 기본 폴더 {#location}

**설정 → 저장**에서 폴더를 고르세요.
```

- 페이지 제목은 `#`으로 한 번만 씁니다. 머리말에 `title`이 있으면 그 값을 우선하고 본문의 `#`은 생략해도 됩니다.
- `##`와 `###`는 페이지 목차에 표시합니다. 더 작은 제목에도 링크를 걸 수 있습니다.
- 이 페이지의 문서 목록을 숨기려면 머리말에 `sidebar: false`를 추가하세요. 페이지 안의 목차만 숨기려면 `toc: false`를 쓰세요.
- `{#location}`은 섹션의 고정 ID입니다. 제목이 바뀌어도 `#location` 링크를 유지하려면 그대로 두세요. 한 페이지 안에서 같은 ID를 반복하거나 `kd-`로 시작하는 ID를 직접 지정할 수 없습니다.

## 페이지 연결하기 {#links}

`docs/index.md`에서 새 페이지의 **기본 폴더** 섹션으로 연결합니다.

```md title="docs/index.md"
[저장 폴더 바꾸기](./install.md#location)
```

링크는 현재 Markdown 파일을 기준으로 씁니다. 예를 들어 `docs/usage/export.md`에서는 `../install.md#location`입니다. 웹용과 [오프라인 도움말](./publish.md#help)용 주소는 빌드할 때 각각 변환합니다.

그림과 첨부 파일은 현재 언어와 판의 문서 폴더에 넣으세요. 아래 예시는 `docs/images/location.png`와 `docs/files/keys.pdf`가 있을 때 사용할 수 있습니다. 링크 제목에 `"download"`를 지정하면 브라우저에 원래 파일 이름으로 다운로드를 요청합니다.

```md title="docs/install.md"
![저장 위치를 지정하는 메뉴](./images/location.png)
[단축키 표 받기](./files/keys.pdf "download")
```

`check`는 내부 문서, 섹션, 첨부 파일을 검사합니다. 외부 웹페이지의 접속 여부는 검사하지 않습니다. 이미지는 로컬 파일만 허용합니다.

## 주소와 문서 ID 유지하기 {#paths}

`id`는 번역·문서판·목차에서 같은 페이지를 찾을 때, `slug`는 출력 경로를 정할 때 씁니다. 둘 다 생략하면 `docs/` 아래 상대 경로에서 확장자를 뺀 값이 기본값입니다.

| Markdown 파일 | 기본 ID | 기본 웹 주소 |
| --- | --- | --- |
| `docs/index.md` | `index` | `/` |
| `docs/usage/index.md` | `usage/index` | `/usage/` |
| `docs/usage/export.md` | `usage/export` | `/usage/export/` |

`install.md`를 `docs/usage/setup.md`로 옮겨도 `/install/`을 유지하려면 머리말에서 두 값을 고정하세요. 해당 페이지를 가리키는 Markdown 링크도 새 파일 위치에 맞게 바꿔야 합니다.

```yaml title="docs/usage/setup.md 머리말"
id: install
slug: install
```

기존 주소를 새 주소로 연결하려면 `id: install`만 남기고 `slug`를 생략하세요. 아래 설정은 기본 언어·기본 판의 `install` 문서를 찾아 `/install/`에서 `/usage/setup/`으로 이동시키는 HTML 파일을 만듭니다. 왼쪽에는 이전 경로, 오른쪽에는 문서 ID를 적습니다.

```yaml title="tora.yml"
redirects:
  install: install
```

이미 페이지가 있는 주소에 리디렉션을 만들면 `invalid redirect`가 발생합니다. 또 `docs/usage.md`와 `docs/usage/index.md`는 같은 주소를 쓰므로 둘 중 하나의 `slug`를 바꾸세요.

## 이동 순서 정하기 {#nav}

`order`가 작을수록 먼저 나옵니다. 기본값은 `docs/index.md`가 0, 나머지가 100입니다. 같은 순서면 출력 경로로 정렬합니다. 같은 `group`의 문서는 첫 문서 위치에 모입니다. 하위 그룹을 만들려면 [다단계 사이드바](./nav-tree.md#groups)를 참고하세요.

페이지가 많아지면 문서 폴더의 `nav.yml`에 그룹과 순서를 모아 둘 수 있습니다. 아래 예시는 홈의 ID가 `index`이고 설치 페이지의 ID가 `install`인 경우입니다.

```yaml title="docs/nav.yml"
- title: 처음 사용하기
  pages: [index, install]
```

`pages`에는 문서 ID를 적습니다. 등록한 문서는 목록에 나오는 순서대로 0부터 번호가 매겨지고, 빠진 문서는 기존 `group`과 `order`를 유지합니다. 목록에서 빠져도 공개되므로 순서를 전부 관리하려면 모든 ID를 넣으세요. 번역판에는 해당 폴더의 `nav.yml`을 따로 둡니다.

## 문서 종류 표시하기 {#label}

`docsLabel`은 제품 이름 옆에 표시하는 짧은 설명입니다. 여러 언어를 등록했다면 `docsLabel: { ko: 사용 설명서, en: User manual }`처럼 언어별로 지정할 수 있습니다. 표시할 이름이 없는 언어에서는 생략합니다.

```yaml title="tora.yml"
title: 캡처 도구
docsLabel: 사용 설명서
```

## 로고 넣기 {#logo}

프로젝트 폴더에 `images/capture.svg`를 넣고 `tora.yml`을 기준으로 경로를 적으세요. 제품 이름 옆과 브라우저 탭에 같은 아이콘을 사용합니다. SVG, PNG, JPG, WebP를 지원하며 오프라인 도움말에도 포함됩니다.

```yaml title="tora.yml"
title: 캡처 도구
logo: images/capture.svg
```

이 안내서의 **TORA** 로고는 내장 값 `logo: tora`를 사용합니다. 별도 파일 없이 테마에 맞게 색이 바뀌고 로고 옆에는 제목을 반복하지 않습니다. `title`은 탭과 홈 링크의 접근 가능한 이름에 쓰입니다.

## 위키와 개발자 문서 나누기 {#areas}

한 제품의 위키와 개발자 문서가 **검색과 저장 목록을 공유**한다면 `areas`로 목차를 나누세요. 문서마다 로고, 언어, 검색 범위를 따로 정하려면 [여러 프로젝트 구성](./projects.md)을 참고하세요.

기존 `docs/index.md`와 별도로 `docs/developer/index.md`를 만들고 `# 개발자 문서`를 적으세요. 두 파일의 기본 ID를 사용한다면 아래 설정으로 **위키**와 **개발자 문서** 탭이 생깁니다.

```yaml title="tora.yml"
areas:
  - home: index
    label: 위키
    labels: { en: Wiki }
  - home: developer/index
    label: 개발자 문서
    labels: { en: Developer guide }
    folders: [developer, api]
```

- 첫 영역은 `folders`를 생략합니다. 다른 영역에 배정하지 않은 문서가 모두 여기에 모입니다.
- 두 번째 영역부터는 문서 폴더 바로 아래의 폴더 이름을 적으세요. 위 설정에서는 `docs/developer/`와 `docs/api/` 아래의 문서가 한 목차를 씁니다. 같은 폴더를 두 영역에 넣을 수 없습니다.
- `home`은 탭을 누르면 열릴 페이지의 **문서 ID**입니다. `Missing area home`이 나오면 해당 언어·판에서 그 ID의 파일이 그 영역에 있는지 확인하세요. 영역이 하나만 있는 언어·판에서는 탭을 숨깁니다.

## 링크 목록 만들기 {#directory}

`:::directory` 다음에 글머리표 목록을 씁니다. 각 줄은 링크 하나로 시작하고 짧은 설명으로 끝납니다. 설명 안에는 이미지나 두 번째 링크를 넣지 마세요. 목록이 끝나면 일반 문단으로 돌아가므로 닫는 기호는 필요 없습니다.

```md title="docs/index.md"
:::directory

- [설치와 설정](./install.md) 설치 후 저장 위치를 확인합니다.
- [저장 위치](./install.md#location) 기본 폴더를 바꿉니다.
```

## 문서와 섹션 저장하기 {#save}

**더보기 → 문서 저장**으로 현재 페이지를 저장하세요. 소제목 옆의 책갈피를 누르면 그 섹션만 저장합니다. **더보기 → 저장한 문서**에서 항목을 열면 저장할 때의 [운영체제 같은 선택값](./choices.md)도 돌아옵니다. 저장한 목록은 이 브라우저에서 프로젝트, 언어, 문서판별로 구분됩니다.
