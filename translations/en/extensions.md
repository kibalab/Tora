---
id: extensions
group: Automation
order: 50
description: Build command and settings tables from YAML, embed source code and OpenAPI examples, and verify download sizes and checksums when you build.
aliases: [OpenAPI, snippets, snippet, commands, settings, cURL, install, downloads, checksums]
symbols:
  - { kind: directive, name: ":::commands", anchor: catalog }
  - { kind: directive, name: ":::settings", anchor: catalog }
  - { kind: directive, name: ":::install", anchor: install }
  - { kind: directive, name: ":::artifacts", anchor: artifacts }
  - { kind: directive, name: ":::snippet", anchor: snippet }
  - { kind: directive, name: ":::openapi", anchor: openapi }
---

# Import content from files

Add `:::settings ./data/catalog.yml` to `docs/guide.md` and Tora reads `docs/data/catalog.yml` at build time to generate a table. Put each directive on **a single line** with no indentation and a blank line above and below it. Inside a code block, readers see the directive itself.

| Content | Directive | Source |
| --- | --- | --- |
| [Command and settings tables](#catalog) | `:::commands`, `:::settings` | YAML or JSON |
| [Installation commands](#install) | `:::install` | Package names, version and list of tools |
| [Download links and checksums](#artifacts) | `:::artifacts` | Release manifest and the files it lists |
| [Code blocks](#snippet) | `:::snippet` | Source files under `snippets/` |
| [Requests and responses](#openapi) | `:::openapi` | OpenAPI 3.x specification |

## Command and settings tables {#catalog}

Keep the commands and settings for a game plugin in a single file to reuse the same tables across pages. Save this example as `catalog.yml` alongside your Markdown file.

```yaml title="catalog.yml"
commands:
  - name: /home
    description: Return to your saved home
    permission: camp.home
    actor: Player
settings:
  - key: cooldown-seconds
    default: 30
    unit: seconds
    description: How long you must wait before returning home again
    restart: true
```

```md
## Commands

:::commands ./catalog.yml

## Settings

:::settings ./catalog.yml
```

Run `tora check` and preview the tables with `tora dev`. The `cooldown-seconds` row shows `30 seconds` as the default and **Required** in the Restart column. Set `restart` to `false` to change that cell to **Not required**.

- Each entry in `commands` needs a unique `name` and a `description` of what the command does. The `permission` and `actor` columns appear only when at least one row specifies a value for that column.
- Each entry in `settings` needs a unique `key`, a `description`, a `default` value and a `restart` flag. The default can be a string, number or boolean. Use `true` or `false` for `restart`. The `unit` field is optional.

## Package installation commands {#install}

If you support only one tool, you can put `version: 2`, `pip: demo-example` and `tools: [pip]` on separate lines in `packages.yml`. For multiple tools, first define a [choice axis](./choices.md#axes) for the installer in `tora.yml`. If you already have an `axes` section, add just the `tool` entry under it.

```yaml title="tora.yml"
axes:
  tool:
    label: Installer
    scope: block
    options:
      npm: { label: npm }
      pnpm: { label: pnpm }
      yarn: { label: Yarn }
      bun: { label: Bun }
      pip: { label: pip }
```

Create `packages.yml` next to your page. Set `axis` to the axis name and list all its option IDs in `tools`. Keep only the tools you support in both files.

```yaml title="packages.yml"
axis: tool
version: 2
npm: '@example/demo'
pip: demo-example
tools: [npm, pnpm, yarn, bun, pip]
```

```md
:::install ./packages.yml
```

The `npm` field holds the package name shared by npm, pnpm, Yarn and Bun. The `pip` field holds the Python distribution name. Include only the names your tools need.

| Version | Argument for npm | Argument for pip |
| --- | --- | --- |
| `2` | `@example/demo@2` | `demo-example>=2,<3` |
| `2.4.1` | `@example/demo@2.4.1` | `demo-example==2.4.1` |

With this configuration, choosing pnpm shows `pnpm add @example/demo@2`. Choosing pip shows `python -m pip install "demo-example>=2,<3"`. The build runs locally without installing packages or contacting a registry.

Use [dependencies](./choices.md#depends) to link the installer to a language selection. If Python allows only pip, the installer selector disappears.

## Verify release files {#artifacts}

Create a release manifest in `docs/releases.yml` and save the shortcut `Ctrl+Tab` in `docs/cards/app-x64.txt`. The values below assume an 8-byte file with no trailing newline.

```yaml title="releases.yml"
version: 1.0.0
artifacts:
  - os: Windows
    cpu: x64
    version: 1.0.0
    file: cards/app-x64.txt
    bytes: 8
    sha256: b14734c4517eda8eaca5534d1ad04d50fd7a509a5ecf05bb377a6b6eb50fb234
```

```md
:::artifacts ./releases.yml
```

Tora resolves `file` relative to the manifest. It supports `.txt` and `.zip` files. The build stops if a file’s version differs from the top-level version or if the actual size or hash differs from the manifest.

Check the release file from the project root. Copy the byte count into `bytes` and the 64 hexadecimal digits from the second result into `sha256`.

```powershell title="PowerShell"
$file = Get-Item -LiteralPath ./docs/cards/app-x64.txt
$file.Length
(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
```

```sh title="Linux"
wc -c < docs/cards/app-x64.txt
sha256sum docs/cards/app-x64.txt
```

If you see `size mismatch`, check the file path and line endings first. A `SHA-256 mismatch` at the expected size means the contents differ from the file used to create the manifest. Confirm that you have the intended release before updating the manifest.

To offer multiple files, set a top-level choice axis such as `axis: cpu`. Each file’s `cpu` becomes its option ID. To use a different ID, add `option` to the file entry. Use `notes` for release notes. Define which CPUs are available for each operating system with `when` in `tora.yml`.

Readers can review the platform, version, size and SHA-256 before clicking the file name to start a download. When viewing offline help in a browser, the local file may open directly.

## Source snippets {#snippet}

Save the example you want to publish under `snippets/`. The directive below uses the file extension to choose the code block language. Tora displays the file as text without running the code or processing directives inside it.

```md
:::snippet ./snippets/sample-api.yml
```

Here is the file this page reads at build time.

:::snippet ./snippets/sample-api.yml

You can also [extract a method or compare two versions](./snippets.md#select).

## OpenAPI specifications {#openapi}

Pass the same file to `:::openapi` to generate a parameter table, a cURL request and sample responses for each path. To let readers edit the inputs, use [API request previews](./api-demo.md). To document types and required fields for each operation, [generate an API reference](./reference.md).

```md
:::openapi ./snippets/sample-api.yml
```

:::openapi ./snippets/sample-api.yml

## Supported inputs {#limits}

- Reference files in the current page’s folder or its subfolders. Tora rejects parent paths, external URLs and symbolic links that point outside the documentation root. Configuration files and code samples read directly by a directive have a 512 KiB limit per file.
- Manifests, tables and OpenAPI specifications use YAML or JSON. Supported snippet extensions are `js`, `mjs`, `ts`, `py`, `rs`, `go`, `java`, `cpp`, `c`, `cs`, `kt`, `swift`, `sh`, `ps1`, `lua`, `yml`, `yaml`, `json`, `toml` and `txt`.
- Define operations and responses in `paths` in an OpenAPI 3.x specification. A `$ref` must point **within the same specification**, as in `#/components/responses/OK`. Path and query parameters use their example values. Request and response bodies show the `example` or the first `value` in `examples` under `application/json`.
- Generated cURL commands always use `example.invalid`. They omit server addresses, headers and cookies from the specification. Only include values you can share publicly in your examples.

## Locate an error {#errors}

For an error such as `docs/guide.md:12 settings ./data/catalog.yml`, check the directive and file path on line 12 of `guide.md` first. If the message continues with `settings[0]`, it points to the first setting in `catalog.yml`.

| Error message | What to check |
| --- | --- |
| `missing or duplicate name/key` | Look for a missing or duplicate name or key in the same list. |
| `expected boolean restart` | Remove the quotes around `"true"` and save the YAML value as `true`. |
| `expected an axis for multiple options` | If you list several tools or downloads, declare `axis` and check the option IDs against it. |
| `expected a supported code file in snippets/` | Make sure the source file is under `snippets/` and its extension is supported. |
