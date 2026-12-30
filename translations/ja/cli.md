---
id: cli
order: 12
group: はじめに
description: Tora CLI で Wiki の原稿を開き、設定とリンクを検証します。静的サイトをビルドしてブラウザーで確認できます。
aliases: [CLI, ターミナル, コマンドライン, ポート, インストール, ビルドエラー]
symbols:
  - { kind: command, name: "tora check", anchor: check }
  - { kind: command, name: "tora preview", anchor: commands }
  - { kind: option, name: "--port", anchor: port }
  - { kind: option, name: "--out", anchor: paths }
  - { kind: option, name: "--target", anchor: paths }
  - { kind: option, name: "--url", anchor: url }
---

# インストールとコマンド

## Tora をインストールする {#install}

[リリース](https://github.com/kibalab/Tora/releases/tag/v0.15.0) から OS に合う **Tora CLI** の ZIP を取得し、`SHA256SUMS` と照合して展開します。Apple Silicon では `chmod +x ./tora` の後に `./tora --version` を実行してください。

[ダウンロード](https://tora.kiba.red/downloads/?lang=ja)から **Tora Server** を入手し、プロジェクトの外に展開します。CLI と静的ファイル用のサーバーが同梱されています。CLI だけを使う場合はサーバーの起動は不要です。

- **Windows x64** では PowerShell で `.\tora.exe --version` を実行します。
- **Linux x64** では `chmod +x ./tora` で実行権限を付け、`./tora --version` を実行します。

実行ファイルのあるフォルダーを `PATH` に追加すると、プロジェクトのフォルダーで `tora` コマンドを使えます。新しいターミナルで確認してください。

```sh
tora --version
tora --help
```

## Wiki を編集してビルドする {#project}

`tora.yml` のあるフォルダーで `tora edit` を実行し、ターミナルに表示された URL を開きます。変更内容は `docs/` 内の Markdown ファイルに自動保存されます。

自動保存が終わったら `Ctrl+C` でエディターを終了し、同じフォルダーで次のコマンドを実行します。

```sh
tora check
tora build
tora preview
```

`check` で設定とページ間のリンクを検証し、`build` で `dist/` に[静的サイト](./publish.md#web)を生成します。`preview` が表示する URL を開いて結果を確認し、`Ctrl+C` で終了します。

## 目的別のコマンド {#commands}

以下の例は `manual/` の親フォルダーで実行します。

| 目的 | コマンド | 変更されるファイル |
| --- | --- | --- |
| [プロジェクトを作成する](./create.md) | `tora create manual` | `manual/tora.yml` と `manual/docs/` |
| 空のページから始める | `tora init manual` | `manual/docs/index.md` のみ |
| [ブラウザーで編集する](./editor.md) | `tora edit manual` | 保存したページと新規作成したファイル |
| 別のエディターで編集する | `tora dev manual` | 保存のたびに `manual/dist/` を更新 |
| 検証する | `tora check manual` | メモリ内で検証し、ファイルは書き込まない |
| Web サイトを生成する | `tora build manual` | `manual/dist/` を置き換え |
| ビルド結果を確認する | `tora preview manual` | 変更なし |
| [API ドキュメントを更新する](./reference.md) | `tora api manual --from spec.yml --out docs/api.md` | `manual/docs/api.md` |

`edit` はプレビューに一時フォルダーを使います。`dev` と `build` はどちらも既定で `dist/` に出力します。

## パスと出力形式 {#paths}

コマンドの後に `tora.yml` と `docs/` があるフォルダーを指定します。省略すると現在のフォルダーが使われます。`--out` に指定する相対パスの起点は、このプロジェクトフォルダーです。

```sh
tora build manual --out review
tora preview manual --out review
```

どちらのコマンドも `manual/review/` を使います。`preview` はビルド済みのファイルを表示するので、原稿を変更した場合は先に `build` を実行し直してください。

- Web サーバーで公開する場合は、既定の `--target web` を使います。各ディレクトリの `index.html` を返すサーバーが必要です。
- ダブルクリックで開くヘルプを作るには `--target help` を指定します。リンクに `index.html` まで含まれるため、オフラインでもページを移動できます。
- `.mdx` ファイルを使う場合は、[MDX の準備](./authoring.md#mdx)を済ませ、`dev`、`edit`、`check`、`build` のすべてに `--mdx` を付けてください。

## 公開 URL を指定する {#url}

同じ原稿を複数のサイトに公開する場合は、`--url` を付けると、そのコマンドに限り `tora.yml` の `url` を上書きできます。

```sh
tora check manual --url https://docs.example.org/recorder
tora build manual --url https://docs.example.org/recorder
```

末尾の `/` は自動的に補われます。上の例では `https://docs.example.org/recorder/` を基準に[正規 URL とサイトマップ](./publish.md#web)が生成されます。`--url` は Web 用の `check` と `build` でのみ使えます。

## 2 つのプロジェクトを同時に開く {#port}

ターミナルを 2 つ開き、最初のコマンドを実行したまま、別のポートで 2 番目のコマンドを実行します。

```sh title="ターミナル 1"
tora dev wiki --port 4173
```

```sh title="ターミナル 2"
tora edit wiki/plugins/map --port 4174
```

`EADDRINUSE` と表示されたら、`--port 0` を指定して実行し、ターミナルに表示されたアドレスを開きます。ローカルサーバーは `127.0.0.1` で接続を受け付けます。終了するときは各ターミナルで `Ctrl+C` を押してください。

## ビルドが止まったときは {#check}

まずエラーに表示されたファイル名と行番号を確認します。複数のプロジェクトをまとめている場合は、該当するページを修正してから、ルートで `tora check` を再実行してください。

| メッセージ | 対処方法 |
| --- | --- |
| `docs/index.md required` | コマンドに `docs` の親フォルダーを指定したか確認します。既定の言語とバージョンにトップページが必要です。 |
| `duplicate id or output` | 同じ言語とバージョン内で `id` や `slug` が重複していないか調べます。`guide.md` と `guide/index.md` も同じ URL になります。 |
| `Output overlaps source` | 出力先が原稿を含んでいるか、ドキュメントのツリー内にあります。`--out site` など、別の場所を指定します。 |
| `Refusing to replace unmarked directory` | 既存のフォルダーはそのまま残し、新しい出力先を指定します。`.tora-output` を手作業で追加すると、次のビルドで既存のファイルが削除されるおそれがあります。 |
| `Run build before preview` | `build` と `preview` でプロジェクトのパスと `--out` の指定をそろえます。 |

`check` では外部サイトの応答や、実際のアプリが送るイベントまでは検証できません。公開前に、外部リンクとアプリのヘルプキーを実際の環境で確認してください。
