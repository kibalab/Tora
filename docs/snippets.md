---
id: snippets
group: 자동화
order: 51
description: 게임의 셰이더와 스크립트에서 필요한 줄이나 메서드를 가져오고, 코드가 바뀌면 설명을 다시 검토할 수 있도록 설정합니다.
aliases: [snippet, HLSL, ShaderLab, "C#", "#region"]
symbols:
  - { kind: setting, name: snippetRoots, anchor: source }
  - { kind: setting, name: languages, anchor: languages }
---

# 소스 코드 가져오기

샘플 수의 최댓값을 4에서 8로 바꾸면 문서의 코드도 함께 갱신할 수 있습니다. `:::snippet`을 한 줄로 쓰고 앞뒤에 빈 줄을 두세요. 빌드할 때 해당 파일을 읽어 [코드 블록](./authoring.md#code)을 만듭니다.

## 소스 위치 정하기 {#source}

문서 옆의 `snippets/` 폴더에 파일을 두면 `:::snippet ./snippets/Frame.cs`로 불러올 수 있습니다. 여러 언어에서 같은 파일을 참조하려면 프로젝트의 `shared/snippets/`에 넣고 아래처럼 적으세요.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp
```

아래 예시는 실제로 위 파일의 `Frame.Clamp` 메서드를 읽은 결과입니다.

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp

기존 프로젝트에 `Assets/Scripts/Frame.cs`가 있다면 프로젝트 루트의 `tora.yml`에 폴더 이름을 등록하세요. 이때 `@game/Frame.cs`로 직접 참조할 수 있습니다.

```yaml title="tora.yml"
snippetRoots:
  game: Assets/Scripts
```

```md
:::snippet @game/Frame.cs region=Sampling
```

원본은 UTF-8 텍스트여야 하며 파일당 최대 512 KiB입니다. `../`와 절대 경로는 허용하지 않습니다. 사이트에는 선택한 부분만 들어갑니다. 비교용 코드와 주석도 공개되므로 범위를 확인하세요.

## 표시할 범위 고르기 {#select}

파일 경로 뒤에 공백을 넣고 다음 중 하나를 적으세요.

| 옵션 | 표시되는 부분 |
| --- | --- |
| `lines=2-4` | 2행부터 4행까지. 첫 줄은 1입니다. |
| `region=Sampling` | `#region Sampling`과 `#endregion` 사이. 공백이 있으면 `region="Frame size"`처럼 적습니다. |
| `class=Frame` | `Frame` 클래스 전체 |
| `method=Frame.Clamp` | `Frame` 클래스 안의 `Clamp` 메서드. `class=Frame method=Clamp`와 같습니다. |

클래스와 메서드는 C#처럼 중괄호를 사용하는 선언과 Python의 `class`, `def`에서 추출합니다. 같은 이름의 메서드가 여러 개이거나 선언을 찾지 못하면 빌드가 중단됩니다. 오버로드나 복잡한 매크로에는 영역 이름이나 줄 번호를 사용하세요.

## 변경 전후 비교하기 {#compare}

현재 파일을 먼저 쓰고 `compare`에 이전 파일을 지정하세요. 양쪽에 같은 범위 옵션을 적용합니다. `−`는 지운 줄, `+`는 추가한 줄입니다.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs
```

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs

## 설명이 오래되면 빌드 중단하기 {#review}

기본적으로 코드는 매번 최신 상태로 갱신됩니다. 코드 변경 시 설명도 검토해야 한다면 지시문에 `sha256=?`를 추가하고 `tora check`를 실행하세요. 처음에는 검사가 실패하면서 현재 범위의 해시를 알려 줍니다.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp sha256=?
```

설명과 코드를 대조한 뒤 `?`를 출력된 해시로 바꾸세요. 이후 같은 부분이 바뀌면 `check`와 `build`가 파일명, 지시문 행 번호, 새 해시를 알려 줍니다. 비교 모드에서는 현재 파일의 선택 범위만 검사합니다.

## 셰이더와 사용자 언어 {#languages}

`.shader`, `.hlsl`, `.cginc`, `.compute` 파일은 확장자로 알아봅니다. 이 예시는 `@shared/snippets/Frame.hlsl`에서 읽어 왔습니다.

:::snippet @shared/snippets/Frame.hlsl

직접 만든 언어라면 `tora.yml`에 아래처럼 확장자와 강조할 단어를 등록하세요. `.drawing` 파일과 언어 이름이 `draw`인 Markdown 코드 블록에 같은 색상이 적용됩니다. 주석과 문자열 안의 단어는 따로 강조하지 않습니다.

```yaml title="tora.yml"
languages:
  draw:
    extensions: [drawing]
    keywords: [rotate, paint]
    builtins: [mix]
    literals: [orange]
    lineComment: "#"
```

컴파일러나 추가 프로그램을 실행하지 않아 오프라인에서도 같은 코드가 보입니다.
