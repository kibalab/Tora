---
id: authoring
group: 자동화
order: 56
description: Markdown 코드 블록에 제목을 붙이고 특정 줄을 강조합니다. 정적 MDX 구성 요소를 사용하고 빌드 플러그인으로 본문을 변환하는 방법도 살펴봅니다.
aliases: [코드 블록, 줄 번호, 강조, 플러그인, MDX, Note, Key, transform]
symbols:
  - { kind: setting, name: "--mdx", anchor: mdx }
  - { kind: function, name: transform, anchor: build-plugin }
---

# 코드 표시와 빌드 확장

## 코드 제목과 강조할 줄 지정하기 {#code}

Markdown에서 여는 백틱 뒤에 언어를 적고 `title`과 줄 번호를 붙이세요. 줄 번호는 1부터 시작합니다. 아래 예시의 `{2,4-5}`는 2행, 4행, 5행을 강조합니다.

````md
```yaml title="capture.yml" {2,4-5}
capture:
  directory: Pictures
  format: png
  width: 1280
  height: 720
```
````

```yaml title="capture.yml" {2,4-5}
capture:
  directory: Pictures
  format: png
  width: 1280
  height: 720
```

**코드 더보기 → 줄 번호**를 눌러 강조된 행을 확인하세요. 줄 번호와 제목은 복사한 코드에 포함되지 않습니다. 13줄부터 접을 수 있고 23줄부터는 처음에 접혀 있습니다.

실제 파일의 내용을 그대로 보여 주려면 [코드 원문 가져오기](./extensions.md#snippet)를 사용하세요. 긴 코드를 분기마다 하나씩 넣을 때는 [조건별 본문](./choices.md#case)에서 언어를 고르게 할 수 있습니다.

## MDX의 정적 구성 요소 {#mdx}

`manual/docs/index.md`가 있는 프로젝트를 준비하세요. 다음 파일을 추가하고 첫 페이지에 `[단축키](./shortcuts.mdx)` 링크를 넣습니다.

```mdx title="manual/docs/shortcuts.mdx"
# 빠른 검색

<Note title="검색 단축키">

<Key>Ctrl+K</Key>를 누르면 검색창이 열립니다.

</Note>
```

정적 MDX 파서는 Tora에 포함되어 있습니다. `manual`의 상위 폴더에서 다음 명령을 실행하세요.

```sh
tora check manual --mdx
tora build manual --mdx
```

`manual/dist/shortcuts/index.html`에 **검색 단축키**가 제목인 인용문과 `Ctrl+K` 인라인 코드가 생깁니다. 독자의 브라우저에는 React나 MDX 모듈이 필요 없습니다.

| 구성 요소 | 작성 규칙 |
| --- | --- |
| `Note` | 별도 문단에 열고 닫습니다. 선택 속성 `title`에는 80자 이내의 글자·숫자·공백·마침표·밑줄·붙임표를 쓸 수 있습니다. |
| `Key` | 한 줄짜리 일반 텍스트만 넣습니다. 속성, 중첩 태그, 백틱은 허용하지 않습니다. |

`check`, `dev`, `edit`, `build`에 같은 `--mdx` 옵션을 전달하세요. 생략하면 `.mdx` 파일을 읽지 않아 그 파일을 가리키는 링크도 검사에 실패합니다. MDX 안에서 모듈을 가져오거나 JavaScript 표현식, 이벤트 속성, 등록되지 않은 태그를 쓰면 파일 이름과 행 번호가 오류에 표시됩니다.

## 빌드 확장 등록하기 {#build-plugin}

같은 자리표시자를 한국어와 영어에서 다르게 표시해 보겠습니다. `Tora` 소스 폴더 옆에 `manual-builder`를 만들고 그 안에 `manual/`과 다음 파일을 둡니다.

```yaml title="manual/tora.yml"
title: Light
locale: ko
locales:
  ko: { label: 한국어 }
  en: { label: English }
```

```md title="manual/docs/index.md"
# [[product]] 시작하기

설정에서 **저장 폴더**를 엽니다.
```

```md title="manual/translations/en/index.md"
# Getting started with [[product]]

Open **Save folder** in Settings.
```

```toml title="Cargo.toml"
[package]
name = "manual-builder"
version = "0.1.0"
edition = "2021"

[dependencies]
tora-core = { path = "../Tora/native/core" }
```

```rust title="src/main.rs"
use std::path::Path;
use tora_core::{build, BuildPlugin, Options};

fn main() -> Result<(), String> {
    let product = BuildPlugin::new("product-label", |source, doc| {
        let name = if doc.locale == "en" { "Light" } else { "빛" };
        Ok(source.replace("[[product]]", name))
    });
    let options = Options {
        plugins: vec![product],
        ..Default::default()
    };
    let site = build(Path::new("manual"), Path::new("manual/dist"), &options)?;
    for page in site.pages {
        println!("{}", page["url"]);
    }
    Ok(())
}
```

`manual-builder`에서 `cargo run`을 실행하세요. `manual/dist/index.html`의 첫 제목은 **빛 시작하기**, `manual/dist/en/index.html`은 **Getting started with Light**입니다. `replace`는 코드 블록 안의 문자열에도 적용됩니다.

## 변환 순서와 오류 {#transform}

1. Tora가 YAML 머리말을 본문에서 분리합니다. `Options`의 `mdx`가 `true`라면 정적 MDX 요소를 Markdown으로 변환합니다.
2. `plugins`에 등록한 순서대로 변환 함수를 실행합니다. 두 번째 인자에는 읽기 전용 프로젝트 상대 경로 `file`, 문서 ID `id`, 언어 `locale`, 문서판 `edition`이 들어 있습니다.
3. 결과에서 [파일 지시문](./extensions.md), [조건별 본문](./choices.md), Markdown을 처리합니다. 새로 만든 소제목과 링크도 검사와 검색에 포함됩니다.

변환 함수는 `Result<String, String>`을 반환합니다. 오류 메시지에 원본 파일과 행, 확장 ID가 표시됩니다. 중복된 ID는 사용할 수 없습니다. 확장 코드는 빌드 프로그램의 권한으로 실행되므로 신뢰하는 코드만 연결하세요. 이전 JavaScript 플러그인은 변환 함수를 Rust로 옮겨 등록하세요.
