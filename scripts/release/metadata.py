#!/usr/bin/env python3
import json
import re
import sys
import tomllib
from pathlib import Path


def main() -> None:
    cargo = tomllib.loads(Path("Cargo.toml").read_text())
    version = cargo["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError(f"Unsupported release version: {version}")
    for path, pattern in (
        (".evin/workspace.flow", r'^\s*version:\s*"([^"]+)"'),
        (".evin/release.flow", r'^\s*fixed_version:\s*"([^"]+)"'),
    ):
        matches = re.findall(pattern, Path(path).read_text(), re.MULTILINE)
        if matches != [version]:
            raise ValueError(f"{path} version does not match Cargo.toml")
    cargo_lock = tomllib.loads(Path("Cargo.lock").read_text())
    versions = [
        package["version"]
        for package in cargo_lock["package"]
        if package["name"] == cargo["package"]["name"]
    ]
    if versions != [version]:
        raise ValueError("Cargo.lock version does not match Cargo.toml")
    lock = json.loads(Path(".evin/release-lock.json").read_text())
    if lock["release"] != {"version": version, "tag": f"v{version}"}:
        raise ValueError("Cargo.toml and Evin release lock disagree")
    for target in ("deb", "rpm", "arch", "apk"):
        if lock["packages"]["waysole"]["targets"][target]["version"] != version:
            raise ValueError(f"{target} package version does not match Cargo.toml")
    print(f"RELEASE_TAG=v{version}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as error:
        print(f"Invalid release metadata: {error}", file=sys.stderr)
        sys.exit(1)
