---
id: studio-guide
slug: studio-guide
order: 17
group: Getting started
description: Create a wiki in your browser, edit Markdown pages and save a copy of the source to continue working on your computer.
aliases: [web editor, browser, studio, template, ZIP export, workspace]
---

# Create a wiki in your browser

[Open the web editor](https://tora.kiba.red/studio/)

Tora Studio saves your work in this browser. To edit files already on your computer, run [`tora edit`](./editor.md#open) in the folder containing `tora.yml`.

## Choose a template {#template}

1. On your first visit, you’ll see **새 위키 만들기** (Create a wiki). If you’re already editing, select the folder icon **내 위키** (My wikis) at the top left.
2. Start with **빈 문서** (Blank) or choose an example. **일반 안내서** is a single-page guide. **웹 서비스** and **게임 플러그인** show content for different readers. **데스크톱 앱** and **SDK** show examples for different environments.
3. Enter a wiki name, set **문서 언어** to English, Korean or Japanese, then select **위키 만들기**. The language setting controls the examples and preview. You can write in any language.

You can return to earlier wikis through **내 위키**. To keep several projects in one wiki, [add a subproject](./projects.md) under **프로젝트 관리** (Manage projects).

## Create an interactive tutorial {#interactive}

Choose **인터랙티브 실습** (Interactive tutorial), name your wiki and choose English, Korean or Japanese. Select **위키 만들기** to open a two-step exercise.

1. In the preview, enter `99` for **Sample count**. The first step completes when the value drops to `8`.
2. Select **Full HD**. The resolution changes to 1920 × 1080 and the sample count per frame increases to 16,588,800.
3. In `docs/index.md`, change `width: 1280` to `width: 960` inside `:::frame-inspector`. The preview shows the new starting width. Edit `tutorial.steps` in the same document to change the goals.

To edit the limits and formulas in `components/frame-inspector.yml`, [open the project on your computer](#download). Its registration in `tora.yml` grants only the `compute` and `tutorial` permissions required for this exercise.

## Write a page {#write}

Edit the home page, `docs/index.md`, or select **+** in the document list. Tora suggests a path when you enter a title. For example, create an installation guide at `docs/install.md`, then add the following link to the home page. Click the link in the preview to open your guide.

```md
[Installation guide](./install.md)
```

Write Markdown in **편집** (Edit) and check the result in **나란히** (Side by side). On a small screen, use [라이브 (Live)](./editor.md#inline) to edit a paragraph in place. Finish with `Ctrl+Enter` or `Esc` and test links in **미리보기** (Preview).

Studio saves to this browser after you pause typing for 0.75 seconds and before you switch pages or wikis. Select **저장** or press `Ctrl+S` to save immediately. If another tab saved a different version, use **초안 복사** (Copy draft), reopen the saved version and merge your changes.

## Continue editing on your computer {#download}

1. Select **ZIP 다운로드** (Download ZIP). Studio saves the current page before packaging `tora.yml`, pages, translations, components, shared resources and connected subprojects. If the save fails, the download stops. Reconnect any detached projects you need under **프로젝트 관리**.
2. Extract the ZIP into a new folder and open the directory containing `tora.yml` in [Editor for Windows](./apps.md#editor). If you use the [CLI](./cli.md#install), run `tora edit` in that directory.
3. Keep editing the files in that folder. To [build a website](./publish.md#web), run `tora check` followed by `tora build` there.

The copy in Studio and the files on your computer do not sync.

## Where your work is stored {#storage}

Editing, preview and ZIP creation run in your browser. Source files stay in this site’s browser storage and do not sync across devices or profiles. A document can be up to 1 MiB. Each wiki can contain up to 500 files and 16 MiB in total, including configuration files and detached folders. Your browser may run out of storage sooner.

Keep a copy of your ZIP file before clearing site data or leaving a private browsing session. Deleting a wiki from **내 위키** also deletes its detached subprojects. You cannot undo this in the browser.
