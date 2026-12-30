---
id: translating
group: Organizing docs
order: 24
description: Start a missing translation, review paragraphs changed since the last approval and compare documentation editions.
aliases: [translations, changed paragraphs, multilingual, version comparison, translation review]
---

# Translations and editions

The range of a setting changed from 1–16 to 1–8. Which manuals need an update? Open **번역 및 버전 관리** in the editor to see the review status of each page in each language. Select **검토할 문서만** to hide pages that are up to date.

## Start a translation {#setup}

1. Set the source language with `locale` in `tora.yml`. The [language and edition example](./publish.md#versions) uses Korean.
2. Choose **번역 및 버전 관리 → 언어 추가**. Enter the language code `en` and label `English`. The editor registers the language in `tora.yml`.
3. Select **누락 → 원문 복사해 시작** on a missing translation. For `docs/setup/frame.md`, this opens a copy at `translations/en/setup/frame.md`. Translate the text and save the page.
4. Keep the page `id` and section IDs such as `{#size}`. A matching `id` links two pages even if the filenames differ. If omitted, the ID defaults to the relative path without the extension.

## Review changed paragraphs {#review}

Select a status to read the original and translation side by side. **미검토** means no review has been recorded yet. When a source page disappears, **원문 없음** flags the translation and leaves its file intact.

Choose **검토 완료** to save `frame.md.tora-source` beside the translation. Commit both files together. This record includes the entire source text at the last review and the results of structural checks. Anyone receiving the project sources also receives that previous text.

When the source changes, **최신** changes to **수정 필요**. Select it to see the previous and current paragraphs with line numbers. The editor also flags differences in section IDs, heading order and depth, code examples, image paths, help keys, navigation position, tutorial settings and component configuration. You can approve intentional differences after checking them.

## Share resources {#shared}

Save a file once in `shared/` at the project root and refer to it with `@shared/` in every language. Both the Korean and English pages can use these same references.

```markdown
![Frame](@shared/frame.png)

:::snippet @shared/snippets/Frame.cs
```

Component options such as `source: "@shared/setup.json"` follow the same rule. Changes to a referenced snippet file or shared data for a component with source permission trigger a review even if the source text stays the same. To stop the build when code changes, configure [snippet change checks](./snippets.md#review).

## Compare editions {#versions}

With two or more editions configured, select **버전 비교**. Pick the earlier edition, the edition to compare and the language. Select **변경된 문서만** and open an added, changed or removed page using **추가**, **변경** or **삭제**. For English in `v1` and current edition `v2`, Tora matches page IDs under `editions/v1/translations/en/` and `translations/en/`.

## Check before publishing {#cli}

Run these commands at the project root. `--check` fails if any translation in the selected edition still needs review. Use `--json` for machine-readable output. For a site with multiple projects, run the check in each project folder.

```sh
tora translations
tora translations --edition v2 --check --json
tora compare --from v1 --edition v2 --locale en
```
