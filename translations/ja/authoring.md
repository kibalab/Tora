---
id: authoring
group: 自動化
order: 56
description: Markdown のコードブロックにタイトルを付け、指定した行を強調します。静的な MDX コンポーネントの使い方と、ビルド時に本文を変換するプラグインの作り方も紹介します。
aliases: [コードブロック, 行番号, 強調表示, プラグイン, MDX, Note, Key, transform]
symbols:
  - { kind: setting, name: "--mdx", anchor: mdx }
  - { kind: function, name: transform, anchor: build-plugin }
---

# コード表示とビルドの拡張

## コードにタイトルを付けて行を強調する {#code}

Markdown の開始バッククォートに続けて、言語、`title`、行番号を指定します。行番号は 1 から数えます。次の例の `{2,4-5}` は 2 行目と 4～5 行目を強調します。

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

**コードのその他の操作 → 行番号** を選択し、強調された行を確認してください。コードをコピーしても行番号とタイトルは含まれません。13 行以上のコードは折りたたみが可能で、23 行以上の場合は最初から折りたたまれています。

ファイルの内容をそのまま表示するには[コードスニペットの読み込み](./extensions.md#snippet)を使います。言語ごとに長いコード例がある場合は、[条件による本文の切り替え](./choices.md#case)を使って読者が言語を選べるようにできます。

## MDX の静的コンポーネント {#mdx}

`manual/docs/index.md` があるプロジェクトを用意します。次のファイルを追加し、トップページから `[ショートカット](./shortcuts.mdx)` でリンクしてください。

```mdx title="manual/docs/shortcuts.mdx"
# クイック検索

<Note title="検索ショートカット">

<Key>Ctrl+K</Key> を押すと検索画面が開きます。

</Note>
```

Tora には静的 MDX パーサーが含まれます。`manual` の親フォルダーで次のコマンドを実行してください。

```sh
tora check manual --mdx
tora build manual --mdx
```

`manual/dist/shortcuts/index.html` に **検索ショートカット** というタイトルの引用ブロックができ、`Ctrl+K` はインラインコードとして表示されます。読者のブラウザーに React や MDX は不要です。

| コンポーネント | 記述ルール |
| --- | --- |
| `Note` | 開始タグと終了タグをそれぞれ独立した段落に置きます。省略可能な `title` 属性には、文字、数字、空白、ピリオド、アンダースコア、ハイフンを合わせて 80 文字まで使用できます。 |
| `Key` | 1 行のプレーンテキストだけを含めます。属性、タグの入れ子、バッククォートは使えません。 |

`check`、`dev`、`edit`、`build` のいずれにも `--mdx` を付けてください。省略すると `.mdx` ファイルが読み込まれず、そのファイルへのリンクの検査も失敗します。MDX でモジュールのインポート、JavaScript 式、イベント属性、未登録のタグを使うと、ファイル名と行番号を含むエラーが表示されます。

## ビルドプラグインを登録する {#build-plugin}

同じプレースホルダーから言語別の製品名を表示します。`Tora` ソースフォルダーの隣に `manual-builder` を作り、その中に `manual/` と次のファイルを配置してください。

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

`manual-builder` で `cargo run` を実行します。`manual/dist/index.html` の見出しは **빛 시작하기**、`manual/dist/en/index.html` の見出しは **Getting started with Light** になります。この例ではコードブロックの中も置換します。

## 変換の順序とエラー {#transform}

1. Tora は YAML ヘッダーと本文を分離します。`Options.mdx` が `true` なら静的 MDX 要素を Markdown に変換します。
2. `plugins` の登録順に変換関数を実行します。第 2 引数にはプロジェクトからの相対パス `file`、文書 ID `id`、言語 `locale`、版 `edition` が読み取り専用で渡されます。
3. [ファイル指示文](./extensions.md)、[条件付きの本文](./choices.md)、Markdown を処理します。変換で追加した見出しやリンクも検査と検索の対象です。

各関数は `Result<String, String>` を返します。エラーにはファイル名、行番号、プラグイン ID が表示されます。ID は重複できません。拡張はビルドプログラムの権限で動くため、信頼できるコードだけを登録してください。以前の JavaScript の変換関数は Rust に移植してから登録してください。
