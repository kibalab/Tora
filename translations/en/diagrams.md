---
id: diagrams
group: Content features
order: 45
description: Try 11 types of Mermaid diagrams in Markdown, including flowcharts and sequence diagrams. Tora renders them as SVG so they work offline.
aliases: [Mermaid, diagrams, flowchart, sequence, SVG]
symbols:
  - { kind: directive, name: flowchart, anchor: flowchart }
  - { kind: directive, name: sequenceDiagram, anchor: sequence }
  - { kind: directive, name: stateDiagram-v2, anchor: state }
  - { kind: directive, name: classDiagram, anchor: class }
  - { kind: directive, name: erDiagram, anchor: er }
  - { kind: directive, name: mindmap, anchor: mindmap }
  - { kind: directive, name: gitGraph, anchor: git }
  - { kind: directive, name: gantt, anchor: gantt }
  - { kind: directive, name: pie, anchor: pie }
  - { kind: directive, name: timeline, anchor: timeline }
  - { kind: directive, name: journey, anchor: journey }
---

# Diagrams

Set the language of a Markdown code block to `mermaid`. Tora renders it as SVG at build time, so the diagram also works offline. Select **Source** on any diagram to copy the syntax used in the examples below.

## Flowcharts {#flowchart}

Put a decision inside `{ }` and each possible answer inside `| |` after an arrow. This example shows how to choose a file name when the folder already contains a file with the same name.

```mermaid title="Save a screenshot"
flowchart TD
  accDescr: If the name is taken, append a number. Otherwise, save the file under the name you entered.
  A([Capture complete]) --> B{File name taken?}
  B -->|Yes| C[Append a number]
  B -->|No| D[Keep the name]
  C --> E[(Save to folder)]
  D --> E
```

Both `C` and `D` lead to node `E`. Set the label and shape the first time you use a node, then refer to it by ID. This minimal example includes the opening and closing fences.

````md
```mermaid title="Steps to save a file"
flowchart LR
  A[Capture] --> B[Preview] --> C[Save]
```
````

Use `TD` or `TB` to draw from top to bottom, or `BT` to draw from bottom to top. For a horizontal layout, use `LR` for left to right or `RL` for right to left.

To group steps that take place in the same app, put their nodes between `subgraph` and `end`. Paste the following into an empty `mermaid` block.

```text title="Group related steps"
flowchart TD
  A([Press shortcut]) --> B
  subgraph editor [Editor]
    B[Select area] --> C[Annotate]
  end
  C --> D[(Save file)]
```

Select **Expand diagram**, then press `+` or `-` to zoom and `0` to fit the diagram to the window. When zoomed in, drag with the mouse or swipe to pan. Press `Esc` to close the viewer.

## Sequence diagrams {#sequence}

After `actor` or `participant`, enter a short ID for use in messages. Put the display name after `as`. In this example, solid arrows `->>` represent requests and dashed arrows `-->>` represent responses. Close the branches defined by `alt` and `else` with `end`.

```mermaid title="Return home on a game server"
sequenceDiagram
  autonumber
  actor P as Player
  participant S as Server
  participant M as Location store
  P->>S: /home
  S->>M: Look up home
  M-->>S: Search result
  alt Home exists
    S-->>P: Move to saved location
  else First use
    S-->>P: Explain /sethome
  end
```

## State diagrams {#state}

Use `[*]` for the start and end. Put the destination state after the arrow and the action that triggers the transition after `:`. For example, pressing **Pause** takes the recorder from **Recording** to **Paused**.

```mermaid title="Recording controls"
stateDiagram-v2
  [*] --> Idle
  Idle --> Recording : Start
  Recording --> Paused : Pause
  Paused --> Recording : Resume
  Recording --> Saving : Stop
  Saving --> [*]
```

## Class diagrams {#class}

Use `*--` to connect a whole to its parts. Put the multiplicity at either end in quotation marks.

```mermaid title="Albums and photos"
classDiagram
  direction LR
  class Album {
    +String title
    +add(photo)
  }
  class Photo {
    +String fileName
    +export()
  }
  Album "1" *-- "0..*" Photo : contains
```

## Entity relationships {#er}

The symbol `||` means exactly one, and `o{` means zero or more. Here, a photo can have any number of export records.

