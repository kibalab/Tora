---
id: api-demo
group: 본문 기능
order: 47
description: OpenAPI 예제로 입력 폼을 만듭니다. 실제 요청을 보내지 않고도 입력값에 따라 달라지는 cURL, JavaScript, Python 코드를 확인하세요.
aliases: [API, OpenAPI, HTTP, 모의 응답, mock, cURL, JavaScript, Python]
apiDemo: ./snippets/api-demo.yml
symbols:
  - { kind: setting, name: apiDemo, anchor: configure }
---

# API 요청 미리보기

[직접 바꿔 보기](#try)의 **프로젝트에 메모 추가**에서 `project`를 `summer trip`으로 바꾸고 `notify`를 `true`로 고르세요. 생성된 코드의 요청 주소에서 공백이 `%20`으로 바뀌고 쿼리가 붙습니다.

```text
https://example.invalid/projects/summer%20trip/notes?notify=true
```

입력값은 현재 탭에서 코드 생성에만 쓰입니다. Tora는 요청을 전송하지 않습니다. **모의 응답**에는 명세에 저장한 결과가 표시되며 입력한 내용에 따라 상태가 자동으로 바뀌지 않습니다.

## 문서에 추가하기 {#configure}

아래 [예제 명세](#spec)를 `docs/snippets/api-demo.yml`로 저장하고 `docs/notes.md`를 만드세요. `apiDemo`는 Markdown 파일 기준의 상대 경로입니다. 파일은 같은 폴더나 그 아래에 둔 512 KiB 이하의 OpenAPI 3.x YAML 또는 JSON이어야 합니다.

```md title="docs/notes.md"
---
apiDemo: ./snippets/api-demo.yml
---

# 메모 API

프로젝트 이름과 메모 제목을 입력하면 요청 코드를 확인할 수 있습니다.
```

`tora check` 후 `tora dev`로 문서를 열면 본문 끝에 `paths`의 작업별 입력 폼이 붙습니다. 이 명세의 `operationId`는 `addNote`입니다. 검색창에서 `addNote`를 찾거나 다른 문서에서 `[메모 추가](./notes.md#kd-api-addNote)`로 연결할 수 있습니다.

## 명세와 화면 연결하기 {#mapping}

| 명세의 위치 | 화면에 표시되는 값 |
| --- | --- |
| `parameters`의 `in: path` | `{project}`를 대체하는 필수 입력칸 |
| `parameters`의 `in: query` | `notify` 같은 쿼리 값. 선택 입력을 비우면 URL에서 빠집니다. |
| `schema.enum` 또는 `type: boolean` | 허용된 값 중 하나를 고르는 목록 |
| `requestBody.content.application/json` | 편집할 수 있는 JSON. 예시를 생략하면 `{}`로 시작합니다. |
| `responses` | 상태별 설명과 JSON 예시. 응답이 둘 이상일 때만 선택기가 생깁니다. |

초기값은 `example`, `examples`의 첫 번째 `value`, `schema.example` 순으로 찾습니다. 경로와 쿼리에는 그다음으로 `schema.default`도 사용합니다. `servers`, 헤더와 쿠키는 요청 코드에 넣지 않습니다. 아래처럼 원본 명세도 코드 블록으로 공개한다면 명세 전체가 독자에게 보이므로 공개할 값만 넣으세요.

## 빌드 오류 고치기 {#errors}

| 오류 문구 | 수정할 항목 |
| --- | --- |
| `missing parameter project` | `{project}`를 쓰는 경로나 작업에 `name: project`, `in: path`를 선언합니다. |
| `unsupported parameter type` | 경로와 쿼리에는 `string`, `integer`, `number`, `boolean`만 씁니다. |
| `expected a JSON body on a supported method` | 본문을 쓸 때는 `application/json`을 선언합니다. GET과 HEAD에는 요청 본문을 지정할 수 없습니다. |
| `missing responses` | 작업에 응답을 하나 이상 추가하고 각 상태에 `description`을 씁니다. |
| `expected a local $ref` | 참조 대상을 같은 명세로 옮기고 `#/components/…` 형식으로 연결합니다. |

JavaScript가 꺼져 있으면 세 언어의 기본 예시와 모든 응답을 펼쳐 보여 줍니다. 원하는 문단에 고정된 요청 예시를 넣으려면 [OpenAPI 명세 가져오기](./extensions.md#openapi)를 사용하세요.

## 예제 명세 {#spec}

이 화면은 다음 파일을 읽어 생성합니다. 예시 데이터를 변경하고 문서를 다시 빌드하면 코드와 응답이 함께 갱신됩니다.

:::snippet ./snippets/api-demo.yml

## 직접 바꿔 보기 {#try}

1. **요청 본문**의 `title`을 바꾸고 cURL, JavaScript, Python 탭에서 같은 내용이 반영되는지 확인하세요. **코드 복사**는 선택한 탭의 코드만 복사합니다.
2. **모의 응답**에서 `201`, `404`, `422`를 선택하면 각각 생성한 메모, 프로젝트를 찾지 못한 경우, 제목을 빠뜨린 경우의 응답을 볼 수 있습니다.
3. JSON의 닫는 중괄호를 지워 보세요. 코드는 숨겨지고 복사 버튼이 비활성화됩니다. **초기화**를 누르면 입력값과 응답 상태가 처음으로 돌아갑니다.
