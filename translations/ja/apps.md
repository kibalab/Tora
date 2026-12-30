---
id: apps
order: 6
group: はじめに
description: Editor で Wiki の原稿を編集し、Server でビルド済みのサイトを配信します。オフラインの説明書は Reader に同梱できます。
aliases: [オフライン, ダウンロード, 説明書, 配布, Windows, Linux, macOS, リーダー, エディター, プロジェクト ZIP, Rust, GPU]
---

# Tora のアプリとサーバーを使う

[アプリとサーバーをダウンロード](https://tora.kiba.red/downloads/?lang=ja)

| 目的 | ダウンロードするもの | 実行環境 |
| --- | --- | --- |
| プロジェクト内の Markdown を編集する | Tora Editor | Windows x64 · Linux x64・macOS arm64（試験版） |
| CLI で Wiki をビルドする、静的サイトを配信する | Tora Server | Windows x64、Linux x64 |
| オフラインの説明書を読む・配布する | Tora Reader | Windows x64 · Linux x64・macOS arm64（試験版） |

Linux と Apple Silicon 向けのアプリは[リリース](https://github.com/kibalab/Tora/releases/tag/v0.15.0)から `tar.gz` を取得し、展開したフォルダーで `./tora-reader` または `./tora-editor` を実行します。Linux では OpenGL と X11 または Wayland、日本語フォントが必要です。macOS 版の実行ファイルは未署名・未公証です。

インストールせずに試すには [ブラウザーで Studio を開きます](./studio.md)。手元の原稿は [Editor](#editor) または [ローカル Web エディター](./editor.md#open) で直接編集できます。

## アプリと CLI を起動する {#start}

1. 必要な ZIP をダウンロードし、それぞれ別の空のフォルダーに**すべて展開**します。ダウンロードページには各ファイルの SHA-256 が記載されています。
2. Windows では `tora-editor.exe` または `tora-reader.exe` を起動します。どちらも GPU で描画します。Web 専用の機能は[ビルドしたサイト](#server)で確認してください。
3. Tora Server には [CLI](./cli.md#install) と[静的ファイル用のサーバー](#server)が入っています。Wiki のビルドには `tora` を、サイトの配信には `tora-server` を使います。

Reader と Editor では、ウィンドウの操作ボタンがツールバーの右端にあります。ツールバーの空白部分をドラッグするとウィンドウが移動し、ダブルクリックすると最大化と元のサイズを切り替えられます。サイズを調整するには、辺や角をドラッグします。

Reader では **その他（…）→ モーション**、Editor では **화면 테마 → 애니메이션** から切り替えます。自動を選ぶと Windows の設定に従います。オンまたはオフを選ぶと現在のウィンドウにすぐ反映され、次回起動時には両方のアプリに適用されます。

## Editor でプロジェクトフォルダーを開く {#editor}

**フォルダーを開く（폴더 열기）** で `tora.yml` のあるフォルダーを選ぶか、Editor のウィンドウにドラッグします。**プロジェクト → 原稿のフォルダーを開く（프로젝트 → 원본 폴더 열기）** で同じフォルダーをエクスプローラーで開けます。

新しく作る場合は **新規ウィキ（새 위키 만들기）** でテンプレート、名前、言語を指定し、**ウィキを作成（위키 만들기）** を押します。`tora.yml` と `docs/` のどちらもないフォルダーを選んでください。[既存の Markdown を取り込む](./create.md#import)こともできます。

1. 最初の文書 `docs/index.md` を編集します。文書一覧の **+** で `docs/install.md` を追加し、最初の文書に `[インストール手順](./install.md)` と書いてリンクを作ります。
2. **ライブ（라이브）** で見出しや段落をクリックすると、その部分を直接編集できます。`Tab` で次のブロック、`Shift+Tab` で前のブロックに移動します。`Ctrl+Enter` または `Esc` で編集を終え、`Ctrl+Z` で変更を取り消します。リンクは **プレビュー（미리보기）** で確認してください。

Windows 版 Editor では `Ctrl+1` で **編集**、`Ctrl+2` で **左右に並べる**、`Ctrl+3` で **ライブ**、`Ctrl+4` で **プレビュー** に切り替えます。`Ctrl+\` で文書一覧の表示を切り替えます。製品ごとに文書を分ける場合は[プロジェクト管理](./projects.md)を参照してください。

入力を 0.75 秒止めると元のファイルに自動保存されます。すぐに保存するには `Ctrl+S` を押します。文書を切り替えるときやアプリを閉じるときにも未保存の変更を保存します。ほかのアプリが先にファイルを変更した場合は保存が止まります。下書きを別の場所にコピーして最新のファイルに反映してください。

[CLI](./cli.md#install) を用意し、プロジェクトのフォルダーで次のコマンドを実行して、原稿を検証しサイトをビルドします。

```sh
tora check
tora build
```

原稿はそのまま残り、[Web サイト](./publish.md#web)は `dist/` に生成されます。

## Server で配信する {#server}

以下の例では、Wiki のフォルダー `manual/` と Tora Server のフォルダーが同じ階層にあります。Tora Server のフォルダーで実行すると、`manual/dist/` にサイトが生成され、`http://127.0.0.1:8080/` で開けます。停止するには `Ctrl+C` を押します。

```powershell title="Windows PowerShell"
.\tora.exe build ..\manual
.\tora-server.exe --root ..\manual\dist
```

```sh title="Linux x64"
chmod +x ./tora ./tora-server
./tora build ../manual
./tora-server --root ../manual/dist
```

`--root` には [Web 用のビルド結果](./publish.md#web)だけを指定します。引数なしで `tora-server` を起動すると、実行ファイルの隣にある `dist/` のガイドと、`/studio/` の Studio が配信されます。自分のサイトに Studio も含めるには、`--studio ./studio` を追加してください。Studio は利用者のブラウザーに原稿を保存し、サーバー上のファイルは変更しません。

別の端末からも接続する場合は `--bind 0.0.0.0:8080` で全ネットワークインターフェースからの接続を受け付けられます。一般公開する場合は、手前のリバースプロキシで HTTPS を設定してください。実行中に別の端末で `./tora-server --healthcheck` を実行すると状態を確認できます。ポートやリビジョンを変更した場合は、確認用コマンドにも同じ値を指定してください。正規 URL と検索の設定は [Web 公開](./publish.md#web)を参照してください。

## ファイルの受け渡しとバックアップ {#export}

ファイルを渡す場合は、ツールバーの **プロジェクト（프로젝트）** メニューを開きます。保存先に同名の ZIP がある場合は新しい名前を付けてください。

| ボタン | 既定のファイル名 | 使い方 |
| --- | --- | --- |
| プロジェクト ZIP（프로젝트 ZIP） | `Tora-project.zip` | 原稿と設定を保存します。展開して [Reader に同梱](#reader)するか、Editor で編集を続けます。 |
| Web サイト ZIP（웹 사이트 ZIP） | `Tora-site.zip` | 生成された HTML と静的ファイルを展開し、`index.html` があるフォルダーをサーバーに指定します。 |

編集用に `tora.yml` と `docs/` のある元のフォルダーを保管してください。

## Reader に説明書を同梱して配布する {#reader}

Reader は常に `tora-reader.exe` と同じ場所にある `docs/` を開きます。ショートカットや別のフォルダーから起動しても同じ説明書が開きます。

1. 付属の `docs/index.md` をテキストエディターで開き、最初のページを UTF-8 で保存します。他のページや画像も `docs/` に入れ、`[導入](./install.md)` や `![画面](./images/start.png)` のように相対パスで指定します。
2. `tora-reader.exe` を起動してページやリンクを確認します。ファイルを修正したら `F5` で再読み込みします。Reader は元のファイルを変更しません。
3. `docs/`、`LICENSES/`、実行ファイルを含む **Reader フォルダー全体**を ZIP にまとめて配布します。受け取った人は ZIP をすべて展開して `tora-reader.exe` を実行するだけです。

**既存の Wiki を配布する場合**は、手順 1 で Reader の空の `docs/` に `tora.yml`、`docs/`、必要な翻訳やサブプロジェクトをコピーします。`docs/tora.yml` と `docs/docs/index.md` があることを確認してください。

### 通常の Markdown フォルダー {#markdown}

Tora の設定がないフォルダーは一時コピーを作って読み込みます。UTF-8 の `.md` ファイルを使用してください。最初の `#` 見出しをタイトルに使い、見出しがないときはファイル名を使います。ルートに `index.md` がなければ文書一覧を生成します。

- `[[導入]]` または `[[導入|はじめに]]` は、`導入.md` が 1 つだけある場合にリンクになります。同名のノートが複数ある場合は `[導入](./アプリ/導入.md)` のようにパスを指定してください。
- メモアプリ固有のプロパティやプラグインは適用されません。隠しファイルとシンボリックリンクは読み飛ばします。
- 通常の Markdown フォルダーから読み込む文書と添付ファイルの合計は 512 MiB までです。
