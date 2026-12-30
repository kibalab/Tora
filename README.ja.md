<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/tora-logo-reverse.svg">
    <img src="design/brand/tora-logo.svg" width="176" alt="Tora">
  </picture>
</h1>

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md)

Tora（Toramaki）は Markdown から検索可能な静的サイトとオフラインマニュアルを作成します。設定を `tora.yml` に、原稿を `docs/` に置きます。Rust 製の CLI、ウェブエディター、デスクトップアプリで同じ原稿とコンパイラーを使えます。

[使い方](https://tora.kiba.red/docs/ja/) · [ウェブエディター](https://tora.kiba.red/studio/) · [ダウンロード](https://tora.kiba.red/downloads/?lang=ja) · [活用例](https://tora.kiba.red/ja/showcase/)

![Tora 公式サイト](media/home-ja.png)

## 最初のプロジェクト

[リリース 0.15.0](https://github.com/kibalab/Tora/releases/tag/v0.15.0) から OS に合う CLI を入手し、`SHA256SUMS` で確認してから、展開したフォルダーを PATH に追加します。Rust があればリポジトリのルートで `cargo install --locked --path native/cli` を実行できます。

```sh
tora create manual --title "操作ガイド" --template interactive --locale ja
cd manual
tora dev
```

表示された URL を開き、`docs/index.md` を編集して保存します。Ctrl+C で終了します。ブラウザーで編集する場合は `tora edit` を実行します。

```sh
tora check
tora build
tora build --target help --out offline
```

`dist/` の中身をウェブサーバーに配置します。オフラインでは `offline/index.html` を直接開けます。原稿を Git で管理し、[GitHub Pages](examples/workflows/pages.yml) や [Jenkins](examples/workflows/Jenkinsfile) でビルドできます。

## 活用例

- [ゲームのコマンドと権限](https://tora.kiba.red/docs/ja/extensions/#catalog)
- [インストーラーの選択](https://tora.kiba.red/docs/ja/choices/) と [アプリへの同梱](https://tora.kiba.red/docs/ja/apps/)
- [ソースの引用](https://tora.kiba.red/docs/ja/snippets/) と [API リファレンス](https://tora.kiba.red/docs/ja/reference/)
- [操作できるブロック](https://tora.kiba.red/docs/ja/components/) と [図の作成](https://tora.kiba.red/docs/ja/diagrams/)

0.15.0 は公開ベータ版です。[変更履歴](CHANGELOG.md) · [開発への参加](CONTRIBUTING.md) · [セキュリティ](SECURITY.md) · [MIT ライセンス](LICENSE) · [再配布](NOTICE.md)
