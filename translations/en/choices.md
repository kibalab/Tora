---
id: choices
group: Organizing docs
order: 30
description: Show the right installation steps and file names for the OS and processor a reader selects. Share a link that opens the page with those choices.
aliases: [choices, platform, options, environment, conditions, audience, variants]
symbols:
  - { kind: setting, name: axes, anchor: axes }
  - { kind: directive, name: ":::choice", anchor: case }
  - { kind: directive, name: "::case", anchor: case }
  - { kind: setting, name: dependsOn, anchor: depends }
---

# Conditional content

Try changing **Operating system** at the top of this page. Windows has two installers, so you can choose an architecture. macOS has one installer, so you'll see just the file name.

## Choose an installer {#installer}

:::choice os required
::case windows
In **Settings → System → About**, check **System type**, then choose x64 or ARM64 below.
::case macos
Intel and Apple silicon Macs use the same Universal installer.
:::

:::choice cpu required
::case x64
Use `Photo-Windows-x64.msi`.
::case arm64
Use `Photo-Windows-arm64.msi`.
::case universal
Use `Photo-macOS-universal.dmg`.
:::

## Define the choices {#axes}

To reproduce this example in your own guide, add two entries under `axes` in `tora.yml`. The IDs `os` and `cpu` appear in the Markdown and URLs. Readers see the names in `label`.

```yaml title="tora.yml"
axes:
  os:
    label: Operating system
    scope: page
    default: windows
    options:
      windows: { label: Windows }
      macos: { label: macOS }
  cpu:
    label: Architecture
    scope: block
    dependsOn: [os]
    options:
      x64: { label: x64, when: { os: windows } }
      arm64: { label: ARM64, when: { os: windows } }
      universal: { label: Universal, when: { os: macos } }
```

| Setting | Where the control appears |
| --- | --- |
| `scope: page` | Once under the title of each page that uses this choice. This is the default. |
| `scope: block` | Before the block. If each case contains just one code block, the control appears in the code header. |
| `scope: site` | Under the page title wherever the choice is needed, as with `page`. |

Reuse the same ID wherever you want to share a choice. Selecting a value in one block updates all other blocks that use that ID. For translations, keep the ID and add localized labels, such as `labels: { ja: OS }` alongside `label: Operating system`.

## Write the variants {#case}

Save this content in `docs/index.md`. Start every directive at the beginning of a line, from `:::choice` to the closing `:::`. Put instructions that apply to everyone outside the blocks.

```md title="docs/index.md"
# Install Photo Organizer

## Choose an installer {#installer}

:::choice os required
::case windows
In **Settings → System → About**, check **System type**, then choose x64 or ARM64 below.
::case macos
Intel and Apple silicon Macs use the same Universal installer.
:::

:::choice cpu required
::case x64
Use `Photo-Windows-x64.msi`.
::case arm64
Use `Photo-Windows-arm64.msi`.
::case universal
Use `Photo-macOS-universal.dmg`.
:::
```

With `required`, the block must contain a `::case` for every ID in `options`. For a warning that applies only to certain operating systems, omit `required` and include just the relevant cases. If no case matches the selection, the block shows nothing.

## Narrow options based on an earlier choice {#depends}

`dependsOn: [os]` puts the operating system choice before the architecture. Each option's `when` specifies the parent ID and the values that allow that option. To share an option across Windows and Linux, first add `linux` to `os.options`, then set `when: { os: [windows, linux] }`. Also add `::case linux` to the `os required` block.

Try choosing ARM64 on Windows, then switch to macOS. Only Universal remains. Switch back to Windows to restore the ARM64 selection. The browser remembers choices by project ID and parent selection.

## Share a link with a selection {#link}

Open the [Windows ARM64 installation instructions](?os=windows&cpu=arm64#installer) and check the file name in the example above. To link to the page you just created from another page, use this Markdown.

```md
[Windows ARM64 installation instructions](./index.md?os=windows&cpu=arm64#installer)
```

Tora takes the first allowed value from the URL, the saved selection, `default`, then the first available option, in that order. If the URL specifies incompatible values for a required choice, such as `?os=macos&cpu=x64`, Tora prompts the reader to choose again.

For a heading that applies to just one option, place it inside the corresponding `::case` and give it a unique ID such as `{#setup}`. At build time, Tora adds the required conditions to Markdown links to that heading. [Search results](./search.md#scope) follow the same conditions.

## Troubleshoot a missing control {#troubleshooting}

- Check whether the current selection leaves only one available option. If all cases have identical content, Tora also combines them into a single view.
- For `unknown or duplicate case`, check that each case uses a valid option ID and that each ID occurs only once in the block.
- For `nested choice`, move the inner block outside the first one and describe the relationship with `dependsOn` and `when`.

With JavaScript disabled, readers see all cases with their labels. Hidden variants are included in the HTML and the search index. Keep administrator keys and private information out of them.
