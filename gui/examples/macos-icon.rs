// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Writes the macOS icon images as raw RGBA, for `tools/macos_app.py` to pack:
//! `cargo run -p gui --example macos-icon -- FOLDER`

#[path = "../src/icon.rs"]
#[allow(dead_code)]
mod icon;

fn main() {
    let folder = std::env::args().nth(1).expect("usage: macos-icon FOLDER");
    std::fs::create_dir_all(&folder).unwrap();
    for size in [16, 32, 64, 128, 256, 512, 1024] {
        let path = std::path::Path::new(&folder).join(format!("{size}.rgba"));
        std::fs::write(path, icon::padded(size, icon::MACOS_MARGIN)).unwrap();
    }
}
