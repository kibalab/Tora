---
id: publish
group: 公開
order: 60
description: 多言語のドキュメントを旧版と一緒に静的サイトで公開し、アプリからオフラインヘルプの特定の節を開く方法を説明します。
aliases: [デプロイ, オフライン, アプリ内ヘルプ, 多言語, 翻訳, バージョン, 更新, ロールバック]
symbols:
  - {kind: command, name: "tora build", anchor: web}
  - {kind: file, name: "help-map.json", anchor: help}
  - {kind: setting, name: locales, anchor: versions}
  - {kind: setting, name: editions, anchor: versions}
help:
  guide.publish: web
  guide.offline: help
---

# Web サイトとオフラインヘルプの公開

## Web サイトを公開する {#web}

[最初の Wiki](./index.md#create) を作成した `manual` の親フォルダーで実行します。別の環境でビルドする場合も、同じ `tora.yml` と `docs/` を使います。画像、添付ファイル、翻訳、旧版、関連プロジェクトも元の相対パスに配置してください。

```sh
tora check manual
tora build manual
```

どちらのコマンドも対話入力は不要で、エラー時は 0 以外の終了コードを返します。両方が成功したら、**`manual/dist/` の中身だけ**を静的 Web サーバーに配置します。出力先は [`--out`](./cli.md#paths) で変更できます。

たとえば `https://docs.example.org/recorder/` で公開する場合は、サーバー上の `recorder/index.html` がトップページになります。公開 URL が固定の場合は設定に追加します。

```yaml title="manual/tora.yml に追加"
url: https://docs.example.org/recorder/
```

ビルドごとに URL が変わる場合は `tora build manual --url https://docs.example.org/recorder/` を使います。指定した URL はそのビルドにだけ適用され、`tora.yml` は変更されません。

Tora は `url` を基に正規 URL、各言語のページへのリンク、`sitemap.xml` を生成します。末尾の `/` も指定してください。ページや画像へのリンクには相対パスを使うため、ローカルのプレビューでも移動できます。

公開時は出力フォルダーごと入れ替えます。既存のファイルに上書きするだけでは、削除したページや古い検索インデックスがサーバーに残ることがあります。トップページと下層ページの URL をそれぞれ直接開き、存在しない URL で 404 が返ることも確認してください。

## Git から公開する {#git}

`tora.yml`、`docs/`、翻訳、サンプルのソースをコミットします。空のフォルダーで `tora create` を実行すると `dist/` は Git の対象から外れます。既存のリポジトリでは除外設定を確認してください。

- [GitHub Pages の設定例](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/pages.yml) を `.github/workflows/pages.yml` にコピーし、Settings → Pages で GitHub Actions を選びます。main にプッシュすると検査とサイト URL に合わせたビルドが行われます。
- CLI に PATH を通した Linux エージェントで [Jenkins の設定例](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/Jenkinsfile) を使います。検査後に `dist/` が保存されます。本番への反映は承認済みのジョブで実行してください。

ウェブとオフライン出力には `assets/tora-license.txt` を含めてください。[再配布について](https://github.com/kibalab/Tora/blob/v0.15.0/NOTICE.md)もご覧ください。

## 検索エンジンや AI ツールに文書を見つけてもらう {#seo}

タイトルには操作の対象を明記し、`description` にはそのページを読むと何ができるかを 1～2 文で書きます。省略すると、Tora はコードブロックや条件別の例を除き、最初の通常の段落から説明を取り出します。

```md title="manual/docs/export.md"
---
description: 録音データを WAV または MP3 形式で書き出し、保存先を選びます。
---
# 録音データを書き出す
```

`url` を設定してウェブ用にビルドすると、各ページの正規 URL と同じ版の翻訳へのリンクが HTML と `sitemap.xml` に記録されます。`llms.txt` には、対応する AI ツール向けに文書のリンクと概要を言語・版ごとにまとめます。オフラインヘルプにはこれらのファイルは含まれません。

- ドメイン直下で公開する場合、Tora はサイトマップの場所を記した `robots.txt` を生成します。既存のファイルがある場合は両方の内容を確認し、必要なルールを残してください。
- 上の例のようにサブディレクトリで公開する場合は、ホストの `/robots.txt` に `Sitemap: https://docs.example.org/recorder/sitemap.xml` を追加してください。
- 公開後はログアウトした状態でサイトマップと文書を開いてください。[Google Search Console](https://search.google.com/search-console/) で所有権を確認すると、サイトマップを送信し、URL 検査でインデックス登録状況を確認できます。

## アプリから特定の節を開く {#help}

録画アプリの **保存先** の横にあるヘルプボタンから、該当する説明を開けるようにします。ページに `help` を追加し、キーの値に節の固定 ID を指定します。

```md title="manual/docs/settings.md"
---
id: settings
help:
  settings.save.location: location
---

# 録画の設定

## 保存先 {#location}

保存先を変更しても、以前の録画は元のフォルダーに残ります。
```

```sh
tora build manual --target help --out help
```

`manual/help/` をフォルダーごとアプリに同梱します。既定の言語とバージョンだけを使い、上のキーを 1 件登録した場合、`help/help-map.json` は次のようになります。

```json
{
  "fallback": "index.html",
  "topics": {
    "settings.save.location": "settings/index.html#location"
  }
}
```

1. アプリで `help-map.json` を読み込み、`topics` から `settings.save.location` を探します。
2. キーがあれば対応するパスを、なければ `fallback` を開きます。どちらも JSON ファイルのあるフォルダーを基準とした相対パスです。
3. 配布前にネットワークを切断し、`help/index.html` を開いて検索とページ移動を確認します。アプリのファイルの開き方によっては、`#location` を URL のフラグメントとして別に渡す必要があります。

同じバージョン・言語の中でヘルプキーが重複しないようにしてください。ページを移動してもキーを維持すれば、アプリ側の呼び出しはそのまま使えます。[複数のプロジェクト](./projects.md#build)をまとめてビルドすると、各プロジェクトの出力フォルダーに個別のマップが作成されます。

## 翻訳と旧バージョン {#versions}

このガイドのバージョン ID は `0.15.0` です。現行版のパスの接頭辞は空なので、韓国語は `/docs/`、英語は `/docs/en/`、日本語は `/docs/ja/` で開けます。ページタイトルの上にバージョンが表示されます。同じページに複数のバージョンがある場合にだけ、切り替えメニューが表示されます。

初めてバージョン番号を付けるときは、このガイドのように対象の版に `storageId: current` を指定すると、既存のブックマークやチュートリアルの進捗を引き継げます。保存用の ID は版ごとに異なる必要があるため、次の版にはこの設定をコピーしないでください。

次の例では韓国語を既定の言語とし、2.x と 1.x を同時に公開します。`tora.yml` にすでに `locale` がある場合は、その値を変更してください。

```yaml title="manual/tora.yml"
locale: ko
locales:
  ko: { label: 한국어, prefix: "" }
  en: { label: English, prefix: en }
  ja: { label: 日本語, prefix: ja }
edition: v2
editions:
  v2: { label: "2.x", prefix: v2 }
  v1: { label: "1.x", prefix: v1 }
```

| トップページの原稿 | サイト内のパス | `settings.save.location` の参照キー |
| --- | --- | --- |
| `docs/index.md` | `/v2/` | `settings.save.location` |
| `translations/en/index.md` | `/v2/en/` | `v2/en/settings.save.location` |
| `translations/ja/index.md` | `/v2/ja/` | `v2/ja/settings.save.location` |
| `editions/v1/docs/index.md` | `/v1/` | `v1/ko/settings.save.location` |
| `editions/v1/translations/en/index.md` | `/v1/en/` | `v1/en/settings.save.location` |

各フォルダーの設定ページに同じ `help` 項目を定義すると、表のキーが生成されます。既定のバージョンに `prefix: v2` を指定したため、ルートの `index.html` から `v2/index.html` に転送されます。

- ファイル名が違っていても、翻訳先のページに原文と同じ `id` を設定すれば言語メニューで切り替えられます。
- 対応するページがない言語やバージョンはメニューに表示されません。翻訳が一部しかない場合、未翻訳のページは既定の言語の名前を添えて目次に表示されます。
- 節へのリンクを共有できるよう、翻訳先でも `{#location}` のようなアンカーを統一してください。
- 次のバージョンを作る前に、`docs/` と `translations/` を `editions/<旧バージョンのID>/` の下にコピーします。旧版のパスの接頭辞を指定し、`edition` を新版の ID に変更してから、最上位フォルダーの原稿を更新します。

## 既存プロジェクトを更新する {#upgrade}

1. 現在の `tora.yml`、原稿、CLI の実行ファイル、公開中の成果物をバックアップします。以前のサンプル専用ビルドコマンドを使っていた場合は、[プロジェクトを登録](./projects.md#config)してから `tora build` に切り替えます。
2. [新しい CLI](./cli.md#install) を準備し、ドキュメントプロジェクトのルートでバージョンを確認します。出力先には空のフォルダーを指定してください。

```sh
tora --version
tora check
tora build --out site-next
tora build --target help --out help-next
tora preview --out site-next
```

3. 更新前後の `pages.json` でページ ID とパスを比較し、`help-map.json` でアプリが使うキーを確認します。アプリから[チュートリアルのイベント](./tutorial.md#host)も試してください。
4. 確認が済んだら公開先を新しいフォルダーに切り替えます。問題があれば以前の出力に戻し、原稿と CLI の実行ファイルも同じ時点のものに復元します。

ブラウザーに保存したページやチュートリアルの進捗は、サイトのオリジンとプロジェクト ID を基に言語・バージョンごとに管理されます。ドメインや保存キーを変更しても、以前のデータは自動的には移行されません。
