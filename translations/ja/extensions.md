---
id: extensions
group: 自動化
order: 50
description: YAML からコマンドや設定の表を作り、ソースコードや OpenAPI の例を文書に取り込みます。配布ファイルのサイズとチェックサムもビルド時に検証できます。
aliases: [OpenAPI, スニペット, snippet, commands, settings, cURL, インストール, ダウンロード, チェックサム]
symbols:
  - { kind: directive, name: ":::commands", anchor: catalog }
  - { kind: directive, name: ":::settings", anchor: catalog }
  - { kind: directive, name: ":::install", anchor: install }
  - { kind: directive, name: ":::artifacts", anchor: artifacts }
  - { kind: directive, name: ":::snippet", anchor: snippet }
  - { kind: directive, name: ":::openapi", anchor: openapi }
---

# ファイルからの読み込み

`docs/guide.md` に `:::settings ./data/catalog.yml` と書くと、ビルド時に `docs/data/catalog.yml` から表が生成されます。ディレクティブは行頭から **1 行**で書き、前後に空行を入れます。コードブロックに入れると、ディレクティブ自体が読者に表示されます。

| 表示する内容 | ディレクティブ | 読み込むデータ |
| --- | --- | --- |
| [コマンドと設定の表](#catalog) | `:::commands`、`:::settings` | YAML または JSON |
| [インストールコマンド](#install) | `:::install` | パッケージ名、バージョン、ツールの一覧 |
| [ダウンロードリンクとチェックサム](#artifacts) | `:::artifacts` | 配布ファイルの一覧と実際のファイル |
| [コードブロック](#snippet) | `:::snippet` | `snippets/` 配下のソースファイル |
| [リクエストとレスポンス](#openapi) | `:::openapi` | OpenAPI 3.x 仕様書 |

## コマンドと設定の表 {#catalog}

ゲームプラグインのコマンドと設定を一つのファイルにまとめておくと、複数のページで同じ表を利用できます。次の例を Markdown ファイルと同じフォルダーに `catalog.yml` として保存します。

```yaml title="catalog.yml"
commands:
  - name: /home
    description: 登録した拠点に戻る
    permission: camp.home
    actor: プレイヤー
settings:
  - key: cooldown-seconds
    default: 30
    unit: 秒
    description: 帰還後にもう一度移動できるようになるまでの待ち時間
    restart: true
```

```md
## コマンド

:::commands ./catalog.yml

## 設定

:::settings ./catalog.yml
```

`tora check` で検証してから `tora dev` で表を確認します。`cooldown-seconds` 行の既定値は `30 秒` で、再起動の列には「**必要**」と表示されます。`restart` を `false` に変更すると「**不要**」に変わります。

- `commands` の各項目には、一意の `name` と動作を説明する `description` が必要です。`permission` と `actor` の列は、それぞれの値を指定した行が一つでもある場合に表示されます。
- `settings` の各項目には、一意の `key`、説明の `description`、既定値の `default`、再起動の要否を示す `restart` が必要です。`default` は文字列、数値、真偽値のいずれかです。`restart` には `true` または `false` を指定します。`unit` は省略できます。

## パッケージのインストールコマンド {#install}

対応するツールが一つだけなら、`packages.yml` に `version: 2`、`pip: demo-example`、`tools: [pip]` を 1 行ずつ書くだけです。複数のツールに対応する場合は、まず `tora.yml` にインストールツールの[選択軸](./choices.md#axes)を定義します。すでに `axes` がある場合は、その下に `tool` だけを追加します。

```yaml title="tora.yml"
axes:
  tool:
    label: インストールツール
    scope: block
    options:
      npm: { label: npm }
      pnpm: { label: pnpm }
      yarn: { label: Yarn }
      bun: { label: Bun }
      pip: { label: pip }
```

ページと同じフォルダーに `packages.yml` を作成し、`axis` に軸の名前を、`tools` にその軸のすべての選択肢の ID を指定します。両方のファイルに、実際に対応しているツールだけを残してください。

```yaml title="packages.yml"
axis: tool
version: 2
npm: '@example/demo'
pip: demo-example
tools: [npm, pnpm, yarn, bun, pip]
```

```md
:::install ./packages.yml
```

`npm` には npm、pnpm、Yarn、Bun で共通のパッケージ名を、`pip` には Python の配布パッケージ名を指定します。使うツールに必要な名前だけを記載してください。

| バージョン指定 | npm コマンドの引数 | pip コマンドの引数 |
| --- | --- | --- |
| `2` | `@example/demo@2` | `demo-example>=2,<3` |
| `2.4.1` | `@example/demo@2.4.1` | `demo-example==2.4.1` |

この設定で pnpm を選ぶと `pnpm add @example/demo@2`、pip を選ぶと `python -m pip install "demo-example>=2,<3"` が表示されます。ビルド時にパッケージをインストールしたり、レジストリに接続したりすることはありません。

ツールの選択肢を言語に応じて変えるには、[依存条件](./choices.md#depends)を使います。Python で pip のみを許可すると、インストールツールの選択欄は非表示になります。

## 配布ファイルの検証 {#artifacts}

配布ファイルの一覧を `docs/releases.yml` に作成し、`docs/cards/app-x64.txt` にショートカット `Ctrl+Tab` を保存します。以下の値は、末尾に改行を付けずに 8 バイトで保存した場合のものです。

```yaml title="releases.yml"
version: 1.0.0
artifacts:
  - os: Windows
    cpu: x64
    version: 1.0.0
    file: cards/app-x64.txt
    bytes: 8
    sha256: b14734c4517eda8eaca5534d1ad04d50fd7a509a5ecf05bb377a6b6eb50fb234
```

```md
:::artifacts ./releases.yml
```

`file` のパスは一覧ファイルのあるフォルダーを基準にします。対応形式は `.txt` と `.zip` です。個別のファイルのバージョンが最上位のバージョンと異なる場合や、実際のサイズやハッシュ値が一覧の記載と一致しない場合、ビルドは中断されます。

プロジェクトのルートで配布ファイルのサイズと SHA-256 を確認します。最初の値を `bytes` に、次の結果の 64 桁のハッシュ値を `sha256` に入力します。

```powershell title="PowerShell"
$file = Get-Item -LiteralPath ./docs/cards/app-x64.txt
$file.Length
(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
```

```sh title="Linux"
wc -c < docs/cards/app-x64.txt
sha256sum docs/cards/app-x64.txt
```

`size mismatch` と表示されたら、まず対象ファイルと改行を確認します。サイズが同じなのに `SHA-256 mismatch` が出る場合は、一覧を作成した時点とファイルの内容が異なります。配布する予定のバージョンであることを確認してから一覧を更新してください。

複数のファイルを提供するには、一覧の最上位に `axis: cpu` のように選択軸を指定します。各ファイルの `cpu` が選択肢の ID になります。別の ID を使う場合は各項目に `option` を、変更内容を添える場合は `notes` を追加します。OS ごとに選べる CPU は `tora.yml` の `when` で指定します。

読者は対象環境、バージョン、サイズ、SHA-256 を確認してから、ファイル名を押してダウンロードを開始できます。ブラウザーでオフラインヘルプを開いているときは、ローカルファイルがそのまま表示される場合があります。

## ソースコードの引用 {#snippet}

公開するサンプルは `snippets/` ディレクトリに保存します。次のように書くと、ファイルの拡張子に応じたコードブロックが表示されます。Tora はコードを実行せず、ファイル内のディレクティブも再処理しません。

```md
:::snippet ./snippets/sample-api.yml
```

以下は、このページが実際に読み込んだファイルです。

:::snippet ./snippets/sample-api.yml

[特定のメソッドだけを取り込んだり、変更前後を比較したり](./snippets.md#select)することもできます。

## OpenAPI 仕様書 {#openapi}

同じファイルを `:::openapi` に渡すと、パスごとにパラメーターの表、cURL リクエスト、レスポンス例が生成されます。読者が入力値を変更できるようにするには [API リクエストのプレビュー](./api-demo.md)を、操作ごとに型と必須フィールドを記載するには [API ドキュメントの自動生成](./reference.md)を使います。

```md
:::openapi ./snippets/sample-api.yml
```

:::openapi ./snippets/sample-api.yml

## 対応する入力と制限 {#limits}

- 参照できるのは、現在のページと同じフォルダーかその配下にあるファイルです。親フォルダーへのパス、外部 URL、ドキュメントのルート外を指すシンボリックリンクは使用できません。ディレクティブが直接読み込む設定ファイルとコード例の上限は、1 ファイルあたり 512 KiB です。
- 一覧、表、OpenAPI 仕様書には YAML または JSON を使います。コード例で使える拡張子は `js`、`mjs`、`ts`、`py`、`rs`、`go`、`java`、`cpp`、`c`、`cs`、`kt`、`swift`、`sh`、`ps1`、`lua`、`yml`、`yaml`、`json`、`toml`、`txt` です。
- OpenAPI 3.x の `paths` に操作とレスポンスを定義します。`$ref` は `#/components/responses/OK` のように**同じ仕様書内**の参照に限ります。パスとクエリにはパラメーターのサンプル値が反映されます。リクエスト本文とレスポンスには `application/json` の `example` または `examples` の最初の `value` が表示されます。
- cURL のホストは `example.invalid` に固定されます。仕様書に記載したサーバーのアドレス、ヘッダー、Cookie の値はコマンドに含まれません。ドキュメントに載せるサンプルには公開できる値だけを使ってください。

## エラーの発生箇所を特定する {#errors}

`docs/guide.md:12 settings ./data/catalog.yml` と表示されたら、まず `guide.md` の 12 行目でディレクティブとファイルパスを確認します。続く `settings[0]` は、`catalog.yml` の最初の設定項目を指しています。

| エラーメッセージ | 確認すること |
| --- | --- |
| `missing or duplicate name/key` | 同じ一覧で名前やキーが抜けている項目や、重複している項目がないか確認します。 |
| `expected boolean restart` | YAML の `"true"` から引用符を外し、`true` として保存します。 |
| `expected an axis for multiple options` | ツールや配布ファイルを複数列挙した場合は `axis` を指定し、各選択肢の ID と照合します。 |
| `expected a supported code file in snippets/` | ソースファイルが `snippets/` 配下にあり、拡張子が対応しているか確認します。 |
