---
id: reference
group: 자동화
order: 52
description: tora api로 OpenAPI 명세나 JavaScript, TypeScript, Python 소스에서 Markdown API 문서를 만들고 빌드 전에 업데이트 누락을 확인합니다.
aliases: [API 문서, 자동 생성, OpenAPI, TypeScript, JavaScript, JSDoc, Python, docstring]
symbols:
  - { kind: command, name: "tora api", anchor: generate }
  - { kind: command, name: "tora api --watch", anchor: watch }
  - { kind: command, name: "tora api --check", anchor: check }
---

# API 문서 자동 생성

`tora api`는 명세나 소스 파일 하나에서 Markdown 페이지 한 장을 만듭니다. 생성한 페이지는 **API** 그룹에 속하며 일반 문서처럼 링크하고 검색할 수 있습니다.

| 필요한 결과 | 사용 방법 |
| --- | --- |
| HTTP 경로, 매개변수, 응답 필드 | [OpenAPI](#openapi) 명세에서 생성 |
| 함수와 클래스의 선언, 주석 | [JavaScript·TypeScript](#typescript) 또는 [Python](#python)에서 생성 |
| 기존 문서 속 고정 요청과 응답 예시 | [`:::openapi`](./extensions.md#openapi) 지시문 |
| 입력에 따라 바뀌는 요청 코드 | [`apiDemo`](./api-demo.md#configure) 설정 |

## 첫 페이지 만들기 {#generate}

기존 Tora 프로젝트의 루트에 아래 [OpenAPI 명세](#openapi)를 `notes.yml`로 저장하세요. `docs/index.md`가 없다면 먼저 [프로젝트를 만드세요](./create.md).

```sh
tora api --from notes.yml --out docs/reference/notes.md
tora api --from notes.yml --out docs/reference/notes.md --check
tora check
```

첫 명령은 `docs/reference/`가 없으면 폴더까지 만들고, 두 번째 명령은 결과가 원본과 일치하는지 확인합니다. 처음 실행한 경우 두 줄이 차례로 표시됩니다.

```text
Tora · API generated · docs/reference/notes.md
Tora · API up to date · docs/reference/notes.md
```

`tora dev`에서 `readNote`를 검색하면 `GET /notes/{id}`로 이동합니다. `docs/index.md`에서 연결하려면 다음 링크를 추가하세요.

```md
[메모 읽기](./reference/notes.md#api-readnote)
[메모 필드](./reference/notes.md#api-note)
```

## 경로와 언어 {#paths}

상위 폴더에서 실행할 때는 `tora api ./manual --from notes.yml --out docs/reference/notes.md`로 프로젝트를 지정합니다. `--from`과 `--out`은 모두 `manual/` 기준입니다. 각 문서판과 언어의 설정에 맞는 위치에 Markdown을 생성하세요.

| 대상 | `--out` 경로 예시 |
| --- | --- |
| 기본 문서 | `docs/reference/notes.md` |
| 영어 번역 | `translations/en/reference/notes.md` |
| 이전 판 `v1` | `editions/v1/docs/reference/notes.md` |
| 이전 판의 영어 번역 | `editions/v1/translations/en/reference/notes.md` |

문서 언어가 한국어이거나 미지정이면 표 머리글은 한국어, 그 외에는 영어로 표시됩니다. 원본의 설명은 그대로 들어갑니다.

## OpenAPI 명세 {#openapi}

OpenAPI 3.x JSON 또는 YAML 파일의 `paths`를 읽습니다. 경로와 작업에 같은 위치와 이름의 매개변수가 있으면 작업 쪽 설명을 사용합니다. 요청과 응답의 콘텐츠 유형, 상태 코드, 필수 필드, 배열과 중첩 객체를 표로 정리합니다.

같은 파일 안의 `$ref`만 사용할 수 있습니다. 예를 들어 아래와 같이 `Note`를 응답에서 참조하면 별도 스키마 섹션이 생깁니다. 스키마가 자기 자신을 참조해도 한 번만 표시됩니다.

```yaml title="notes.yml"
openapi: 3.1.0
info: { title: Notes, version: "1.0" }
paths:
  /notes/{id}:
    get:
      operationId: readNote
      summary: 메모 한 건 읽기
      parameters:
        - name: id
          in: path
          required: true
          schema: { type: string }
      responses:
        "200":
          description: 조회한 메모
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Note" }
components:
  schemas:
    Note:
      type: object
      required: [title]
      properties:
        title: { type: string, description: 메모 제목 }
```

여기서 `readNote`는 작업의 검색어와 섹션 ID `api-readnote`를 결정합니다. `summary`만 바꾸면 이 ID가 유지됩니다. `Note`는 `api-note`에 별도 표로 표시되며 `title` 행은 필수 문자열입니다. 서버 주소와 응답의 `example` 값은 생성 문서에 들어가지 않습니다.

## JavaScript와 TypeScript {#typescript}

```ts title="src/plugin.ts"
/**
 * 귀환 대기 시간을 초 단위로 표시합니다.
 * @param player - 플레이어 이름
 * @param seconds - 남은 초
 * @returns 채팅창에 표시할 안내
 */
export function cooldown(player: string, seconds = 5): string {
  return player + " 님은 " + seconds + "초 뒤에 귀환할 수 있습니다."
}
```

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md
```

생성된 `#api-cooldown` 섹션에는 `cooldown(player: string, seconds?): string`이 표시됩니다. 기본값 `5`로부터 타입을 추론하지 않으므로 타입도 표시하려면 `seconds: number = 5`처럼 직접 적거나 JSDoc의 `@param {number} seconds`로 명시하세요.

- `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts`에서 내보낸 선언과 공개 멤버를 읽습니다.
- 함수, 클래스, 인터페이스, 타입 별칭, 열거형과 변수 선언을 지원합니다. 같은 파일의 이름 변경 내보내기와 일반적인 `exports.name`, `module.exports` 할당도 읽습니다.
- JSDoc의 설명과 `@param`, `@returns`, `@throws`, `@deprecated`, `@example`을 표시합니다. 선언 바로 위에 `@internal`, `@private` 또는 `@ignore`를 붙이면 제외합니다.
- 다른 파일로 이어지는 재내보내기, 동적으로 추가한 멤버와 계산된 이름은 추적하지 않습니다. 실제 선언이 있는 파일을 선택하세요.

## Python 플러그인 {#python}

```python title="tools/convert.py"
def export_map(name: str, scale: int = 1) -> str:
    """지도를 내보내고 파일 경로를 반환합니다."""
    return f"{name}.png"
```

```sh
tora api --from tools/convert.py --out docs/reference/convert.md
```

`#api-export_map` 섹션에는 `def export_map(name: str, scale: int=...) -> str`과 설명 한 줄이 들어갑니다. 기본값은 `...`으로 표시하므로 실제 기본 배율을 알려 주려면 첫 문자열 설명에 적으세요.

`.py` 파일의 최상위 함수와 클래스, 바로 아래 메서드를 읽습니다. `async def`와 여러 줄에 걸친 매개변수를 지원합니다. `__init__`을 제외하고 밑줄로 시작하는 이름은 건너뜁니다. `__all__`, 데코레이터가 추가하는 멤버, 중첩 클래스는 해석하지 않습니다.

## 저장할 때마다 갱신하기 {#watch}

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --watch
```

실행하면 문서를 한 번 생성한 뒤 `src/plugin.ts`의 저장을 감지합니다. 연속으로 저장하면 잠시 기다렸다가 마지막 내용을 읽습니다. 편집기가 원본을 새 파일로 교체해도 감지가 이어집니다. 다른 소스나 프로젝트 설정만 바꾼 경우에는 명령을 다시 실행하세요.

구문 오류가 생기면 기존 문서를 유지하고 터미널에 오류를 표시합니다. 원본을 고쳐 저장하면 다시 생성합니다. 미리보기가 필요하면 다른 터미널에서 `tora dev`를 실행하세요. 감지를 끝내려면 `Ctrl+C`를 누르세요. `--watch`와 `--check`는 함께 쓸 수 없습니다.

## 최신 문서인지 확인하기 {#check}

원본의 공개 선언이 바뀌면 **같은 생성 명령을 다시 실행**하세요. `build`는 저장된 문서를 읽습니다. 빌드 전에 문서가 최신인지 확인하려면 생성 명령에 `--check`를 붙입니다.

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --check
tora check
```

문서가 없거나 생성 결과와 다르면 첫 명령이 종료 코드 1을 반환합니다. 검사 중에는 파일을 만들거나 수정하지 않습니다. 두 번째 명령은 저장된 문서 전체를 검사해 다른 페이지가 변경된 API를 여전히 올바르게 가리키는지 확인합니다.

| 오류 문구 | 복구 방법 |
| --- | --- |
| `API documentation missing or out of date` | `--check`를 빼고 생성한 뒤 Markdown 변경분을 검토하세요. |
| `Refusing to overwrite` | 직접 편집한 페이지나 다른 경로에서 생성한 페이지를 보호합니다. 새 `--out` 경로로 생성해 두 파일을 비교하고 수동 설명은 별도 안내서에 옮기세요. |
| `No supported public API declarations or operations found` | 소스가 선언을 직접 내보내는지, 함수가 비공개로 표시됐는지, OpenAPI의 `paths`에 작업이 있는지 확인하세요. |
| `Duplicate operationId` | 같은 명세 안에서 각 작업의 `operationId`를 고유하게 바꾸고 관련 링크도 갱신하세요. |

## 입력 범위와 공개 전 확인 {#limits}

- 프로젝트 안의 일반 UTF-8 파일만 읽습니다. 외부 주소, 상위 경로, 심볼릭 링크, YAML 별칭은 허용하지 않습니다. 원본 코드를 실행하거나 모듈을 불러오지 않습니다.
- 입력은 1 MiB, 문서 본문과 색인은 합쳐서 2 MiB, 한 페이지는 최대 256개 섹션과 표 항목 4,096개입니다. 큰 API는 파일별로 나눠 주세요.
- 이 명령은 일부 선언과 명세를 추출합니다. 언어별 구문 검사와 OpenAPI 검증은 별도로 실행하세요. 공개 문서에 타입 리터럴, 열거 값, 주석, JSDoc 예제가 포함될 수 있으므로 배포 전 생성 결과를 검토하세요.
