---
id: pages
group: [ドキュメント構成, ページとナビゲーション]
order: 20
description: Markdown のページを追加し、目次の順序を決めて Wiki と開発者向け文書の目次を分けます。ファイルを移動した後も既存のリンクが使えるように設定できます。
aliases: [ナビゲーション, ページの順序, フロントマター, セクション ID, ファイルの移動, ロゴ]
symbols:
  - { kind: setting, name: sidebar, anchor: add }
  - { kind: setting, name: toc, anchor: add }
  - { kind: setting, name: slug, anchor: paths }
  - { kind: setting, name: redirects, anchor: paths }
  - { kind: setting, name: nav.yml, anchor: nav }
  - { kind: setting, name: docsLabel, anchor: label }
  - { kind: setting, name: logo, anchor: logo }
  - { kind: setting, name: areas, anchor: areas }
  - { kind: directive, name: ":::directory", anchor: directory }
---

# ページと目次

## ページを追加する {#add}

トップページは `docs/index.md` です。同じフォルダーに `install.md` を追加すると、既定では `/install/` で開けます。次の例で 2 行の `---` に挟まれた部分を YAML フロントマターと呼びます。

```md title="docs/install.md"
---
id: install
group: 使い方
order: 10
description: スクリーンショットの既定の保存先を指定します。
---

# インストールと設定

## 既定のフォルダー {#location}

**設定 → 保存** でフォルダーを選んでください。
```

- ページタイトルは `#` の見出しで 1 回だけ指定します。フロントマターの `title` が優先されるので、指定した場合は本文の `#` を省略できます。
- ページ内の目次には `##` と `###` の見出しが表示されます。さらに下位の見出しにもリンクできます。
- このページでサイドバーを隠すには、フロントマターに `sidebar: false` を追加します。ページ内の目次だけを隠すには `toc: false` を指定します。
- `{#location}` はセクションの固定 ID です。見出しを変更しても `#location` へのリンクを維持できるように、ID はそのままにしてください。同じページ内で ID を重複させたり、予約済みの `kd-` で始まる ID を指定したりすることはできません。

## ページやファイルにリンクする {#links}

`docs/index.md` から、新しいページの **既定のフォルダー** セクションにリンクします。

```md title="docs/index.md"
[保存先のフォルダーを変更する](./install.md#location)
```

