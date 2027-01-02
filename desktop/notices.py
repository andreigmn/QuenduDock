"""Collect license notices from Cargo's locked dependency graph at build time."""
from pathlib import Path
import json
import subprocess

host = next(line.split(": ")[1] for line in subprocess.check_output(
    ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--manifest-path", "../Cargo.toml", "--locked", "--format-version", "1", "--filter-platform", host]))
with Path("Rust-notices.txt").open("w", encoding="utf-8") as output:
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        root = Path(package["manifest_path"]).parent
        print(package["name"], package["version"], package["license"] or "", file=output)
        print(f'https://crates.io/crates/{package["name"]}/{package["version"]}', file=output)
        files = set()
        for path in root.iterdir():
            if path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
                if path.is_file():
                    files.add(path)
                elif path.is_dir():
                    files.update(f for f in path.rglob("*") if f.is_file())
        if package["license_file"]:
            files.add(root / package["license_file"])
        for path in sorted(files):
            if path.is_file() and path.resolve().is_relative_to(root.resolve()):
                print(path.read_text(encoding="utf-8", errors="replace"), file=output)
        print(file=output)

    for name in ("Inter", "Lucide"):
        notice = Path("../assets") / f"{name}-LICENSE.txt"
        print(name, notice.read_text(encoding="utf-8"), sep="\n", file=output)
