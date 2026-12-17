#!/usr/bin/env python3
"""Empaquette l'extension Chrome et Firefox en zips déterministes."""
from __future__ import annotations

import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXT = ROOT / "extension"
DIST = EXT / "dist"


def workspace_version() -> str:
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    section = re.search(r"\[workspace\.package\]([\s\S]*?)(?:\n\[|$)", cargo)
    match = section and re.search(r'^\s*version\s*=\s*"([^"]+)"', section.group(1), re.M)
    if not match:
        raise SystemExit("version workspace introuvable dans Cargo.toml")
    return match.group(1)


def package(target: str, version: str, out_dir: Path) -> Path:
    source = DIST / target
    if not (source / "manifest.json").is_file():
        raise SystemExit(f"extension non assemblée : {source} (lancer build.mjs)")
    out_dir.mkdir(parents=True, exist_ok=True)
    destination = out_dir / f"Crypte_{version}_{target}.zip"
    with zipfile.ZipFile(destination, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(p for p in source.rglob("*") if p.is_file()):
            arcname = path.relative_to(source).as_posix()
            info = zipfile.ZipInfo(arcname, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            archive.writestr(info, path.read_bytes())
    return destination


def main() -> None:
    version = workspace_version()
    out_dir = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "dist"
    for target in ("chrome", "firefox"):
        destination = package(target, version, out_dir)
        print(f"Archive extension : {destination}")


if __name__ == "__main__":
    main()
