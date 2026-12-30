---
id: diagrams
group: コンテンツ機能
order: 45
description: フローチャートやシーケンス図など、11 種類の Mermaid の記述例を Markdown で試せます。Tora が生成した SVG はオフラインでも表示できます。
aliases: [Mermaid, マーメイド, ダイアグラム, フローチャート, シーケンス図, SVG]
symbols:
  - { kind: directive, name: flowchart, anchor: flowchart }
  - { kind: directive, name: sequenceDiagram, anchor: sequence }
  - { kind: directive, name: stateDiagram-v2, anchor: state }
  - { kind: directive, name: classDiagram, anchor: class }
  - { kind: directive, name: erDiagram, anchor: er }
  - { kind: directive, name: mindmap, anchor: mindmap }
  - { kind: directive, name: gitGraph, anchor: git }
  - { kind: directive, name: gantt, anchor: gantt }
  - { kind: directive, name: pie, anchor: pie }
  - { kind: directive, name: timeline, anchor: timeline }
  - { kind: directive, name: journey, anchor: journey }
---

# 図の作成

Markdown のコードブロックで言語を `mermaid` に指定します。Tora がビルド時に SVG を生成するため、オフラインでも図を表示できます。各図の「**ソース**」を押すと、以下の例で使った構文をコピーできます。

## フローチャート {#flowchart}

判断する条件は `{ }` の中に、選択肢は矢印の後の `| |` の中に書きます。次の例では、同名のファイルがすでにあるかどうかによって保存時のファイル名が変わります。

```mermaid title="スクリーンショットの保存"
flowchart TD
  accDescr: 同名のファイルがあれば末尾に番号を付け、なければ入力した名前で保存します。
  A([撮影完了]) --> B{同名のファイルがある？}
  B -->|はい| C[ファイル名に番号を追加]
  B -->|いいえ| D[入力した名前を使用]
  C --> E[(フォルダーに保存)]
  D --> E
```

上の図では、`C` と `D` のどちらもノード `E` に接続します。ノードの名前と形は最初に指定し、次からは ID だけで参照できます。コードブロックの開始行と終了行を含む最小限の例を示します。

````md
```mermaid title="保存の流れ"
flowchart LR
  A[撮影] --> B[プレビュー] --> C[保存]
```
````

上から下に描くには `TD` または `TB`、下から上に描くには `BT` を指定します。横向きの場合、`LR` は左から右、`RL` は右から左です。

同じアプリ内で行う処理をまとめるには、`subgraph` と `end` の間にノードを置きます。次の例は `mermaid` ブロックの先頭から貼り付けられます。

```text title="手順をまとめる"
flowchart TD
  A([ショートカットを押す]) --> B
  subgraph editor [エディター]
    B[範囲を選択] --> C[注釈を追加]
  end
  C --> D[(ファイルを保存)]
```

「**図を拡大**」を選び、`+` と `-` で倍率を変えます。`0` を押すとウィンドウに収まる大きさに戻ります。拡大中はマウスでドラッグするか、指でスワイプして表示位置を移動できます。`Esc` で閉じます。

## シーケンス図 {#sequence}

`actor` や `participant` の後にメッセージで使う短い ID を、`as` の後に表示名を書きます。次の例では実線の `->>` がリクエスト、破線の `-->>` がレスポンスです。`alt` と `else` で分けた分岐は `end` で閉じます。

```mermaid title="ゲームサーバーで拠点に戻る"
sequenceDiagram
  autonumber
  actor P as プレイヤー
  participant S as サーバー
  participant M as 位置データベース
  P->>S: /home
  S->>M: 帰還地点を検索
  M-->>S: 検索結果
  alt 地点が登録済み
    S-->>P: 保存した位置へ移動
  else 初めての利用
    S-->>P: /sethome を案内
  end
```

## 状態遷移図 {#state}

`[*]` は開始と終了を示します。矢印の後に遷移先の状態を、`:` の後に状態を変える操作を書きます。例えば「**一時停止**」を押すと、**録画中**から**一時停止中**に移ります。

```mermaid title="録画の操作"
stateDiagram-v2
  [*] --> 待機中
  待機中 --> 録画中 : 開始
  録画中 --> 一時停止中 : 一時停止
  一時停止中 --> 録画中 : 再開
  録画中 --> 保存中 : 停止
  保存中 --> [*]
```

## クラス図 {#class}

全体とその構成要素を `*--` で結びます。両端に引用符で囲んだ多重度を指定できます。

```mermaid title="アルバムと写真"
classDiagram
  direction LR
  class Album {
    +String title
    +add(photo)
  }
  class Photo {
    +String fileName
    +export()
  }
  Album "1" *-- "0..*" Photo : 含む
```

## ER 図 {#er}

`||` は必ず一つ、`o{` はゼロ個以上を表します。次の例では、1 枚の写真を何度でも書き出せます。

