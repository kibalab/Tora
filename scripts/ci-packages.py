"""Generate CLI distribution manifests offline from verified Tora release ZIPs."""

import argparse
import hashlib
import re
from pathlib import Path
from string import Template
from zipfile import ZipFile, ZipInfo


def render(version: str, assets: Path, output: Path) -> None:
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Expected a release version such as 0.15.0")
    hashes = {}
    for line in (assets / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        entry = re.fullmatch(r"([0-9a-fA-F]{64}) [ *]([A-Za-z0-9][A-Za-z0-9._-]*)", line)
        if not entry or entry[2] in hashes:
            raise ValueError(f"Invalid or duplicate SHA256SUMS entry: {line}")
        hashes[entry[2]] = entry[1].lower()

    url = f"https://github.com/kibalab/Tora/releases/download/v{version}"
    values = {"version": version, "schema": "$schema"}
    for system, arch in (("windows", "x64"), ("linux", "x64"), ("macos", "arm64")):
        name = f"Tora-CLI-{version}-{system}-{arch}.zip"
        path = assets / name
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if hashes.get(name) != digest:
            raise ValueError(f"Missing or incorrect checksum for {name}")
        with ZipFile(path) as package:
            exe = "tora.exe" if system == "windows" else "tora"
            if package.getinfo(exe).file_size == 0 or package.testzip() is not None:
                raise ValueError(f"Invalid CLI payload in {name}")
            notices = ("LICENSES/Rust.txt", "LICENSE.txt", "NOTICE.md")
            if not all(package.getinfo(file).file_size for file in notices):
                raise ValueError(f"Missing notices in {name}")
        values[f"{system}_url"] = f"{url}/{name}"
        values[f"{system}_hash"] = digest
    values["windows_sha256"] = values["windows_hash"].upper()

    templates = Path(__file__).resolve().parents[1] / "packaging"
    winget = f"winget/manifests/k/KibaLab/Tora/{version}"
    files = {
        "scoop/tora.json.in": "scoop/bucket",
        "homebrew/tora.rb.in": "homebrew/Formula",
        "winget/KibaLab.Tora.yaml.in": winget,
        "winget/KibaLab.Tora.installer.yaml.in": winget,
        "winget/KibaLab.Tora.locale.en-US.yaml.in": winget,
    }
    output.mkdir(parents=True, exist_ok=True)
    archive = f"Tora-Package-Manifests-{version}.zip"
    with ZipFile(output / archive, "w") as package:
        for source, folder in sorted(files.items()):
            name = f"{folder}/{Path(source).stem}"
            template = Template((templates / source).read_text(encoding="utf-8"))
            data = template.substitute(values).encode("utf-8")
            path = output / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            # Fix the timestamp, mode and host. These tiny files need no compression.
            info = ZipInfo(name, date_time=(2000, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            package.writestr(info, data)
    digest = hashlib.sha256((output / archive).read_bytes()).hexdigest()
    if archive in hashes and digest != hashes[archive]:
        raise ValueError("The generated manifests differ from this release")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("--assets", type=Path, default=Path("test-results/release-assets"))
    parser.add_argument("--output", type=Path, default=Path("test-results/package-manifests"))
    args = parser.parse_args()
    render(args.version, args.assets, args.output)
