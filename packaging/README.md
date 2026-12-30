# CLI package manifests

A release includes `Tora-Package-Manifests-<version>.zip`. Each manifest points to the matching CLI archive on GitHub and includes its SHA-256 digest. Publication to an external package repository requires a separate submission. Version 0.15.0 is a public beta.

| Package manager | Platform | Path in the ZIP |
| --- | --- | --- |
| Scoop | Windows x64 | `scoop/bucket/tora.json` |
| WinGet | Windows x64 | Three YAML files under `winget/manifests/k/KibaLab/Tora/<version>/` |
| Homebrew | Apple Silicon macOS and x86-64 Linux | `homebrew/Formula/tora.rb` |

## Reproduce the manifests

Use a checkout of the matching release tag. Download `SHA256SUMS` and the three CLI ZIPs from the [release](https://github.com/kibalab/Tora/releases). Place them in `test-results/release-assets/`. For version 0.15.0 the files are named

- `Tora-CLI-0.15.0-windows-x64.zip`
- `Tora-CLI-0.15.0-linux-x64.zip`
- `Tora-CLI-0.15.0-macos-arm64.zip`

From the repository root, run the generator with Python 3.10 or later.

```sh
python3 scripts/ci-packages.py 0.15.0
```

Use the same version in the command and all three filenames. The script verifies each digest, executable entry and license file before writing the manifests and ZIP to `test-results/package-manifests/`. If the release lists the manifest ZIP in `SHA256SUMS`, the generated archive must match it. Use `--assets` and `--output` to choose other directories.

## Test before submission

Review the generated URLs and hashes. Run the following checks from `test-results/package-manifests/`. Test installations in a disposable environment after the referenced CLI archives are public.

- For [Scoop](https://github.com/ScoopInstaller/Scoop/wiki/App-Manifests), run `scoop install .\scoop\bucket\tora.json`.
- For [WinGet](https://learn.microsoft.com/windows/package-manager/package/manifest), run `winget validate --manifest .\winget\manifests\k\KibaLab\Tora\0.15.0`.
- For [Homebrew](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap), run `ruby -c homebrew/Formula/tora.rb`. Copy the formula into the `Formula/` directory of a test tap and run `brew install` and `brew test` with its fully qualified name.

Check the installed version with `tora --version`, then run `tora check` in a sample wiki. If an archive changes after publication, issue a new version so existing manifests remain verifiable.
