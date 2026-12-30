---
id: choices
group: 문서 구성
order: 30
description: 독자가 선택한 운영체제와 CPU에 맞춰 설치 안내와 파일 이름을 바꿉니다. 선택한 조건이 그대로 열리는 문서 링크도 만들 수 있습니다.
aliases: [선택, 플랫폼, 선택지, 환경, 조건, 독자, 분기]
symbols:
  - { kind: setting, name: axes, anchor: axes }
  - { kind: directive, name: ":::choice", anchor: case }
  - { kind: directive, name: "::case", anchor: case }
  - { kind: setting, name: dependsOn, anchor: depends }
---

# 조건별 본문

이 페이지 위쪽에서 **운영체제**를 바꿔 보세요. Windows에서는 설치 파일이 두 가지라 아키텍처를 고를 수 있습니다. macOS에서는 한 가지라 파일 이름만 보입니다.

## 설치 파일 고르기 {#installer}

:::choice os required
::case windows
**설정 → 시스템 → 정보**에서 시스템 종류를 확인하고 아래에서 x64 또는 ARM64를 선택하세요.
::case macos
Intel과 Apple Silicon에서 같은 Universal 설치 파일을 사용합니다.
:::

:::choice cpu required
::case x64
설치 파일은 `Photo-Windows-x64.msi`입니다.
::case arm64
설치 파일은 `Photo-Windows-arm64.msi`입니다.
::case universal
설치 파일은 `Photo-macOS-universal.dmg`입니다.
:::

## 선택 항목 선언하기 {#axes}

위 예시를 내 문서에서 재현하려면 `tora.yml`의 `axes` 아래에 두 항목을 넣으세요. `os`와 `cpu`는 본문과 주소에 쓸 ID이고 `label`은 독자가 보는 이름입니다.

```yaml title="tora.yml"
axes:
  os:
    label: 운영체제
    scope: page
    default: windows
    options:
      windows: { label: Windows }
      macos: { label: macOS }
  cpu:
    label: 아키텍처
    scope: block
    dependsOn: [os]
    options:
      x64: { label: x64, when: { os: windows } }
      arm64: { label: ARM64, when: { os: windows } }
      universal: { label: Universal, when: { os: macos } }
```

| 설정 | 표시 위치 |
| --- | --- |
| `scope: page` | 이 선택이 필요한 페이지의 제목 아래에 한 번 표시합니다. 기본값입니다. |
| `scope: block` | 해당 블록 앞에 표시합니다. 모든 경우가 코드 블록 하나씩으로만 구성되면 코드 상단에 표시합니다. |
| `scope: site` | `page`와 마찬가지로 선택이 필요한 페이지의 제목 아래에 표시합니다. |

선택을 여러 곳에서 공유하려면 같은 ID를 쓰세요. 한 블록에서 선택하면 같은 ID를 쓰는 다른 블록도 바뀝니다. 번역에서는 ID를 유지하고 `label: 운영체제` 옆에 `labels: { en: Platform }`처럼 표시 이름만 추가할 수 있습니다.

## 달라지는 부분 작성하기 {#case}

아래 내용을 `docs/index.md`에 저장하세요. `:::choice`부터 닫는 `:::`까지 각 지시문은 줄 맨 앞에서 시작합니다. 공통 설명은 블록 밖에 두세요.

```md title="docs/index.md"
# 사진 정리 설치

## 설치 파일 고르기 {#installer}

:::choice os required
::case windows
**설정 → 시스템 → 정보**에서 시스템 종류를 확인하고 아래에서 x64 또는 ARM64를 선택하세요.
::case macos
Intel과 Apple Silicon에서 같은 Universal 설치 파일을 사용합니다.
:::

:::choice cpu required
::case x64
설치 파일은 `Photo-Windows-x64.msi`입니다.
::case arm64
설치 파일은 `Photo-Windows-arm64.msi`입니다.
::case universal
설치 파일은 `Photo-macOS-universal.dmg`입니다.
:::
```

`required`를 붙이면 `options`에 등록한 모든 ID의 `::case`가 필요합니다. 일부 운영체제에서만 필요한 주의 사항은 `required` 없이 해당 경우만 작성하세요. 선택한 값에 대응하는 경우가 없으면 그 부분은 비어 있습니다.

## 상위 선택에 따라 범위 좁히기 {#depends}

`dependsOn: [os]`는 운영체제를 정한 뒤 아키텍처를 고르게 합니다. 각 옵션의 `when`에는 상위 항목의 ID와 허용할 값이 들어갑니다. Windows와 Linux에서 같은 옵션을 쓰려면 먼저 `os.options`에 `linux`를 추가하고 `when: { os: [windows, linux] }`로 지정하세요. `os required` 블록에도 `::case linux`가 필요합니다.

이 예시에서는 Windows에서 ARM64를 선택했다가 macOS로 바꾸면 Universal만 남습니다. 다시 Windows로 돌아가면 앞서 고른 ARM64가 복원됩니다. 선택 기록은 브라우저에 프로젝트 ID와 상위 선택값별로 저장합니다.

## 선택을 담은 링크 만들기 {#link}

[Windows ARM64 설치 안내](?os=windows&cpu=arm64#installer)를 열어 위쪽 예시의 파일 이름을 확인하세요. 다른 페이지에서 방금 만든 문서를 연결하려면 다음처럼 작성합니다.

```md
[Windows ARM64 설치 안내](./index.md?os=windows&cpu=arm64#installer)
```

주소로 지정한 값, 저장한 값, `default`, 첫 번째 옵션 순으로 현재 조건에서 허용되는 값을 찾습니다. 필수 항목의 주소가 `?os=macos&cpu=x64`처럼 서로 맞지 않으면 다시 선택하라는 안내가 나타납니다.

한 가지 조건에서만 보이는 소제목은 `::case` 안에 넣고 고유한 `{#아이디}`를 붙이세요. 그 소제목을 향하는 Markdown 링크에는 빌드할 때 필요한 조건이 자동으로 붙습니다. [검색 결과](./search.md#scope)도 같은 조건을 따릅니다.

## 선택기가 보이지 않을 때 {#troubleshooting}

- 현재 조건에서 가능한 값이 하나인지 확인하세요. 선택지가 여럿이어도 모든 경우의 본문이 같으면 합쳐서 한 번만 표시합니다.
- `unknown or duplicate case`가 나오면 표시 이름 대신 옵션 ID를 썼는지, 같은 블록에서 ID를 반복했는지 확인하세요.
- `nested choice`가 나오면 안쪽 블록을 바깥으로 옮기고 `dependsOn`과 `when`으로 관계를 지정하세요.

JavaScript를 끄면 모든 경우가 이름과 함께 표시됩니다. 숨겨 놓은 설명도 HTML과 검색 색인에 포함되므로 운영자 전용 키나 비공개 정보는 넣지 마세요.
