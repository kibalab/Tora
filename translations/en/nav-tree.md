---
id: nav-tree
group: [Organizing docs, Pages and navigation]
order: 21
description: Build a nested sidebar from folders, customize category names and order, and filter pages in the tree.
aliases: [sidebar, nested groups, category, tree, filter pages]
---

# Nested sidebars

## Build a tree from folders {#folders}

Create these files and give each one a heading such as `# RPC`. Open **developer → network** in the sidebar to see Variables and RPC together. No configuration is required.

```text
docs/
  index.md
  developer/
    network/
      variables.md
      rpc.md
    codec/
      shaders.md
```

The tree starts at the document folder of each language and edition. Changing a URL with `slug` leaves the page in the same category. If you [split the guide into areas](./pages.md#areas), each area has its own tree.

## Move one page to a category {#groups}

To change the sidebar without moving the file, add front matter at the top of the page. This moves only RPC to **Developer → Custom Network Behaviour**.

```yaml title="docs/developer/network/rpc.md"
---
group: [Developer, Custom Network Behaviour]
---
```

Use `group: Developer` for one level or `group: []` for the top level. List up to 32 names in an array to nest categories. A slash in a name stays visible as `/`.

## Arrange several pages together {#tree}

To organize both the network and codec pages, mix [page IDs](./pages.md#paths) and subcategories in `pages` in the order you want.

```yaml title="docs/nav.yml"
- index
- title: Developer
  pages:
    - title: Custom Network Behaviour
      pages: [developer/network/variables, developer/network/rpc]
    - title: Custom Codec
      pages: [developer/codec/shaders]
```

For listed pages, `nav.yml` takes precedence. Other pages keep their categories and [sort order](./pages.md#nav). Pages with the same category path appear together at the position of the first page. Validation flags unknown and duplicate IDs.
To list an `.mdx` page, use its page ID and pass [`--mdx`](./authoring.md#mdx) when checking and building.

## Filter the tree {#filter}

Type `network rp` in **Filter pages**. Both words must match somewhere in the category path, page title or ID. In the Editor file list, search by file path. Clear the filter to restore collapsed categories.

Select a category name to collapse or expand it. Opening a page expands its ancestors. If your browser blocks local storage, it may forget collapsed categories between visits.
