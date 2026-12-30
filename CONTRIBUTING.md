# Contributing to Tora

You can open issues and pull requests in English, 한국어 or 日本語. Use the [private reporting channel](SECURITY.md) for security issues. Follow the [code of conduct](CODE_OF_CONDUCT.md) and contribute only material that you have permission to share under the [project license](LICENSE).

## Work on the guide

Use a recent stable Rust toolchain with Cargo. The initial Windows build used Rust 1.101.0, MSVC C++ Build Tools and the Windows SDK. The guide builder does not require Node.js.

```sh
git clone https://github.com/kibalab/Tora.git
cd Tora
cargo run --locked --manifest-path native/Cargo.toml -p tora-cli -- check
cargo install --locked --path native/cli
tora dev
```

Korean originals live in `docs/`. English and Japanese sources are in `translations/en/` and `translations/ja/`. Match relative file names, page IDs, stable heading anchors and links. For a new topic include all three languages, or open a draft asking for translation help. Document which languages and examples you checked. When moving a page preserve old URLs with the page's redirects.

A wiki contains its complete public search index, including conditional content. Remove internal paths, addresses and private samples. Add small examples with their expected results and enough source to rebuild. The [workflow examples](examples/workflows/) are for downstream wikis.

## Change the engine

```sh
rustup target add wasm32-unknown-unknown
cargo fmt --manifest-path native/Cargo.toml --all --check
cargo build --manifest-path native/Cargo.toml --locked --workspace --release --bins
cargo test --manifest-path native/Cargo.toml --locked --workspace --release
cargo build --manifest-path native/Cargo.toml --locked --release --lib --target wasm32-unknown-unknown -p tora-studio -p tora-vscode
native/target/release/tora-studio-build
```

For the Linux test environment, including system libraries, isolation, VSIX and Chromium tests, run `docker build --platform linux/amd64 --target verified .` with BuildKit. The first build downloads the toolchain and dependencies. The verification step runs without network access. For native desktop prerequisites and GPU checks see [the desktop guide](native/README.md).

To run the browser tests directly, set `TORA_CHROMIUM` to a Chromium executable, `TORA_CLI` and `TORA_SERVER` to absolute paths to the built binaries, and `TORA_STUDIO_DIR` to the absolute path to `test-results/studio`. On Windows use the .exe names. Then run:

```sh
cargo test --manifest-path native/Cargo.toml --locked --release -p tora-studio --test browser --test search -- --ignored --test-threads=1
```

The website in `site/` is separate from the wiki engine. Build the guide with environment variables `TORA_STUDIO=1` and `TORA_DOWNLOADS=1`. Run `native/target/release/tora-server --prepare-site dist --output test-results/site` with a fresh output path. The `website` browser test uses this folder. A local wiki build works without these settings.

## Pull requests

Describe the use case, what changed and how to reproduce it. Add a focused test. For UI changes check the narrow layout at 320px, keyboard focus, reduced motion, and both themes. Keep a single-language site free of language menus. Check the fallback when scripts are disabled. For changes to public links, compare `pages.json`, `help-map.json`, redirects and the generated search index.

Use a feature branch and a pull request. CI verifies changes without publishing them. Maintainers publish a reviewed commit by matching the workspace version and guide edition, updating the change log, running the native release checks, then tagging the same commit. Wait for a green push build on `main` before creating the `vX.Y.Z` tag. Within seven days the release job can publish those exact archives from the successful run. The optional container job requires `TORA_PUBLISH_GHCR=true` before the main build and a tag within two days. If the artifacts expire, rerun the original push build before tagging.

Use **Tora** in product copy, **Toramaki** for the full name, **TORA** in the wordmark and `tora` in commands. See [distribution notes](NOTICE.md).
