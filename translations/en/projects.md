---
id: projects
group: Organizing docs
order: 22
description: Add, reorder or remove projects in the Tora web editor. Host several guides on one site with separate navigation and search for each project.
aliases: [manage projects, add a project, remove a project, reorder, connect an existing folder, project list, switch projects, multiple wikis, monorepo, multiple projects]
symbols:
  - {kind: option, name: projects, anchor: config}
  - {kind: option, name: projects.slug, anchor: paths}
  - {kind: option, name: projectPosition, anchor: config}
---

# Multiple projects

In a server wiki, choose **Projects → Map plugin** to open the plugin guide. On mobile, open **More options → Projects**. If there is only one project, the reader hides the menu.

For user and developer guides that should share search results, use [navigation areas](./pages.md#areas). Group translations and older versions of the same page using [languages and versions](./publish.md#versions).

## Manage projects in the web editor {#editor}

Run `tora edit` at the wiki root. In the [web editor](./editor.md#open), open the **Page list** (문서 목록) and select **Manage projects** (프로젝트 관리). The management button is available even with one project. Each change automatically updates the wiki's `tora.yml`.

1. Select **Add project** (프로젝트 추가) and enter `Map plugin` as the name. Tora suggests a URL segment and folder path based on the name. Change the segment to `map` and the default folder becomes `projects/map`.
2. Select the **Game plugin** (게임 플러그인) template and choose **Add** (추가). To start without examples, keep the default **Blank page** (빈 문서). Open **Map plugin** in the list to edit the new pages.
3. In **Manage projects**, drag the handle on the left or use the up and down arrow buttons to reorder projects. You can move the wiki root as well. Reordering keeps existing URLs intact.

| Task | Steps |
| --- | --- |
| Connect an existing project | Choose **Connect existing folder** (기존 폴더 연결). Select a folder or enter a path relative to the wiki root, such as `plugins/map`, if the project is missing from the list. Choose the folder containing `docs`. |
| Rename a menu entry | Select the pencil and change the name. Leave it blank to use the project's title. |
| Change a URL | Select the pencil and edit the URL segment. Check existing links before publishing because they still point to the old address. |
| Remove a project | Select the trash icon, check the folder, then choose **Remove from list** (목록에서 삭제). The files stay on disk so you can reconnect the folder later. The wiki root cannot be removed. |

If someone saved the settings in another window, select **Reload** (다시 불러오기) and reapply your change. The local preview reflects the saved list immediately. To update the public site, [rebuild and deploy](#build).

## Create folders from the command line {#folders}

If you have a wiki already, treat its root as `wiki/` and add only the child project. To start from scratch, run these commands in the parent directory for `wiki/`.

```sh
tora create wiki --title "Server wiki" --locale en
tora create wiki/plugins/map --template game --title "Map plugin" --locale en
```

```text
wiki/
  tora.yml
  docs/
    index.md
  plugins/
    map/
      tora.yml
      docs/
        index.md
```

Edit the first heading and body in each `docs/index.md` to describe the product. To move an existing project, bring along its entire folder, including images, settings, and translations.

## Register projects in the root configuration {#config}

If you manage projects in `wiki/tora.yml`, list only the child projects under `projects` in display order. The wiki root comes first by default. The top-level `projectPosition` setting specifies how many projects appear before the root. For example, `projectPosition: 1` places the root second. Use Tora 0.8.0 or later in your build environment when you enable this setting.

```yaml title="wiki/tora.yml"
schema: 1
id: server-wiki
title: Server wiki
locale: en
url: https://docs.example.org/wiki/
projects:
  - path: plugins/map
    slug: map
```

In the plugin's `tora.yml`, add a unique ID such as `id: map-plugin`. Keep the existing `title`, `locale`, and `axes`. Keeping the same `id` when you rename a project lets readers retain their saved pages and choices.

## Folder names and public URLs {#paths}

| Setting | Purpose | If omitted |
| --- | --- | --- |
| `path` | Source folder relative to the root, resolving to `wiki/plugins/map/` in the example | Required |
| `slug` | One path segment in the public URL | Last folder name in `path` |
| `label` | Name in the project menu | Project `title` or home page title |

The example produces the paths below. If you publish the wiki at a different base path, update just the root `url`.

| Source | Web path | Offline file |
| --- | --- | --- |
| `wiki/docs/index.md` | `/wiki/` | `index.html` |
| `wiki/plugins/map/docs/index.md` | `/wiki/map/` | `map/index.html` |
| `wiki/plugins/map/docs/commands.md` | `/wiki/map/commands/` | `map/commands/index.html` |

To add another plugin, add an entry to the same list. This example keeps `/wiki/map/` after a folder move and shortens the product names only in the menu.

```yaml
projects:
  - {path: plugins/world-map, slug: map, label: Map}
  - {path: plugins/chat, slug: chat, label: Chat}
```

## Check and deploy {#build}

```sh
tora check wiki
tora dev wiki
```

Open the address in the terminal and switch between projects. If the destination has a home page in the language you're reading, it opens that translation. Otherwise, you get the project's default language. Each project has its own search, saved pages, and tutorial progress.

Stop `dev`, then build the website and offline help in separate folders.

```sh
tora build wiki
tora build wiki --target help --out help
```

- Upload the entire contents of `wiki/dist/` to the web server. Set the root `url` to include pages from all projects in `sitemap.xml`.
- Bundle all of `wiki/help/` with the app. For the map plugin, look up help keys in `map/help-map.json` and resolve the returned paths relative to `map/`.
- Run `tora edit wiki` to manage the full list. To open just the plugin, use `tora edit wiki/plugins/map`.

## Troubleshoot registration {#errors}

| Message | What to check |
| --- | --- |
| `Expected a local project directory` | Check the spelling and case of `path` against the folder on disk. Tora disallows `..`, absolute paths, and symbolic links. |
| `duplicate project id` | Assign distinct `id` values. Tora derives an ID from the title when you omit it. |
| `duplicate project label` | If two entries have the same name, add a `label` to one of them. |
| `Project slug conflicts` | A root page, translation folder, or redirect already uses the URL. Pick a different `slug`. |

The editor stops a save if project entries share YAML anchors or aliases. Replace those references with independent values.

When publishing after removing a project, replace the entire output directory on the static server to clear the old pages.
