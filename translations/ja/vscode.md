---
id: vscode
group: はじめに
order: 18
description: VSIX ファイルから Tora の VS Code 拡張機能をインストールし、条件分岐ブロックやリンクを補完します。コマンドパレットからプロジェクトも検証できます。
aliases: [VS Code, Visual Studio Code, VSIX, 自動補完, 診断, コマンドパレット]
symbols:
  - { kind: setting, name: tora.cliPath, anchor: troubleshoot }
  - { kind: setting, name: tora.openEditorInBrowser, anchor: commands }
---

# VS Code 拡張機能

## 拡張機能をインストールする {#install}

[VSIX をダウンロード](https://github.com/kibalab/Tora/releases/download/v0.15.0/tora-0.15.0.vsix) · [リリースとチェックサム](https://github.com/kibalab/Tora/releases/tag/v0.15.0)

1. VS Code 1.90 以降で **拡張機能 → … → VSIX からのインストール** を選び、配布ファイルの中から `tora-<バージョン>.vsix` を指定します。
2. **フォルダーを開く** で、`tora.yml` または `docs/index.md` を含むプロジェクトのルートを選びます。拡張機能は信頼済みのローカルワークスペースでのみ動作します。
3. `docs/index.md` を開き、コマンドパレットで `Tora` を検索します。**プロジェクトの検証**（프로젝트 검사）と **ブラウザーで編集**（브라우저에서 편집）が表示されることを確認してください。

VSIX を自分で作成するには、Rust ツールチェーンをインストールし、**Tora リポジトリのルート**で次のコマンドを実行します。出力先は `test-results/vscode/` です。

```sh
rustup target add wasm32-unknown-unknown
cargo build --manifest-path native/Cargo.toml --release -p tora-vscode --lib --target wasm32-unknown-unknown
cargo run --manifest-path native/Cargo.toml --release -p tora-vscode --bin package-vsix
```

## 選択ブロックを書く {#choices}

[デスクトップアプリのテンプレート](./create.md#templates)にある `os` 軸を使ってみましょう。Markdown の空行の先頭に `:::` と入力し、`:::choice os` を選びます。候補の一覧が閉じたら、コマンドパレットから **候補をトリガー**（Trigger Suggest）を実行してください。

Tab キーで入力位置を移動しながら、各 OS の説明を入力します。

```md
:::choice os required
::case windows
設定で **アプリ → インストールされているアプリ** を開きます。
::case macos
Finder で **アプリケーション** を開きます。
:::
```

| 入力する位置と内容 | 表示される候補 |
| --- | --- |
| 先頭行の `---` の下で `des` と入力 | `description` など、まだ指定していないページのメタデータ |
| `:::choice` の後にスペースを入力 | `tora.yml` に定義した[選択軸](./choices.md) |
| 選択ブロック内で `::case` の後にスペースを入力 | 同じブロック内でまだ使っていない値 |
| `:::snippet` の後にスペースを入力 | 現在のページがあるフォルダーの `snippets/` にあるコードファイル |
| `:::settings` または `:::openapi` の後にスペースを入力 | 現在のフォルダーとサブフォルダー内の YAML・JSON ファイル |

`:::choice os` の候補には `required` が付きます。選択肢が足りない場合は、**問題**パネルに不足している値が表示されます。一部の選択肢だけを使いたい場合は、`:::choice` を選び、軸を手入力してください。コードブロック内ではディレクティブの補完は行われません。

## リンクを作成して確認する {#links}

1. `docs/install.md` に `## 初回起動 {#launch}` を追加します。
2. `docs/index.md` に `[初回起動](` まで入力し、`./install.md` を選びます。候補は同じ言語とバージョンのファイルに限られます。
3. `#` を入力して `launch` を選び、閉じ括弧を確認します。完成したリンクは `[初回起動](./install.md#launch)` です。

同じページ内へのリンクは `[先頭へ](#` のように入力します。開いているタブで変更した[タイトルやセクション名](./pages.md#links)は、保存前でも候補に反映されます。

**問題**パネルで、ソースが **Tora** のメッセージを選ぶと、該当する行に移動できます。ファイルやセクションの欠落、項目の重複、選択ブロックの閉じ忘れ、`required` を付けたブロックでの選択肢の不足を確認してください。

## プロジェクトの検証とブラウザーでの編集 {#commands}

自動補完とリアルタイム診断は、拡張機能だけで利用できます。プロジェクト全体の検証とブラウザーでの編集には [Tora CLI](./cli.md#install) が必要です。ユーザー設定で実行ファイルを指定しなければ、拡張機能は `PATH` から `tora` を探します。

**すべて保存** を実行してから、Markdown ファイルまたは `tora.yml` を開いた状態でコマンドパレットを使います。

| コマンド | 動作 |
| --- | --- |
| `Tora: 프로젝트 검사`（プロジェクトの検証） | 保存済みのファイルを対象に `tora check` を実行します。成否は **出力 → Tora**、詳細はタスクのターミナルで確認します。 |
| `Tora: 브라우저에서 편집`（ブラウザーで編集） | `edit` に対応した CLI で空いているポートにローカルサーバーを起動し、現在のページをブラウザーで開きます。 |
| `Tora: 편집 서버 중지`（編集サーバーの停止） | この拡張機能が起動した編集サーバーを終了します。 |

**ブラウザーで編集** を再実行すると、前のサーバーは終了します。ブラウザーで編集中の下書きを先に保存してください。拡張機能の終了時にもサーバーは停止します。アドレスだけをコピーする場合は、ユーザー設定で `tora.openEditorInBrowser` をオフにしてください。**出力** パネルにローカルアドレスが表示されます。

## 検証がうまくいかないときは {#troubleshoot}

| 症状 | 対処方法 |
| --- | --- |
| ローカルの CLI が見つからない。 | ターミナルで `tora --version` を実行します。コマンドが見つからない場合は [CLI の設定](./cli.md#install)を確認してください。`PATH` を変更したら VS Code を完全に終了し、起動し直します。 |
| ターミナルと拡張機能で異なるバージョンが起動する。 | PowerShell では `(Get-Command tora).Source`、macOS と Linux では `command -v tora` で場所を調べます。使用する実行ファイルの絶対パスを VS Code の**ユーザー設定**で `tora.cliPath` に指定します。 |
| MDX ページが検証されない。 | `.mdx` ファイルを開いてコマンドを実行すると `--mdx` が付きます。[静的 MDX の設定](./authoring.md)も確認してください。 |
| 編集中は問題がなくても、プロジェクト全体の検証で失敗する。 | **すべて保存** を実行し、**ターミナル**パネルの検証タスクでエラーの出たファイル名と行番号を確認します。ビルド時に生成される内容は、編集中にすべてを検証することはできません。 |

拡張機能がインデックスに登録できるのは、ドキュメントフォルダーごとに最大 500 ページ、原稿の合計で約 8 MiB までです。512 KiB を超えるファイルの本文とシンボリックリンクは対象外です。**問題** パネルには、開いているファイルごとに最大 100 件の診断が表示されます。
