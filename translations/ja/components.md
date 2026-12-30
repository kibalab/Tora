---
id: components
group: コンテンツ機能
order: 47
description: インスペクターの入力で実習を完了し、式の計算や 3D 投影を試します。
symbols:
  - { kind: setting, name: components, anchor: register }
  - { kind: setting, name: tutorial.steps.target, anchor: check }
tutorial:
  steps:
    - id: configure-frame
      title: 解像度を 1920 × 1080 に変更してください
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: 幅と高さを入力するか、解像度ボタンを押します。
      feedback: Width と Height の両方を確認してください。
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
    - id: clamp-samples
      title: Sample Size を上限に設定してください
      target: inspector.setup
      requires: [configure-frame]
      initial: { samples: 2 }
      hint: Sampling タブで 99 を入力します。
      feedback: 1 から 8 までの範囲です。上限を試してください。
      check:
        all:
          - { field: samples, equals: 8 }
---

# 操作できるブロック

TSMPSetup の設定を簡略化した例です。`1920 × 1080` を選び、Sampling タブの Sample Size に `99` を入力して、入力欄の外をクリックします。値が上限の `8` に変わり、両方の手順が完了します。

:::unity-inspector
source: "@shared/examples/controller.json"
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::

## ブロックを登録する {#register}

ブロックに名前を付け、プロジェクトで権限を許可します。ここでは入力と実習の判定だけを行う最小構成を使います。

```yaml
# tora.yml
components:
  unity-inspector:
    manifest: components/inspector.yml
    permissions: [source, tutorial]
```

```yaml
# components/inspector.yml
version: 1
needs: [source, tutorial]
target: inspector.setup
```

ページと同じ階層に `examples/controller.json` を作り、次の JSON を保存します。続いて Markdown の本文にブロックを追加します。

```json
{
  "components": {
    "TSMPSetup": {
      "fields": {
        "width": { "type": "integer", "value": 640, "min": 1, "max": 4096, "tab": "Frame" },
        "height": { "type": "integer", "value": 480, "min": 1, "max": 2160, "tab": "Frame" },
        "samples": { "type": "integer", "value": 2, "min": 1, "max": 8, "tab": "Sampling" }
      }
    }
  }
}
```

```md
:::unity-inspector
source: ./examples/controller.json
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::
```

各言語で共有するには `shared/examples/controller.json` に置き、`source: "@shared/examples/controller.json"` を指定します。同じページに複数置く場合は、それぞれに固有の `target` を設定します。

### キャプチャーから項目を選ぶ {#capture}

`version`、`objects[].type`、`objects[].fields` を含む JSON では、設定ファイルを次の内容に置き換えます。`source` に 8 MiB までのキャプチャーを指定します。`component` に一致する編集可能な `Integer`、`Float`、`Boolean`、`String` のうち、指定した項目だけを読み込みます。`unity` を指定するとバージョンも確認します。サイトにはスキンや実行コードが含まれません。プロジェクトの原本にはファイル全体が含まれます。

```yaml
version: 1
needs: [source, tutorial]
sourceFormat: inspector-v1
target: inspector.setup
fields:
  width: { tab: Frame, min: 1, max: 4096 }
  height: { tab: Frame, min: 1, max: 2160 }
  sampleSize: { tab: Sampling, min: 1, max: 8 }
```

## 完了条件を設定する {#check}

ページのフロントマターに追加します。`all` は全条件、`any` はいずれかの条件を満たしたときに完了します。`equals` または数値範囲 `min` と `max` で判定します。`initial` は初回だけ適用されます。値を変えると完了した手順が未完了に戻る場合があります。

```yaml
tutorial:
  steps:
    - id: configure-frame
      title: 解像度を 1920 × 1080 に変更してください
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: 幅と高さを入力するか、解像度ボタンを押します。
      feedback: Width と Height の両方を確認してください。
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
```

## 式でモデルを回転させる {#projection}

角度を変えて実行を押すと正弦を計算します。30° の結果は `0.5` です。式を `angle 2 *` に変えてみましょう。次に設定の要点を示します。

不透明度を調整したり、**ワイヤーフレーム**を有効にしたりしてメッシュの構造を確認します。

:::projection
values: { angle: 30 }
:::

```yaml
version: 1
needs: [compute, draw]
fields:
  angle: { type: range, value: 30, min: 0, max: 360 }
  opacity: { type: range, value: 100, min: 0, max: 100 }
  wire: { type: toggle, value: false }
  formula: { type: program, value: "angle pi * 180 / sin" }
outputs:
  radians: { expr: "angle pi * 180 /" }
actions:
  - label: "+ 15°"
    set: { angle: { expr: "angle 15 + 360 %" } }
scene:
  items:
    - { kind: circle, x: "angle 1.2 * 24 +", y: 206, r: 5 }
  mesh:
    angle: angle
    opacity: opacity 100 /
    wireframe: wire
    color: "#278078"
    vertices: [[0,1.2,0], [-1,-0.65,-0.9], [1,-0.65,-0.9], [1,-0.65,0.9], [-1,-0.65,0.9]]
    faces: [[0,1,2], [0,2,3], [0,3,4], [0,4,1], [1,2,3], [1,3,4]]
```

## ブロック API v1 {#api}

- `fields` に `integer`、`number`、`range`、`toggle`、`options` 付きの `select`、`text`、`program` を定義します。既定値は `value`、個別の値は `values` で指定します。
- `source` は文書フォルダーまたは共有フォルダーの YAML・JSON を読み込みます。`component` は `components` 内の項目を選びます。1 ファイルの上限は 256 KiB です。
- `compute` は `outputs`、`actions`、`program` に必要です。空白で区切った後置記法で `width height *` と書くと積を求めます。`+ - * / % min max pow sqrt abs round floor sin cos pi < > = if` に対応し、1 式は最大 128 トークンです。
- `draw` は 480 × 240 の座標系に `line`、`rect`、`circle`、`label` や三角形メッシュを描きます。回転角は度、三角関数はラジアンです。
- `tutorial` で入力値と計算結果を実習の条件に結び付けます。状態はブロックごとに独立し、開き直すと初期化されます。
- `needs` で要求した権限をプロジェクトの `permissions` で許可します。任意のスクリプトの実行やネットワーク通信はできません。出力に値が含まれるので公開可能なデータだけを使います。

## エラーと変更の確認 {#diagnostics}

ローカルエディターは設定やデータを保存するとプレビューを更新します。`tora check` で未登録の名前、不明な項目、権限不足を確認します。公開文書とオフラインリーダーの更新には再ビルドが必要です。

[チェックリストと手順別の実習](tutorial.md)
