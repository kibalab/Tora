---
id: components
group: Content features
order: 47
description: Configure an inspector, check a task against live values, and explore expressions and 3D projection.
symbols:
  - { kind: setting, name: components, anchor: register }
  - { kind: setting, name: tutorial.steps.target, anchor: check }
tutorial:
  steps:
    - id: configure-frame
      title: Set the resolution to 1920 × 1080
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: Enter both dimensions or use the resolution button.
      feedback: Check both Width and Height.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
    - id: clamp-samples
      title: Set Sample Size to its upper limit
      target: inspector.setup
      requires: [configure-frame]
      initial: { samples: 2 }
      hint: Enter 99 on the Sampling tab.
      feedback: The range is 1 to 8. Try the upper limit.
      check:
        all:
          - { field: samples, equals: 8 }
---

# Interactive blocks

This example models a few TSMPSetup controls. Choose `1920 × 1080`, then enter `99` for Sample Size on the Sampling tab. Click outside the field. The value drops to the maximum of `8`, and both steps are complete.

:::unity-inspector
source: "@shared/examples/controller.json"
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::

## Register a block {#register}

Choose a name for the block and grant the permissions it needs. This minimal version covers input and practice checks.

```yaml
# tora.yml
components:
  unity-inspector:
    manifest: components/inspector.yml
    permissions: [source, tutorial]
```

```yaml
# components/inspector.yml
version: 1
needs: [source, tutorial]
target: inspector.setup
```

Save this JSON as `examples/controller.json` beside the page. Paste the block into the Markdown body.

```json
{
  "components": {
    "TSMPSetup": {
      "fields": {
        "width": { "type": "integer", "value": 640, "min": 1, "max": 4096, "tab": "Frame" },
        "height": { "type": "integer", "value": 480, "min": 1, "max": 2160, "tab": "Frame" },
        "samples": { "type": "integer", "value": 2, "min": 1, "max": 8, "tab": "Sampling" }
      }
    }
  }
}
```

```md
:::unity-inspector
source: ./examples/controller.json
component: TSMPSetup
unity: 6000.1.13f1
tab: Frame
height: auto
:::
```

To reuse the file across languages, place it in `shared/examples/controller.json` and use `source: "@shared/examples/controller.json"`. Assign a distinct `target` to each instance on one page.

### Select fields from an inspector capture {#capture}

For JSON with `version`, `objects[].type` and `objects[].fields`, replace the manifest with this example. Point `source` to a capture up to 8 MiB. Only the listed editable `Integer`, `Float`, `Boolean` and `String` fields of the selected `component` are imported. Set `unity` to require a matching version. The site omits skins and executable code. Sharing project sources includes the entire capture.

```yaml
version: 1
needs: [source, tutorial]
sourceFormat: inspector-v1
target: inspector.setup
fields:
  width: { tab: Frame, min: 1, max: 4096 }
  height: { tab: Frame, min: 1, max: 2160 }
  sampleSize: { tab: Sampling, min: 1, max: 8 }
```

## Set a completion rule {#check}

Add this to the page front matter. Use `all` for every condition or `any` for at least one. Match with `equals` or numeric `min` and `max` bounds. `initial` applies once on entering the step. Editing a value may reopen a completed step.

```yaml
tutorial:
  steps:
    - id: configure-frame
      title: Set the resolution to 1920 × 1080
      target: inspector.setup
      initial: { width: 640, height: 480 }
      highlight: [width, height]
      hint: Enter both dimensions or use the resolution button.
      feedback: Check both Width and Height.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
```

## Rotate a model with an expression {#projection}

Change the angle and press Run to calculate its sine. At 30° the result is `0.5`. Try `angle 2 *` instead. This is the core of the model above.

Adjust opacity or enable **Wireframe** to inspect the mesh.

:::projection
values: { angle: 30 }
:::

```yaml
version: 1
needs: [compute, draw]
fields:
  angle: { type: range, value: 30, min: 0, max: 360 }
  opacity: { type: range, value: 100, min: 0, max: 100 }
  wire: { type: toggle, value: false }
  formula: { type: program, value: "angle pi * 180 / sin" }
outputs:
  radians: { expr: "angle pi * 180 /" }
actions:
  - label: "+ 15°"
    set: { angle: { expr: "angle 15 + 360 %" } }
scene:
  items:
    - { kind: circle, x: "angle 1.2 * 24 +", y: 206, r: 5 }
  mesh:
    angle: angle
    opacity: opacity 100 /
    wireframe: wire
    color: "#278078"
    vertices: [[0,1.2,0], [-1,-0.65,-0.9], [1,-0.65,-0.9], [1,-0.65,0.9], [-1,-0.65,0.9]]
    faces: [[0,1,2], [0,2,3], [0,3,4], [0,4,1], [1,2,3], [1,3,4]]
```

## Block API v1 {#api}

- Define `integer`, `number`, `range`, `toggle`, `select` with `options`, `text` and `program` controls in `fields`. Use `value` for a default and `values` for per-instance overrides.
- `source` loads YAML or JSON from the document tree or shared folder. `component` selects an entry in `components`. Each file can be up to 256 KiB.
- `compute` enables `outputs`, `actions` and `program`. Separate postfix tokens with spaces. `width height *` multiplies two fields. Operators include `+ - * / % min max pow sqrt abs round floor sin cos pi < > = if`. Each expression accepts up to 128 tokens.
- `draw` renders `line`, `rect`, `circle`, `label` and a triangle mesh on a 480 × 240 canvas. Rotation uses degrees. Trigonometric functions use radians.
- `tutorial` binds checks to this block’s fields and outputs. Each block has private state that resets when reopened.
- Grant the requested `needs` under project `permissions`. Blocks cannot run arbitrary scripts or access the network. Use public data only, as the output includes the values.

## Diagnose changes {#diagnostics}

The local editor refreshes the preview when you save the manifest or data. Run `tora check` for unregistered names, unknown fields and missing grants. Rebuild to update published documents and offline readers.

[Checklists and tutorials](tutorial.md)
