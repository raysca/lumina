#!/usr/bin/env python3
"""Writes the licence texts of every Rust crate built into Lumina.

MIT, BSD and Apache-2.0 crates ask a binary distribution to carry their
notices, so each package ships the file this writes (the release bundle's
Resources, /usr/share/lumina on Linux) beside THIRD_PARTY_NOTICES.md.

Usage: crate_licenses.py OUTPUT [--target TRIPLE] [--offline]

The crates are the ones reachable from the workspace through normal
dependency edges for TRIPLE (default: the host). cargo metadata does not
resolve features, so a few crates that are not built (proc macros, an
optional dependency's tree) are listed too; listing more is harmless.
Texts come from each crate's source as cargo fetched it, so run it after a
build. A text shared by several crates is written once, with their names.
A crate that ships no licence file is listed with its SPDX expression and
its authors, the notice its manifest gives.
Generated at package time; never committed.
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|notice|unlicense)", re.IGNORECASE)


def host_triple() -> str:
    out = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    return next(line.split(": ", 1)[1] for line in out.splitlines() if line.startswith("host: "))


def main() -> int:
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 2
    output = Path(args[0])
    target = args[args.index("--target") + 1] if "--target" in args else host_triple()
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
    if "--offline" in args:
        command.append("--offline")
    meta = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)

    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    members = set(meta["workspace_members"])
    # Walk normal dependencies only: build scripts and tests are not shipped.
    seen, stack = set(), list(members)
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])

    texts = {}  # sha256 -> (text, [crate names])
    unfiled = []
    for pid in sorted(seen - members, key=lambda i: (packages[i]["name"], packages[i]["version"])):
        package = packages[pid]
        label = f'{package["name"]} {package["version"]} ({package.get("license") or "no SPDX expression"})'
        root = Path(package["manifest_path"]).parent
        files = sorted(f for f in root.iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
        if package.get("license_file"):
            files.append(root / package["license_file"])
        if not files:
            authors = ", ".join(package.get("authors") or []) or "authors not listed"
            unfiled.append(f"{label}, copyright {authors}")
            continue
        for path in dict.fromkeys(files):
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            digest = hashlib.sha256(text.encode()).hexdigest()
            texts.setdefault(digest, (text, []))[1].append(label)

    with output.open("w", encoding="utf-8") as out:
        out.write("Licences of the Rust crates built into Lumina\n")
        out.write(f"({len(seen - members)} crates, target {target})\n\n")
        for text, crates in sorted(texts.values(), key=lambda entry: entry[1][0]):
            out.write("=" * 78 + "\n")
            out.write("Used by:\n")
            out.write("".join(f"  {name}\n" for name in sorted(set(crates))))
            out.write("-" * 78 + "\n")
            out.write(text + "\n\n")
        if unfiled:
            out.write("=" * 78 + "\n")
            out.write(
                "These crates ship no licence file. Each is distributed under the licence its\n"
                "SPDX expression names (standard texts: https://spdx.org/licenses/), copyright\n"
                "its listed authors:\n"
            )
            out.write("".join(f"  {name}\n" for name in unfiled))
    print(f"wrote {output}: {len(seen - members)} crates, {len(texts)} distinct texts, {len(unfiled)} without a file")
    return 0


if __name__ == "__main__":
    sys.exit(main())
