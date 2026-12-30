---
id: frame
tutorial:
  title: 프레임 설정 확인
  steps:
    - id: limit
      title: 샘플 수에 99를 입력하세요
      target: frame
      highlight: [samples]
      hint: 입력한 값이 상한인 8로 조정됩니다.
      feedback: 샘플 수가 8인지 확인하세요.
      check:
        all:
          - { field: samples, equals: 8 }
    - id: resolution
      title: 해상도를 1920 × 1080으로 바꾸세요
      requires: [limit]
      target: frame
      highlight: [width, height]
      hint: 너비와 높이를 입력하거나 Full HD를 누르세요.
      feedback: 너비 1920, 높이 1080이 필요합니다.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
---

# 한 프레임에 필요한 샘플은 몇 개일까요?

샘플 수에 99를 입력한 다음 **Full HD**를 눌러 보세요. 픽셀 하나에 쓰는 샘플 수와 해상도가 전체 샘플 수에 어떤 영향을 주는지 확인할 수 있습니다.

:::frame-inspector
title: 프레임 설정
values: { samples: 2, width: 1280, height: 720 }
:::

## 결과 확인하기 {#result}

픽셀 2,073,600개에 샘플을 8개씩 사용하면 한 프레임에 16,588,800개가 필요합니다.

이 예제를 바꾸려면 문서의 `values`에서 `width: 1280`을 `width: 960`으로 수정하세요. 미리보기에서 너비와 전체 샘플 수가 바뀌는지 확인하세요. 실습 조건은 문서 위쪽의 `tutorial`에, 입력 범위와 계산식은 `components/frame-inspector.yml`에 있습니다.
