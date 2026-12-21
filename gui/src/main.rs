// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Deviometry, an FM deviation meter.

// No console window behind released versions on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod status;
mod trace;
mod worker;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([940.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Deviometry",
        options,
        Box::new(|_| Ok(Box::new(app::App::new()))),
    )
}
