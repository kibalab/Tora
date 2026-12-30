---
id: pages
group: [Organizing docs, Pages and navigation]
order: 20
description: Add Markdown pages, arrange the sidebar and give your wiki and developer docs separate menus. Keep old links working after you move a file.
aliases: [navigation, page order, front matter, section ID, moving files, logo]
symbols:
  - { kind: setting, name: sidebar, anchor: add }
  - { kind: setting, name: toc, anchor: add }
  - { kind: setting, name: slug, anchor: paths }
  - { kind: setting, name: redirects, anchor: paths }
  - { kind: setting, name: nav.yml, anchor: nav }
  - { kind: setting, name: docsLabel, anchor: label }
  - { kind: setting, name: logo, anchor: logo }
  - { kind: setting, name: areas, anchor: areas }
  - { kind: directive, name: ":::directory", anchor: directory }
---

# Pages and navigation

## Add a page {#add}

Your home page is `docs/index.md`. Add `install.md` in the same folder and Tora will publish it at `/install/` by default. The YAML between the two `---` lines is the page's front matter.

```md title="docs/install.md"
---
id: install
group: How-to guides
order: 10
description: Choose where to save new screenshots.
---

# Installation and setup

## Default folder {#location}

Choose a folder under **Settings → Storage**.
```

- Use a single `#` heading for the page title. If the front matter includes `title`, that value takes priority and you can omit the `#` heading.
- The page outline lists `##` and `###` headings. You can also link to deeper headings.
- To hide the sidebar on this page, add `sidebar: false` to the front matter. To hide just the page outline, use `toc: false`.
- `{#location}` gives the section a stable ID. Keep it when you rename the heading so links to `#location` still work. IDs must be unique within a page. The `kd-` prefix is reserved.

## Link pages and files {#links}

Link from `docs/index.md` to the **Default folder** section on the new page.

```md title="docs/index.md"
[Change the save folder](./install.md#location)
```

Write links relative to the current Markdown file. From `docs/usage/export.md`, for example, use `../install.md#location`. Tora converts links to the appropriate URLs for the web and [offline help](./publish.md#help) at build time.

Put images and attachments in the document folder for the current language and edition. This example uses `docs/images/location.png` and `docs/files/keys.pdf`. Set the link title to `"download"` to ask the browser to download the file under its original name.

```md title="docs/install.md"
![Menu for choosing a save folder](./images/location.png)
[Download the keyboard shortcuts](./files/keys.pdf "download")
```

`check` verifies links to internal pages, sections and attachments. It skips availability checks for external websites. Images must be local files.

## Keep URLs and page IDs stable {#paths}

Tora uses `id` to match pages across translations, editions and navigation lists. The `slug` sets the output path. Both default to the path relative to `docs/` without the file extension.

| Markdown file | Default ID | Default web URL |
| --- | --- | --- |
| `docs/index.md` | `index` | `/` |
| `docs/usage/index.md` | `usage/index` | `/usage/` |
| `docs/usage/export.md` | `usage/export` | `/usage/export/` |

To move `install.md` to `docs/usage/setup.md` while keeping `/install/`, set both values in the front matter. Update Markdown links that point to the file to use its new location.

```yaml title="Front matter in docs/usage/setup.md"
id: install
slug: install
```

To redirect the old URL to the new one, keep `id: install` and omit `slug`. The following configuration looks up the page with ID `install` in the default language and edition, then generates an HTML redirect from `/install/` to `/usage/setup/`. Put the old path on the left and the page ID on the right.

```yaml title="tora.yml"
redirects:
  install: install
```

A redirect that overlaps an existing page produces an `invalid redirect` error. Also, `docs/usage.md` and `docs/usage/index.md` share a default URL. Set a different `slug` on one of them.

## Set the navigation order {#nav}

Lower `order` values come first. The default is 0 for `docs/index.md` and 100 for other pages. Tora breaks ties by output path. Pages with the same `group` appear together at the position of the first page. See [nested sidebars](./nav-tree.md#groups) to create subcategories.

For larger guides, put groups and ordering in `nav.yml` in the document folder. In this example, the home page has ID `index` and the installation page has ID `install`.

```yaml title="docs/nav.yml"
- title: Getting started
  pages: [index, install]
```

List page IDs under `pages`. Tora numbers them from 0 in the order shown. Unlisted pages keep their existing `group` and `order` and remain public. Include every ID if you want to control the entire sequence. Give each translation its own `nav.yml` in the corresponding folder.

## Label your documentation {#label}

`docsLabel` adds a short description next to the product name. For multilingual guides, you can supply one label per language, such as `docsLabel: { en: User manual, ja: ユーザーマニュアル }`. Languages without a label display only the product name.

```yaml title="tora.yml"
title: Capture Tool
docsLabel: User manual
```

## Add a logo {#logo}

Place `images/capture.svg` in your project and specify its path relative to `tora.yml`. The icon appears next to the product name and in the browser tab. Tora supports SVG, PNG, JPG and WebP and bundles the image with offline help.

```yaml title="tora.yml"
title: Capture Tool
logo: images/capture.svg
```

This guide uses the built-in **TORA** wordmark with `logo: tora`. It changes color with the theme, needs no separate file and replaces the visible product name. The browser tab and the accessible name of the home link still use `title`.

## Separate the wiki and the developer guide {#areas}

Use `areas` to give a product's wiki and developer guide separate navigation while **sharing search and saved pages**. For separate logos, languages and search scopes, see [Multiple projects](./projects.md).

Keep `docs/index.md` and create `docs/developer/index.md` with the heading `# Developer guide`. If both files use their default IDs, this configuration adds **Wiki** and **Developer guide** tabs.

```yaml title="tora.yml"
areas:
  - home: index
    label: Wiki
    labels: { ja: ウィキ }
  - home: developer/index
    label: Developer guide
    labels: { ja: 開発者ガイド }
    folders: [developer, api]
```

- Omit `folders` for the first area. It collects all pages that don't belong to another area.
- For each additional area, list folder names directly under the document folder. In the example, `docs/developer/` and `docs/api/` share a navigation list. A folder can belong to only one area.
- Set `home` to the **page ID** to open when a reader selects the tab. If you see `Missing area home`, check that the area contains a page with that ID in the current language and edition. Tora hides the tabs when only one area is available.

## Build a link directory {#directory}

Follow `:::directory` with a bulleted list. Start each item with one link and finish with a short description. Keep images and additional links out of the description. The next paragraph resumes normal text, so no closing marker is needed.

```md title="docs/index.md"
:::directory

- [Installation and setup](./install.md) Check the save location after installation.
- [Save location](./install.md#location) Change the default folder.
```

## Save pages and sections {#save}

Select **More options → Save page** to save the current page. Use the bookmark beside a heading to save just that section. Opening an item under **More options → Saved pages** also restores [choices such as the operating system](./choices.md). This browser keeps separate lists for each project, language and edition.
