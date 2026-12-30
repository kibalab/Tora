---
id: frame
tutorial:
  title: Check the frame settings
  steps:
    - id: limit
      title: Enter 99 for Sample count
      target: frame
      highlight: [samples]
      hint: The value drops to the maximum of 8.
      feedback: Check that Sample count is 8.
      check:
        all:
          - { field: samples, equals: 8 }
    - id: resolution
      title: Set the resolution to 1920 × 1080
      requires: [limit]
      target: frame
      highlight: [width, height]
      hint: Enter the width and height or select Full HD.
      feedback: Use a width of 1920 and a height of 1080.
      check:
        all:
          - { field: width, equals: 1920 }
          - { field: height, equals: 1080 }
---

# How many samples does a frame need?

Enter 99 for Sample count, then select **Full HD**. Watch how samples per pixel and resolution affect the total number of samples in a frame.

:::frame-inspector
title: Frame settings
values: { samples: 2, width: 1280, height: 720 }
:::

## Check the result {#result}

At 8 samples for each of 2,073,600 pixels, a frame needs 16,588,800 samples.

To customize this exercise, change `width: 1280` to `width: 960` under `values` in the document. Check the new width and sample total in the preview. Edit `tutorial` at the top to change the goals. The input limits and formulas live in `components/frame-inspector.yml`.
