---
id: search
group: Organizing docs
order: 40
description: Prioritize the right section when readers search for a command or setting. Add aliases so they can find a page by the names they already know.
aliases: [index, query, search history, Hangul initials, typo, keyboard shortcut]
symbols:
  - { kind: shortcut, name: "Ctrl+K", anchor: search }
  - { kind: shortcut, name: "⌘ K", anchor: search }
  - { kind: setting, name: aliases, anchor: aliases }
  - { kind: setting, name: symbols, anchor: symbols }
---

# Search and aliases

Press `Ctrl+K` or `⌘ K` and search for `symbols`. The first match leads to **Link commands and settings** on this page. When several pages mention the same term, you can designate the best page and heading for it.

## Link commands and settings {#symbols}

Suppose players see `/home` in a game and need instructions. Add `symbols` to the top of the page. Set `anchor` to the heading ID without the `#`.

```md title="docs/home.md"
---
kind: command
aliases: [return, teleport, recall]
symbols:
  - { kind: command, name: "/home", anchor: use }
  - { kind: setting, name: cooldown-seconds, anchor: cooldown }
---

# Return home

## Usage {#use}

Enter `/home` in chat.

## Cooldown {#cooldown}

Set `cooldown-seconds` to the number of seconds to wait before the next teleport.
```

After adding the file, try these searches and check where each result takes you.

| Query | Destination on this page | Match |
| --- | --- | --- |
| `/home` | `#use` | The command's `anchor` |
| `cooldown-seconds` | `#cooldown` | The setting's `anchor` |
| `recall` | Top of the page | The page's `aliases` |

Use `symbols` for results that should come first on an exact name match. Register names separately when punctuation changes the meaning, as in `/home` and `--home` or `C` and `C++`. Mentions of the same command in the body of other pages are searchable without additional entries.

Omit `anchor` to link to the top of the page. If you see `invalid symbol`, check that `name` and `kind` are present and that `anchor` matches an existing heading ID.

Readers can filter by `kind`, for example `command`, `setting` or `function`. The filter appears only when the results span more than one kind.

## Aliases and Hangul initials {#aliases}

Put page-specific names in the file's `aliases` as shown above. Define groups of equivalent terms for the entire project in `tora.yml`.

```yaml title="tora.yml"
aliases:
  - ["서비스 계정", "service account"]
  - ["저장 위치", "save location"]
```

Tora matches `서비스계정` and the Hangul initials `ㅅㅂㅅㄱㅈ` to `서비스 계정` automatically. With the group above, a search for `service account` also finds it. For a function name, try `openProject`, `open_project` or `open project`. If there are no results, **Search instead** suggests a nearby page title, heading, alias or symbol when available. To try it, register `openProject` as a function and type `opneProject`.

## Results that depend on choices {#scope}

If one page covers both player instructions and operator settings, put each heading inside its own case. Symbols linked to that heading inherit the same conditions. To restrict one symbol under a shared heading, use `when`.

```yaml title="tora.yml"
axes:
  audience:
    label: Audience
    scope: page
    default: player
    options:
      player: { label: Player }
      operator: { label: Operator }
```

```md title="docs/permissions.md"
---
symbols:
  - kind: permission
    name: stargate.home
    anchor: setup
    when: { audience: operator }
---

# Permission to return home

## Before you begin {#setup}

:::choice audience required
::case player
Save your home location before running the command.
::case operator
Check the permissions list to see if the group can teleport home.
:::
```

Add these files, select **Player** and search for `stargate.home`. Select **Include other options** to see the operator result marked **Switch & open**. Open it to select **Operator** and jump to `#setup`. To copy code from a result with different conditions, open the result first.

By default, search uses the current [project](./projects.md), language, edition and [selections](./choices.md). If your wiki and developer guide use separate [areas](./pages.md#areas), search covers both. To search a different project, switch to it first.

> All variants are part of the same static file. Keep passwords and real keys out of public documentation, including operator examples.

## Keyboard shortcuts and controls {#search}

| Action | Key or control |
| --- | --- |
| Open search | `Ctrl+K`, `⌘ K` or `/` |
| Select and open a result | `↑` or `↓`, then `Enter` |
| Show other matches on the same page | The `+` count next to the result |
| Copy source code | Open **Preview**, then select **Copy full code** |
| Search the current page | **More options → Find in this page** |
| Next or previous match | `Enter` or `Shift+Enter` |
| Close search | `Esc` |

Search runs in your browser. With an empty query, you see one row per page. Start typing to see matching passages and commands.

To keep a history, select the clock icon in search to open **History settings** and turn on **Save history on this device**. Tora retains up to six recently viewed pages and six queries that led to opened results. Empty the search field to remove individual entries. **Clear history** erases all entries and keeps the setting enabled. Turning off history also erases existing entries.

## Measure search performance {#measure}

Before publishing, try a few common queries. Check that the first result opens the right page, heading and choices. Compare matches for words repeated in the body with matches for commands in `symbols` to spot links to the wrong section.

To measure how long it takes to open search and display results, build the site you plan to publish and start a preview from the root of your docs project.

```sh
tora build
tora preview
```

1. Open the preview URL in your browser and select **Performance** in the developer tools.
2. Reload the page and start recording. Open search, enter your first query and stop recording when the results appear.
3. In the recording, measure the time to open the search box separately from the time between entering the query and seeing the results. Repeat the query to isolate the cost of the first search.

When comparing changes, use the same computer, browser, documents and queries for both runs.

Build the test server from the root of the Tora repository.

```sh
cargo build --release --manifest-path native/Cargo.toml -p tora-server
```

The test starts the server for you. Set `TORA_SERVER` to the absolute path of `native/target/release/tora-server`, named `tora-server.exe` on Windows. Set `TORA_CHROMIUM` to the absolute path of the Chromium executable and run this command in the same terminal.

```sh
cargo test --release --manifest-path native/Cargo.toml -p tora-studio --test search -- --ignored --nocapture
```

The benchmark runs 17 queries over 1,000 mixed Korean and English pages with 5,000 sections for 10 rounds. The `open` and `first` values measure the first search dialog opening and the first query. The `p50` and `p95` values show the median and 95th percentile of query times after the first round. Times are in milliseconds and exclude file downloads and painting.
