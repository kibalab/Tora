---
id: overview
order: 1
group: Getting started
description: Tora (Toramaki) is a wiki engine that turns Markdown into a searchable static site and offline help.
aliases: [introduction, quick start, first page, Toramaki, wiki]
help:
  guide.start: create
---

# Get started with Tora

Use Tora to document game plugin commands, write an installation guide or publish an API reference. A wiki is a project folder with settings in `tora.yml` and Markdown files and images in `docs/`. Edit those files directly and use the same content on the web and in your app.

[Install the CLI](./cli.md#install) · [Import a README](./create.md#import) · [Open the web editor](https://tora.kiba.red/studio/)

## Create a wiki {#create}

Let's write a help page for a screen recorder. After installing the CLI, run these commands to create the `manual` folder and start the local editor.

```sh
tora create manual --locale en --title "Screen recorder help"
tora edit manual
```

Open the URL printed in the terminal and replace the contents of `docs/index.md` with this example.

```md title="manual/docs/index.md"
# Find a recording

## Storage location {#location}

Choose **Settings → Recording → Open recordings folder**.
Sort by date modified, newest first, to see your latest recording at the top.
```

The editor saves directly to the Markdown file. If you prefer your own editor, run [`tora dev manual`](./editor.md#live) for a live preview that refreshes each time you save.

## Check and build the site {#build}

Wait for the editor to save, then stop it with `Ctrl+C` in the terminal. Run these commands from the directory where you created `manual`.

```sh
tora check manual
tora build manual
tora preview manual
```

1. `check` validates the settings and links between pages.
2. `build` writes HTML, stylesheets and a search index to `manual/dist/`.
3. Append `#location` to the URL printed by `preview` and open it to jump to **Storage location**.

Press `Ctrl+C` to stop the preview. To update the site, edit the source files in `manual/docs/` and rebuild. To [publish the site](./publish.md#web), upload the contents of `manual/dist/`.

## Wiki examples {#examples}

:::directory

- [Game plugin commands](./extensions.md#catalog) Define `/home` and its `camp.home` permission in YAML and reuse the table across pages.
- [Desktop installation guide](./choices.md?os=windows&cpu=arm64#installer) Switch the operating system or CPU to see which installer to use.
- [API request preview](./api-demo.md#try) Change the inputs to generate cURL, JavaScript and Python examples without sending a request.

## Next steps {#authoring}

- [Add pages and organize navigation](./pages.md#add)
- [Draw a flowchart with Mermaid](./diagrams.md#flowchart)
- [Generate API docs from OpenAPI or source code](./reference.md#generate)
- [Bundle an offline manual with Reader](./apps.md#reader)
