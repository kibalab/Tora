---
id: publish
group: Publishing
order: 60
description: Publish a multilingual documentation site, keep older versions online and link directly from your app to a section of its offline help.
aliases: [deploy, offline, in-app help, multilingual, translation, version, upgrade, rollback]
symbols:
  - {kind: command, name: "tora build", anchor: web}
  - {kind: file, name: "help-map.json", anchor: help}
  - {kind: setting, name: locales, anchor: versions}
  - {kind: setting, name: editions, anchor: versions}
help:
  guide.publish: web
  guide.offline: help
---

# Publish a website and offline help

## Deploy the website {#web}

From the parent directory of your [first wiki](./index.md#create), run the following commands. To build elsewhere, use the same `tora.yml` and `docs/`. Keep any images, attachments, translations, older editions and linked projects at their original relative paths.

```sh
tora check manual
tora build manual
```

Both commands run without prompts and return a nonzero exit code on error. Once both succeed, publish **only the contents of `manual/dist/`** to a static web server. Use [`--out`](./cli.md#paths) to change the output directory.

To serve the site at `https://docs.example.org/recorder/`, place the home page at `recorder/index.html`. If the public URL is fixed, add it to the configuration.

```yaml title="Add to manual/tora.yml"
url: https://docs.example.org/recorder/
```

For a different URL on each build, run `tora build manual --url https://docs.example.org/recorder/`. The override applies to that build and leaves `tora.yml` unchanged.

Tora uses `url` for canonical links, links to translations, and `sitemap.xml`. Include the trailing `/`. Links between pages and images are relative, so they also work in the local preview.

Replace the entire output directory on each deploy. Copying over the previous files can leave deleted pages and old search indexes on the server. Open the home page, visit a nested page directly, and check that an unknown URL returns 404.

## Publish from Git {#git}

Commit `tora.yml`, `docs/`, translations and example sources. In an empty folder, `tora create` excludes `dist/` from Git. Check your own ignore rules in an existing repository.

- Copy the [GitHub Pages example](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/pages.yml) to `.github/workflows/pages.yml` and select GitHub Actions under Settings → Pages. Pushing to main checks the sources and builds with the site's URL.
- Run the [Jenkins pipeline](https://github.com/kibalab/Tora/blob/v0.15.0/examples/workflows/Jenkinsfile) on a Linux agent with the CLI on PATH. The job checks the wiki and archives `dist/`. Use an approved job for production deployment.

Keep `assets/tora-license.txt` with web and offline output. See the [distribution notes](https://github.com/kibalab/Tora/blob/v0.15.0/NOTICE.md).

## Help search engines and AI tools find your docs {#seo}

Name the task in the page title. Use `description` to explain what the reader can accomplish in one or two sentences. If you leave it out, Tora uses the first ordinary paragraph, skipping code blocks and conditional examples.

```md title="manual/docs/export.md"
---
description: Export a recording as a WAV or MP3 file and choose where to save it.
---
# Export a recording
```

With `url` set, a web build puts each page’s canonical URL and links to its translations in the same edition in both HTML and `sitemap.xml`. The `llms.txt` directory lists links and summaries by language and edition for AI tools that read it. Offline help omits these files.

- At the domain root, Tora generates `robots.txt` with the sitemap address. If the host already has a policy, review both files and preserve the rules you need.
- For a subdirectory like the example above, add `Sitemap: https://docs.example.org/recorder/sitemap.xml` to the host’s existing `/robots.txt`.
- After publishing, open the sitemap and a few pages while signed out. Once you verify ownership in [Google Search Console](https://search.google.com/search-console/), you can submit the sitemap and check indexing with URL Inspection.

## Open a help section from your app {#help}

Suppose you want the help button beside **Storage location** in a recording app to open the relevant instructions. Add a `help` entry to the page and set its value to the section's stable ID.

```md title="manual/docs/settings.md"
---
id: settings
help:
  settings.save.location: location
---

# Recording settings

## Storage location {#location}

If you change the storage location, existing recordings stay in the original folder.
```

```sh
tora build manual --target help --out help
```

Bundle the entire `manual/help/` directory with your app. With only the default language and edition and the single key above, `help/help-map.json` contains the following entries.

```json
{
  "fallback": "index.html",
  "topics": {
    "settings.save.location": "settings/index.html#location"
  }
}
```

1. Read `help-map.json` in the app and look up `settings.save.location` in `topics`.
2. Open the matching path or use `fallback` if the key is missing. Resolve both paths relative to the folder containing the JSON file.
3. Disconnect from the network and open `help/index.html`. Test search and navigation before shipping. Depending on how the app opens local files, you may need to pass `#location` separately as a URL fragment.

Help keys must be unique within each combination of edition and language. Keep a key stable when moving a page so the app can keep using it. If you [build multiple projects together](./projects.md#build), each project has its own map in its output folder.

## Translations and previous editions {#versions}

This guide uses edition ID `0.15.0`. Its edition prefix is empty, so Korean is at `/docs/`, English at `/docs/en/`, and Japanese at `/docs/ja/`. The version appears above the page title. The edition menu appears only when the page exists in multiple editions.

When you first give an unversioned guide a version number, set `storageId: current` on that edition to keep existing bookmarks and tutorial progress. This guide uses that setting. Leave it off the next edition so each edition has its own storage ID.

The sample project below uses Korean as its default language and publishes both 2.x and 1.x. If `tora.yml` already contains `locale`, edit that entry.

```yaml title="manual/tora.yml"
locale: ko
locales:
  ko: { label: 한국어, prefix: "" }
  en: { label: English, prefix: en }
  ja: { label: 日本語, prefix: ja }
edition: v2
editions:
  v2: { label: "2.x", prefix: v2 }
  v1: { label: "1.x", prefix: v1 }
```

| Home page source | Path on the site | Lookup key for `settings.save.location` |
| --- | --- | --- |
| `docs/index.md` | `/v2/` | `settings.save.location` |
| `translations/en/index.md` | `/v2/en/` | `v2/en/settings.save.location` |
| `translations/ja/index.md` | `/v2/ja/` | `v2/ja/settings.save.location` |
| `editions/v1/docs/index.md` | `/v1/` | `v1/ko/settings.save.location` |
| `editions/v1/translations/en/index.md` | `/v1/en/` | `v1/en/settings.save.location` |

These keys assume the settings page in each folder defines the same `help` entry. The default edition uses `prefix: v2`, so `index.html` at the site root redirects to `v2/index.html`.

- Use the same page `id` in every language. The language menu can then match pages even if their filenames differ.
- Languages and editions without a matching page are absent from the menu. If a translation is incomplete, navigation also lists the missing pages in the default language, marked with that language's name.
- Reuse anchors such as `{#location}` across translations so readers can share section links.
- Before starting a new edition, copy `docs/` and `translations/` into `editions/<previous-edition-id>/`. Assign a path prefix to the previous edition, set `edition` to the new ID, and update the files in the top-level folders.

## Upgrade an existing project {#upgrade}

1. Back up `tora.yml`, your source files, the CLI executable and the deployed output. If you used a separate command to build example projects, [register the projects](./projects.md#config) and switch to `tora build`.
2. Set up the [new CLI](./cli.md#install) and verify its version from the documentation project root. Choose empty output directories for both builds.

```sh
tora --version
tora check
tora build --out site-next
tora build --target help --out help-next
tora preview --out site-next
```

3. Compare page IDs and paths in the old and new `pages.json` files. Check your app's keys in `help-map.json` and test [tutorial events](./tutorial.md#host) in the app.
4. Switch the deployment to the new directory. To roll back, switch back to the previous output and restore the matching source files and CLI executable.

The browser looks up saved pages and tutorial progress using the site origin and project ID. Records are separate for each language and edition. Changing the domain or storage key does not migrate existing records automatically.
