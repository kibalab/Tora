---
id: reference
group: 自動化
order: 52
description: tora api で OpenAPI 仕様書や JavaScript、TypeScript、Python のソースから Markdown 形式の API ドキュメントを生成し、ビルド前に更新漏れを検出します。
aliases: [API ドキュメント, 自動生成, OpenAPI, TypeScript, JavaScript, JSDoc, Python, docstring]
symbols:
  - { kind: command, name: "tora api", anchor: generate }
  - { kind: command, name: "tora api --watch", anchor: watch }
  - { kind: command, name: "tora api --check", anchor: check }
---

# API ドキュメントの自動生成

`tora api` は 1 つの仕様書またはソースファイルから Markdown ページを 1 つ生成します。生成したページは **API** グループに入り、通常のページと同様にリンクや検索ができます。

| 必要なもの | 方法 |
| --- | --- |
| HTTP パス、パラメーター、レスポンスのフィールド | [OpenAPI](#openapi) 仕様書から生成 |
| 関数やクラスの宣言とコメント | [JavaScript・TypeScript](#typescript) または [Python](#python) から生成 |
| 既存のページに固定のリクエスト例とレスポンス例を掲載 | [`:::openapi` ディレクティブ](./extensions.md#openapi)を使用 |
| 入力に応じて変わるリクエストコード | [`apiDemo`](./api-demo.md#configure) を設定 |

## 最初のページを生成する {#generate}

後述の [OpenAPI 仕様書](#openapi)を、既存の Tora プロジェクトのルートに `notes.yml` として保存します。`docs/index.md` がなければ、先に[プロジェクトを作成](./create.md)してください。

```sh
tora api --from notes.yml --out docs/reference/notes.md
tora api --from notes.yml --out docs/reference/notes.md --check
tora check
```

最初のコマンドは `docs/reference/` がなければフォルダーも作成します。2 つ目のコマンドは出力が入力元と一致するか検査します。初回は次の 2 行が順に表示されます。

```text
Tora · API generated · docs/reference/notes.md
Tora · API up to date · docs/reference/notes.md
```

`tora dev` を実行し、`readNote` を検索すると `GET /notes/{id}` に移動できます。`docs/index.md` からリンクするには次の記述を追加します。

```md
[メモの読み取り](./reference/notes.md#api-readnote)
[メモのフィールド](./reference/notes.md#api-note)
```

## パスと言語 {#paths}

親フォルダーから実行する場合は `tora api ./manual --from notes.yml --out docs/reference/notes.md` のようにプロジェクトを指定します。`--from` と `--out` はどちらも `manual/` からの相対パスです。バージョンと言語ごとに設定した場所に Markdown を生成してください。

| 対象 | `--out` のパスの例 |
| --- | --- |
| 既定のドキュメント | `docs/reference/notes.md` |
| 英語版 | `translations/en/reference/notes.md` |
| 旧バージョン `v1` | `editions/v1/docs/reference/notes.md` |
| 旧バージョンの英語版 | `editions/v1/translations/en/reference/notes.md` |

ドキュメントの言語が韓国語または未指定の場合、生成される表の見出しは韓国語になります。日本語を含むその他の言語では英語になります。入力元の説明文はそのまま掲載されます。

## OpenAPI 仕様書 {#openapi}

OpenAPI 3.x の JSON または YAML ファイルから `paths` を読み取ります。パスと操作に同じ位置、同じ名前のパラメーターがあれば、操作側の説明を優先します。リクエストとレスポンスのコンテンツタイプ、ステータスコード、必須フィールド、配列、ネストしたオブジェクトを表にまとめます。

`$ref` で参照できるのは同一ファイル内の定義だけです。次の例ではレスポンスが `Note` を参照しているため、スキーマのセクションが個別に生成されます。スキーマが自分自身を参照している場合も、表示は 1 回だけです。

```yaml title="notes.yml"
openapi: 3.1.0
info: { title: Notes, version: "1.0" }
paths:
  /notes/{id}:
    get:
      operationId: readNote
      summary: メモを 1 件取得
      parameters:
        - name: id
          in: path
          required: true
          schema: { type: string }
      responses:
        "200":
          description: 取得したメモ
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Note" }
components:
  schemas:
    Note:
      type: object
      required: [title]
      properties:
        title: { type: string, description: メモのタイトル }
```

この例の `readNote` は操作の検索語とセクション ID `api-readnote` を決定します。`summary` だけを変更しても ID は変わりません。`Note` は `api-note` に別の表として表示され、`title` 行は必須の文字列になります。サーバーの URL やレスポンスの `example` の値は生成ページに含まれません。

## JavaScript と TypeScript {#typescript}

```ts title="src/plugin.ts"
/**
 * 帰還までの待ち時間を秒単位で表示します。
 * @param player - プレイヤー名
 * @param seconds - 残り秒数
 * @returns チャットに表示するメッセージ
 */
export function cooldown(player: string, seconds = 5): string {
  return player + " さんは " + seconds + " 秒後に帰還できます。"
}
```

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md
```

生成された `#api-cooldown` セクションに `cooldown(player: string, seconds?): string` が表示されます。Tora は既定値 `5` から型を推論しません。型も表示するには、`seconds: number = 5` のように宣言に書くか、JSDoc の `@param {number} seconds` で明示してください。

- `.js`、`.jsx`、`.mjs`、`.cjs`、`.ts`、`.tsx`、`.mts`、`.cts` ファイルから、エクスポートされた宣言と公開メンバーを読み取ります。
- 関数、クラス、インターフェイス、型エイリアス、列挙型、変数宣言に対応します。同じファイル内で名前を変えたエクスポートや、一般的な `exports.name`、`module.exports` への代入も読み取ります。
- JSDoc の説明と `@param`、`@returns`、`@throws`、`@deprecated`、`@example` を表示します。除外する場合は宣言の直前に `@internal`、`@private`、`@ignore` のいずれかを付けます。
- 他のファイルからの再エクスポート、動的に追加されたメンバー、計算された名前は追跡しません。実際に宣言があるファイルを指定してください。

## Python プラグイン {#python}

```python title="tools/convert.py"
def export_map(name: str, scale: int = 1) -> str:
    """マップをエクスポートし、ファイルパスを返します。"""
    return f"{name}.png"
```

```sh
tora api --from tools/convert.py --out docs/reference/convert.md
```

`#api-export_map` セクションには `def export_map(name: str, scale: int=...) -> str` と 1 行の説明が入ります。既定値は `...` と表示されるため、実際の既定倍率を伝えるには docstring に記述してください。

`.py` ファイルのトップレベルの関数とクラス、クラス直下のメソッドを読み取ります。`async def` や複数行にわたるパラメーターリストにも対応します。`__init__` を除き、アンダースコアで始まる名前はスキップします。`__all__`、デコレーターが追加したメンバー、ネストしたクラスは解析しません。

## 保存するたびに更新する {#watch}

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --watch
```

初回の生成後、`src/plugin.ts` の保存を監視します。保存が続く場合は少し待ってから最新の内容を読み取ります。エディターがソースを新しいファイルに置き換えた場合も監視は続きます。別のソースやプロジェクト設定だけを変更した場合は、コマンドを再実行してください。

構文エラーが発生すると既存のページを保持し、ターミナルにエラーを表示します。ソースを修正して保存すると再生成されます。プレビューを見るには別のターミナルで `tora dev` を実行してください。監視は `Ctrl+C` で終了します。`--watch` と `--check` は併用できません。

## 更新漏れを確認する {#check}

ソースの公開宣言を変更したら **同じ生成コマンドを再実行** してください。`build` は保存済みのページを読み取ります。ビルド前に生成コマンドに `--check` を付けて実行します。

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --check
tora check
```

ページが存在しない場合や生成結果と異なる場合は、最初のコマンドが終了コード 1 を返します。検査中はファイルを作成、変更しません。2 つ目のコマンドは保存済みのドキュメント全体を検査し、他のページから変更後の API へのリンクが有効かどうかも確認します。

| エラーメッセージ | 対処方法 |
| --- | --- |
| `API documentation missing or out of date` | `--check` を外して生成し、Markdown の差分を確認します。 |
| `Refusing to overwrite` | 手作業で編集したページや別のパスから生成したページは保護されます。新しい `--out` パスに生成し、2 つのファイルを比較して手書きの説明を別のガイドに移します。 |
| `No supported public API declarations or operations found` | ソースが宣言を直接エクスポートしているか、関数に非公開の指定がないか、OpenAPI の `paths` に操作があるかを確認します。 |
| `Duplicate operationId` | 同じ仕様書内の各操作に一意の `operationId` を付け、関連するリンクも更新します。 |

## 入力の制限と公開前の確認 {#limits}

- プロジェクト内の通常の UTF-8 ファイルだけを読み取ります。外部 URL、親への相対パス、シンボリックリンク、YAML のエイリアスは使えません。ソースコードの実行やモジュールの読み込みは行いません。
- 入力は 1 MiB、本文とインデックスの合計は 2 MiB までです。1 ページにつき最大 256 セクション、表の項目は最大 4,096 件です。大規模な API は複数のファイルに分割してください。
- このコマンドが抽出するのは宣言や仕様の一部です。言語ごとの構文チェックや OpenAPI の検証は別途実行してください。公開ページにはリテラル型、列挙値、コメント、JSDoc の例が含まれることがあるため、公開前に生成結果を確認してください。
