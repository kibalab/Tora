---
id: choices
group: ドキュメント構成
order: 30
description: 読者が選んだ OS と CPU に合わせてインストール手順とファイル名を切り替えます。選択内容を反映したページへのリンクも作れます。
aliases: [選択, プラットフォーム, 選択肢, 環境, 条件, 読者, 分岐]
symbols:
  - { kind: setting, name: axes, anchor: axes }
  - { kind: directive, name: ":::choice", anchor: case }
  - { kind: directive, name: "::case", anchor: case }
  - { kind: setting, name: dependsOn, anchor: depends }
---

# 条件による本文の切り替え

このページの上部で **OS** を切り替えてみてください。Windows には 2 種類のインストーラーがあるため、アーキテクチャを選べます。macOS は 1 種類なのでファイル名だけが表示されます。

## インストーラーを選ぶ {#installer}

:::choice os required
::case windows
**設定 → システム → バージョン情報** でシステムの種類を確認し、下で x64 または ARM64 を選んでください。
::case macos
Intel 搭載 Mac と Apple シリコン搭載 Mac では同じ Universal インストーラーを使います。
:::

:::choice cpu required
::case x64
インストーラーは `Photo-Windows-x64.msi` です。
::case arm64
インストーラーは `Photo-Windows-arm64.msi` です。
::case universal
インストーラーは `Photo-macOS-universal.dmg` です。
:::

## 選択項目を定義する {#axes}

この例を自分のドキュメントで再現するには、`tora.yml` の `axes` に 2 つの項目を追加します。`os` と `cpu` は本文と URL で使う ID、`label` は読者に表示する名前です。

```yaml title="tora.yml"
axes:
  os:
    label: OS
    scope: page
    default: windows
    options:
      windows: { label: Windows }
      macos: { label: macOS }
  cpu:
    label: アーキテクチャ
    scope: block
    dependsOn: [os]
    options:
      x64: { label: x64, when: { os: windows } }
      arm64: { label: ARM64, when: { os: windows } }
      universal: { label: Universal, when: { os: macos } }
```

| 設定 | 選択欄の表示位置 |
| --- | --- |
| `scope: page` | この選択が必要なページのタイトルの下に 1 回だけ表示します。これが既定値です。 |
| `scope: block` | 該当するブロックの前に表示します。すべてのケースがコードブロック 1 つずつで構成されていれば、コードの上部に表示します。 |
| `scope: site` | `page` と同じく、選択が必要なページのタイトルの下に表示します。 |

選択を複数の場所で共有するには同じ ID を使います。あるブロックで選択すると、同じ ID を使う他のブロックも切り替わります。翻訳時には ID を維持し、`label: OS` に `labels: { en: Operating system }` のように表示名だけを追加できます。

## 条件ごとの内容を書く {#case}

次の内容を `docs/index.md` に保存してください。`:::choice` から閉じ記号の `:::` まで、各ディレクティブは行頭から書きます。共通の説明はブロックの外に置きます。

```md title="docs/index.md"
# 写真整理ツールのインストール

## インストーラーを選ぶ {#installer}

:::choice os required
::case windows
**設定 → システム → バージョン情報** でシステムの種類を確認し、下で x64 または ARM64 を選んでください。
::case macos
Intel 搭載 Mac と Apple シリコン搭載 Mac では同じ Universal インストーラーを使います。
:::

:::choice cpu required
::case x64
インストーラーは `Photo-Windows-x64.msi` です。
::case arm64
インストーラーは `Photo-Windows-arm64.msi` です。
::case universal
インストーラーは `Photo-macOS-universal.dmg` です。
:::
```

`required` を付けると、`options` に登録したすべての ID に対応する `::case` が必要になります。一部の OS だけに該当する注意事項は `required` を省略し、必要なケースだけを書いてください。選択内容に一致するケースがないときは何も表示されません。

## 親の選択に応じて選択肢を絞る {#depends}

`dependsOn: [os]` を指定すると、OS を決めた後にアーキテクチャを選べます。各選択肢の `when` に親の ID と許可する値を指定します。Windows と Linux で同じ選択肢を使うには、まず `os.options` に `linux` を追加し、`when: { os: [windows, linux] }` と指定してください。`os required` のブロックにも `::case linux` が必要です。

この例で Windows の ARM64 を選んでから macOS に切り替えると、Universal だけが残ります。Windows に戻すと、先ほどの ARM64 が復元されます。選択履歴はプロジェクト ID と親の選択値ごとにブラウザーに保存されます。

## 選択内容を含むリンクを作る {#link}

[Windows ARM64 のインストール手順](?os=windows&cpu=arm64#installer)を開き、上の例のファイル名を確認してください。別のページから先ほど作ったページにリンクする場合は、次のように書きます。

```md
[Windows ARM64 のインストール手順](./index.md?os=windows&cpu=arm64#installer)
```

URL の指定値、保存した値、`default`、最初の選択肢の順に、現在の条件で使える値を探します。必須項目の指定が `?os=macos&cpu=x64` のように矛盾している場合は、選び直すよう案内が表示されます。

特定の条件でのみ表示する見出しは、該当する `::case` 内に置き、`{#setup}` のような固有の ID を付けてください。その見出しへの Markdown リンクには、ビルド時に必要な条件が自動で追加されます。[検索結果](./search.md#scope)にも同じ条件が適用されます。

## 選択欄が表示されない場合 {#troubleshooting}

- 現在の条件で選択肢が 1 つだけになっていないか確認してください。複数あっても、すべてのケースの本文が同じ場合は 1 つにまとめて表示されます。
- `unknown or duplicate case` が表示されたら、選択肢の ID を正しく使っているか、同じブロック内で ID が重複していないか確認してください。
- `nested choice` が表示されたら、内側のブロックを外に出し、`dependsOn` と `when` で関係を指定してください。

JavaScript を無効にすると、すべてのケースが名前とともに表示されます。非表示の説明も HTML と検索インデックスに含まれるため、管理者専用のキーや非公開情報は記載しないでください。
