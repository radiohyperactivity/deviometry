"""Pack the Linux program as NAME.tar.gz, and as NAME.deb for Debian, Ubuntu and Raspberry Pi OS.

    python3 tools/linux_package.py PROGRAM NAME

Run from the project folder on Linux, after building PROGRAM. Both get the menu entry and the
icons. The .deb also installs the dongle's permission rules and keeps Linux's TV receiver driver
off the dongle, so there is nothing to set up by hand.
"""

# Copyright (C) 2026 Claude and Bård Bjerke Johannessen
# SPDX-License-Identifier: GPL-3.0-only

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import package
from macos_app import png, version

# Set in gui/src/main.rs too: the desktop finds the menu entry and icon by this name.
APP_ID = "com.radiohyperactivity.deviometry"
ICON_SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
FILES = Path("packaging/linux")
MAINTAINER = "Bård Bjerke Johannessen <45232493+radiohyperactivity@users.noreply.github.com>"
URL = "https://github.com/radiohyperactivity/deviometry"
# The program loads these while running, for the window, graphics and keyboard. It loads them by
# name rather than linking to them, so they have to be listed here.
DEPENDS = [
    "libegl1", "libgl1", "libwayland-client0", "libwayland-cursor0", "libwayland-egl1",
    "libx11-6", "libxcursor1", "libxi6", "libxrandr2", "libxkbcommon0", "libxkbcommon-x11-0",
]
# Faster graphics where the computer supports it.
RECOMMENDS = ["libvulkan1"]
# Named so that they don't clash with the files of Debian's own rtl-sdr package. The rules come
# before systemd's 70-uaccess.rules, which then gives the logged-in user the dongle.
UDEV_RULES = "60-deviometry-rtl-sdr.rules"
BLACKLIST = "deviometry-blacklist.conf"


def share(folder):
    """The menu entry and icons, laid out as in /usr/share."""
    (folder / "applications").mkdir(parents=True)
    shutil.copy2(FILES / f"{APP_ID}.desktop", folder / "applications")
    with tempfile.TemporaryDirectory() as raw:
        subprocess.run(
            ["cargo", "run", "--quiet", "--locked", "-p", "gui", "--example", "linux-icon", raw,
             *map(str, ICON_SIZES)],
            check=True,
        )
        for size in ICON_SIZES:
            icons = folder / "icons" / "hicolor" / f"{size}x{size}" / "apps"
            icons.mkdir(parents=True)
            image = png(Path(raw, f"{size}.rgba").read_bytes(), size)
            (icons / f"{APP_ID}.png").write_bytes(image)


def glibc(program):
    """The newest version of the C library that the program asks for."""
    symbols = subprocess.run(["objdump", "-T", str(program)], check=True, capture_output=True,
                             text=True).stdout
    versions = {tuple(map(int, v.split("."))) for v in re.findall(r"GLIBC_([\d.]+\d)", symbols)}
    return ".".join(map(str, max(versions)))


def deb(program, name, share_folder):
    full, _ = version()
    # Debian puts 0.2.0~beta.1 before 0.2.0, as it should be.
    deb_version = full.replace("-", "~", 1)
    architecture = subprocess.run(["dpkg", "--print-architecture"], check=True,
                                  capture_output=True, text=True).stdout.strip()

    root = Path("dist") / "deb"
    shutil.rmtree(root, ignore_errors=True)
    usr = root / "usr"
    (usr / "bin").mkdir(parents=True)
    shutil.copy2(program, usr / "bin" / "deviometry")
    (usr / "bin" / "deviometry").chmod(0o755)
    shutil.copytree(share_folder, usr / "share")

    docs = usr / "share" / "doc" / "deviometry"
    docs.mkdir(parents=True)
    for document in ["README.md", "MEASUREMENT.md", "THIRD-PARTY.md"]:
        shutil.copy2(document, docs)
    # Debian looks for the licence under this name.
    shutil.copy2("LICENSE", docs / "copyright")
    shutil.copytree("licences", docs / "licences")
    # The icon and screenshots shown in the README.
    shutil.copytree("docs", docs / "docs")

    (usr / "lib" / "udev" / "rules.d").mkdir(parents=True)
    shutil.copy2("rtlsdr/vendor/rtl-sdr-blog/rtl-sdr.rules",
                 usr / "lib" / "udev" / "rules.d" / UDEV_RULES)
    (usr / "lib" / "modprobe.d").mkdir(parents=True)
    shutil.copy2(FILES / "deviometry-blacklist.conf", usr / "lib" / "modprobe.d" / BLACKLIST)

    # Only the program may be run, whatever the files' permissions were in the checkout.
    for path in root.rglob("*"):
        path.chmod(0o755 if path.is_dir() or path == usr / "bin" / "deviometry" else 0o644)
    size = sum(f.stat().st_size for f in root.rglob("*") if f.is_file()) // 1024 + 1
    control = root / "DEBIAN"
    control.mkdir()
    (control / "control").write_text(
        f"Package: deviometry\n"
        f"Version: {deb_version}\n"
        f"Architecture: {architecture}\n"
        f"Maintainer: {MAINTAINER}\n"
        f"Installed-Size: {size}\n"
        f"Depends: libc6 (>= {glibc(program)}), {', '.join(DEPENDS)}\n"
        f"Recommends: {', '.join(RECOMMENDS)}\n"
        f"Section: hamradio\n"
        f"Priority: optional\n"
        f"Homepage: {URL}\n"
        f"Description: FM deviation meter for RTL-SDR dongles\n"
        f" Measures the FM deviation of two-way and amateur radio transmitters using an\n"
        f" RTL-SDR Blog V3, V4 or V4L dongle. The package lets the logged-in user use the\n"
        f" dongle, and keeps Linux's TV receiver driver from taking it.\n",
        encoding="utf8",
    )
    for script in ["postinst", "postrm"]:
        shutil.copy2(FILES / script, control / script)
        (control / script).chmod(0o755)

    output = Path("dist") / f"{name}.deb"
    subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "--build", str(root), str(output)],
                   check=True)
    print(output)


def main(program, name):
    with tempfile.TemporaryDirectory() as temporary:
        share_folder = Path(temporary) / "share"
        share(share_folder)
        package.main(program, name, extra={"share": share_folder})
        deb(program, name, share_folder)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), sys.argv[2])
