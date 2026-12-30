#!/usr/bin/env bash
# Build on the destination OS. Package only files staged by this invocation.
set -euo pipefail
smoke=false
cli=false
for option in "$@"; do
    case "$option" in
        --smoke) smoke=true ;;
        --cli) cli=true ;;
        *) echo 'Usage: bash scripts/portable-desktop.sh [--smoke] [--cli]' >&2; exit 2 ;;
    esac
done
cd "$(dirname "$0")/.."
host=$(rustc -vV | sed -n 's/^host: //p')
case "$host" in
    x86_64-unknown-linux-gnu) platform=linux-x64 ;;
    aarch64-unknown-linux-gnu) platform=linux-arm64 ;;
    x86_64-apple-darwin) platform=macos-x64 ;;
    aarch64-apple-darwin) platform=macos-arm64 ;;
    *) echo "Unsupported desktop host $host" >&2; exit 1 ;;
esac

manifest=native/Cargo.toml
pkg=$(cargo pkgid --locked --manifest-path "$manifest" -p tora-desktop)
version=${pkg##*@}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid version $version" >&2; exit 1; }
export CARGO_TARGET_DIR="$PWD/native/target"
unset CARGO_BUILD_TARGET RUSTFLAGS
export CARGO_ENCODED_RUSTFLAGS
CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s\037%s\037%s' \
    "--remap-path-prefix=$HOME=/build" "--remap-path-prefix=$PWD=/tora" \
    "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" "--remap-path-prefix=$(rustc --print sysroot)=/rust")
tree=$(cargo tree --manifest-path "$manifest" --locked -p tora-desktop --edges normal --prefix none)
if ! grep -q '^egui_glow v' <<< "$tree" || grep -Eq '^(tauri|wry|webview2-com|webkit2gtk|cef) v' <<< "$tree"; then
    echo 'Expected the native egui OpenGL renderer.' >&2
    exit 1
fi
packages=(-p tora-desktop -p tora-pack)
if "$cli"; then
    [[ $platform == macos-arm64 || $platform == linux-x64 ]] || {
        echo "CLI packaging is unavailable for $platform" >&2; exit 1;
    }
    packages+=(-p tora-cli)
fi
cargo test --manifest-path "$manifest" --locked --release -p tora-desktop
cargo build --manifest-path "$manifest" --locked --release --bins "${packages[@]}"
bin="$CARGO_TARGET_DIR/release"
dest="$PWD/test-results/portable"
mkdir -p "$dest"
stage=$(mktemp -d "$dest/.tora.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
"$bin/tora-pack" desktop-notices "$stage" "$host"
mkdir "$stage/check"
export COPYFILE_DISABLE=1
for app in Reader Editor; do
    name="Tora-$app-$version-$platform"
    dir="$stage/$name"
    mkdir "$dir"
    cp "$stage/LICENSE.txt" "$stage/NOTICE.md" "$dir/"
    cp -R "$stage/LICENSES" "$dir/"
    if [[ $app == Reader ]]; then
        exe=tora-reader
        mkdir "$dir/docs"
        cp native/desktop/manual/index.md "$dir/docs/"
        reader="$stage/check/$name/$exe"
    else
        exe=tora-editor
        editor="$stage/check/$name/$exe"
    fi
    cp "$bin/$exe" "$dir/"
    printf 'Tora %s %s (%s)\n\n' "$app" "$version" "$platform" > "$dir/README.txt"
    if [[ $app == Reader ]]; then
        printf 'Run ./tora-reader to open the adjacent docs/ folder. Edit docs/index.md, then press F5 to reload.\n' >> "$dir/README.txt"
    else
        printf 'Run ./tora-editor to create a project, or ./tora-editor /path/to/project to open an existing project.\n' >> "$dir/README.txt"
    fi
    if [[ $platform == linux-* ]]; then
        printf 'Use a Wayland or X11 desktop with OpenGL, Noto CJK fonts, XDG Desktop Portal, xdg-utils and Zenity.\n' >> "$dir/README.txt"
    fi
    printf 'Third-party notices are in LICENSES/.\n' >> "$dir/README.txt"
    tar -czf "$stage/$name.tar.gz" -C "$stage" "$name"
    tar -xzf "$stage/$name.tar.gz" -C "$stage/check"
    [[ -x "$stage/check/$name/$exe" && -s "$stage/check/$name/LICENSES/Rust.txt" ]]
    cmp "$stage/check/$name/LICENSE.txt" LICENSE
    cmp "$stage/check/$name/NOTICE.md" NOTICE.md
    cmp "$stage/check/$name/$exe" "$bin/$exe"
done

if "$cli"; then
    "$bin/tora-pack" cli "$stage"
    unzip -q "$stage/Tora-CLI-$version-$platform.zip" -d "$stage/check/cli"
    [[ $("$stage/check/cli/tora" --version) == "Tora $version" ]]
fi
if "$smoke"; then
    (
        # Run the extracted binaries from a different directory with a decoy
        # manual in both the working directory and argv.
        mkdir -p "$stage/project/docs"
        cd "$stage/project"
        printf 'title: Test\nlocale: en\n' > tora.yml
        printf '# Wrong manual\n\n편집기 · 日本語\n' > docs/index.md
        cp docs/index.md "$stage/original.md"
        export TORA_APP_CHECK=1 TORA_CHECK_CJK=1 TORA_CHECK_LOG="$stage/check.log"
        trap 'if [[ -s "$TORA_CHECK_LOG" ]]; then cat "$TORA_CHECK_LOG" >&2; fi' EXIT
        TORA_CHECK_READER_TITLE='사용 설명서' TORA_CHECK_PNG="$stage/reader.png" "$reader" "$PWD"
        TORA_CHECK_LAYOUT=live TORA_CHECK_PNG="$stage/editor.png" "$editor" "$PWD"
        [[ -s "$stage/reader.png" && -s "$stage/editor.png" ]]
        cmp "$stage/original.md" docs/index.md
        cmp "${reader%/*}/docs/index.md" "$stage/Tora-Reader-$version-$platform/docs/index.md"
    )
fi

(
    cd "$stage"
    archives=(Tora-*.tar.gz)
    if "$cli"; then archives+=(Tora-*.zip); fi
    if command -v sha256sum >/dev/null; then
        sha256sum "${archives[@]}" > SHA256SUMS
    else
        shasum -a 256 "${archives[@]}" > SHA256SUMS
    fi
    mv "${archives[@]}" SHA256SUMS "$dest/"
)
echo "Verified portable packages in $dest"
