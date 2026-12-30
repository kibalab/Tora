---
id: overview
order: 1
group: 시작하기
description: Tora(Toramaki)는 Markdown으로 검색 가능한 정적 사이트와 오프라인 도움말을 만드는 위키 엔진입니다.
aliases: [처음, 빠른 시작, 소개, Toramaki, 위키, Wiki]
help:
  guide.start: create
---

# Tora 시작하기

게임 플러그인의 명령어 목록, 앱 설치 가이드, 라이브러리의 API 문서를 만들 수 있습니다. 위키 하나가 프로젝트 폴더 하나에 담깁니다. `tora.yml`에 설정을 적고 `docs/`에 Markdown 파일과 이미지를 넣으면 같은 원본을 웹과 앱에서 쓸 수 있습니다.

[CLI 설치](./cli.md#install) · [기존 README 가져오기](./create.md#import) · [웹 편집기 열기](https://tora.kiba.red/studio/)

## 첫 위키 만들기 {#create}

녹화 앱의 도움말을 만들어 보겠습니다. CLI를 설치한 뒤 터미널에서 `manual` 폴더를 만들고 로컬 편집기를 실행하세요.

```sh
tora create manual --title "녹화 앱 도움말"
tora edit manual
```

터미널에 표시된 주소를 열고 `docs/index.md`를 아래 내용으로 바꾸세요.

```md title="manual/docs/index.md"
# 녹화 파일 찾기

## 저장 위치 {#location}

**설정 → 녹화 → 저장 폴더 열기**를 선택하세요.
수정일을 최신순으로 정렬하면 마지막 녹화 파일이 맨 위에 표시됩니다.
```

편집기는 변경 사항을 원본 파일에 자동 저장합니다. 평소 쓰는 편집기로 작업할 때는 [`tora dev manual`](./editor.md#live)로 시작하세요. 파일을 저장할 때마다 미리보기가 갱신됩니다.

## 검사하고 빌드하기 {#build}

저장이 끝나면 터미널에서 `Ctrl+C`로 편집기를 종료하세요. `manual` 폴더를 만든 위치에서 다음 명령을 실행합니다.

```sh
tora check manual
tora build manual
tora preview manual
```

1. `check`는 설정과 문서 간 링크를 검사합니다.
2. `build`는 HTML, 스타일시트, 검색 색인을 `manual/dist/`에 만듭니다.
3. `preview`가 표시한 주소 끝에 `#location`을 붙여 여세요. **저장 위치**로 바로 이동합니다.

`Ctrl+C`로 미리보기를 종료하세요. 문서를 고칠 때는 `manual/docs/`의 원본을 수정하고 다시 빌드합니다. [웹에 게시](./publish.md#web)할 때는 `manual/dist/`의 내용만 올리면 됩니다.

## 위키 예제 {#examples}

:::directory

- [게임 플러그인 명령어 목록](./extensions.md#catalog) `/home` 명령과 `camp.home` 권한을 YAML에 정의하고 여러 페이지에서 같은 표를 사용합니다.
- [데스크톱 앱 설치 가이드](./choices.md?os=windows&cpu=arm64#installer) 운영체제와 CPU를 바꾸면 설치 파일 이름도 달라집니다.
- [API 요청 미리보기](./api-demo.md#try) 입력값에 맞는 cURL, JavaScript, Python 코드를 실제 요청 없이 확인합니다.

## 다음 단계 {#authoring}

- [페이지 추가와 목차 구성](./pages.md#add)
- [Mermaid로 흐름도 그리기](./diagrams.md#flowchart)
- [OpenAPI 명세나 소스 코드에서 API 문서 생성하기](./reference.md#generate)
- [Reader에 오프라인 설명서 담기](./apps.md#reader)