```mermaid title="写真ごとの書き出し履歴"
erDiagram
  PHOTO ||--o{ EXPORT : "記録"
  PHOTO {
    int id PK
    string name
  }
  EXPORT {
    int id PK
    int photo_id FK
    datetime created_at
  }
```

## マインドマップ {#mindmap}

インデントで親子関係を表します。同じ階層では先頭のスペースの数をそろえます。

```mermaid title="キャプチャーツールのメニュー"
mindmap
  root((キャプチャー))
    範囲を選択
      画面全体
      ウィンドウ
    編集
      切り抜き
      注釈
    共有
      ファイルに保存
      コピー
```

## ブランチとマージ {#git}

`branch shortcuts` でブランチを作成し、そのブランチに移動します。`checkout main` で元のブランチに戻り、`merge shortcuts` で変更を取り込みます。

```mermaid title="ショートカットの変更を取り込む"
gitGraph
  commit id: "開始"
  branch shortcuts
  commit id: "キー変更"
  commit id: "テスト"
  checkout main
  commit id: "説明書を更新"
  merge shortcuts tag: "v1.2"
```

## ガントチャート {#gantt}

開始日を `YYYY-MM-DD` 形式で指定するか、`after` の後に先行タスクの ID を書きます。期間の単位は `d` が日、`w` が週、`h` が時間です。

```mermaid title="新バージョンの準備"
gantt
  dateFormat YYYY-MM-DD
  axisFormat %m/%d
  section 開発
  ショートカットを追加 :done, keys, 2026-04-06, 3d
  互換性テスト :active, check, after keys, 2d
  section 配布
  説明書を更新 :docs, 2026-04-08, 2d
  インストーラーを作成 :crit, build, after check docs, 1d
  リリース :milestone, after build, 0d
```

## 円グラフ {#pie}

項目名を引用符で囲み、その後ろに数量を書きます。`showData` を指定すると、割合の横に実際の数量も表示されます。

```mermaid title="画像形式別のスクリーンショット数"
pie showData
  "PNG" : 42
  "JPEG" : 25
  "WebP" : 13
```

## タイムライン {#timeline}

時期と出来事を `:` で区切ります。同じ時期に複数の出来事があれば、次の行を `:` で始めて書き足せます。

```mermaid title="主なアップデート"
timeline
  1.0 : 範囲を指定して撮影
  1.1 : 注釈ツール
      : 元に戻す
  1.2 : ショートカットの設定
  1.3 : WebP 対応
```

## ユーザージャーニー {#journey}

各ステップに 1 から 5 までの満足度と、参加者の名前や役割を書きます。

```mermaid title="スクリーンショットを同僚に送る"
journey
  section 準備
    範囲を選択 : 4 : 作成者
    注釈を追加 : 3 : 作成者
  section 共有
    ファイルを送信 : 2 : 作成者, 同僚
    内容を確認 : 5 : 同僚
```

## タイトルと代替説明 {#accessibility}

図のタイトルには、コードブロックの `title="..."`、図中の `accTitle:`、図の種類の順で最初に見つかった値を使います。タイトルは短くまとめ、図から読み取ってほしい結論を `accDescr:` の後に 1 行で書きます。この説明は SVG の `desc` 要素に入ります。読者が必ず知っておくべき条件は本文にも記載しましょう。

```text title="説明を付けたフローチャート"
flowchart LR
  accTitle: スクリーンショットの保存手順
  accDescr: プレビューを確認してから保存を押すと、ファイルが作成されます。
  A[撮影] --> B[プレビュー] --> C[保存]
```

## 対応する構文と上限 {#support}

Tora の内蔵レンダラーは、上記 11 種類の図の主要な構文を解釈します。`graph` はフローチャート、`stateDiagram` は状態遷移図として扱います。空行と `%%` で始まるコメントは無視します。

| 対象 | 上限 |
| --- | --- |
| 図 1 点あたり | 200 行、24,000 文字 |
| フローチャート | ノード 90 個、接続線 160 本、グループ 24 個 |
| シーケンス図 | 参加者 16 名 |
| 円グラフ | 8 項目 |

## 図の代わりにソースが表示されるとき {#errors}

構文を解釈できない場合もビルドは続行され、該当する図の位置にソースとエラーメッセージが表示されます。公開前にプレビューで各図が描画されているか確認してください。

1. **エラーが出ずにコードだけが表示される場合**は、コードブロックの開始行で言語が `mermaid` になっているか確認します。`text` ブロックはコード例としてそのまま表示されます。
2. **未対応の形式と表示される場合**は、先頭行の図の種類を上の例と照らし合わせます。別のエディターからコピーした `%%{init: ...}%%` などのテーマ指定や、`classDef`、`style`、`click` は削除します。ラベル内で改行するには `<br>` を使います。
3. **行番号が表示された場合**は、その行と直前の行の括弧、引用符、`end` を確認します。フローチャートのラベルに `]` が含まれる場合は、`A["設定 [詳細]"]` のように引用符で囲みます。
