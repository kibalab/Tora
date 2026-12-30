---
id: api-demo
group: コンテンツ機能
order: 47
description: OpenAPI の例から入力フォームを作ります。実際にリクエストを送らずに、入力値に応じて変わる cURL、JavaScript、Python のコードを確認できます。
aliases: [API, OpenAPI, HTTP, 模擬レスポンス, モック, mock, cURL, JavaScript, Python]
apiDemo: ./snippets/api-demo.yml
symbols:
  - { kind: setting, name: apiDemo, anchor: configure }
---

# API リクエストのプレビュー

[試してみる](#try)の「**プロジェクトにメモを追加**」で、`project` を `summer trip` に変更し、`notify` で `true` を選びます。生成されたコードの URL を見ると、空白が `%20` に変換され、末尾にクエリが付いています。

```text
https://example.invalid/projects/summer%20trip/notes?notify=true
```

入力値はこのタブでコードを生成するためだけに使います。実際のリクエストは送信されません。**模擬レスポンス**には仕様書に記載したサンプルが表示されます。入力値を変えても、レスポンスのステータスは自動で切り替わりません。

## ページにプレビューを追加する {#configure}

下の[サンプル仕様書](#spec)を `docs/snippets/api-demo.yml` として保存し、`docs/notes.md` を作成します。`apiDemo` には Markdown ファイルからの相対パスを指定します。同じフォルダーかその配下に、512 KiB 以下の OpenAPI 3.x 仕様書を YAML または JSON 形式で置いてください。

```md title="docs/notes.md"
---
apiDemo: ./snippets/api-demo.yml
---

# メモ API

プロジェクト名とメモのタイトルを入力すると、リクエストのコードを確認できます。
```

`tora check` を実行してから `tora dev` でページを開くと、`paths` に定義した操作ごとに入力フォームが本文の末尾に表示されます。この例の `operationId` は `addNote` です。検索欄で `addNote` を検索したり、別のページから `[メモを追加](./notes.md#kd-api-addNote)` でリンクしたりできます。

## 仕様書とフォームの対応 {#mapping}

| 仕様書の項目 | 画面に表示される内容 |
| --- | --- |
| `parameters` の `in: path` | `{project}` を置き換える値を入力する必須欄 |
| `parameters` の `in: query` | `notify` などのクエリパラメーター。任意の項目は空欄にすると URL から省かれます。 |
| `schema.enum` または `type: boolean` | 許可された値から一つを選ぶリスト |
| `requestBody.content.application/json` | 編集できる JSON。サンプルを省くと初期値は `{}` になります。 |
| `responses` | ステータスごとの説明と JSON の例。レスポンスが複数ある場合だけ選択欄が表示されます。 |

初期値は `example`、`examples` の最初の `value`、`schema.example` の順で探します。パスとクエリでは最後に `schema.default` も確認します。リクエストのコードには `servers`、ヘッダー、Cookie を含めません。下の例のように仕様書自体もコードブロックで公開する場合、読者にはファイル全体が見えます。公開できる値だけを記載してください。

## ビルドエラーを解消する {#errors}

| エラーメッセージ | 修正方法 |
| --- | --- |
| `missing parameter project` | `{project}` を使うパスか操作に `name: project` と `in: path` を指定します。 |
| `unsupported parameter type` | パスとクエリには `string`、`integer`、`number`、`boolean` のいずれかを使います。 |
| `expected a JSON body on a supported method` | 本文には `application/json` を指定します。GET と HEAD にはリクエスト本文を指定できません。 |
| `missing responses` | 操作に一つ以上のレスポンスを追加し、各ステータスに `description` を記載します。 |
| `expected a local $ref` | 参照先を同じ仕様書に移し、`#/components/…` の形式で参照します。 |

JavaScript が無効な場合は、3 言語の初期サンプルとすべてのレスポンスが展開されます。本文の好きな位置に固定のリクエスト例を載せるには、[OpenAPI 仕様書の読み込み](./extensions.md#openapi)を使います。

## サンプル仕様書 {#spec}

このページのプレビューは次のファイルから生成しています。サンプルデータを変更して再ビルドすると、コードとレスポンスの両方が更新されます。

:::snippet ./snippets/api-demo.yml

## 試してみる {#try}

1. **リクエスト本文**の `title` を変更し、cURL、JavaScript、Python の各タブに同じ内容が反映されることを確認します。**コードをコピー**を押すと、選択中のタブのコードだけがコピーされます。
2. **模擬レスポンス**で `201` を選ぶと作成したメモ、`404` を選ぶとプロジェクトが見つからない場合、`422` を選ぶとタイトルがない場合の応答を確認できます。
3. JSON の閉じ波括弧を消してみましょう。コードが非表示になり、コピーボタンが無効になります。**リセット**を押すと、入力値とレスポンスのステータスが初期状態に戻ります。