```mermaid title="Export history for each photo"
erDiagram
  PHOTO ||--o{ EXPORT : "records"
  PHOTO {
    int id PK
    string name
  }
  EXPORT {
    int id PK
    int photo_id FK
    datetime created_at
  }
```

## Mind maps {#mindmap}

Indent child items beneath their parent. Use the same number of spaces for all items at a given level.

```mermaid title="Screenshot tool menus"
mindmap
  root((Capture))
    Select area
      Full screen
      Window
    Edit
      Crop
      Annotate
    Share
      Save file
      Copy
```

## Branches and merges {#git}

The command `branch shortcuts` creates a branch and switches to it. Return to the main branch with `checkout main`, then run `merge shortcuts` to merge the changes.

```mermaid title="Merge a shortcut change"
gitGraph
  commit id: "Start"
  branch shortcuts
  commit id: "Change key"
  commit id: "Test"
  checkout main
  commit id: "Update docs"
  merge shortcuts tag: "v1.2"
```

## Gantt charts {#gantt}

Specify a start date in `YYYY-MM-DD` format or put the ID of a prerequisite task after `after`. Use `d` for days, `w` for weeks and `h` for hours.

```mermaid title="Prepare a new release"
gantt
  dateFormat YYYY-MM-DD
  axisFormat %m/%d
  section Development
  Add shortcut :done, keys, 2026-04-06, 3d
  Test compatibility :active, check, after keys, 2d
  section Release
  Update guide :docs, 2026-04-08, 2d
  Build installer :crit, build, after check docs, 1d
  Ship :milestone, after build, 0d
```

## Pie charts {#pie}

Put each label in quotation marks and follow it with the count. Use `showData` to display the counts alongside the percentages.

```mermaid title="Screenshots by file format"
pie showData
  "PNG" : 42
  "JPEG" : 25
  "WebP" : 13
```

## Timelines {#timeline}

Separate each period from its event with `:`. For another event in the same period, start the next line with `:`.

```mermaid title="Major updates"
timeline
  1.0 : Capture a region
  1.1 : Annotation tools
      : Undo
  1.2 : Custom shortcuts
  1.3 : WebP support
```

## User journeys {#journey}

Give each step a satisfaction score from 1 to 5 and list the people involved.

```mermaid title="Share a screenshot with a teammate"
journey
  section Prepare
    Select area : 4 : Author
    Annotate : 3 : Author
  section Share
    Send file : 2 : Author, Teammate
    Review : 5 : Teammate
```

## Titles and accessible descriptions {#accessibility}

For the title, Tora uses the code block’s `title="..."`, then the diagram’s `accTitle:`, then the diagram type. Keep the title short. After `accDescr:`, write a one-line explanation of the main point. Tora places this text in the SVG’s `desc` element. Include essential conditions in the surrounding text as well.

```text title="Flowchart with a description"
flowchart LR
  accTitle: Save a screenshot
  accDescr: The file is created when you choose Save after checking the preview.
  A[Capture] --> B[Preview] --> C[Save]
```

## Supported syntax and limits {#support}

Tora’s built-in renderer handles the core syntax for the 11 diagram types above. It treats `graph` as a flowchart and `stateDiagram` as a state diagram. It ignores blank lines and comments that start with `%%`.

| Scope | Limit |
| --- | --- |
| Each diagram | 200 lines, 24,000 characters |
| Flowchart | 90 nodes, 160 edges, 24 groups |
| Sequence diagram | 16 participants |
| Pie chart | 8 slices |

## When you see source instead of a diagram {#errors}

If Tora cannot parse a diagram, the build continues and the page displays the source and a diagnostic message in its place. Before publishing, preview the page and check that every diagram renders.

1. **If you see only code and no error**, check that the opening fence uses `mermaid`. A `text` block displays the example as plain code.
2. **If the diagram type is unsupported**, compare the first line with the examples above. Remove theme directives such as `%%{init: ...}%%` and statements such as `classDef`, `style` and `click` copied from other editors. Use `<br>` for a line break inside a label.
3. **If the message gives a line number**, check the brackets, quotation marks and `end` statements on that line and the one above it. Quote flowchart labels that contain `]`, as in `A["Settings [Advanced]"]`.
