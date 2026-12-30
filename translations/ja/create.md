---
id: create
group: はじめに
order: 14
description: tora create でアプリ、ゲームプラグイン、SDK 向けのテンプレートを選びます。既存の README とリンク先の Markdown や画像を取り込むこともできます。
aliases: [新規プロジェクト, セットアップウィザード, テンプレート, インポート, 移行, README]
symbols:
  - { kind: command, name: "tora create", anchor: wizard }
  - { kind: command, name: "tora init", anchor: init }
  - { kind: option, name: "--template", anchor: templates }
  - { kind: option, name: "--from", anchor: import }
  - { kind: option, name: "--wizard", anchor: automation }
  - { kind: option, name: "--yes", anchor: automation }
---

# プロジェクトを作成する

## ウィザードで始める {#wizard}

[Tora CLI](./cli.md#install) を準備し、ターミナルで文書の保存先となる親フォルダーに移動します。実行ファイルの場所に合わせて起動コマンドを選んでください。

| 実行する場所 | ウィザードの起動コマンド |
| --- | --- |
| `tora.exe` があるフォルダーで PowerShell を使う場合 | `.\tora.exe create` |
| `tora` があるフォルダーで macOS または Linux のターミナルを使う場合 | `./tora create` |
| `tora` コマンドを直接実行できるターミナル | `tora create` |

1. テンプレートの番号か名前を入力します。既存のドキュメントがある場合は **インポート**（가져오기）を選択して元のパスを入力します。
2. 新しいプロジェクトのフォルダー、サイト名、既定の言語を順に入力します。角括弧内の値を使う場合は Enter を押します。
3. パスを確認して Enter を押します。`n` を入力するとファイルを作成せずに終了します。

例えば **デスクトップアプリ**（데스크톱 앱）を選択し、ほかの項目を既定値のまま進めると、次の構成になります。`.gitignore` でビルド先の `/dist/` を Git の管理対象から外しています。

```text
manual/
├── .gitignore
├── tora.yml
└── docs/
    └── index.md
```

`manual/tora.yml` の `title` はサイト名、`manual/docs/index.md` の最初の `#` 見出しはページ名です。両方を書き換えてから、ウィザードを起動したフォルダーで次のコマンドを実行します。

```sh
tora check manual
tora dev manual
```

検証に成功すると `Tora · 1 pages checked` と表示されます。`dev` が表示したアドレスを開き、Windows を選んで x64 と ARM64 を切り替えてみてください。macOS では Universal しか選べないため、プロセッサーのメニューが消えます。この条件は `tora.yml` の[選択肢の設定](./choices.md)で変更できます。終了するには `Ctrl+C` を押します。

## テンプレートを選ぶ {#templates}

| 名前 | 生成される内容 | 選択肢と設定キー |
| --- | --- | --- |
| `plain` | 会議室の利用案内 1 ページ | なし |
| `web` | ワークスペースへの招待方法と `roles.md` の権限表 | メンバーまたは管理者 · `audience` |
| `desktop` | インストーラーの選び方と初回起動の手順 | OS · `os`、プロセッサー · `cpu` |
| `game` | 拠点に戻るコマンドと権限の設定 | プレイヤーまたはサーバー管理者 · `audience` |
| `sdk` | 未完了のタスクを表示するコード | JavaScript または Python · `example` |
| `interactive` | サンプル数と解像度を調整する実習 | 入力範囲と計算式 · `frame-inspector` |

`tora create lab --template interactive --locale ja` を実行すると、`lab/docs/index.md` に実習が、`lab/components/frame-inspector.yml` に入力設定が作成されます。`tora edit lab` で開くか、[同じ例をブラウザーで試してみてください](./studio.md#interactive)。

次の例では、`camp` フォルダーにゲームプラグインのドキュメントを作成し、言語を日本語に設定します。

```sh
tora create camp --template game --title "星空キャンプ" --locale ja
tora check camp
```

`camp/docs/index.md` で `/home` コマンドや `camp.home` 権限を変更したら、ファイル冒頭にある `symbols` の `name` も更新してください。[検索](./search.md)で新しい権限を選ぶと、サーバー管理者向けの権限設定が開くことを確認します。

`--locale ko` と `--locale ko-KR` では韓国語の本文が生成されます。`interactive` は `--locale ja` で日本語の実習も作れます。テンプレートに指定した言語の翻訳がない場合は英語が使われます。言語が 1 つしかないときは、言語メニューは表示されません。

## 既存の Markdown をインポートする {#import}

`handbook` のドキュメントを新しい `guide` フォルダーに取り込み、結果を確認します。

```sh
tora create guide --from ./handbook --title "チームガイド" --locale ja
tora dev guide
```

フォルダーを指定すると、サブフォルダー内の `.md` ファイルも取り込まれます。トップページは最上位の `index.md`、`README.md` の順に探します。どちらもなければ、フォルダー全体でページが 1 つだけあり、それが最上位にある場合に限り、そのページを使います。それ以外の場合は `docs/index.md` にページ一覧を作成します。

特定のファイルとそのリンク先だけを取り込むには、ファイルを指定してください。

```sh
tora create reference --from ./handbook/start.md
```

例えば、`start.md` に `[インストール](./setup/install.md)` があり、インストール手順から `[トップへ](../start.md)` で戻れる場合、取り込み結果は次のようになります。

| 元のファイル | コピー先 | リンクの扱い |
| --- | --- | --- |
| `handbook/start.md` | `reference/docs/index.md` | インストール手順へのリンクを維持 |
| `handbook/setup/install.md` | `reference/docs/setup/install.md` | 戻り先を `../index.md` に変更 |
| `handbook/draft.md` | コピーされない | 上記 2 ページからのリンクがないため |

元のファイルはそのまま残ります。ターミナルで取り込んだページ数（가져온 문서）と関連ファイル数（연결된 자료）を確認してから、`tora check reference` でリンクを検証してください。

- フォルダーを指定した場合はそのフォルダー内、ファイルを指定した場合はその親フォルダー内が対象です。範囲外のファイルも必要なら、共通の親フォルダーを指定してください。隠しパスと `node_modules` は探索の対象外です。シンボリックリンクがあると処理を中止します。
- 画像やページへのリンクには、拡張子を含むファイル名を指定します。外部サイトへのリンクはそのまま維持されます。外部画像は事前にドキュメントフォルダーへ保存し、相対パスで参照してください。
- 条件付きの本文がある Tora のページを移すときは、`--template desktop` のように同じ選択肢を持つテンプレートを指定できます。サイトの設定や、ほかの言語とバージョンのドキュメントは別途移してください。

## 既存のフォルダーに追加する・自動化する {#automation}

現在のフォルダーに `docs/` と `tora.yml` がなければ、ほかのファイルを変更せずに両方を追加できます。

```sh
tora create . --template sdk --title "My SDK" --locale en
```

| コマンド | 動作 |
| --- | --- |
| `tora create manual --template desktop --wizard` | テンプレートとフォルダーを固定し、名前と言語を尋ねます。 |
| `tora create manual --yes` | フォルダー名をタイトルにし、`plain` と `ko` を使います。 |
| `tora create manual --from ./handbook` | ドキュメントを取り込み、新しい設定ファイルを作成します。 |

`--template`、`--from`、`--title`、`--locale` のいずれかを指定すると、標準では質問が省略されます。`--yes` または `-y` は `--wizard` より優先されます。**質問を省略して作成先も指定しない場合は、現在のフォルダーにプロジェクトが作成されます。** 自動化スクリプトでは作成先を明示してください。

ファイルを書き込む前に、一時フォルダーでビルドとリンクの検証を行います。作成先に `docs/` または `tora.yml` があると処理を中止します。既存のドキュメントと統合するには、まず別のフォルダーに取り込んでから、必要なファイルだけを移してください。

## 空のページを 1 つ作る {#init}

```sh
tora init notes
```

`notes/docs/index.md` に見出しと短い案内だけのページを作成します。同じパスにファイルがある場合は処理を中止します。設定ファイルも作る場合は、最初から `tora init notes --wizard` を使ってください。すでに `init` を実行した場合は、`notes/tora.yml` を手作業で追加できます。

```yaml title="notes/tora.yml"
schema: 1
title: 運用記録
locale: ja
```

2 ページ目の追加と表示順の設定については、[ページと目次](./pages.md)をご覧ください。
