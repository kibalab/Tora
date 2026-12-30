---
id: extensions
group: 자동화
order: 50
description: YAML 파일로 명령어와 설정 표를 만들고 소스 코드와 OpenAPI 예시를 문서에 넣습니다. 배포 파일의 크기와 체크섬도 빌드할 때 검사하세요.
aliases: [OpenAPI, 스니펫, snippet, commands, settings, cURL, 설치, 다운로드, 체크섬]
symbols:
  - { kind: directive, name: ":::commands", anchor: catalog }
  - { kind: directive, name: ":::settings", anchor: catalog }
  - { kind: directive, name: ":::install", anchor: install }
  - { kind: directive, name: ":::artifacts", anchor: artifacts }
  - { kind: directive, name: ":::snippet", anchor: snippet }
  - { kind: directive, name: ":::openapi", anchor: openapi }
---

# 파일에서 가져오기

`docs/guide.md`에서 `:::settings ./data/catalog.yml`을 쓰면 빌드할 때 `docs/data/catalog.yml`을 읽어 표를 만듭니다. 지시문은 줄 맨 앞부터 **한 줄**로 쓰고 앞뒤에 빈 줄을 두세요. 코드 블록에 넣으면 독자에게 지시문 자체가 보입니다.

| 넣을 내용 | 지시문 | 원본 |
| --- | --- | --- |
| [명령어와 설정 표](#catalog) | `:::commands`, `:::settings` | YAML 또는 JSON |
| [설치 명령](#install) | `:::install` | 패키지 이름과 버전, 도구 목록 |
| [다운로드 링크와 체크섬](#artifacts) | `:::artifacts` | 배포 목록과 실제 파일 |
| [코드 블록](#snippet) | `:::snippet` | `snippets/` 아래의 코드 |
| [요청과 응답](#openapi) | `:::openapi` | OpenAPI 3.x 명세 |

## 명령어와 설정 표 {#catalog}

게임 플러그인의 명령어와 설정을 한 파일에 모아 두면 여러 페이지에서 같은 표를 가져올 수 있습니다. 아래 예시를 문서 옆에 `catalog.yml`로 저장하세요.

```yaml title="catalog.yml"
commands:
  - name: /home
    description: 지정한 집으로 이동
    permission: camp.home
    actor: 플레이어
settings:
  - key: cooldown-seconds
    default: 30
    unit: 초
    description: 귀환 후 다시 이동할 때까지 기다리는 시간
    restart: true
```

```md
## 명령어

:::commands ./catalog.yml

## 설정

:::settings ./catalog.yml
```

`tora check`로 검사한 뒤 `tora dev`에서 표를 확인하세요. `cooldown-seconds` 행의 기본값은 `30 초`이고 재시작 열에는 **필요**가 표시됩니다. `restart`를 `false`로 고치면 **불필요**로 바뀝니다.

- `commands`에는 고유한 `name`과 동작을 설명하는 `description`이 필요합니다. `permission`과 `actor`는 각각 값을 지정한 행이 하나라도 있을 때만 열이 생깁니다.
- `settings`에는 고유한 `key`와 `description`, 기본값 `default`, 재시작 여부 `restart`가 필요합니다. `default`는 문자열, 숫자, 불리언 중 하나이며 `restart`에는 `true` 또는 `false`를 적습니다. `unit`은 생략할 수 있습니다.

## 패키지 설치 명령 {#install}

한 도구만 지원한다면 `packages.yml`에 `version: 2`, `pip: demo-example`, `tools: [pip]`을 한 줄씩 적으면 됩니다. 여러 도구를 지원한다면 먼저 `tora.yml`의 [선택 축](./choices.md#axes)에 설치 도구를 등록하세요. 기존 `axes`가 있으면 그 아래에 `tool`만 추가합니다.

```yaml title="tora.yml"
axes:
  tool:
    label: 설치 도구
    scope: block
    options:
      npm: { label: npm }
      pnpm: { label: pnpm }
      yarn: { label: Yarn }
      bun: { label: Bun }
      pip: { label: pip }
```

문서 옆에 `packages.yml`을 만들고 `axis`에 축 이름을, `tools`에 그 축의 모든 옵션 ID를 적습니다. 실제로 지원하는 도구만 두 파일에 남기세요.

```yaml title="packages.yml"
axis: tool
version: 2
npm: '@example/demo'
pip: demo-example
tools: [npm, pnpm, yarn, bun, pip]
```

```md
:::install ./packages.yml
```

`npm`은 npm, pnpm, Yarn, Bun에서 공유하는 패키지 이름입니다. `pip`은 Python 배포판 이름입니다. 쓰는 도구에 필요한 이름만 넣으세요.

| 버전 지정 | npm 명령에 들어가는 값 | pip 명령에 들어가는 값 |
| --- | --- | --- |
| `2` | `@example/demo@2` | `demo-example>=2,<3` |
| `2.4.1` | `@example/demo@2.4.1` | `demo-example==2.4.1` |

위 설정에서 pnpm을 선택하면 `pnpm add @example/demo@2`, pip을 선택하면 `python -m pip install "demo-example>=2,<3"`가 표시됩니다. 빌드 중 패키지를 설치하거나 레지스트리에 접속하지 않습니다.

설치 도구와 언어 선택을 연결할 때는 [의존 조건](./choices.md#depends)을 사용하세요. Python에서 pip만 허용하면 설치 도구 선택기가 사라집니다.

## 배포 파일 검증 {#artifacts}

`docs/releases.yml`에 배포 목록을 두고 `docs/cards/app-x64.txt`에 단축키 `Ctrl+Tab`을 저장합니다. 아래 목록은 파일 끝에 줄바꿈 없이 8바이트로 저장했을 때의 값입니다.

```yaml title="releases.yml"
version: 1.0.0
artifacts:
  - os: Windows
    cpu: x64
    version: 1.0.0
    file: cards/app-x64.txt
    bytes: 8
    sha256: b14734c4517eda8eaca5534d1ad04d50fd7a509a5ecf05bb377a6b6eb50fb234
```

```md
:::artifacts ./releases.yml
```

`file`은 배포 목록의 위치를 기준으로 찾습니다. `.txt`와 `.zip`만 지원합니다. 파일별 버전이 최상위 버전과 다르거나 실제 크기 또는 해시값이 기록과 다르면 빌드가 중단됩니다.

프로젝트 루트에서 배포할 파일의 크기와 SHA-256을 확인하세요. 첫 번째 값은 `bytes`에, 두 번째 값의 64자리 해시는 `sha256`에 입력합니다.

```powershell title="PowerShell"
$file = Get-Item -LiteralPath ./docs/cards/app-x64.txt
$file.Length
(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
```

```sh title="Linux"
wc -c < docs/cards/app-x64.txt
sha256sum docs/cards/app-x64.txt
```

`size mismatch`가 나오면 먼저 대상 파일과 줄바꿈을 확인하세요. 크기가 같은데 `SHA-256 mismatch`가 나온다면 파일 내용이 목록을 작성했을 때와 다릅니다. 배포하려던 버전인지 확인한 뒤에만 목록을 갱신하세요.

여러 파일을 제공하려면 최상위에 `axis: cpu`처럼 선택 축을 지정하세요. 각 파일의 `cpu`가 옵션 ID로 쓰입니다. 별도 ID가 필요하면 파일 항목에 `option`을, 변경 내용을 덧붙이려면 `notes`를 적으세요. 운영체제에 따라 허용되는 CPU는 `tora.yml`의 `when`에서 정합니다.

독자가 파일 이름을 눌러야 다운로드를 시작합니다. 브라우저에서 오프라인 도움말을 열었다면 로컬 파일이 곧바로 표시될 수 있습니다. 대상 환경과 버전, 크기, SHA-256은 파일을 받기 전에 확인할 수 있습니다.

## 코드 원문 {#snippet}

공개할 예제를 `snippets/` 디렉터리에 저장하세요. 다음처럼 적으면 파일 확장자에 따라 코드 블록으로 표시합니다. 코드를 실행하지 않으며 파일에 들어 있는 지시문도 다시 처리하지 않습니다.

```md
:::snippet ./snippets/sample-api.yml
```

아래는 이 페이지에서 실제로 읽은 파일입니다.

:::snippet ./snippets/sample-api.yml

[특정 메서드만 가져오거나 변경 전후를 비교](./snippets.md#select)할 수도 있습니다.

## OpenAPI 명세 {#openapi}

같은 파일을 `:::openapi`에 넘기면 경로별로 매개변수 표와 cURL 요청, 응답 예시가 생깁니다. 독자가 입력을 바꿔 볼 수 있게 하려면 [API 요청 미리보기](./api-demo.md), 작업마다 자료형과 필수 필드를 문서화하려면 [API 문서 자동 생성](./reference.md)을 사용하세요.

```md
:::openapi ./snippets/sample-api.yml
```

:::openapi ./snippets/sample-api.yml

## 입력 범위 {#limits}

- 경로에는 현재 문서 폴더와 그 아래의 파일만 사용할 수 있습니다. 상위 경로, 외부 주소, 문서 루트를 벗어나는 심볼릭 링크는 허용하지 않습니다. 지시문이 직접 읽는 설정 파일과 코드 예제는 한 파일당 512 KiB까지 허용합니다.
- 목록과 표, OpenAPI는 YAML 또는 JSON을 읽습니다. 코드는 `js`, `mjs`, `ts`, `py`, `rs`, `go`, `java`, `cpp`, `c`, `cs`, `kt`, `swift`, `sh`, `ps1`, `lua`, `yml`, `yaml`, `json`, `toml`, `txt`를 지원합니다.
- OpenAPI 3.x의 `paths`에 작업과 응답을 작성하세요. `$ref`는 `#/components/responses/OK`처럼 **같은 명세 안**에서만 쓸 수 있습니다. 경로와 쿼리에는 매개변수의 예시 값이 반영됩니다. 요청 본문과 응답은 `application/json`의 `example` 또는 `examples`의 첫 `value`를 표시합니다.
- cURL의 호스트는 `example.invalid`로 고정됩니다. 명세에 적힌 서버 주소, 헤더와 쿠키 값은 명령어에 넣지 않습니다. 문서에 포함될 예제에는 공개해도 되는 값만 사용하세요.

## 오류 위치 읽기 {#errors}

`docs/guide.md:12 settings ./data/catalog.yml`처럼 표시되면 먼저 `guide.md` 12번째 줄에서 지시문과 파일 경로를 확인합니다. 뒤에 나오는 `settings[0]`은 `catalog.yml`의 첫 번째 설정 항목입니다.

| 오류 문구 | 확인할 내용 |
| --- | --- |
| `missing or duplicate name/key` | 같은 목록에 이름이 없거나 중복된 항목이 있는지 확인하세요. |
| `expected boolean restart` | YAML에서 `"true"`의 따옴표를 빼고 `true`로 저장하세요. |
| `expected an axis for multiple options` | 여러 도구나 다운로드 파일을 나열했다면 `axis`를 선언하고 각 옵션 ID를 대조하세요. |
| `expected a supported code file in snippets/` | 소스 파일이 `snippets/` 아래에 있는지, 확장자가 지원 목록에 있는지 확인하세요. |
