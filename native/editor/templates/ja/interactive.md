---
id: frame
tutorial:
  title: フレーム設定を確認する
  steps:
    - id: limit
      title: サンプル数に 99 を入力してください
      target: frame
      highlight: [samples]
      hint: 上限の 8 に調整されます。
      feedback: サンプル数が 8 か確認してください。
      check:
        all:
          - { field: samples, equals: 8 }
    - id: resolution
      title: 解像度を 1920 × 1080 に変更してください
      requires: [limit]
      target: frame
      highlight: [width, height]
      hint: 幅と高さを入力するか、Full HD を押します。
      feedback: 幅を 1920、高さを 1080 に設定してください。
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
---

# 1 フレームに必要なサンプル数は？

サンプル数に 99 を入力してから **Full HD** を押します。画素あたりのサンプル数と解像度によって、1 フレームに必要なサンプル数がどう変わるか確認できます。

:::frame-inspector
title: フレーム設定
values: { samples: 2, width: 1280, height: 720 }
:::

## 結果を確認する {#result}

2,073,600 画素に対して画素ごとに 8 サンプルを使うと、1 フレームに 16,588,800 サンプルが必要です。

この例を編集するには、文書内の `values` で `width: 1280` を `width: 960` に変更します。プレビューで幅とサンプル数の合計を確認します。達成条件は文書冒頭の `tutorial` で、入力範囲と計算式は `components/frame-inspector.yml` で変更できます。
