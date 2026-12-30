---
id: search
group: 문서 구성
order: 40
description: 명령어나 설정 키를 검색하면 사용법이 있는 문단이 먼저 나오도록 지정합니다. 별칭과 한글 초성으로 원하는 문서를 찾는 방법도 확인하세요.
aliases: [색인, 검색어, 검색 기록, 초성, 오타, 단축키]
symbols:
  - { kind: shortcut, name: "Ctrl+K", anchor: search }
  - { kind: shortcut, name: "⌘ K", anchor: search }
  - { kind: setting, name: aliases, anchor: aliases }
  - { kind: setting, name: symbols, anchor: symbols }
---

# 검색과 별칭

`Ctrl+K` 또는 `⌘ K`를 누르고 `symbols`를 검색해 보세요. 이 문서의 **명령어와 설정 키 연결하기**가 먼저 나옵니다. 같은 단어를 여러 페이지에서 설명할 때 대표 페이지와 소제목을 지정하는 방법입니다.

## 명령어와 설정 키 연결하기 {#symbols}

예를 들어 게임에서 `/home`을 본 사람이 사용법으로 바로 이동하게 하려면 페이지 위에 `symbols`를 적습니다. `anchor`에는 소제목 뒤에 붙인 ID를 `#` 없이 넣으세요.

```md title="docs/home.md"
---
kind: command
aliases: [귀환, 집, 홈]
symbols:
  - { kind: command, name: "/home", anchor: use }
  - { kind: setting, name: cooldown-seconds, anchor: cooldown }
---

# 집으로 돌아가기

## 사용법 {#use}

채팅창에 `/home`을 입력합니다.

## 대기 시간 {#cooldown}

`cooldown-seconds`에 다음 이동까지 기다릴 시간을 초 단위로 입력합니다.
```

위 파일을 추가했다면 다음 세 검색어로 결과와 이동 위치를 확인하세요.

| 입력 | 이 문서에서 열릴 위치 | 근거 |
| --- | --- | --- |
| `/home` | `#use` | 명령어에 지정한 `anchor` |
| `cooldown-seconds` | `#cooldown` | 설정 키에 지정한 `anchor` |
| `홈` | 문서 첫 부분 | 문서 전체의 `aliases` |

`symbols`에는 이름이 정확히 일치하면 맨 먼저 보여 줄 항목을 적습니다. `/home`과 `--home`, `C`와 `C++`처럼 구두점에 따라 뜻이 달라지는 이름은 각각 등록하세요. 다른 문서에서 같은 명령어를 언급할 때는 본문에만 써도 검색됩니다.

`anchor`를 생략하면 문서 처음으로 연결됩니다. `invalid symbol` 오류가 나면 `name`과 `kind`가 있는지, `anchor`가 실제 소제목 ID와 일치하는지 확인하세요.

`kind`는 검색 결과를 걸러 볼 때 쓰입니다. 예를 들어 `command`는 명령어, `setting`은 설정, `function`은 함수입니다. 결과에 종류가 하나뿐이면 종류 선택은 나타나지 않습니다.

## 별칭과 초성 검색 {#aliases}

한 페이지에서만 쓸 별칭은 위 예시처럼 그 파일의 `aliases`에 적습니다. 모든 페이지에 적용할 용어 묶음은 프로젝트의 `tora.yml`에 넣으세요.

```yaml title="tora.yml"
aliases:
  - ["서비스 계정", "service account"]
  - ["저장 위치", "save location"]
```

`서비스계정`과 `ㅅㅂㅅㄱㅈ`은 별칭을 따로 쓰지 않아도 `서비스 계정`과 일치합니다. 위 묶음을 추가하면 `service account`로도 같은 항목을 찾을 수 있습니다. 함수 이름은 `openProject`, `open_project`, `open project`처럼 바꿔 입력할 수 있습니다. 검색 결과가 없을 때는 가까운 문서 제목, 소제목, 별칭, 등록한 기호가 있으면 **다시 검색** 버튼이 표시됩니다. 예를 들어 `openProject`를 함수 이름으로 등록하고 `opneProject`로 입력해 확인할 수 있습니다.

## 조건이 있는 항목 {#scope}

같은 페이지에 플레이어용 설명과 운영자용 설정이 함께 있다면 각 설명의 소제목을 해당 조건 안에 두세요. 그 소제목에 연결한 기호는 자동으로 같은 조건을 따릅니다. 여러 조건에서 공유하는 소제목 아래 기호 하나만 따로 구분할 때는 `when`을 지정합니다.

```yaml title="tora.yml"
axes:
  audience:
    label: 독자
    scope: page
    default: player
    options:
      player: { label: 플레이어 }
      operator: { label: 운영자 }
```

```md title="docs/permissions.md"
---
symbols:
  - kind: permission
    name: stargate.home
    anchor: setup
    when: { audience: operator }
---

# 귀환 권한

## 먼저 확인할 사항 {#setup}

:::choice audience required
::case player
귀환 지점을 저장한 뒤 명령어를 실행하세요.
::case operator
권한 목록에서 해당 그룹에 귀환 권한이 있는지 확인하세요.
:::
```

