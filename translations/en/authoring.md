---
id: authoring
group: Automation
order: 56
description: Add titles and line highlights to Markdown code blocks, use static MDX components and write a Tora plugin to transform text at build time.
aliases: [code block, line numbers, highlighting, plugins, MDX, Note, Key, transform]
symbols:
  - { kind: setting, name: "--mdx", anchor: mdx }
  - { kind: function, name: transform, anchor: build-plugin }
---

# Code formatting and build plugins

## Add a code title and highlight lines {#code}

After the opening backticks, write the language, `title` and line numbers. Number lines starting at 1. The `{2,4-5}` in this example highlights lines 2, 4 and 5.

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

Select **More code options → Line numbers** to check the highlighted lines. Copying the code leaves out the line numbers and title. You can collapse blocks of 13 lines or more. Blocks of 23 lines or more start collapsed.

To show the contents of a file verbatim, [include a code snippet](./extensions.md#snippet). If you have a long example for each programming language, use [conditional content](./choices.md#case) to let readers choose their language.

## Static MDX components {#mdx}

Start with a project that has `manual/docs/index.md`. Add the following file and link to it from the home page with `[Shortcuts](./shortcuts.mdx)`.

```mdx title="manual/docs/shortcuts.mdx"
# Quick search

<Note title="Search shortcut">

Press <Key>Ctrl+K</Key> to open search.

</Note>
```

Tora includes a static MDX parser. Run these commands from the directory containing `manual`.

```sh
tora check manual --mdx
tora build manual --mdx
```

Open `manual/dist/shortcuts/index.html`. You'll see a blockquote titled **Search shortcut** with `Ctrl+K` formatted as inline code. Readers can view it without React or MDX in their browser.

| Component | Rules |
| --- | --- |
| `Note` | Put the opening and closing tags in separate paragraphs. The optional `title` accepts up to 80 characters made up of letters, digits, spaces, periods, underscores and hyphens. |
| `Key` | Supply one line of plain text. Attributes, nested tags and backticks are unsupported. |

Pass `--mdx` to `check`, `dev`, `edit` and `build` consistently. Without it, Tora skips `.mdx` files and reports links to them as broken. If an MDX file contains a module import, JavaScript expression, event attribute or unregistered tag, the error includes the file name and line number.

## Register a build plugin {#build-plugin}

Use one placeholder for two product names. Create `manual-builder` next to the `Tora` checkout. Put `manual/` and the following files inside `manual-builder`.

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

Run `cargo run` in `manual-builder`. The main heading in `manual/dist/index.html` reads **빛 시작하기**, and the heading in `manual/dist/en/index.html` reads **Getting started with Light**. This example replaces text inside code blocks too.

## Transform order and errors {#transform}

1. Tora separates the YAML header from the body. Set `Options.mdx` to `true` to expand static MDX components before transforms run.
2. Each function in `plugins` receives the previous result and read-only context with the project-relative path `file`, document `id`, `locale` and `edition`.
3. Tora processes [file directives](./extensions.md), [conditional content](./choices.md) and Markdown. Generated headings and links are checked and indexed.

Return `Result<String, String>` from each transform. Errors identify the source file, line and plugin ID. IDs must be unique. Register only trusted code because transforms run with the privileges of the build program. Port existing JavaScript transforms to Rust before registering them.
