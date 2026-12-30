<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/tora-logo-reverse.svg">
    <img src="design/brand/tora-logo.svg" width="176" alt="Tora">
  </picture>
</h1>

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md)

Tora (Toramaki) builds searchable websites and offline manuals from Markdown. A project is a directory with `tora.yml`, `docs/` and any optional assets, translations or editions. The Rust CLI, browser editor and desktop apps use the same compiler.

[Documentation](https://tora.kiba.red/docs/en/) · [Try the editor](https://tora.kiba.red/studio/) · [Downloads](https://tora.kiba.red/downloads/?lang=en) · [Examples](https://tora.kiba.red/en/showcase/)

![Tora website](media/home-en.png)

## First project

Download the CLI for your platform from [v0.15.0](https://github.com/kibalab/Tora/releases/tag/v0.15.0), check the archive against `SHA256SUMS`, and put the extracted executable on your PATH. With Rust installed you can also run `cargo install --locked --path native/cli` from this repository.

```sh
tora create manual --title "Player guide" --template game --locale en
cd manual
tora dev
```

Open the printed URL, edit `docs/index.md`, and save. Stop the preview with Ctrl+C. Use `tora edit` for the local browser editor.

```sh
tora check
tora build
tora build --target help --out offline
```

Serve the contents of `dist/` on a static host or open `offline/index.html` directly. Commit the source folder and automate the build with [GitHub Pages](examples/workflows/pages.yml) or [Jenkins](examples/workflows/Jenkinsfile).

## Examples

| Project | Try it |
| --- | --- |
| Game plugin | [Command reference and permissions](https://tora.kiba.red/docs/en/extensions/#catalog) |
| Desktop software | [Installer choices](https://tora.kiba.red/docs/en/choices/) and [bundled manuals](https://tora.kiba.red/docs/en/apps/) |
| SDK | [Source snippets](https://tora.kiba.red/docs/en/snippets/) and [API reference](https://tora.kiba.red/docs/en/reference/) |
| Interactive lessons | [Exercises](https://tora.kiba.red/docs/en/components/) and [diagrams](https://tora.kiba.red/docs/en/diagrams/) |

Tora 0.15.0 is a public beta. See [changes and migration notes](CHANGELOG.md), [development](CONTRIBUTING.md), [security](SECURITY.md), and [redistribution](NOTICE.md). The original code, templates and documentation use the [MIT license](LICENSE).
