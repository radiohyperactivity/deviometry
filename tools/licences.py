"""Collect the licence texts that must accompany the program, in the licences folder.

Run from the project folder after changing libraries or updating Rust:

    python tools/licences.py

Stops with an error if a library comes without a licence text and is not listed in
FROM_PROJECT below.
"""

# Copyright (C) 2026 Claude and Bård Bjerke Johannessen
# SPDX-License-Identifier: GPL-3.0-only

import json
import re
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

TARGETS = [
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
]
OUTPUT = Path("licences")
# Texts from the projects' own repositories, for libraries published without one.
FROM_PROJECT = {
    "AccessKit/accesskit": ["accesskit-mit", "accesskit-apache", "accesskit-chromium"],
    "DoumanAsh/clipboard-win": ["clipboard-win"],
    "SSheldon/rust-dispatch": ["dispatch"],
    "aclysma/profiling": ["profiling"],
    "emilk/egui": ["egui"],
    "gfx-rs/rspirv": ["rspirv"],
    "madsmtm/objc2": ["objc2"],
}
NAMES = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)", re.I)
SOURCE = {".rs", ".toml", ".py", ".html", ".json", ".ttf", ".otf"}


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, encoding="utf-8").stdout


def packages(target):
    """Packages linked into the program for a target, leaving out build and test tools."""
    data = json.loads(
        run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target)
    )
    by_id = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    todo = [i for i, p in by_id.items() if p["name"] == "gui" and p["source"] is None]
    found = {}
    while todo:
        i = todo.pop()
        if i in found:
            continue
        found[i] = by_id[i]
        for dep in nodes[i]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    return found


def texts(folder):
    files = [
        f
        for f in folder.rglob("*")
        if f.is_file() and NAMES.search(f.name) and f.suffix.lower() not in SOURCE
    ]
    return [clean(f) for f in sorted(files)]


def clean(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    return "\n".join(line.rstrip() for line in text.strip().splitlines())


def main():
    found = {}
    for target in TARGETS:
        found.update(packages(target))
    found = [p for p in found.values() if p["source"] is not None]
    found.sort(key=lambda p: (p["name"], p["version"]))

    users = defaultdict(list)
    missing = []
    for p in found:
        folder = Path(p["manifest_path"]).parent
        own = texts(folder)
        if p["name"] == "epaint_default_fonts":
            own = [clean(f) for f in sorted(folder.rglob("*.txt"))]
        if not own:
            project = "/".join((p["repository"] or "").split("/")[3:5])
            own = [
                clean(Path("tools/licences") / f"{name}.txt")
                for name in FROM_PROJECT.get(project, [])
            ]
        if not own:
            missing.append(f"{p['name']} {p['version']} ({p['repository']})")
        for text in dict.fromkeys(own):
            users[text].append(f"{p['name']} {p['version']}")
    if missing:
        sys.exit("No licence text for:\n  " + "\n  ".join(missing))

    line = "=" * 80
    parts = [
        "Licences of the Rust libraries in Deviometry\n\n"
        "Covers Windows, Linux (x86-64 and ARM) and macOS, so a program for one of them may not contain every\n"
        "library listed. Where a library offers a choice of licences, all its texts are included.\n\n"
        + "\n".join(f"{p['name']} {p['version']}: {p['license']}" for p in found)
    ]
    for text, names in sorted(users.items(), key=lambda item: item[1]):
        parts.append(f"{line}\nUsed by: {', '.join(names)}\n{line}\n\n{text}")
    OUTPUT.mkdir(exist_ok=True)
    (OUTPUT / "rust-libraries.txt").write_text(
        "\n\n".join(parts) + "\n", encoding="utf-8", newline="\n"
    )

    toolchain = Path(run("rustc", "--print", "sysroot").strip())
    shutil.copyfile(
        toolchain / "share/doc/rust/COPYRIGHT-library.html",
        OUTPUT / "rust-standard-library.html",
    )
    for name in ["rtl-sdr-blog", "libusb"]:
        shutil.copyfile(Path("rtlsdr/vendor") / name / "COPYING", OUTPUT / f"{name}.txt")
    print(f"{len(found)} libraries, {len(users)} different texts")


main()
