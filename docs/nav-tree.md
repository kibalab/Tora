---
id: nav-tree
group: [문서 구성, 페이지와 탐색]
order: 21
description: 문서 폴더로 다단계 사이드바를 만들고, 표시 이름과 순서를 바꾸고, 목록을 검색합니다.
aliases: [사이드바, 다단계 목차, 하위 그룹, 트리, 목록 필터]
---

# 다단계 사이드바

## 폴더로 목차 만들기 {#folders}

아래처럼 파일을 배치하고 각 파일에 `# RPC`와 같은 제목을 쓰세요. 따로 설정하지 않아도 사이드바에서 **developer → network**를 펼치면 Variables와 RPC가 함께 보입니다.

```text
docs/
  index.md
  developer/
    network/
      variables.md
      rpc.md
    codec/
      shaders.md
```

각 언어와 문서판의 문서 폴더가 목차의 기준입니다. `slug`로 주소를 바꿔도 목차 위치는 그대로입니다. [영역을 나누면](./pages.md#areas) 각 영역에 속한 문서로만 목차를 만듭니다.

## 한 페이지의 분류 바꾸기 {#groups}

문서 파일을 옮기지 않고 다른 분류에 넣으려면 페이지 맨 위에 머리말을 추가하세요. 아래 설정은 RPC만 **Developer → Custom Network Behaviour**로 옮깁니다.

```yaml title="docs/developer/network/rpc.md"
---
group: [Developer, Custom Network Behaviour]
---
```

`group: Developer`는 한 단계, `group: []`는 최상위에 표시합니다. 단계별 이름을 배열로 나열하면 최대 32단계까지 중첩할 수 있습니다. 이름에 들어간 `/`는 그대로 표시됩니다.

## 여러 페이지를 한 번에 정리하기 {#tree}

네트워크와 코덱 문서의 분류를 함께 바꿔 보세요. `pages`에는 [문서 ID](./pages.md#paths)와 하위 분류를 원하는 순서로 섞어 쓸 수 있습니다.

```yaml title="docs/nav.yml"
- index
- title: Developer
  pages:
    - title: Custom Network Behaviour
      pages: [developer/network/variables, developer/network/rpc]
    - title: Custom Codec
      pages: [developer/codec/shaders]
```

목록에 적은 문서에는 `nav.yml`의 위치가 우선합니다. 생략한 문서는 기존 분류와 [정렬 순서](./pages.md#nav)를 유지합니다. 같은 경로의 분류는 첫 문서 위치에 한 번만 나타납니다. 한 ID를 여러 곳에 넣거나 없는 ID를 넣으면 검사에서 알려줍니다.
`.mdx` 문서도 ID로 지정합니다. 검사와 빌드에 [`--mdx`](./authoring.md#mdx)를 붙이세요.

## 목록에서 문서 찾기 {#filter}

사이드바의 **목록 필터**에 `network rp`를 입력하면 상위 분류와 제목 또는 ID에 두 단어가 모두 있는 문서만 남습니다. Editor의 파일 목록에서는 경로로 찾습니다. 검색어를 지우면 이전에 접어 둔 분류가 다시 접힙니다.

분류 이름을 눌러 접거나 펼치세요. 현재 문서로 이어지는 분류는 페이지를 열 때 자동으로 펼쳐집니다. 브라우저에서 로컬 저장소를 차단하면 다음 방문 시 접기 상태가 초기화될 수 있습니다.
