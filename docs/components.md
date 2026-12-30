---
id: components
group: 본문 기능
order: 47
description: 인스펙터를 조작하고 입력값으로 실습을 완료하세요. 플러그인 권한, 계산식, 3D 투영과 오류 확인 방법을 설명합니다.
symbols:
  - { kind: setting, name: components, anchor: register }
  - { kind: setting, name: tutorial.steps.target, anchor: check }
tutorial:
  steps:
    - id: configure-frame
      title: 해상도를 1920 × 1080으로 바꾸세요
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: 너비와 높이를 입력하거나 해상도 버튼을 누르세요.
      feedback: Width와 Height를 모두 확인하세요.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
    - id: clamp-samples
      title: Sample Size를 상한으로 올리세요
      target: inspector.setup
      requires: [configure-frame]
      initial: { samples: 2 }
      hint: Sampling 탭에서 99를 입력하세요.
      feedback: 1부터 8까지 입력할 수 있습니다. 상한을 확인하세요.
      check:
        all:
          - { field: samples, equals: 8 }
---

# 직접 조작하는 문서 블록

TSMPSetup의 프레임 설정을 단순화한 예제입니다. `1920 × 1080`을 누른 다음 Sampling 탭에서 Sample Size에 `99`를 입력하고 입력란 밖을 눌러 보세요. 값이 상한인 `8`로 바뀌고 두 단계가 모두 완료됩니다.

:::unity-inspector
source: "@shared/examples/controller.json"
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::

## 내 블록 등록하기 {#register}

문서에 넣을 이름을 정하고 프로젝트에서 허용할 권한을 기록합니다. 아래는 입력과 실습 판정만 담은 최소 예제입니다.

```yaml
# tora.yml
components:
  unity-inspector:
    manifest: components/inspector.yml
    permissions: [source, tutorial]
```

```yaml
# components/inspector.yml
version: 1
needs: [source, tutorial]
target: inspector.setup
```

페이지 옆에 `examples/controller.json`을 만들고 아래 JSON을 저장하세요. 이어서 Markdown 본문에 블록을 붙여 넣습니다.

```json
{
  "components": {
    "TSMPSetup": {
      "fields": {
        "width": { "type": "integer", "value": 640, "min": 1, "max": 4096, "tab": "Frame" },
        "height": { "type": "integer", "value": 480, "min": 1, "max": 2160, "tab": "Frame" },
        "samples": { "type": "integer", "value": 2, "min": 1, "max": 8, "tab": "Sampling" }
      }
    }
  }
}
```

```md
:::unity-inspector
source: ./examples/controller.json
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::
```

여러 언어에서 공유하려면 `shared/examples/controller.json`에 두고 `source: "@shared/examples/controller.json"`을 씁니다. 같은 페이지에 여러 번 넣을 때는 각 블록에 고유한 `target`을 지정하세요.

### 인스펙터 캡처에서 필드 선택하기 {#capture}

`version`과 `objects[].type`, `objects[].fields`가 있는 JSON 캡처라면 위 설정 파일을 아래 내용으로 바꿉니다. `source`에 최대 8 MiB의 캡처를 지정하세요. `component`와 일치하는 객체에서 지정한 필드의 이름과 값만 읽습니다. 지원 형식은 `Integer`, `Float`, `Boolean`, `String`입니다. 숨김·읽기 전용 필드는 제외합니다. `unity`를 지정하면 버전도 검사합니다. 스킨과 실행 코드는 사이트에 포함되지 않습니다. 원본 폴더를 전달할 때는 캡처 파일 전체가 포함됩니다.

```yaml
version: 1
needs: [source, tutorial]
sourceFormat: inspector-v1
target: inspector.setup
fields:
  width: { tab: Frame, min: 1, max: 4096 }
  height: { tab: Frame, min: 1, max: 2160 }
  sampleSize: { tab: Sampling, min: 1, max: 8 }
```

