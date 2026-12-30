---
id: overview
order: 1
group: はじめに
description: Tora（Toramaki）は、Markdown から検索機能付きの静的サイトとオフラインヘルプを作成する Wiki エンジンです。
aliases: [入門, クイックスタート, 最初のページ, Toramaki, ウィキ, Wiki]
help:
  guide.start: create
---

# Tora を使い始める

ゲームプラグインのコマンド一覧、アプリのインストール手順、ライブラリの API リファレンスなどを作成できます。プロジェクトフォルダーには、設定を記述する `tora.yml` と、Markdown ファイルや画像を置く `docs/` があります。原稿を直接編集し、同じ内容を Web とアプリの両方で使えます。

[CLI をインストール](./cli.md#install) · [README を取り込む](./create.md#import) · [Web エディターを開く](https://tora.kiba.red/studio/)

## Wiki を作る {#create}

画面録画アプリのヘルプを作ってみましょう。CLI をインストールしたら、ターミナルで次のコマンドを実行して `manual` フォルダーを作成し、ローカルエディターを起動します。

```sh
tora create manual --locale ja --title "録画アプリのヘルプ"
tora edit manual
```

ターミナルに表示された URL を開き、`docs/index.md` の内容を次の例に置き換えてください。

```md title="manual/docs/index.md"
# 録画ファイルを探す

## 保存先 {#location}

**設定 → 録画 → 保存フォルダーを開く** を選びます。
更新日時の新しい順に並べ替えると、直前の録画が先頭に表示されます。
```

変更は Markdown ファイルに自動保存されます。使い慣れたエディターで書く場合は、[`tora dev manual`](./editor.md#live) を実行すると、保存するたびにプレビューが更新されます。

## 検証してビルドする {#build}

自動保存が終わったら、ターミナルで `Ctrl+C` を押してエディターを終了します。`manual` フォルダーを作成した場所で次のコマンドを実行します。

```sh
tora check manual
tora build manual
tora preview manual
```

1. `check` は設定とページ間のリンクを検証します。
2. `build` は HTML、スタイルシート、検索インデックスを `manual/dist/` に出力します。
3. `preview` が表示した URL の末尾に `#location` を付けて開くと、**保存先** の節に移動します。

`Ctrl+C` でプレビューを終了します。サイトを更新するには、`manual/docs/` の原稿を編集して再度ビルドします。[Web に公開する](./publish.md#web)ときは、`manual/dist/` の中身だけをアップロードします。

## Wiki の使用例 {#examples}

:::directory

- [ゲームプラグインのコマンド一覧](./extensions.md#catalog) `/home` コマンドと実行権限 `camp.home` を YAML に定義し、複数のページで同じ表を使います。
- [デスクトップアプリのインストール手順](./choices.md?os=windows&cpu=arm64#installer) OS と CPU を切り替えると、対応するインストーラーのファイル名が表示されます。
- [API リクエストのプレビュー](./api-demo.md#try) リクエストを送信せずに、入力値に応じた cURL、JavaScript、Python のコードを確認できます。

## 次のステップ {#authoring}

- [ページを追加して目次を整える](./pages.md#add)
- [Mermaid でフローチャートを描く](./diagrams.md#flowchart)
- [OpenAPI 仕様書やソースコードから API ドキュメントを生成する](./reference.md#generate)
- [Reader にオフラインマニュアルを同梱する](./apps.md#reader)
