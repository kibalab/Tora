---
id: tutorial
group: 본문 기능
order: 46
description: Markdown 체크리스트와 단계별 실습을 만듭니다. 각 단계의 완료 조건을 정하고 브라우저에 진행률을 저장하거나 앱에서 확인 결과를 전달하세요.
aliases: [튜토리얼, 체크리스트, 개인화, 호스트, 진행률]
symbols:
  - { kind: setting, name: tutorial, anchor: steps }
  - { kind: setting, name: requires, anchor: steps }
  - { kind: setting, name: revision, anchor: revision }
  - { kind: event, name: "tora:tutorial", anchor: host }
  - { kind: event, name: "tora:logout", anchor: reset }
tutorial:
  title: 프로젝트 열기 실습
  steps:
    - id: prepare
      revision: 1
      title: 프로젝트 이름 정하기
      field: projectName
      example: 작은 정원
      expected: 아래 단계에서 확인할 이름을 정하세요. 앱 없이 연습할 때는 위에 표시된 이름을 사용하세요.
      help: 연동된 앱에서 파일을 열면 예시가 현재 프로젝트 이름으로 바뀝니다.
    - id: open
      revision: 1
      requires: [prepare]
      title: 창 제목 확인하기
      check: host
      expected: 연동된 앱이라면 창 제목에 고른 이름이 나타납니다. 연습 중이라면 앞 단계의 이름을 확인하고 직접 완료로 표시하세요.
      help: 다른 이름이 보이면 앱의 파일 메뉴에서 최근 프로젝트를 다시 여세요.
---

# 단계별 튜토리얼

