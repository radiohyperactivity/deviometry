// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Builds the icon into the Windows program, so Explorer and shortcuts show it.

#[path = "src/icon.rs"]
#[allow(dead_code)]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    let target = std::env::var("TARGET").unwrap();
    // Microsoft's linker takes a compiled resource file as it is.
    if target.ends_with("windows-msvc") {
        let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
        std::fs::write(&path, icon::windows_resource()).unwrap();
        println!("cargo:rustc-link-arg-bins={}", path.display());
    }
}
