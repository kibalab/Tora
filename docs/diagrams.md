---
id: diagrams
group: 본문 기능
order: 45
description: 흐름도와 시퀀스 다이어그램 등 11가지 Mermaid 예제를 Markdown에 넣어 보세요. Tora가 만든 SVG는 오프라인에서도 볼 수 있습니다.
aliases: [머메이드, Mermaid, 다이어그램, 흐름도, 시퀀스, SVG]
symbols:
  - { kind: directive, name: flowchart, anchor: flowchart }
  - { kind: directive, name: sequenceDiagram, anchor: sequence }
  - { kind: directive, name: stateDiagram-v2, anchor: state }
  - { kind: directive, name: classDiagram, anchor: class }
  - { kind: directive, name: erDiagram, anchor: er }
  - { kind: directive, name: mindmap, anchor: mindmap }
  - { kind: directive, name: gitGraph, anchor: git }
  - { kind: directive, name: gantt, anchor: gantt }
  - { kind: directive, name: pie, anchor: pie }
  - { kind: directive, name: timeline, anchor: timeline }
  - { kind: directive, name: journey, anchor: journey }
---

# 다이어그램

Markdown 코드 블록의 언어를 `mermaid`로 지정하세요. Tora가 빌드할 때 SVG를 만들므로 오프라인에서도 도표를 읽을 수 있습니다. 각 도표의 **원본**을 누르면 아래에서 쓰인 구문을 복사할 수 있습니다.

## 흐름도 {#flowchart}

결정할 조건은 `{ }`에, 선택지는 화살표 뒤의 `| |` 안에 적습니다. 아래 예제는 같은 이름의 파일이 있을 때 저장 경로가 어떻게 달라지는지 보여 줍니다.

```mermaid title="캡처 저장 과정"
flowchart TD
  accDescr: 같은 이름의 파일이 있으면 새 번호를 붙이고, 없으면 입력한 이름으로 저장합니다.
  A([캡처 완료]) --> B{같은 이름의 파일이 있나요?}
  B -->|있음| C[파일명에 번호 추가]
  B -->|없음| D[입력한 이름 유지]
  C --> E[(폴더에 저장)]
  D --> E
```

위 도표에서 `C`와 `D`는 모두 노드 `E`로 이어집니다. 처음에 이름과 모양을 정하고 다음 연결부터는 ID만 쓰세요. 코드 블록의 시작과 끝을 포함한 최소 예시는 다음과 같습니다.

````md
```mermaid title="저장 순서"
flowchart LR
  A[캡처] --> B[미리보기] --> C[저장]
```
````

`TD`와 `TB`는 위에서 아래로, `BT`는 아래에서 위로 그립니다. 가로로 그릴 때는 `LR`이 왼쪽에서 오른쪽, `RL`이 오른쪽에서 왼쪽입니다.

한 프로그램 안에서 처리하는 단계를 묶으려면 `subgraph`와 `end` 사이에 노드를 놓으세요. 아래 내용은 `mermaid` 블록의 첫 줄부터 붙여 넣을 수 있습니다.

```text title="단계 묶기"
flowchart TD
  A([단축키 입력]) --> B
  subgraph editor [편집기]
    B[영역 선택] --> C[주석 추가]
  end
  C --> D[(파일 저장)]
```

**크게 보기**에서 `+`와 `-`로 배율을 바꾸고 `0`으로 화면에 맞춥니다. 확대하면 마우스로 끌거나 손가락으로 밀어 이동할 수 있습니다. `Esc`로 닫습니다.

## 시퀀스 {#sequence}

`actor`와 `participant` 뒤에 메시지에서 쓸 짧은 ID를 적고 `as` 뒤에 표시 이름을 적으세요. 아래 예시에서 실선 `->>`는 요청, 점선 `-->>`는 응답입니다. `alt`와 `else`로 나눈 분기는 `end`로 닫습니다.

```mermaid title="게임 서버에서 귀환하기"
sequenceDiagram
  autonumber
  actor P as 플레이어
  participant S as 서버
  participant M as 위치 저장소
  P->>S: /home
  S->>M: 귀환 지점 조회
  M-->>S: 조회 결과
  alt 지점이 있으면
    S-->>P: 저장한 위치로 이동
  else 처음 사용하면
    S-->>P: /sethome 안내
  end
```

## 상태 전이 {#state}

`[*]`는 시작과 끝입니다. 화살표 뒤에는 도착할 상태, `:` 뒤에는 상태를 바꾸는 동작을 적습니다. 예를 들어 **멈춤**을 누르면 **녹화**에서 **일시정지**로 이동합니다.

```mermaid title="녹화 제어"
stateDiagram-v2
  [*] --> 대기
  대기 --> 녹화 : 시작
  녹화 --> 일시정지 : 멈춤
  일시정지 --> 녹화 : 재개
  녹화 --> 저장 : 종료
  저장 --> [*]
```

## 클래스 {#class}

`*--`로 전체와 부분을 연결합니다. 양쪽의 따옴표 안에 관계의 개수를 적을 수 있습니다.

```mermaid title="앨범과 사진"
classDiagram
  direction LR
  class Album {
    +String title
    +add(photo)
  }
  class Photo {
    +String fileName
    +export()
  }
  Album "1" *-- "0..*" Photo : 포함
```

## 데이터 관계 {#er}