## 완료 조건 설정하기 {#check}

페이지 머리말에 아래 설정을 추가합니다. `all`은 모든 조건, `any`는 하나 이상의 조건을 검사합니다. `equals` 또는 숫자 범위 `min`과 `max`를 씁니다. `initial`은 단계에 처음 진입할 때 적용됩니다. 값을 다시 바꾸면 완료 여부도 달라집니다.

```yaml
tutorial:
  steps:
    - id: configure-frame
      title: 해상도를 1920 × 1080으로 바꾸세요
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: 너비와 높이를 입력하거나 해상도 버튼을 누르세요.
      feedback: Width와 Height를 모두 확인하세요.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
```

## 수식으로 모형 움직이기 {#projection}

각도를 바꾸고 실행을 누르면 사인값이 표시됩니다. 30°에서 결과는 `0.5`입니다. 수식을 `angle 2 *`로 바꿔 보세요. 아래는 이 예제의 핵심 설정입니다.

불투명도를 조절하거나 **윤곽선만**을 켜서 메시 구조를 확인하세요.

:::projection
values: { angle: 30 }
:::

```yaml
version: 1
needs: [compute, draw]
fields:
  angle: { type: range, value: 30, min: 0, max: 360 }
  opacity: { type: range, value: 100, min: 0, max: 100 }
  wire: { type: toggle, value: false }
  formula: { type: program, value: "angle pi * 180 / sin" }
outputs:
  radians: { expr: "angle pi * 180 /" }
actions:
  - label: "+ 15°"
    set: { angle: { expr: "angle 15 + 360 %" } }
scene:
  items:
    - { kind: circle, x: "angle 1.2 * 24 +", y: 206, r: 5 }
  mesh:
    angle: angle
    opacity: opacity 100 /
    wireframe: wire
    color: "#278078"
    vertices: [[0,1.2,0], [-1,-0.65,-0.9], [1,-0.65,-0.9], [1,-0.65,0.9], [-1,-0.65,0.9]]
    faces: [[0,1,2], [0,2,3], [0,3,4], [0,4,1], [1,2,3], [1,3,4]]
```

## 블록 API v1 {#api}

- `fields`에 `integer`, `number`, `range`, `toggle`, `select`와 `options`, `text`, `program`을 정의합니다. 기본값은 `value`, 인스턴스별 값은 `values`입니다.
- `source`로 문서 폴더 또는 공용 폴더의 YAML·JSON을 불러옵니다. `component`는 `components` 안의 항목을 선택합니다. 파일당 최대 256 KiB입니다.
- `compute`는 `outputs`, `actions`, `program`에 필요합니다. 공백으로 구분한 후위 표기식에서 `width height *`는 두 수의 곱입니다. `+ - * / % min max pow sqrt abs round floor sin cos pi < > = if`를 지원합니다. 한 식은 최대 128개 토큰입니다.
- `draw`는 480 × 240 좌표계에 `line`, `rect`, `circle`, `label`과 삼각형 메시를 그립니다. 회전각의 단위는 도, 삼각함수는 라디안입니다.
- `tutorial`은 현재 블록의 필드와 계산 결과를 실습 조건에 연결합니다. 조작 상태는 블록마다 분리되며 새로 열면 초기화됩니다.
- `needs`로 요청한 권한을 프로젝트의 `permissions`에서 허용해야 합니다. 블록은 임의의 스크립트를 실행하거나 네트워크에 접근할 수 없습니다. 입력 데이터는 결과에 포함되므로 공개할 값만 넣으세요.

## 오류와 변경 확인 {#diagnostics}

로컬 편집기에서 설정이나 데이터를 저장하면 미리보기가 갱신됩니다. `tora check`로 미등록 블록, 잘못된 필드명과 누락된 권한을 확인합니다. 게시한 문서와 오프라인 리더는 다시 빌드한 결과를 엽니다.

[체크리스트와 단계별 튜토리얼](tutorial.md)
