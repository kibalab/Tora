---
id: reference
group: Automation
order: 52
description: Generate Markdown API docs from OpenAPI, JavaScript, TypeScript or Python with tora api. Check when the docs fall out of date.
aliases: [API documentation, automatic generation, OpenAPI, TypeScript, JavaScript, JSDoc, Python, docstring]
symbols:
  - { kind: command, name: "tora api", anchor: generate }
  - { kind: command, name: "tora api --watch", anchor: watch }
  - { kind: command, name: "tora api --check", anchor: check }
---

# Generate API documentation

`tora api` turns one specification or source file into one Markdown page. The page appears in the **API** group. You can link to it and search it like any other page.

| What you need | How to get it |
| --- | --- |
| HTTP paths, parameters and response fields | Generate from [OpenAPI](#openapi) |
| Function and class declarations with comments | Generate from [JavaScript or TypeScript](#typescript) or [Python](#python) |
| Fixed request and response examples inside an existing page | Use the [`:::openapi` directive](./extensions.md#openapi) |
| Request code that changes with reader input | Configure [`apiDemo`](./api-demo.md#configure) |

## Generate your first page {#generate}

Save the [OpenAPI specification below](#openapi) as `notes.yml` at the root of an existing Tora project. If you don't have `docs/index.md`, [create a project](./create.md) first.

```sh
tora api --from notes.yml --out docs/reference/notes.md
tora api --from notes.yml --out docs/reference/notes.md --check
tora check
```

The first command also creates `docs/reference/` if needed. The second verifies that the output matches the source. On the first run, these commands print the following lines in order.

```text
Tora · API generated · docs/reference/notes.md
Tora · API up to date · docs/reference/notes.md
```

Run `tora dev` and search for `readNote` to jump to `GET /notes/{id}`. To link from `docs/index.md`, add these links.

```md
[Read a note](./reference/notes.md#api-readnote)
[Note fields](./reference/notes.md#api-note)
```

## Paths and languages {#paths}

From a parent directory, specify the project with `tora api ./manual --from notes.yml --out docs/reference/notes.md`. Both `--from` and `--out` are relative to `manual/`. Generate the Markdown in the folder configured for each edition and language.

| Target | Example `--out` path |
| --- | --- |
| Default documentation | `docs/reference/notes.md` |
| English translation | `translations/en/reference/notes.md` |
| Earlier edition `v1` | `editions/v1/docs/reference/notes.md` |
| English translation of the earlier edition | `editions/v1/translations/en/reference/notes.md` |

Generated table headings are in Korean if the document language is Korean or unspecified. All other languages use English headings. Descriptions retain the original wording.

## OpenAPI specifications {#openapi}

Tora reads `paths` from OpenAPI 3.x files in JSON or YAML. When a path and an operation define a parameter with the same name and location, the operation's description takes precedence. Tables list request and response content types, status codes, required fields, arrays and nested objects.

`$ref` can only point within the same file. The response below references `Note`, which gets a separate schema section. Even a self-referencing schema appears only once.

```yaml title="notes.yml"
openapi: 3.1.0
info: { title: Notes, version: "1.0" }
paths:
  /notes/{id}:
    get:
      operationId: readNote
      summary: Read one note
      parameters:
        - name: id
          in: path
          required: true
          schema: { type: string }
      responses:
        "200":
          description: The requested note
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Note" }
components:
  schemas:
    Note:
      type: object
      required: [title]
      properties:
        title: { type: string, description: Note title }
```

Here, `readNote` determines the operation's search term and section ID, `api-readnote`. Changing only `summary` keeps the ID stable. The table for `Note` appears under `api-note` with `title` marked as a required string. Tora omits server URLs and response `example` values from generated pages.

## JavaScript and TypeScript {#typescript}

```ts title="src/plugin.ts"
/**
 * Show how many seconds remain before a player can return home.
 * @param player - Player name
 * @param seconds - Seconds remaining
 * @returns Message to show in chat
 */
export function cooldown(player: string, seconds = 5): string {
  return player + " can return home in " + seconds + " seconds."
}
```

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md
```

The generated `#api-cooldown` section shows `cooldown(player: string, seconds?): string`. Tora doesn't infer a type from the default value `5`. To display a type, write `seconds: number = 5` in the declaration or specify `@param {number} seconds` in JSDoc.

- Tora reads exported declarations and public members from `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts` and `.cts` files.
- It supports functions, classes, interfaces, type aliases, enums and variable declarations, as well as renamed exports in the same file and common assignments to `exports.name` and `module.exports`.
- It displays JSDoc descriptions and `@param`, `@returns`, `@throws`, `@deprecated` and `@example`. Place `@internal`, `@private` or `@ignore` immediately above a declaration to exclude it.
- Choose the file that contains the actual declarations. Tora skips re-exports from other files, dynamically added members and computed names.

## Python plugins {#python}

```python title="tools/convert.py"
def export_map(name: str, scale: int = 1) -> str:
    """Export the map and return its file path."""
    return f"{name}.png"
```

```sh
tora api --from tools/convert.py --out docs/reference/convert.md
```

The `#api-export_map` section contains `def export_map(name: str, scale: int=...) -> str` and a one-line description. Tora shows default values as `...`. To tell readers the default scale, include it in the docstring.

Tora reads top-level functions, classes and their immediate methods in `.py` files. It supports `async def` and multiline parameter lists. It skips names starting with an underscore except for `__init__`. It doesn't interpret `__all__`, members added by decorators or nested classes.

## Regenerate on save {#watch}

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --watch
```

This command generates the page once, then watches `src/plugin.ts` for saves. After a burst of changes, it waits briefly and reads the most recent version. Watching continues if your editor replaces the source with a new file. Rerun the command if you change only another source file or the project configuration.

On a syntax error, Tora keeps the previous page and reports the problem in the terminal. Fix and save the source to regenerate the page. For a preview, run `tora dev` in another terminal. Press `Ctrl+C` to stop watching. Use `--watch` and `--check` separately.

## Check for outdated pages {#check}

When public declarations change, **rerun the same generation command**. `build` reads the saved pages. Add `--check` to the generation command before building.

```sh
tora api --from src/plugin.ts --out docs/reference/plugin.md --check
tora check
```

The first command exits with code 1 if the page is missing or out of date. It leaves the filesystem unchanged. The second checks all saved pages, including links from other pages to the updated API.

| Error | How to fix it |
| --- | --- |
| `API documentation missing or out of date` | Generate without `--check`, then review the changes to the Markdown. |
| `Refusing to overwrite` | Tora protects hand-edited pages and pages generated from other paths. Choose a new `--out` path, compare the two files and move handwritten explanations into a separate guide. |
| `No supported public API declarations or operations found` | Check for direct exports, private functions or missing operations in OpenAPI `paths`. |
| `Duplicate operationId` | Give each operation in the specification a unique `operationId` and update any links to it. |

## Input limits and publication checks {#limits}

- Use regular UTF-8 files inside the project. External URLs, parent paths, symbolic links and YAML aliases are unsupported. Tora reads the source without running it or loading its modules.
- Input is limited to 1 MiB. The page body and index together can use up to 2 MiB. Each page can have up to 256 sections and 4,096 table entries. Split large APIs across files.
- This command extracts a subset of declarations and specification data. Run language syntax checks and OpenAPI validation separately. Review the output for type literals, enum values, comments and JSDoc examples before publishing.