`||`는 정확히 하나, `o{`는 0개 이상입니다. 아래에서는 사진 한 장이 여러 번 내보내질 수 있습니다.

```mermaid title="사진별 내보내기 기록"
erDiagram
  PHOTO ||--o{ EXPORT : "기록"
  PHOTO {
    int id PK
    string name
  }
  EXPORT {
    int id PK
    int photo_id FK
    datetime created_at
  }
```

## 마인드맵 {#mindmap}

들여쓰기로 하위 항목을 묶습니다. 같은 단계에는 같은 수의 공백을 넣으세요.

```mermaid title="캡처 도구의 메뉴"
mindmap
  root((캡처))
    영역 선택
      전체 화면
      창
    편집
      자르기
      주석
    공유
      파일 저장
      복사
```

## 브랜치와 병합 {#git}

`branch shortcuts`는 새 브랜치를 만들고 그 브랜치로 이동합니다. `checkout main`으로 돌아온 뒤 `merge shortcuts`로 병합합니다.

```mermaid title="단축키 변경 반영"
gitGraph
  commit id: "시작"
  branch shortcuts
  commit id: "키 변경"
  commit id: "테스트"
  checkout main
  commit id: "문서 수정"
  merge shortcuts tag: "v1.2"
```

## 일정 {#gantt}

시작일을 `YYYY-MM-DD`로 지정하거나 `after` 뒤에 선행 작업의 ID를 적으세요. `d`는 일, `w`는 주, `h`는 시간입니다.

```mermaid title="새 버전 준비"
gantt
  dateFormat YYYY-MM-DD
  axisFormat %m/%d
  section 개발
  단축키 추가 :done, keys, 2026-04-06, 3d
  호환성 테스트 :active, check, after keys, 2d
  section 배포
  설명서 수정 :docs, 2026-04-08, 2d
  설치 파일 만들기 :crit, build, after check docs, 1d
  출시 :milestone, after build, 0d
```

## 원형 차트 {#pie}

따옴표 안에는 항목을, 뒤에는 수량을 적습니다. `showData`를 넣으면 비율 옆에 실제 수량도 표시합니다.

```mermaid title="캡처 형식별 파일 수"
pie showData
  "PNG" : 42
  "JPEG" : 25
  "WebP" : 13
```

## 연표 {#timeline}

기간과 사건을 `:`로 나눕니다. 같은 기간에 일어난 사건은 다음 줄에서 `:`로 이어 적을 수 있습니다.

```mermaid title="주요 업데이트"
timeline
  1.0 : 영역 캡처
  1.1 : 주석 도구
      : 실행 취소
  1.2 : 단축키 설정
  1.3 : WebP 지원
```

## 사용자 여정 {#journey}

각 단계에 만족도 점수와 참여자를 적습니다. 점수는 1에서 5까지입니다.

```mermaid title="화면을 캡처해 동료에게 보내기"
journey
  section 준비
    영역 선택 : 4 : 작성자
    주석 추가 : 3 : 작성자
  section 공유
    파일 전송 : 2 : 작성자, 동료
    내용 확인 : 5 : 동료
```

## 제목과 대체 설명 {#accessibility}

도표의 제목은 코드 블록의 `title="..."`, 도표 안의 `accTitle:`, 도표 종류 순으로 정합니다. 제목을 짧게 쓰고 `accDescr:` 뒤에 도표에서 읽어야 할 결론을 한 줄로 적으세요. 설명은 SVG의 `desc`에 들어갑니다. 독자가 반드시 알아야 할 조건은 본문에도 적어 두세요.

```text title="설명이 포함된 흐름도"
flowchart LR
  accTitle: 캡처 저장 순서
  accDescr: 미리보기에서 확인한 뒤 저장을 눌러야 파일이 생깁니다.
  A[캡처] --> B[미리보기] --> C[저장]
```

## 지원 범위 {#support}

Tora는 위 11가지 형식의 주요 구문을 직접 해석합니다. `graph`는 흐름도, `stateDiagram`은 상태 전이도로 읽습니다. 빈 줄과 `%%`로 시작하는 주석은 무시합니다.

| 구분 | 상한 |
| --- | --- |
| 도표 한 개 | 200줄, 24,000자 |
| 흐름도 | 노드 90개, 연결선 160개, 그룹 24개 |
| 시퀀스 | 참여자 16명 |
| 원형 차트 | 항목 8개 |

## 도표 대신 원본이 보일 때 {#errors}

문법을 해석할 수 없으면 빌드는 계속되고 해당 도표 자리에 원본과 오류 안내가 남습니다. 배포 전 미리보기에서 각 도표가 그림으로 표시되는지 확인하세요.

1. **코드만 보이고 오류 안내가 없다면** 여는 줄의 언어가 `mermaid`인지 확인하세요. 일반 코드 예시로 작성한 `text` 블록은 그림으로 변환하지 않습니다.
2. **지원하지 않는 형식이라면** 첫 줄의 도표 이름을 위 예시와 맞춰 보세요. 다른 편집기에서 복사한 `%%{init: ...}%%` 테마 지시문, `classDef`, `style`, `click`은 제거하세요. 레이블 안에서 줄을 바꿀 때는 `<br>`를 씁니다.
3. **특정 행이 표시되면** 그 행과 앞 행의 괄호, 따옴표, `end`를 확인하세요. 흐름도에 `]`가 포함된 문구는 `A["설정 [고급]"]`처럼 따옴표로 감싸세요.
