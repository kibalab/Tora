---
id: cli
order: 12
group: Getting started
description: Use the Tora CLI to edit pages, check links and settings, and preview a static site built from your project folder.
aliases: [CLI, terminal, command line, port, install, build errors]
symbols:
  - { kind: command, name: "tora check", anchor: check }
  - { kind: command, name: "tora preview", anchor: commands }
  - { kind: option, name: "--port", anchor: port }
  - { kind: option, name: "--out", anchor: paths }
  - { kind: option, name: "--target", anchor: paths }
  - { kind: option, name: "--url", anchor: url }
---

# Installation and CLI commands

## Install Tora {#install}

Download the **Tora CLI** ZIP for your platform from the [release](https://github.com/kibalab/Tora/releases/tag/v0.15.0), verify it against `SHA256SUMS` and extract it. On Apple Silicon, run `chmod +x ./tora` and `./tora --version`.

Download **Tora Server** from [Downloads](https://tora.kiba.red/downloads/?lang=en) and extract it outside your project. The package includes both the CLI and the static server. You can use the CLI without starting the server.

- **Windows x64** — Run `.\tora.exe --version` in PowerShell.
- **Linux x64** — Run `chmod +x ./tora`, then `./tora --version`.

Add the directory containing the executable to `PATH` so you can run `tora` from your project folder. Check it in a new terminal.

```sh
tora --version
tora --help
```

## Edit and build a wiki {#project}

Run `tora edit` in the directory containing `tora.yml`, then open the URL printed in the terminal. The editor saves your changes directly to the Markdown files in `docs/`.

Wait for the editor to save and press `Ctrl+C` to stop it. Run these commands in the same directory.

```sh
tora check
tora build
tora preview
```

`check` validates settings and links between pages. `build` writes the [static site](./publish.md#web) to `dist/`. Open the URL printed by `preview` and press `Ctrl+C` when you’re done.

## Commands by task {#commands}

Run these examples from the parent directory of `manual/`.

| Task | Command | Files affected |
| --- | --- | --- |
| [Create a project](./create.md) | `tora create manual` | `manual/tora.yml` and `manual/docs/` |
| Start with a blank page | `tora init manual` | Only `manual/docs/index.md` |
| [Write in your browser](./editor.md) | `tora edit manual` | Pages you save and files you create |
| Write in another editor | `tora dev manual` | Updates `manual/dist/` on every save |
| Check the docs | `tora check manual` | Validates in memory without writing files |
| Build a website | `tora build manual` | Replaces `manual/dist/` |
| Preview a build | `tora preview manual` | No changes |
| [Update API docs](./reference.md) | `tora api manual --from spec.yml --out docs/api.md` | `manual/docs/api.md` |

`edit` uses a temporary directory for previews. Both `dev` and `build` write to `dist/` by default.

## Paths and output formats {#paths}

Pass the folder containing `tora.yml` and `docs/` after the command. If you omit it, Tora uses the current folder. Relative paths in `--out` start at the project folder.

```sh
tora build manual --out review
tora preview manual --out review
```

Both commands use `manual/review/`. The `preview` command serves an existing build. If you edited the source, run `build` again first.

- For a website, use the default `--target web`. Your server must serve `index.html` for each directory.
- To open help by double-clicking a file, use `--target help`. Links include `index.html` so you can navigate offline.
- For `.mdx` files, [set up MDX](./authoring.md#mdx) and add `--mdx` to `dev`, `edit`, `check`, and `build`.

## Set the public site URL {#url}

If you publish the same sources to several sites, pass `--url` to override the `url` in `tora.yml` for one command.

```sh
tora check manual --url https://docs.example.org/recorder
tora build manual --url https://docs.example.org/recorder
```

Tora adds the trailing `/` automatically. The example uses `https://docs.example.org/recorder/` for [canonical URLs and the sitemap](./publish.md#web). Only `check` and `build` for the web target accept `--url`.

## Open two projects at once {#port}

Run each command in its own terminal. Keep the first one running and use a different port for the second.

```sh title="Terminal 1"
tora dev wiki --port 4173
```

```sh title="Terminal 2"
tora edit wiki/plugins/map --port 4174
```

If you see `EADDRINUSE`, use `--port 0` and open the address printed in the terminal. The local server listens on `127.0.0.1`. Press `Ctrl+C` in each terminal to stop the servers.

## Troubleshoot a failed build {#check}

Start with the filename and line number in the error message. If your wiki contains several projects, fix the affected page and rerun `tora check` from the wiki root.

| Message | What to check |
| --- | --- |
| `docs/index.md required` | Pass the parent folder of `docs` to the command. The default language and version need a home page. |
| `duplicate id or output` | Look for duplicate `id` or `slug` values within the same language and version. Both `guide.md` and `guide/index.md` produce the same URL. |
| `Output overlaps source` | The output folder contains the source or sits inside the docs tree. Choose a separate path such as `--out site`. |
| `Refusing to replace unmarked directory` | Leave the existing folder intact and pick a new output path. Adding `.tora-output` by hand could cause the next build to delete existing files. |
| `Run build before preview` | Use the same project path and `--out` value for `build` and `preview`. |

The `check` command cannot verify responses from external sites or events sent by your running app. Test external links and in-app help keys in your target environment before publishing.
