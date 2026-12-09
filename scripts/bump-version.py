#!/usr/bin/env python3
"""Update the public Qiyu package version in Cargo.toml and app.rc."""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]):
        print("usage: python3 scripts/bump-version.py MAJOR.MINOR.PATCH", file=sys.stderr)
        return 2
    version = sys.argv[1]
    major, minor, patch = version.split(".")
    numeric = f"{major},{minor},{patch},0"

    cargo_path = ROOT / "Cargo.toml"
    cargo = cargo_path.read_text(encoding="utf-8")
    cargo, count = re.subn(
        r'(?m)^version = "[^"]+"',
        f'version = "{version}"',
        cargo,
        count=1,
    )
    if count != 1:
        raise SystemExit("could not find [package] version in Cargo.toml")
    cargo_path.write_text(cargo, encoding="utf-8")

    lock_path = ROOT / "Cargo.lock"
    lock, count = re.subn(r'(?m)^(name = "qiyu-desktop"\nversion = ")[^"]+("$)',
                          rf'\g<1>{version}\g<2>', lock_path.read_text(encoding="utf-8"))
    if count != 1:
        raise SystemExit("could not find qiyu-desktop in Cargo.lock")
    lock_path.write_text(lock, encoding="utf-8")

    rc_path = ROOT / "app.rc"
    rc = rc_path.read_text(encoding="utf-8")
    rc, file_count = re.subn(r'(?m)^( FILEVERSION )\d+,\d+,\d+,0$', rf'\g<1>{numeric}', rc)
    rc, product_count = re.subn(r'(?m)^( PRODUCTVERSION )\d+,\d+,\d+,0$', rf'\g<1>{numeric}', rc)
    rc, product_string_count = re.subn(
        r'(?m)^(            VALUE "ProductVersion", ")[^"]+(")$',
        rf'\g<1>{version}\g<2>',
        rc,
    )
    rc, file_string_count = re.subn(
        r'(?m)^(            VALUE "FileVersion", ")[^"]+(")$',
        rf'\g<1>{version}\g<2>',
        rc,
    )
    if (file_count, product_count, product_string_count, file_string_count) != (1, 1, 1, 1):
        raise SystemExit("could not update every version field in app.rc")
    rc_path.write_text(rc, encoding="utf-8")
    print(f"Qiyu version set to {version}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
