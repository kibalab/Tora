---
id: nav-tree
group: [ドキュメント構成, ページとナビゲーション]
order: 21
description: フォルダーからサイドバーに階層を作り、分類名や順序を変更し、ページを絞り込みます。
aliases: [サイドバー, 階層化, サブグループ, ツリー, 絞り込み]
---

# 階層型サイドバー

## フォルダーから目次を作る {#folders}

次のファイルを用意し、それぞれに `# RPC` などの見出しを書きます。特別な設定をしなくても、サイドバーの **developer → network** を開くと Variables と RPC が並びます。

```text
docs/
  index.md
  developer/
    network/
      variables.md
      rpc.md
    codec/
      shaders.md
```

各言語と各版の文書フォルダーを起点に目次を作ります。`slug` で URL を変更しても分類は変わりません。[エリアを分ける](./pages.md#areas)と、エリアごとに目次ができます。

## 1 ページの分類を変える {#groups}

ファイルを移動せずに分類を変えるには、ページの先頭にフロントマターを追加します。次の例では RPC だけを **Developer → Custom Network Behaviour** に移します。

```yaml title="docs/developer/network/rpc.md"
---
group: [Developer, Custom Network Behaviour]
---
```

`group: Developer` で 1 階層、`group: []` で最上位に表示します。名前を配列に並べると最大 32 階層まで指定できます。名前に含まれる `/` はそのまま表示されます。

## 複数のページをまとめて並べる {#tree}

ネットワークとコーデックのページをまとめて整理してみましょう。`pages` には [ページ ID](./pages.md#paths) と下位の分類を表示したい順に並べます。

```yaml title="docs/nav.yml"
- index
- title: Developer
  pages:
    - title: Custom Network Behaviour
      pages: [developer/network/variables, developer/network/rpc]
    - title: Custom Codec
      pages: [developer/codec/shaders]
```

一覧にあるページは `nav.yml` の指定が優先されます。省略したページは既存の分類と[表示順](./pages.md#nav)を引き継ぎます。同じ階層パスのページは最初のページの位置にまとまります。存在しない ID や重複する ID は検査で報告されます。
`.mdx` のページも ID で指定します。検査とビルドには [`--mdx`](./authoring.md#mdx) を付けてください。

## 目次でページを探す {#filter}

**ページを絞り込む** に `network rp` と入力します。上位の分類、タイトル、ID のどこかに両方の語が含まれるページが残ります。Editor のファイル一覧ではファイルパスで探せます。検索語を消すと、折りたたみ状態が元に戻ります。

分類名を選択すると、開閉できます。ページを開くと、そのページに至る階層が自動的に展開されます。ブラウザーでローカルストレージを無効にすると、次回の閲覧時に折りたたみ状態がリセットされることがあります。
