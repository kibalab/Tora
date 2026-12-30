#!/usr/bin/env bash
# Run on Linux with the three packages-* artifacts from this workflow.
set -euo pipefail
version=${1:?Pass the workspace version}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
cd test-results
for dir in packages-windows packages-Linux packages-macOS; do
  (cd "$dir" && sha256sum --strict --check SHA256SUMS)
done
(cd packages-windows/downloads && sha256sum --strict --check SHA256SUMS.txt)

# Copy only the public payloads, excluding the web download page and local manifests.
mkdir release-assets
cp "packages-windows/tora-$version.vsix" \
   "packages-windows/Tora-CLI-$version-windows-x64.zip" \
   "packages-windows/Tora-CLI-$version-linux-x64.zip" \
   "packages-macOS/Tora-CLI-$version-macos-arm64.zip" \
   "packages-windows/Tora-Guide-$version.zip" \
   "packages-windows/Tora-Offline-$version.zip" \
   "packages-windows/Tora-Reader-with-Guide-$version-windows-x64.zip" \
   "packages-windows/downloads/Tora-Reader-$version-windows-x64.zip" \
   "packages-windows/downloads/Tora-Editor-$version-windows-x64.zip" \
   "packages-windows/downloads/Tora-Server-$version-x64.zip" \
   release-assets/
for app in Reader Editor; do
  cp "packages-Linux/Tora-$app-$version-linux-x64.tar.gz" \
     "packages-macOS/Tora-$app-$version-macos-arm64.tar.gz" release-assets/
done
cd release-assets
for file in *.zip *.vsix; do unzip -tq "$file"; done
for file in *.tar.gz; do tar -tzf "$file" >/dev/null; done

# Verify Linux executable permissions have survived ZIP extraction.
unzip -q "Tora-CLI-$version-linux-x64.zip" -d ../extracted-cli
unzip -q "Tora-Server-$version-x64.zip" -d ../extracted-server
cmp ../extracted-cli/tora ../extracted-server/tora
[[ $(../extracted-cli/tora --version) == "Tora $version" ]]
[[ $(../extracted-server/tora-server --version) == "tora-server $version" ]]
../extracted-server/tora-server --probe --revision packaged
sha256sum -- *.zip *.vsix *.tar.gz > SHA256SUMS
sha256sum --strict --check SHA256SUMS
