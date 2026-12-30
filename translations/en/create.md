---
id: create
group: Getting started
order: 14
description: Use tora create to start from an app, game plugin or SDK template, or import an existing README with its linked Markdown pages and images.
aliases: [new project, setup wizard, templates, import, migration, README]
symbols:
  - { kind: command, name: "tora create", anchor: wizard }
  - { kind: command, name: "tora init", anchor: init }
  - { kind: option, name: "--template", anchor: templates }
  - { kind: option, name: "--from", anchor: import }
  - { kind: option, name: "--wizard", anchor: automation }
  - { kind: option, name: "--yes", anchor: automation }
---

# Create a project

## Start with the wizard {#wizard}

Set up the [Tora CLI](./cli.md#install) and open a terminal in the parent folder for your docs. Choose the command that matches the location of the executable.

| Where you run the command | Start the wizard |
| --- | --- |
| PowerShell in the folder containing `tora.exe` | `.\tora.exe create` |
| macOS or Linux terminal in the folder containing `tora` | `./tora create` |
| A terminal where `tora` is on your path | `tora create` |

1. Enter a template number or name. If you already have docs, choose **Import** (가져오기) and enter the source path.
2. Enter the new project folder, site name, and default language. Press Enter to accept a value in brackets.
3. Review the paths and press Enter. Enter `n` to cancel without creating any files.

For example, choose **Desktop app** (데스크톱 앱) and accept the other defaults. The new project includes a `.gitignore` that excludes the `/dist/` build output from Git.

```text
manual/
├── .gitignore
├── tora.yml
└── docs/
    └── index.md
```

The `title` in `manual/tora.yml` sets the site name. The first `#` heading in `manual/docs/index.md` sets the page title. Change both, then run these commands from the folder where you started the wizard.

```sh
tora check manual
tora dev manual
```

A successful check prints `Tora · 1 pages checked`. Open the address printed by `dev`. Select Windows and switch between x64 and ARM64. On macOS, Universal is the only option, so the processor menu disappears. You can change these rules in the [choice settings](./choices.md) in `tora.yml`. Press `Ctrl+C` to stop the server.

## Choose a template {#templates}

| Name | Generated pages | Choices and setting keys |
| --- | --- | --- |
| `plain` | A one-page meeting room guide | None |
| `web` | Workspace invitations and a permissions table in `roles.md` | Member or admin · `audience` |
| `desktop` | Choosing an installer and launching the app | Platform · `os`, processor · `cpu` |
| `game` | A command to return to camp and the permission it needs | Player or server operator · `audience` |
| `sdk` | Code that lists unfinished tasks | JavaScript or Python · `example` |
| `interactive` | An exercise with sample count and resolution controls | Input limits and formulas · `frame-inspector` |

Run `tora create lab --template interactive --locale en` to create the exercise in `lab/docs/index.md` and the input settings in `lab/components/frame-inspector.yml`. Open it with `tora edit lab` or [try the same example in your browser](./studio.md#interactive).

For example, create English docs for a game plugin in the `camp` folder.

```sh
tora create camp --template game --title "Starlight Camp" --locale en
tora check camp
```

If you change the `/home` command or the `camp.home` permission in `camp/docs/index.md`, update the corresponding `name` in `symbols` at the top of the file. Select the new permission in [search](./search.md) and check that it opens the permissions section for **Server operator**.

The `--locale ko` and `--locale ko-KR` options generate Korean copy. The `interactive` template also offers a Japanese exercise with `--locale ja`. When a translation is unavailable, the template uses English. The language menu stays hidden when there is only one language.

## Import existing Markdown {#import}

Import the docs in `handbook` into a new folder called `guide` and preview the result.

```sh
tora create guide --from ./handbook --title "Team handbook" --locale en
tora dev guide
```

When you import a folder, Tora includes `.md` files in subfolders. For the home page, it looks for `index.md` at the top level, then `README.md` there. If neither exists and the only page in the entire tree is at the top level, Tora uses that page. Otherwise it creates a list of pages in `docs/index.md`.

To import just one file and the pages it links to, pass a file path.

```sh
tora create reference --from ./handbook/start.md
```

Suppose `start.md` contains `[Install](./setup/install.md)` and the installation guide links back with `[Home](../start.md)`. The import produces the following files.

| Source | Destination | Result |
| --- | --- | --- |
| `handbook/start.md` | `reference/docs/index.md` | Keeps the link to the installation guide |
| `handbook/setup/install.md` | `reference/docs/setup/install.md` | Updates the return link to `../index.md` |
| `handbook/draft.md` | Skipped | Neither of the two pages links to this file |

Your originals stay in place. Check the counts for imported pages (가져온 문서) and linked assets (연결된 자료) in the terminal. Then run `tora check reference` to validate the links.

- A folder import stays inside the specified folder. A file import stays inside the file's parent folder. If a linked file falls outside that boundary, import a common parent folder. Tora skips hidden paths and `node_modules` and stops the import if it encounters a symbolic link.
- Include filenames and extensions in image and page links. External web links stay intact. Save external images in the docs folder first and link to them with relative paths.
- When importing Tora pages with conditional content, you can specify a template with matching choices, such as `--template desktop`. Move site settings, translations, and other versions separately.

## Existing repositories and automation {#automation}

If the current folder has no `docs/` or `tora.yml`, you can add both without changing the other files.

```sh
tora create . --template sdk --title "My SDK" --locale en
```

| Command | Result |
| --- | --- |
| `tora create manual --template desktop --wizard` | Uses the specified template and folder, then asks for a name and language. |
| `tora create manual --yes` | Uses the folder name as the title, the `plain` template, and the `ko` locale. |
| `tora create manual --from ./handbook` | Imports the docs and creates a new configuration file. |

Specifying any of `--template`, `--from`, `--title`, or `--locale` skips the prompts by default. The `--yes` or `-y` flag takes precedence over `--wizard`. **If you skip the prompts and omit the destination, Tora creates the project in the current folder.** Always specify a destination in automation scripts.

Tora builds the project and checks links in a temporary folder before writing the files. It stops if the destination already contains `docs/` or `tora.yml`. To merge with existing docs, import into a separate folder first, then move only the files you need.

## Start with one blank page {#init}

```sh
tora init notes
```

This creates `notes/docs/index.md` with just a heading and a short prompt. It stops if the file already exists. Use `tora init notes --wizard` from the outset to generate a settings file too. If you already ran `init`, you can add `notes/tora.yml` yourself.

```yaml title="notes/tora.yml"
schema: 1
title: Operations log
locale: en
```

See [Pages and navigation](./pages.md) to add a second page and set the reading order.
