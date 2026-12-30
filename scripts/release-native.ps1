#Requires -Version 7.4
# Build and verify files locally. Publication is a separate, tag-only job.
param(
    # Use binaries exported by the Linux job on the same commit.
    [switch]$UseLinuxArtifacts,
    # Hosted Windows runners have no interactive OpenGL session.
    [switch]$Headless,
    # CI may build and test Windows while the independent Linux job runs.
    [ValidateSet('All','Build','Package')][string]$Stage = 'All'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$previous = @{}
foreach ($key in 'RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','CARGO_TARGET_DIR','CARGO_BUILD_TARGET',
                 'TORA_STUDIO','TORA_DOWNLOADS','TORA_CHROMIUM','TORA_SERVER','TORA_CLI','TORA_STUDIO_DIR','TORA_VSIX',
                 'TORA_HEADLESS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (!$IsWindows -or (rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') {
        throw 'Use the Windows x64 Rust MSVC toolchain.'
    }
    if (!$env:TORA_CHROMIUM) {
        $env:TORA_CHROMIUM = @(
            "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
            "$([Environment]::GetFolderPath('ProgramFilesX86'))\Microsoft\Edge\Application\msedge.exe"
        ) | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    }
    if (!$env:TORA_CHROMIUM -or !(Test-Path -LiteralPath $env:TORA_CHROMIUM -PathType Leaf)) {
        throw 'Set TORA_CHROMIUM to a Chromium or Chrome Headless Shell executable.'
    }
    $env:TORA_CHROMIUM = (Resolve-Path -LiteralPath $env:TORA_CHROMIUM).Path
    $manifest = 'native/Cargo.toml'
    $release = "$PWD\native\target\release"
    $env:TORA_CLI = "$release\tora.exe"
    $env:TORA_SERVER = "$release\tora-server.exe"
    $env:TORA_STUDIO_DIR = "$PWD\test-results\studio"
    $env:TORA_STUDIO = $env:TORA_DOWNLOADS = $null
    $env:TORA_HEADLESS = $Headless ? '1' : $null
    $env:RUSTFLAGS = $env:CARGO_BUILD_TARGET = $null
    $env:CARGO_TARGET_DIR = "$PWD\native\target"
    $cargoHome = $env:CARGO_HOME ?? "$HOME\.cargo"
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "--remap-path-prefix=$HOME=/build"
        "--remap-path-prefix=$PWD=/tora"
        "--remap-path-prefix=$cargoHome=/cargo"
        "--remap-path-prefix=$(rustc --print sysroot)=/rust"
    ) -join [char]31
    $workspace = cargo metadata --format-version 1 --no-deps --locked --manifest-path $manifest | ConvertFrom-Json
    $version = ($workspace.packages | Where-Object name -eq 'tora-cli').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid release version.' }
    $dest = "test-results/releases/$version"

    if ($Stage -ne 'Package') {
        rustup target add wasm32-unknown-unknown
        $desktop = cargo tree --manifest-path $manifest -p tora-desktop --locked --edges normal --prefix none
        if (!($desktop -match '^egui_glow v') -or !($desktop -match '^eframe v') -or
            ($desktop -match '^(tauri|wry|webview2-com|webkit2gtk|cef) v')) {
            throw 'Expected the native egui OpenGL renderer.'
        }
        cargo build --manifest-path $manifest --workspace --locked --release --bins
        cargo build --manifest-path $manifest --locked --release --lib --target wasm32-unknown-unknown -p tora-studio -p tora-vscode
        cargo test --manifest-path $manifest --workspace --locked --release
        & "$release\tora-studio-build.exe"
        $env:TORA_STUDIO = '1'
        & $env:TORA_CLI build
        cargo test --manifest-path $manifest -p tora-studio --release --locked --test browser --test search -- --ignored --test-threads=1
    }
    if ($Stage -eq 'Build') { return }
    $env:TORA_STUDIO = '1'
    if (!$UseLinuxArtifacts) {
        docker build --platform linux/amd64 --target server-artifact --output type=local,dest=test-results/linux-rust .
    }
    foreach ($tool in 'tora','tora-server') {
        if (!(Test-Path -LiteralPath "test-results/linux-rust/$tool" -PathType Leaf)) {
            throw "Missing Linux build of $tool. Export the Docker server-artifact stage first."
        }
    }

    & "$release\package-vsix.exe" $dest
    $env:TORA_VSIX = "$PWD/$dest/tora-$version.vsix"
    cargo test --manifest-path $manifest -p tora-vscode --release --locked --test browser -- --ignored --test-threads=1
    foreach ($action in 'desktop','guide','guide-reader','cli','checksums') { & "$release\tora-pack.exe" $action }
    if (!$Headless) {
        cargo test --manifest-path $manifest -p tora-desktop --release --locked --lib -- --ignored --nocapture
    }
    cargo test --manifest-path $manifest -p tora-pack --release --locked --test windows -- --ignored --nocapture
    cargo test --manifest-path $manifest -p tora-studio --release --locked --test downloads -- --ignored --nocapture
    Write-Host "Verified $dest (interactive OpenGL checks: $(!$Headless))"
} finally {
    foreach ($key in $previous.Keys) {
        # PowerShell can coerce a missing value to an empty string. Cargo
        # rejects an empty CARGO_TARGET_DIR on the next invocation.
        if ($null -eq $previous[$key]) {
            Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue
        } else {
            [Environment]::SetEnvironmentVariable($key, $previous[$key])
        }
    }
    Pop-Location
}
