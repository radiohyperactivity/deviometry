// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Writes the Linux icon images as raw RGBA, for `tools/linux_package.py` to pack:
//! `cargo run -p gui --example linux-icon -- FOLDER SIZE...`

#[path = "../src/icon.rs"]
#[allow(dead_code)]
mod icon;

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("usage: linux-icon FOLDER SIZE...");
    std::fs::create_dir_all(&folder).unwrap();
    for size in args {
        let size: u32 = size.parse().expect("a size in pixels");
        let path = std::path::Path::new(&folder).join(format!("{size}.rgba"));
        std::fs::write(path, icon::rgba(size)).unwrap();
    }
}