[이 페이지의 실습](#practice)에서 첫 단계를 완료로 표시하면 두 번째 단계가 열립니다. 두 단계의 순서, 확인 방법, 도움말을 모두 문서 머리말에서 지정합니다.

[인스펙터 예제](components.md)에서는 필드 값이 바뀔 때 실습 완료 여부를 자동으로 판정합니다.

## 간단한 체크리스트 {#checklist}

순서에 관계없이 확인할 항목은 일반 Markdown 목록으로 충분합니다. `[ ]`는 빈 칸, `[x]`는 이미 체크한 항목입니다.

```md
- [ ] 기본 폴더 확인
- [ ] 샘플 파일 열기
- [x] 자동 저장 켜기
```

독자가 체크한 값은 브라우저에 저장됩니다. 항목 순서나 문구를 자주 바꾼다면 아래처럼 단계별로 고정 ID를 정해 두세요.

## 단계 작성하기 {#steps}

아래 파일을 추가하세요. Tora는 본문 끝에 실습을 붙입니다. `expected`에는 독자가 직접 확인할 결과, `help`에는 그 결과가 나오지 않을 때 해 볼 일을 적으세요.

```md title="docs/tutorial.md"
---
id: tutorial
tutorial:
  title: 프로젝트 열기 실습
  steps:
    - id: prepare
      revision: 1
      title: 프로젝트 이름 정하기
      field: projectName
      example: 작은 정원
      expected: 이름을 하나 정하세요.
      help: 예시 이름을 그대로 써도 됩니다.
    - id: open
      revision: 1
      requires: [prepare]
      title: 창 제목 확인하기
      check: host
      expected: 창 제목에 프로젝트 이름이 나타납니다.
      help: 파일 메뉴에서 프로젝트를 다시 여세요.
---

# 프로젝트 열기

앱에서 작업할 파일을 열고 아래 두 단계를 확인하세요.
```

각 단계에는 고유한 `id`, 1 이상의 정수 `revision`, `title`, `expected`, `help`가 필요합니다. `requires`에는 앞에서 선언한 단계의 ID만 한 번씩 적습니다. 두 단계를 모두 마쳐야 다음 단계가 열리게 하려면 세 번째 단계에 `requires: [prepare, open]`을 넣으세요.

단계의 고정 주소는 `#kd-step-` 뒤에 단계 ID를 붙입니다. 예를 들어 `#kd-step-open`은 두 번째 단계로 연결됩니다. JavaScript를 꺼도 단계 설명과 도움말은 읽을 수 있습니다.

## 진행 기록과 개정 번호 {#revision}

직접 표시한 완료 기록은 현재 브라우저에서 프로젝트, 문서, 언어, 문서판별로 구분됩니다. 저장소를 사용할 수 없으면 **현재 화면에서만 유지**가 표시됩니다.

- 맞춤법만 고쳤다면 `id`와 `revision`을 유지하세요.
- 확인할 동작이 바뀌었다면 해당 단계의 `revision`을 올리세요. 이전에 완료했던 독자도 그 단계를 다시 확인해야 합니다.
- 첫 단계만 바뀌면 두 번째 단계는 잠시 잠깁니다. 첫 단계를 다시 완료했을 때 두 번째 단계의 개정 번호가 같으면 이전 완료 기록이 다시 적용됩니다. 두 단계 모두 새로 확인해야 한다면 양쪽의 번호를 올리세요.

## 앱에서 확인 결과 전달하기 {#host}

독자가 직접 체크하는 실습에는 이 연동을 생략하세요. 앱이 도움말을 내장하고 있다면 **문서 로드가 끝난 뒤** 도움말의 `document`에 현재 값을 한 번에 전달할 수 있습니다. 아래 예시는 이 페이지의 [실습](#practice)에 맞춘 값입니다.

```js title="내장 도움말에서 호출"
document.dispatchEvent(new CustomEvent('tora:tutorial', {
  detail: {
    site: 'tora-guide', page: 'tutorial', locale: 'ko', edition: '0.15.0',
    fields: { projectName: '여름 정원' },
    checks: { open: { revision: 1, status: 'passed' } }
  }
}))
```

| 이벤트 항목 | 내 문서에서 사용할 값 |
| --- | --- |
| `site` | `tora.yml`의 `id`. 앱과 연동한다면 고정 ID를 명시하세요. |
| `page` | 문서 머리말의 `id`. 생략하면 확장자를 제외한 상대 경로입니다. |
| `locale`과 `edition` | 현재 언어와 문서판의 ID. 별도 설정이 없으면 `und`와 `current`입니다. |
| `fields` | 단계의 `field`에 해당하는 공개 표시값입니다. |
| `checks` | 단계 ID별로 현재 `revision`과 `status`를 묶은 결과입니다. |

`field`에는 `projectName`, `appVersion`, `platform` 중 하나를 쓰고 공개 예시 `example`도 적으세요. 앱에서 받은 값이 비어 있거나 120자를 넘으면 예시를 유지합니다. 비밀번호, 개인 정보, 비공개 경로는 전달하지 마세요.

`check: host`로 지정한 단계에서만 앱의 상태를 사용합니다. `passed`는 선행 단계를 마치면 완료로 계산합니다. `failed`, `skipped`, `unavailable`은 각각 실패, 건너뜀, 확인 불가로 표시합니다. 독자가 직접 완료를 표시해도 앱의 확인 결과가 함께 보입니다. 이 기록을 접근 권한 판정에 사용하지 마세요.

## 앱 정보와 진행 기록 지우기 {#reset}

새 이벤트는 이전 앱 값을 모두 교체합니다. 필요한 필드와 확인 결과는 매번 함께 보내세요. 앱의 값과 자동 확인 결과는 브라우저 저장소에 남기지 않습니다.

- **진행 초기화**는 수동 완료 기록과 화면의 앱 정보를 지웁니다.
- **앱 정보 지우기**는 수동 기록을 보존합니다. 문서를 다시 열 때까지 새 앱 정보도 받지 않습니다.
- 로그아웃할 때는 아래 이벤트를 보내세요. 현재 앱 값이 사라지고 공개 예시로 돌아옵니다. 이후 다른 프로젝트를 열면 새 값을 다시 전달할 수 있습니다.

```js
document.dispatchEvent(new Event('tora:logout'))
```

## 직접 확인하기 {#practice}

1. 첫 단계만 체크하고 새로고침하세요. 브라우저가 저장을 허용한다면 **1 / 2 완료**가 유지됩니다.
2. 두 번째 단계도 체크하세요. 앱 없이 연습하면 **앱 확인 불가**가 함께 표시되지만 진행률은 **2 / 2 완료**입니다.
3. **진행 초기화**를 누르면 두 단계가 모두 미완료로 돌아갑니다.
