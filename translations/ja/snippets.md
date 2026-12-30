---
id: snippets
group: 自動化
order: 51
description: スクリプトやシェーダーから必要な行やメソッドを抜き出し、説明の見直しが必要な変更を検出します。
aliases: [snippet, HLSL, ShaderLab, "C#", "#region"]
symbols:
  - { kind: setting, name: snippetRoots, anchor: source }
  - { kind: setting, name: languages, anchor: languages }
---

# ソースコードの引用

サンプル数の上限を 4 から 8 に変更すると、ガイドのコードも更新できます。`:::snippet` は前後に空行を入れ、1 行で記述します。ビルド時に元のファイルを読み、[コードブロック](./authoring.md#code)を生成します。

## ソースの場所を指定する {#source}

ページと同じ場所に `snippets/` フォルダーを作り、`:::snippet ./snippets/Frame.cs` と書きます。複数の言語で共通のファイルを使う場合は、プロジェクト直下の `shared/snippets/` に置き、次のように指定します。

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp
```

このファイルから実際に取り込んだ `Frame.Clamp` メソッドです。

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp

プロジェクトに `Assets/Scripts/Frame.cs` がある場合は、ルートの `tora.yml` にフォルダー名を登録します。`@game/Frame.cs` で直接参照できます。

```yaml title="tora.yml"
snippetRoots:
  game: Assets/Scripts
```

```md
:::snippet @game/Frame.cs region=Sampling
```

UTF-8 のテキストファイルを使います。上限は各 512 KiB です。絶対パスと `../` は使えません。サイトに含まれるのは選択した部分だけです。比較用コードやコメントも公開されるため、範囲を確認してください。

## 引用範囲を選ぶ {#select}

ファイル名の後にスペースを入れ、次のいずれかを指定します。

| オプション | 表示範囲 |
| --- | --- |
| `lines=2-4` | 2 行目から 4 行目まで。先頭行は 1 です。 |
| `region=Sampling` | `#region Sampling` と `#endregion` の間。空白を含む名前は `region="Frame size"` のように囲みます。 |
| `class=Frame` | `Frame` クラス全体。 |
| `method=Frame.Clamp` | `Frame` の `Clamp` メソッド。`class=Frame method=Clamp` と同じです。 |

C# のように波括弧を使う宣言や Python の `class`、`def` からクラスやメソッドを抽出します。名前が重複する場合や対象が見つからない場合はビルドを中断します。オーバーロードや複雑なマクロには領域名か行番号を使ってください。

## 変更前後を比較する {#compare}

現在のファイルを先に書き、`compare` に以前のファイルを指定します。両方に同じ範囲指定が適用されます。`−` は削除行、`+` は追加行です。

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs
```

:::snippet @shared/snippets/Frame.cs method=Frame.Clamp compare=@shared/snippets/Frame-before.cs

## コード変更時に説明の確認を求める {#review}

通常はビルドのたびに最新のコードが表示されます。変更時に説明を見直すには `sha256=?` を追加して `tora check` を実行します。初回の検査は失敗し、選択した範囲のハッシュが表示されます。

```md
:::snippet @shared/snippets/Frame.cs method=Frame.Clamp sha256=?
```

説明とコードを照合してから `?` を表示されたハッシュで置き換えます。以降、その範囲が変わると `check` と `build` がファイル名、指定行、新しいハッシュを表示します。比較時は現在のファイルの引用範囲だけを検査します。

## シェーダーと独自言語の強調表示 {#languages}

`.shader`、`.hlsl`、`.cginc`、`.compute` を拡張子で判定します。次の例は `@shared/snippets/Frame.hlsl` から取り込んでいます。

:::snippet @shared/snippets/Frame.hlsl

独自言語の拡張子と強調する語を `tora.yml` に登録します。次の設定は `.drawing` ファイルと `draw` を指定した Markdown コードブロックに適用されます。コメントや文字列内の語は元の色のまま表示されます。

```yaml title="tora.yml"
languages:
  draw:
    extensions: [drawing]
    keywords: [rotate, paint]
    builtins: [mix]
    literals: [orange]
    lineComment: "#"
```

コンパイラーや外部プログラムを起動しないため、オフラインでも同じ表示になります。
