// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Writes the icon as a Windows `.ico` file, for the installer:
//! `cargo run -p gui --example windows-icon -- FILE`

#[path = "../src/icon.rs"]
#[allow(dead_code)]
mod icon;

fn main() {
    let path = std::env::args().nth(1).expect("usage: windows-icon FILE");
    std::fs::write(path, icon::windows_ico()).unwrap();
}