위 파일을 추가하고 **플레이어**로 선택한 다음 `stargate.home`을 검색하세요. **다른 조건 포함**을 누르면 **조건 변경 후 이동** 표시와 함께 운영자용 결과가 나옵니다. 그 결과를 열면 **운영자**가 선택되고 `#setup`으로 이동합니다. 조건이 다른 결과의 코드는 이동한 뒤에 복사할 수 있습니다.

기본 검색 범위는 현재 [프로젝트](./projects.md)의 언어·문서판과 [선택값](./choices.md)입니다. 위키와 개발자 문서를 [영역](./pages.md#areas)으로 구분했다면 양쪽 모두 검색됩니다. 다른 프로젝트 문서를 찾으려면 프로젝트를 전환한 뒤 검색하세요.

> 조건별 설명은 같은 정적 파일에 포함됩니다. 공개 문서의 운영자용 예시에도 비밀번호나 실제 키를 넣지 마세요.

## 독자가 사용하는 단축키 {#search}

| 동작 | 키 또는 버튼 |
| --- | --- |
| 문서 검색 열기 | `Ctrl+K`, `⌘ K` 또는 `/` |
| 결과 선택과 이동 | `↑`, `↓`로 선택한 뒤 `Enter` |
| 같은 문서의 다른 결과 보기 | 결과 옆의 `+숫자` |
| 코드 원문 복사 | **미리보기**를 열고 **전체 코드 복사** |
| 현재 본문에서 찾기 | **더보기 → 이 문서에서 찾기** |
| 다음 일치 항목과 이전 일치 항목 | `Enter`와 `Shift+Enter` |
| 검색 닫기 | `Esc` |

검색어는 브라우저 안에서 처리합니다. 검색창에 아무것도 입력하지 않으면 문서 목록을 한 줄씩 볼 수 있습니다. 검색어를 입력하면 일치하는 본문과 명령어도 표시됩니다.

기록을 남기려면 검색창의 시계 아이콘으로 **검색 기록 설정**을 열고 **이 기기에 기록 저장**을 켜세요. 최근 열람 페이지와 결과를 열 때 사용한 검색어를 각각 최대 여섯 개씩 기록합니다. 검색창을 비우면 기록을 하나씩 지울 수 있습니다. 설정에서 **기록 전체 삭제**를 누르면 저장 설정을 유지한 채 기록만 지웁니다. 저장을 끄면 기존 기록도 지웁니다.

## 검색 성능 확인 {#measure}

배포할 문서에서는 독자가 자주 입력하는 검색어 몇 개를 정해 첫 결과의 페이지, 소제목, 선택 조건이 맞는지 확인하세요. 본문에 반복되는 단어로 검색한 결과와 `symbols`에 등록한 명령어로 검색한 결과를 비교하면 잘못된 섹션으로 연결되는 경우를 찾기 쉽습니다.

검색창을 열고 결과를 표시하기까지 얼마나 걸리는지 확인하려면 문서 프로젝트 루트에서 배포할 사이트를 빌드하고 미리보기를 시작하세요.

```sh
tora build
tora preview
```

1. 미리보기 주소를 브라우저에서 열고 개발자 도구의 **성능** 탭을 선택합니다.
2. 페이지를 새로고침한 뒤 녹화를 시작하세요. 검색창을 열고 첫 검색어를 입력해 결과가 보이면 녹화를 중지합니다.
3. 녹화에서 검색창이 처음 열릴 때와 입력 후 결과가 화면에 그려질 때를 구분해 시간을 확인하세요. 같은 검색어로 한 번 더 측정하면 첫 실행에만 드는 시간을 구분할 수 있습니다.

변경 전후를 비교할 때는 같은 컴퓨터와 브라우저에서 같은 문서와 검색어를 사용하세요.

Tora 저장소 루트에서 아래 명령으로 테스트 서버를 빌드하세요.

```sh
cargo build --release --manifest-path native/Cargo.toml -p tora-server
```

서버를 실행할 필요는 없습니다. `TORA_SERVER` 환경 변수에 `native/target/release/tora-server`의 절대 경로를 지정하세요. Windows에서는 파일 이름이 `tora-server.exe`입니다. `TORA_CHROMIUM`에는 Chromium 실행 파일의 절대 경로를 지정하고 같은 터미널에서 다음 명령을 실행하세요.

```sh
cargo test --release --manifest-path native/Cargo.toml -p tora-studio --test search -- --ignored --nocapture
```

자동 측정은 한국어와 영어가 섞인 문서 1,000개와 섹션 5,000개에서 검색어 17개를 10회씩 실행합니다. `open`과 `first`는 각각 검색창을 처음 열 때와 첫 검색어를 입력했을 때 걸린 시간입니다. `p50`과 `p95`는 첫 회차를 제외한 검색 시간의 중앙값과 95백분위 값입니다. 단위는 밀리초이며 파일 다운로드와 화면을 그리는 시간은 포함하지 않습니다.
