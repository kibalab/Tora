---
id: snippets
group: Automation
order: 51
description: Extract lines or methods from project scripts and shaders. Detect changes that require a documentation review.
aliases: [snippet, HLSL, ShaderLab, "C#", "#region"]
symbols:
  - { kind: setting, name: snippetRoots, anchor: source }
  - { kind: setting, name: languages, anchor: languages }
---

# Include source code

When the maximum sample count changes from 4 to 8, the code in the guide can update along with the implementation. Put `:::snippet` on a line of its own between blank lines. The build reads the file and creates a [code block](./authoring.md#code).

## Choose a source folder {#source}

Place an example in the `snippets/` folder next to your page and use `:::snippet ./snippets/Frame.cs`. To reuse one example across languages, put it in `shared/snippets/` at the project root and write the following directive.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp
```

Here is the actual `Frame.Clamp` method from that file.

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp

If `Assets/Scripts/Frame.cs` already exists in the project, register its folder in `tora.yml` at the root. You can then refer to the file as `@game/Frame.cs`.

```yaml title="tora.yml"
snippetRoots:
  game: Assets/Scripts
```

```md
:::snippet @game/Frame.cs region=Sampling
```

Use UTF-8 text files up to 512 KiB each. Absolute paths and `../` are rejected. Only the selected excerpt is included on the site. Review both versions and any comments before publishing.

## Choose an excerpt {#select}

Add a space after the path and choose one of the following selectors.

| Option | What appears |
| --- | --- |
| `lines=2-4` | Lines 2 through 4, counting from 1. |
| `region=Sampling` | Lines between `#region Sampling` and `#endregion`. Quote names with spaces, such as `region="Frame size"`. |
| `class=Frame` | The entire `Frame` class. |
| `method=Frame.Clamp` | The `Clamp` method of `Frame`. Equivalent to `class=Frame method=Clamp`. |

Class and method selectors work with brace-delimited declarations such as C# and with Python `class` and `def` suites. Missing or ambiguous names stop the build. Use named regions or line numbers for overloads and complex macros.

## Compare two versions {#compare}

Put the current file first. Set `compare` to the previous file. Both inputs use the same selector. A `−` marks a removed line and a `+` marks an added one.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs
```

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs

## Require review when code changes {#review}

By default, each build shows the current code. To require a review when the example changes, add `sha256=?` and run `tora check`. The first check fails and reports the current hash of the selected excerpt.

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp sha256=?
```

Compare the explanation with the code, then replace `?` with the reported hash. When that excerpt changes, both `check` and `build` report the file, directive line and new hash. In comparison mode the hash covers the excerpt in the current file.

## Highlight shaders and custom languages {#languages}

Tora recognizes `.shader`, `.hlsl`, `.cginc` and `.compute` files. This example comes from `@shared/snippets/Frame.hlsl`.

:::snippet @shared/snippets/Frame.hlsl

Register file extensions and highlighted words in `tora.yml`. The following definition applies to `.drawing` files and Markdown code fences marked `draw`. Words in comments and quoted strings keep the color of the surrounding text.

```yaml title="tora.yml"
languages:
  draw:
    extensions: [drawing]
    keywords: [rotate, paint]
    builtins: [mix]
    literals: [orange]
    lineComment: "#"
```

The same highlighting works offline without running a compiler or external program.
