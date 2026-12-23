"""Pack a built program with its documents and licences, in the dist folder.

    python tools/package.py PROGRAM NAME

Makes NAME.zip for a Windows program and NAME.tar.gz for others. tools/linux_package.py uses
this for the Linux program, adding the menu entry and icons.
"""

# Copyright (C) 2026 Claude and Bård Bjerke Johannessen
# SPDX-License-Identifier: GPL-3.0-only

import shutil
import sys
from pathlib import Path

INCLUDE = [
    "README.md",
    "MEASUREMENT.md",
    "BUILD.md",
    "LICENSE",
    "THIRD-PARTY.md",
    "licences",
    # The icon and screenshots shown in the README.
    "docs",
    # At the same place as in the project, so the commands in the README work.
    "rtlsdr/vendor/rtl-sdr-blog/rtl-sdr.rules",
]


def main(program, name, extra=None):
    """Pack the program, with the INCLUDE files and any EXTRA folder, named as in EXTRA."""
    folder = Path("dist") / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copy2(program, folder)
    (folder / program.name).chmod(0o755)
    for item in map(Path, INCLUDE):
        target = folder / item
        target.parent.mkdir(parents=True, exist_ok=True)
        if item.is_dir():
            shutil.copytree(item, target)
        else:
            shutil.copy2(item, target)
    for target, source in (extra or {}).items():
        shutil.copytree(source, folder / target)
    kind = "zip" if program.suffix == ".exe" else "gztar"
    print(shutil.make_archive(str(folder), kind, root_dir="dist", base_dir=name))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), sys.argv[2])
