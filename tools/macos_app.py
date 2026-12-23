"""Put the macOS program together as Deviometry.app, in a folder ready to become a disk image.

    python3 tools/macos_app.py PROGRAM FOLDER

Run from the project folder. PROGRAM is the built program. FOLDER receives Deviometry.app and
a folder with the documents and licences. Signing and making the disk image are done by the
build on GitHub, since they need a Mac.
"""

# Copyright (C) 2026 Claude and Bård Bjerke Johannessen
# SPDX-License-Identifier: GPL-3.0-only

import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

NAME = "Deviometry"
# How macOS recognises the app, and where it keeps its settings. Don't change it once
# people have installed the app.
IDENTIFIER = "com.radiohyperactivity.deviometry"
# The oldest macOS the Rust compiler supports on Apple silicon.
MINIMUM_MACOS = "11.0"
# docs holds the icon and screenshots shown in the README.
DOCUMENTS = ["README.md", "MEASUREMENT.md", "LICENSE", "THIRD-PARTY.md", "licences", "docs"]
DOCUMENTS_FOLDER = "Documents and licences"

# Image types in an .icns file, and the size each holds.
ICNS = [
    ("icp4", 16), ("icp5", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128),
    ("ic13", 256), ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024),
]


def version():
    """The version from Cargo.toml, and its plain numeric part, which macOS wants."""
    text = Path("Cargo.toml").read_text(encoding="utf8")
    full = re.search(r'^version = "(.*)"', text, re.M).group(1)
    return full, re.match(r"\d+\.\d+\.\d+", full).group(0)


def png(rgba, size):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    rows = b"".join(b"\0" + rgba[y * size * 4:(y + 1) * size * 4] for y in range(size))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def icns(images):
    """An .icns file from PNG images by size."""
    body = b"".join(
        kind.encode() + struct.pack(">I", 8 + len(images[size])) + images[size]
        for kind, size in ICNS
    )
    return b"icns" + struct.pack(">I", 8 + len(body)) + body


def info_plist(full, numeric):
    values = {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleDisplayName": NAME,
        "CFBundleExecutable": "deviometry",
        "CFBundleIconFile": "AppIcon",
        "CFBundleIdentifier": IDENTIFIER,
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": NAME,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": numeric,
        "CFBundleVersion": numeric,
        "LSApplicationCategoryType": "public.app-category.utilities",
        "LSMinimumSystemVersion": MINIMUM_MACOS,
        "NSHumanReadableCopyright": f"Version {full}. Copyright © 2026 Claude and "
                                    "Bård Bjerke Johannessen. GNU GPL version 3.",
    }
    lines = "".join(f"\t<key>{k}</key>\n\t<string>{v}</string>\n" for k, v in values.items())
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" '
        '"http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n'
        '<plist version="1.0">\n<dict>\n'
        + lines
        + "\t<key>NSHighResolutionCapable</key>\n\t<true/>\n"
        "</dict>\n</plist>\n"
    )


def main(program, folder):
    full, numeric = version()
    shutil.rmtree(folder, ignore_errors=True)
    contents = folder / f"{NAME}.app" / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy2(program, contents / "MacOS" / "deviometry")
    (contents / "MacOS" / "deviometry").chmod(0o755)
    (contents / "Info.plist").write_text(info_plist(full, numeric), encoding="utf8")

    with tempfile.TemporaryDirectory() as raw:
        subprocess.run(
            ["cargo", "run", "--quiet", "--locked", "-p", "gui", "--example", "macos-icon", raw],
            check=True,
        )
        images = {size: png(Path(raw, f"{size}.rgba").read_bytes(), size)
                  for size in sorted({size for _, size in ICNS})}
    (contents / "Resources" / "AppIcon.icns").write_bytes(icns(images))

    documents = folder / DOCUMENTS_FOLDER
    documents.mkdir()
    for item in map(Path, DOCUMENTS):
        if item.is_dir():
            shutil.copytree(item, documents / item.name)
        else:
            shutil.copy2(item, documents / item.name)
    print(f"{folder / (NAME + '.app')}, version {full}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
