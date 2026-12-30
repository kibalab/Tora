---
id: editor
order: 16
group: Getting started
description: Run tora edit to write and preview Markdown in your browser. Switch between local projects and resolve conflicts when another editor changes a file.
aliases: [local editor, web editor, live preview, inline editing, autosave, project picker, draft, save conflict, port]
symbols:
  - { kind: command, name: "tora edit", anchor: open }
  - { kind: command, name: "tora dev", anchor: live }
  - { kind: option, name: "--file", anchor: open }
  - { kind: option, name: "--port", anchor: open }
---

# Local web editor

To start without installing anything, [create a wiki in your browser](./studio.md). The steps below open a project on your computer and save changes directly to its files.

## Open a project {#open}

Set up the [Tora CLI](./cli.md#install) and run this command in the project root containing `tora.yml`.

```sh
tora edit
```

Open the address printed in the terminal. The default is `http://127.0.0.1:4173/.tora/edit`. The editor opens `docs/index.md` if it exists, or the first page in the list otherwise.

To start with a particular file, pass its path relative to the project root using `--file`. If the port is in use, specify `--port 0` to have Tora pick an available port.

```sh
tora edit --file docs/install.md --port 0
```

To open a [new project](./create.md) from its parent directory, include the folder name, as in `tora edit manual`. Only this computer can access the editor server. Press `Ctrl+C` in the terminal to stop it.

## Switch projects in the same window {#projects}

Open **Manage projects** (프로젝트 관리) on the left to [create projects, connect folders, reorder the menu, or remove projects](./projects.md#editor). On narrow screens, open the **Page list** (문서 목록) in the upper left first.

When you add a second project, a picker appears below **Manage projects**. Selecting another project updates the file list and preview together. Bookmark the current address to reopen the same project and page on this editor server.

The editor saves the current page before switching pages or projects. A failed save stops the switch. If another window disconnects your project, copy the draft or reconnect the original folder.

## Write and preview a page {#draft}

Let's link the home page to a keyboard shortcuts guide. Start in a project with a `docs/index.md` file.

1. In the page list, choose **New page** (새 문서). Enter `Keyboard shortcuts` as the title and `docs/shortcuts.md` as the file path. **Create** (만들기) immediately writes a file containing the title.
2. Paste the following text below the title. Check the heading and bold text in the preview and look for **Saved** (저장됨) beside the filename.

```md
## Switch tabs {#switch}

Press **Ctrl + Tab** to move to the next document.
```

3. Type `index.md` in **Find file** (파일 찾기) and open the home page. Place the cursor where you want the link and choose **Insert link** (링크 삽입).
4. Enter `Switch tabs` in **Link text** (표시할 글자) and select `./shortcuts.md` in **Page or URL** (문서 또는 URL). Append `#switch` to that path. Choose **Insert** (삽입) to add `[Switch tabs](./shortcuts.md#switch)`.
5. Follow the link in the preview. The editor opens `shortcuts.md` at **Switch tabs**.

After you pause typing for 0.75 seconds, `tora edit` saves changes to the source file. Select **Save** (저장) or press `Ctrl+S` to save immediately. **Open saved site** (저장한 사이트 열기) in the upper right opens the last successful build in a new window. If it differs from the preview, check the save status and look for errors at the bottom of the editor.

## Edit in place with Live {#inline}

**Edit** (편집) shows the Markdown source, **Side by side** (나란히) shows the source and its preview, and **Preview** (미리보기) shows the page as readers see it. Choose **Live** (라이브) to edit a single block on the rendered page.

1. Click a heading, paragraph, table or diagram to edit its Markdown in place. Press `Enter` at the end of a heading or paragraph to start another paragraph, or use **Add paragraph** (문단 추가) at the bottom.
2. Use `Tab` and `Shift+Tab` to move to the next or previous block. Press `Ctrl+Enter` or `Esc`, or click outside the block, to finish editing and see your changes.
3. Use `Ctrl+Z` to undo and `Ctrl+Shift+Z` to redo. Autosave runs even while a block is open. Switch to **Preview** to follow links.

## Layout and shortcuts {#layout}

The formatting toolbar can insert headings, tables, code blocks, and [Mermaid flowcharts](./diagrams.md). In **Side by side** (나란히) mode, drag the divider or focus it and use the left and right arrow keys to resize the panes. Double-click the divider to restore equal widths.

By default, the preview follows the scroll position of the source proportionally. If the source and the rendered page differ in length, as they often do with tables, turn off **Follow source scrolling** (원본 스크롤 따라가기). **Mobile width** (모바일 너비) limits the preview to 390 px. On small screens, switch between **Edit** (편집) and **Preview** (미리보기).

| Shortcut | Action |
| --- | --- |
| Ctrl + S | Save the file |
| Ctrl + K | Insert a link |
| Ctrl + B | Bold |
| Ctrl + I | Italic |

On macOS, use Command in place of Ctrl.

## Save after an external edit {#save}

When another program changes the open file, the editor reloads it if you have no unsaved changes. If both copies have changed, Tora disables **Save** to prevent an overwrite.

1. Select **Copy draft** (초안 복사) and paste the draft into another editor. If the browser only selects the text because clipboard access is restricted, copy it manually.
2. Check that you have a copy, then select **Reopen from disk** (디스크에서 다시 열기). Confirm when asked to discard your changes.
3. Merge the parts you want to keep into the latest copy from disk and save it.

Closing or refreshing the tab discards unsaved drafts. If you see **Needs attention** (수정 필요) in the preview, fix the error even if the last successful preview is still visible. The editor lets you save files containing syntax errors.

## Troubleshoot opening or creating files {#troubleshooting}

| Problem | What to check |
| --- | --- |
| The destination folder does not exist. | Create `docs/guide/` in your file manager first, then enter `docs/guide/shortcuts.md`. Use hyphens in place of spaces. |
| The editor opens the home page instead of the file passed to `--file`. | Include the content folder, such as `docs/` or `translations/en/`, in the path. Only languages and versions registered in `tora.yml` appear. |
| MDX files are missing. | Restart with `tora edit --mdx`. See [static MDX](./authoring.md) for supported syntax. |
| Opening or saving a file reports a size error. | Each UTF-8 file must be 1 MiB or smaller. Move long appendices into separate pages. |
| The editor flags a generated page. | Edit the input to the [API generator](./reference.md#check). Changing the generated Markdown directly prevents the next automatic update. |

## Use your usual editor {#live}

```sh
tora dev --port 0
```

Open the displayed address in a browser and save a file in your usual editor. The `dev` server watches saved files and refreshes the reader view. When you fix a broken link or setting and save, the error message disappears.

By default, `edit` builds its preview in a temporary folder and `dev` builds in the project's `dist/` folder. If your app already uses `dist/`, give Tora a separate output path with a command such as `tora dev --out manual-preview`.

[Published websites and offline help](./publish.md) do not include the editor or its save controls.
