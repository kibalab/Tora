---
id: tutorial
group: Content features
order: 46
description: Create Markdown checklists and step-by-step tutorials. Set prerequisites, save progress in the browser and let your app report completed steps.
aliases: [tutorial, checklist, personalization, host, progress]
symbols:
  - { kind: setting, name: tutorial, anchor: steps }
  - { kind: setting, name: requires, anchor: steps }
  - { kind: setting, name: revision, anchor: revision }
  - { kind: event, name: "tora:tutorial", anchor: host }
  - { kind: event, name: "tora:logout", anchor: reset }
tutorial:
  title: Practice opening a project
  steps:
    - id: prepare
      revision: 1
      title: Choose a project name
      field: projectName
      example: Small Garden
      expected: Pick a name to check in the next step. If you are practicing without the app, use the name shown above.
      help: When you open a file in a connected app, the current project name replaces the example.
    - id: open
      revision: 1
      requires: [prepare]
      title: Check the window title
      check: host
      expected: In a connected app, look for your chosen name in the window title. If you are practicing here, check the name from the previous step and mark this step complete.
      help: If you see another name, open your recent project again from the File menu.
---

# Step-by-step tutorials

In the [exercise on this page](#practice), mark the first step complete to unlock the second. The page’s front matter defines the order, checks and help for both steps.

The [inspector example](components.md) checks the task as you edit fields.

## Make a simple checklist {#checklist}

Use a Markdown list for tasks that readers can complete in any order. Write `[ ]` for an empty box or `[x]` for a checked one.

```md
- [ ] Check the default folder
- [ ] Open a sample file
- [x] Turn on autosave
```

The browser remembers which items the reader checks. If you often change the order or wording, give each step a stable ID as shown below.

## Define the steps {#steps}

Create the following file. Tora appends the exercise to the page. Use `expected` to describe what readers should see and `help` to suggest what to try if they see something else.

```md title="docs/tutorial.md"
---
id: tutorial
tutorial:
  title: Practice opening a project
  steps:
    - id: prepare
      revision: 1
      title: Choose a project name
      field: projectName
      example: Small Garden
      expected: Pick a name.
      help: You can use the example name.
    - id: open
      revision: 1
      requires: [prepare]
      title: Check the window title
      check: host
      expected: The project name appears in the window title.
      help: Reopen the project from the File menu.
---

# Open a project

Open the file you want to work on in the app and follow the two steps below.
```

Each step needs a unique `id`, an integer `revision` of at least 1, a `title`, an `expected` result and `help`. In `requires`, list only the IDs of earlier steps, each at most once. To unlock a third step after the reader completes both of the first two, set `requires: [prepare, open]` on the third step.

To link to a step, append its ID to `#kd-step-`. For example, `#kd-step-open` links to the second step. The instructions and help are available even when JavaScript is disabled.

## Track progress across revisions {#revision}

The current browser stores manual completion records separately for each project, page, language and edition. If storage is unavailable, readers see **Unsaved**.

- Keep the `id` and `revision` when fixing a typo.
- When you change what readers need to verify, increase that step’s `revision`. Readers who finished it earlier will need to check it again.
- If you revise only the first step, the second step locks temporarily. Once the reader completes the first step again, Tora restores the previous completion record for the second step if its revision is unchanged. To require both checks again, increase both revisions.

## Send check results from an app {#host}

Skip this integration if readers mark every step themselves. If you embed help in your app, wait **until the page has loaded**, then send all current values to the help page’s `document` in one event. These values match the [exercise on this page](#practice).

```js title="Run in embedded help"
document.dispatchEvent(new CustomEvent('tora:tutorial', {
  detail: {
    site: 'tora-guide', page: 'tutorial', locale: 'en', edition: '0.15.0',
    fields: { projectName: 'Summer Garden' },
    checks: { open: { revision: 1, status: 'passed' } }
  }
}))
```

| Event field | Value to send |
| --- | --- |
| `site` | The `id` in `tora.yml`. Set a stable ID when integrating with an app. |
| `page` | The page’s front matter `id`. By default, it is the relative path without the file extension. |
| `locale` and `edition` | The current language and edition IDs. These default to `und` and `current`. |
| `fields` | Public display values keyed by the `field` names in your steps. |
| `checks` | The current `revision` and `status` for each step, keyed by step ID. |

Set `field` to `projectName`, `appVersion` or `platform` and supply a public `example`. If the app sends an empty value or one longer than 120 characters, the example stays in place. Keep passwords, personal data and private paths out of these events.

Only steps with `check: host` use app results. A `passed` step counts as complete once the reader finishes its prerequisites. The other statuses are `failed`, `skipped` and `unavailable`. The app result stays visible even when the reader marks a step complete manually. Never use tutorial progress to make access control decisions.

## Clear app data and progress {#reset}

Each event replaces all previous app values. Send the full set of fields and check results every time. Tora keeps app values and automatic check results out of browser storage.

- **Reset progress** clears manual check marks and the app data on the page.
- **Clear app data** keeps manual progress and blocks new app data until the reader reopens the page.
- On logout, send the event below. The page clears the current app values and restores the public examples. You can send new values when the reader opens another project.

```js
document.dispatchEvent(new Event('tora:logout'))
```

## Try it {#practice}

1. Check only the first step and reload. If the browser allows storage, the progress indicator still reads **1 / 2 complete**.
2. Check the second step. Without an app connected, you’ll see **App check unavailable** alongside **2 / 2 complete**.
3. Choose **Reset progress** to clear both steps.