リンクには現在の Markdown ファイルからの相対パスを使います。たとえば `docs/usage/export.md` からは `../install.md#location` と指定します。ビルド時に、ウェブと[オフラインヘルプ](./publish.md#help)のそれぞれに適した URL に変換されます。

画像と添付ファイルは、現在の言語とバージョンのドキュメントフォルダーに置いてください。次の例では `docs/images/location.png` と `docs/files/keys.pdf` を使います。リンクのタイトルに `"download"` を指定すると、元のファイル名でダウンロードするようブラウザーに要求します。

```md title="docs/install.md"
![保存先を指定するメニュー](./images/location.png)
[ショートカット一覧をダウンロード](./files/keys.pdf "download")
```

`check` は内部のページ、セクション、添付ファイルへのリンクを検査します。外部サイトに接続できるかどうかは検査しません。画像にはローカルファイルのみ使用できます。

## URL とページ ID を維持する {#paths}

`id` は翻訳や別バージョン、目次で同じページを識別するために使います。`slug` は出力先のパスを決めます。どちらも省略すると、`docs/` からの相対パスから拡張子を除いた値になります。

| Markdown ファイル | 既定の ID | 既定のウェブ URL |
| --- | --- | --- |
| `docs/index.md` | `index` | `/` |
| `docs/usage/index.md` | `usage/index` | `/usage/` |
| `docs/usage/export.md` | `usage/export` | `/usage/export/` |

`install.md` を `docs/usage/setup.md` に移動した後も `/install/` を使うには、フロントマターに両方の値を明記します。このファイルを指す Markdown リンクも、新しい場所に合わせて更新してください。

```yaml title="docs/usage/setup.md のフロントマター"
id: install
slug: install
```

以前の URL から新しい URL に転送する場合は、`id: install` だけを残して `slug` を省略します。次の設定では、既定の言語とバージョンから ID が `install` のページを探し、`/install/` から `/usage/setup/` へ転送する HTML ファイルを生成します。左側に以前のパス、右側にページ ID を記述します。

```yaml title="tora.yml"
redirects:
  install: install
```

すでにページがある URL にリダイレクトを設定すると、`invalid redirect` エラーが発生します。また、`docs/usage.md` と `docs/usage/index.md` は既定の URL が同じになるので、どちらかの `slug` を変更してください。

## 目次の順序を決める {#nav}

`order` の値が小さいページから順に並びます。既定値は `docs/index.md` が 0、それ以外は 100 です。同じ値のページは出力パス順になります。`group` が同じページは最初のページの位置にまとまります。下位の分類を作る方法は[階層型サイドバー](./nav-tree.md#groups)を参照してください。

ページ数が増えたら、ドキュメントフォルダーの `nav.yml` にグループと順序をまとめて指定できます。次の例では、トップページの ID は `index`、インストールページの ID は `install` です。

```yaml title="docs/nav.yml"
- title: はじめに
  pages: [index, install]
```

`pages` にページ ID を列挙します。記載順に 0 から番号が付き、一覧にないページは元の `group` と `order` を維持します。一覧から外してもページは公開されます。順序をすべて管理する場合は全 ID を記載してください。翻訳版では各言語のフォルダーに専用の `nav.yml` を置きます。

## ドキュメントの種類を表示する {#label}

`docsLabel` には製品名の横に表示する短い説明を指定します。複数の言語を登録している場合は `docsLabel: { ja: ユーザーマニュアル, en: User manual }` のように言語別に設定できます。指定のない言語では説明を省略します。

```yaml title="tora.yml"
title: キャプチャツール
docsLabel: ユーザーマニュアル
```

## ロゴを追加する {#logo}

プロジェクト内に `images/capture.svg` を置き、`tora.yml` からの相対パスを指定してください。製品名の横とブラウザーのタブに同じアイコンが表示されます。SVG、PNG、JPG、WebP に対応しており、オフラインヘルプにも画像が含まれます。

```yaml title="tora.yml"
title: キャプチャツール
logo: images/capture.svg
```

このガイドの **TORA** ロゴには組み込みの `logo: tora` を使っています。画像ファイルは不要で、テーマに合わせて色が変わります。ロゴの横では製品名を省略し、ブラウザーのタブとホームリンクのアクセシブルネームには `title` を使います。

## ウィキと開発者ガイドを分ける {#areas}

同じ製品のウィキと開発者ガイドで **検索と保存したページを共有する** 場合は、`areas` で目次を分けます。ロゴ、言語、検索範囲を個別に設定する場合は、[複数のプロジェクト](./projects.md)を参照してください。

既存の `docs/index.md` に加えて `docs/developer/index.md` を作成し、`# 開発者ガイド` と記入します。両方のファイルで既定の ID を使っていれば、次の設定で **ウィキ** と **開発者ガイド** のタブが表示されます。

```yaml title="tora.yml"
areas:
  - home: index
    label: ウィキ
    labels: { en: Wiki }
  - home: developer/index
    label: 開発者ガイド
    labels: { en: Developer guide }
    folders: [developer, api]
```

- 最初のエリアでは `folders` を省略します。他のエリアに割り当てていないページがすべてここに入ります。
- 2 番目以降のエリアには、ドキュメントフォルダー直下のフォルダー名を指定します。この例では `docs/developer/` と `docs/api/` のページが目次を共有します。同じフォルダーを複数のエリアに割り当てることはできません。
- `home` はタブを選んだときに開く **ページ ID** です。`Missing area home` が表示されたら、その言語とバージョンの対象エリアに指定 ID のページがあるか確認してください。エリアが 1 つしかない言語やバージョンではタブが非表示になります。

## リンク一覧を作る {#directory}

`:::directory` の後に箇条書きを書きます。各項目はリンク 1 件で始め、短い説明を続けます。説明には画像や別のリンクを入れないでください。リストの後は通常の段落に戻るため、閉じ記号は不要です。

```md title="docs/index.md"
:::directory

- [インストールと設定](./install.md) インストール後の保存先を確認します。
- [保存先](./install.md#location) 既定のフォルダーを変更します。
```

## ページやセクションを保存する {#save}

**その他 → ページを保存** で現在のページを保存します。見出しの横のブックマークを押すと、そのセクションだけを保存できます。**その他 → 保存したページ** から項目を開くと、保存時の [OS などの選択内容](./choices.md)も復元されます。保存したページはこのブラウザー内で、プロジェクト、言語、バージョンごとに管理されます。
