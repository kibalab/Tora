# Chromium and Cargo are build tools only. All verification runs with no network.
FROM rust:slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS tools
WORKDIR /work
ENV CARGO_BUILD_JOBS=4 RUSTFLAGS="--remap-path-prefix=/usr/local/cargo=deps --remap-path-prefix=/work=."
RUN rustup target add wasm32-unknown-unknown \
 && apt-get update && apt-get install --no-install-recommends -y chromium-headless-shell fonts-noto-cjk fonts-dejavu-core pkg-config libwayland-dev libxkbcommon-dev libx11-dev \
 && rm -rf /var/lib/apt/lists/* \
 && printf '%s\n' '#!/bin/sh' 'exec /usr/bin/chromium-headless-shell --no-sandbox --disable-dev-shm-usage "$@"' >/usr/local/bin/test-browser \
 && chmod 755 /usr/local/bin/test-browser
COPY native/ native/
RUN --mount=type=cache,id=tora-registry,target=/usr/local/cargo/registry cargo fetch --locked --manifest-path native/Cargo.toml --target x86_64-unknown-linux-gnu --target wasm32-unknown-unknown

FROM tools AS verified
COPY LICENSE NOTICE.md ./
COPY site/ site/
COPY web/ web/
COPY design/brand/ design/brand/
COPY editors/vscode/ editors/vscode/
COPY docs/ docs/
COPY translations/ translations/
COPY shared/ shared/
COPY components/ components/
COPY tora.yml README.md CONTRIBUTING.md CHANGELOG.md ./
ENV CARGO_NET_OFFLINE=true TORA_CHROMIUM=/usr/local/bin/test-browser \
    TORA_SERVER=/work/native/target/release/tora-server TORA_CLI=/work/native/target/release/tora
RUN --network=none --mount=type=cache,id=tora-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=tora-target,target=/work/native/target \
    cd native && cargo build --release --workspace --bins --locked \
 && cargo build --release --locked --lib --target wasm32-unknown-unknown -p tora-studio -p tora-vscode \
 && cargo test --release --workspace --locked --no-fail-fast \
 && cd .. && native/target/release/tora-studio-build \
 && native/target/release/tora-pack notices test-results/studio \
 && native/target/release/tora-pack server-notices test-results/notices \
 && TORA_STUDIO=1 TORA_DOWNLOADS=1 native/target/release/tora build \
 && native/target/release/tora-server --prepare-site dist --output test-results/site \
 && native/target/release/tora-pack cli && native/target/release/tora-pack guide \
 && version="$(native/target/release/tora --version | cut -d ' ' -f 2)" \
 && native/target/release/package-vsix "test-results/releases/$version" \
 && native/target/release/tora-pack checksums \
 && cp "$TORA_CLI" /work/tora && cp "$TORA_SERVER" /work/tora-server \
 && cd native && TORA_VSIX="/work/test-results/releases/$version/tora-$version.vsix" cargo test --release --locked -p tora-vscode --test browser -- --ignored --test-threads=1 \
 && cargo test --release --locked -p tora-studio --test browser --test search --test website -- --ignored --test-threads=1 --nocapture

FROM scratch AS server-artifact
COPY --from=verified /work/tora /work/tora-server /

FROM scratch AS artifacts
COPY --from=verified /work/test-results/releases/ /

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS common
WORKDIR /app
COPY --from=verified /work/tora-server /app/tora-server
COPY --from=verified /work/test-results/notices/ /usr/share/doc/tora/
COPY --from=verified /work/test-results/studio/ studio/
ARG REVISION=local
LABEL org.opencontainers.image.title="Tora" org.opencontainers.image.revision=$REVISION
ENV REVISION=$REVISION
USER 1000:1000
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=5s --start-period=5s --retries=3 CMD ["/app/tora-server","--healthcheck","--bind","127.0.0.1:8080"]
ENTRYPOINT ["/app/tora-server"]
CMD ["--bind","0.0.0.0:8080"]

# Portable server distribution, independent of the project's homepage.
FROM common AS standalone
COPY --from=verified /work/dist/ dist/

# Official website and its guide. Release archives are mounted separately.
FROM common AS runtime
COPY --from=verified /work/test-results/site/ dist/
