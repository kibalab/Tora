---
id: apps
order: 6
group: Getting started
description: Edit your wiki’s source files in Editor, serve the built site with Server, or bundle an offline manual with Reader.
aliases: [offline, downloads, manual, distribution, Windows, Linux, macOS, reader, editor, project ZIP, Rust, GPU]
---

# Use the Tora apps and server

[Download the apps and server](https://tora.kiba.red/downloads/?lang=en)

| Task | Download | Platform |
| --- | --- | --- |
| Edit Markdown in your project folder | Tora Editor | Windows x64 · Linux x64 and macOS arm64 (experimental) |
| Build a wiki with the CLI or serve a static site | Tora Server | Windows x64 and Linux x64 |
| Read and distribute an offline manual | Tora Reader | Windows x64 · Linux x64 and macOS arm64 (experimental) |

For Linux or Apple Silicon, download the matching `tar.gz` from the [release](https://github.com/kibalab/Tora/releases/tag/v0.15.0). Extract it and run `./tora-reader` or `./tora-editor` in the extracted directory. Linux requires OpenGL and either X11 or Wayland. The macOS executables are unsigned and have not been notarized.

To try Tora without installing anything, [open Studio in your browser](./studio.md). To edit files on your computer, use [Editor](#editor) or the [local web editor](./editor.md#open).

## Run the apps and CLI {#start}

1. Download the ZIP for each app you need. Choose **Extract All** and use a separate empty folder for each one. The downloads page lists a SHA-256 checksum for each file.
2. On Windows, run `tora-editor.exe` or `tora-reader.exe`. Both use the GPU to render pages. Test web-only interactions on the [built site](#server).
3. Tora Server includes the [CLI](./cli.md#install) and a [static server](#server). Run `tora` to build your wiki and `tora-server` to serve the result.

Reader and Editor put the window controls at the right end of the toolbar. Drag an empty part of the toolbar to move the window, or double-click it to maximize or restore the window. Drag an edge or corner to resize.

Use **More (…) → Motion** in Reader or **화면 테마 → 애니메이션** in Editor. Auto follows Windows. Choosing On or Off changes the current window immediately and applies to both apps the next time you open them.

## Open a project folder in Editor {#editor}

Select **Open folder (폴더 열기)** and choose the directory containing `tora.yml`, or drag it into Editor. Choose **Project → Open source folder (프로젝트 → 원본 폴더 열기)** to see the same directory in File Explorer.

For a new wiki, pick a template, name and language under **New wiki (새 위키 만들기)**. Select **Create wiki (위키 만들기)** and choose a folder that has neither `tora.yml` nor `docs/`. You can also [import existing Markdown](./create.md#import).

1. Edit the first page, `docs/index.md`. Use **+** in the page list to create `docs/install.md` and add `[Installation](./install.md)` to the first page.
2. In **Live (라이브)**, click a heading or paragraph to edit it in place. Use `Tab` and `Shift+Tab` to move to the next or previous block. Press `Ctrl+Enter` or `Esc` to finish editing, or `Ctrl+Z` to undo. Test links in **Preview (미리보기)**.

In Editor for Windows, use `Ctrl+1` for **Edit**, `Ctrl+2` for **Side by side**, `Ctrl+3` for **Live** and `Ctrl+4` for **Preview**. Press `Ctrl+\` to toggle the page list. See [Manage projects](./projects.md) to organize multiple products.

Editor saves the source file after you pause typing for 0.75 seconds. Press `Ctrl+S` to save immediately. Editor also saves pending changes when you switch pages or close the app. If another app changed the file first, saving stops. Copy your draft elsewhere and merge it with the latest file.

With the [CLI](./cli.md#install) installed, open a terminal in the project folder to check the source and build the site.

```sh
tora check
tora build
```

The source files stay in place. Tora writes the [website](./publish.md#web) to `dist/`.

## Host a site with Server {#server}

This example assumes the wiki folder `manual/` and the Tora Server folder share a parent directory. Run the commands in the Tora Server folder to build `manual/dist/` and serve it at `http://127.0.0.1:8080/`. Press `Ctrl+C` to stop the server.

```powershell title="Windows PowerShell"
.\tora.exe build ..\manual
.\tora-server.exe --root ..\manual\dist
```

```sh title="Linux x64"
chmod +x ./tora ./tora-server
./tora build ../manual
./tora-server --root ../manual/dist
```

Point `--root` at the [web build output](./publish.md#web) only. With no arguments, `tora-server` serves the bundled guide from `dist/` next to the executable and Studio at `/studio/`. To include Studio with your own site, add `--studio ./studio`. Studio saves work in each visitor’s browser and leaves the server’s files unchanged.

To accept connections on every network interface, add `--bind 0.0.0.0:8080`. Configure HTTPS on a reverse proxy for public sites. While the server is running, use `./tora-server --healthcheck` in another terminal to check its status. If you set a different port or revision, pass those values to the health check too. See [Publish a website](./publish.md#web) for canonical URLs and search settings.

## Share a copy or make a backup {#export}

To send files to someone, open **Project (프로젝트)** in the toolbar. If a ZIP already exists at the destination, choose a new filename.

| Button | Default filename | How to use it |
| --- | --- | --- |
| Project ZIP (프로젝트 ZIP) | `Tora-project.zip` | Keep the source files and settings. Extract them to [bundle the project with Reader](#reader) or resume work in Editor. |
| Website ZIP (웹 사이트 ZIP) | `Tora-site.zip` | Extract the generated HTML and static assets. Point your server at the directory containing `index.html`. |

Keep the original folder containing `tora.yml` and `docs/` for future edits.

## Distribute a manual with Reader {#reader}

Reader always opens the `docs/` folder next to `tora-reader.exe`, even when launched from a shortcut or a different directory.

1. Open the supplied `docs/index.md` in a text editor and write your first page in UTF-8. Keep other pages and images inside `docs/` and use relative paths such as `[Install](./install.md)` and `![Screen](./images/start.png)`.
2. Run `tora-reader.exe` to check the pages and links. Press `F5` to reload after changes. Reader leaves the source files unchanged.
3. Zip the **entire Reader folder**, including `docs/`, `LICENSES/` and the executable. Recipients only need to extract the whole ZIP and run `tora-reader.exe`.

**For an existing wiki**, copy `tora.yml`, `docs/` and any required translations and subprojects into Reader’s empty `docs/` folder in step 1. Check for `docs/tora.yml` and `docs/docs/index.md`.

### Plain Markdown folders {#markdown}

Reader makes a temporary copy of a folder with no Tora configuration. Use UTF-8 `.md` files. Reader takes the title from the first `#` heading or uses the filename when there is no heading. If the folder has no top-level `index.md`, Reader generates a page list.

- `[[Install]]` or `[[Install|Get started]]` links to `Install.md` when the name is unique. If two notes share a name, specify the path, for example `[Install](./app/Install.md)`.
- Metadata and plugins from your note-taking app do not apply. Reader skips hidden files and symbolic links.
- Documents and attachments in a plain Markdown folder can total up to 512 MiB.
