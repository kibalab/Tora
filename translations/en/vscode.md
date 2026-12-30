---
id: vscode
group: Getting started
order: 18
description: Install the Tora VS Code extension from a VSIX file. Complete conditional blocks and links as you type, then check the project from the Command Palette.
aliases: [VS Code, Visual Studio Code, VSIX, autocomplete, diagnostics, Command Palette]
symbols:
  - { kind: setting, name: tora.cliPath, anchor: troubleshoot }
  - { kind: setting, name: tora.openEditorInBrowser, anchor: commands }
---

# VS Code extension

## Install the extension {#install}

[Download the VSIX](https://github.com/kibalab/Tora/releases/download/v0.15.0/tora-0.15.0.vsix) · [Release and checksums](https://github.com/kibalab/Tora/releases/tag/v0.15.0)

1. In VS Code 1.90 or later, choose **Extensions → … → Install from VSIX**. Select `tora-<version>.vsix` from the distribution files.
2. Choose **Open Folder** and select the project root containing `tora.yml` or `docs/index.md`. The extension runs only in a trusted local workspace.
3. Open `docs/index.md` and search for `Tora` in the Command Palette. Look for **Check project** (프로젝트 검사) and **Edit in browser** (브라우저에서 편집).

To build your own VSIX, install the Rust toolchain and run these commands at the **root of the Tora repository**. The VSIX is written to `test-results/vscode/`.

```sh
rustup target add wasm32-unknown-unknown
cargo build --manifest-path native/Cargo.toml --release -p tora-vscode --lib --target wasm32-unknown-unknown
cargo run --manifest-path native/Cargo.toml --release -p tora-vscode --bin package-vsix
```

## Write a choice block {#choices}

Try the `os` axis from the [desktop app template](./create.md#templates). At the beginning of a blank line in a Markdown page, type `:::` and select `:::choice os`. If the list closes, run **Trigger Suggest** from the Command Palette.

Press Tab to move between placeholders and fill in the instructions for each operating system.

```md
:::choice os required
::case windows
In Settings, open **Apps → Installed apps**.
::case macos
In Finder, open **Applications**.
:::
```

| Where to type | Suggestions |
| --- | --- |
| Type `des` below the opening `---` on the first line | Unused front matter fields such as `description` |
| Type a space after `:::choice` | [Choice axes](./choices.md) defined in `tora.yml` |
| Type a space after `::case` inside a choice block | Values you have yet to use in that block |
| Type a space after `:::snippet` | Code files in the `snippets/` folder under the current page's directory |
| Type a space after `:::settings` or `:::openapi` | YAML and JSON files in the current directory and its subfolders |

The `:::choice os` suggestion adds `required`. If you leave out a choice, the **Problems** panel lists the missing value. To cover only some choices, select the generic `:::choice` suggestion and enter the axis yourself. Directive completion stays off inside fenced code blocks.

## Link to a section and check the link {#links}

1. Add `## First launch {#launch}` to `docs/install.md`.
2. In `docs/index.md`, type `[First launch](` and select `./install.md`. Suggestions include only files in the same language and version.
3. Type `#`, select `launch`, and check for the closing parenthesis. The finished link should read `[First launch](./install.md#launch)`.

For a link within the current page, start with `[Back to top](#`. Suggestions reflect changes to [titles and sections](./pages.md#links) in open tabs even before you save.

Select a message with **Tora** as its source in the **Problems** panel to jump to the line that caused it. Check for missing files and sections, duplicates, unclosed choice blocks, and missing values in `required` blocks.

## Check a project and edit in the browser {#commands}

The extension provides completions and live diagnostics on its own. To check an entire project or edit in a browser, set up the [Tora CLI](./cli.md#install). Unless you specify an executable in User Settings, the extension looks for `tora` on your `PATH`.

Choose **Save All**, then open the Command Palette with a Markdown file or `tora.yml` active.

| Command | Action |
| --- | --- |
| `Tora: 프로젝트 검사` (Check project) | Runs `tora check` on the saved files. See **Output → Tora** for the status and the task terminal for detailed results. |
| `Tora: 브라우저에서 편집` (Edit in browser) | Uses a CLI that supports `edit` to start a local server on an available port and open the current page in your browser. |
| `Tora: 편집 서버 중지` (Stop editor server) | Stops the editor server started by this extension. |

Running **Edit in browser** again stops the previous server. Save browser drafts first. The server also stops when the extension shuts down. If you prefer to copy the address, turn off `tora.openEditorInBrowser` in your user settings. The **Output** panel shows the local address.

## Troubleshoot project checks {#troubleshoot}

| Problem | What to do |
| --- | --- |
| The extension cannot find the local CLI. | Run `tora --version` in a terminal. If the command fails, check the [CLI setup](./cli.md#install). Quit and reopen VS Code after changing `PATH`. |
| The terminal and the extension run different versions. | Locate the executable with `(Get-Command tora).Source` in PowerShell or `command -v tora` on macOS and Linux. Set `tora.cliPath` in VS Code **User Settings** to the absolute path of the executable you want. |
| The check skips MDX pages. | Run the command with a `.mdx` file active to include `--mdx`. Check the [static MDX setup](./authoring.md) too. |
| A full check fails despite no issues while editing. | Choose **Save All** and find the failing file and line in the project check task in the **Terminal** panel. Live diagnostics cannot check all the content generated at build time. |

The extension indexes up to 500 pages and about 8 MiB of source per content folder. It skips symbolic links and the contents of files larger than 512 KiB. The **Problems** panel shows at most 100 diagnostics per open file.
