// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Deviometry, an FM deviation meter.

// No console window behind released versions on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icon;
mod status;
mod trace;
mod worker;

use eframe::egui;

/// How the desktop recognises the app, the same as on macOS. Linux packages name the .desktop
/// file and icons after it. Don't change it once people have installed the app.
const APP_ID: &str = "com.radiohyperactivity.deviometry";

/// Pixels across the window and taskbar icon.
const ICON_SIZE: u32 = 128;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        // A fixed size, in the system's scaled units, so text keeps its usual size.
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 420.0])
            .with_resizable(false)
            .with_maximize_button(false)
            // Linux desktops find the icon and name through this: under Wayland a window
            // can't set its own icon, so the desktop looks up the .desktop file by this name.
            .with_app_id(APP_ID)
            .with_icon(egui::IconData {
                rgba: icon::rgba(ICON_SIZE),
                width: ICON_SIZE,
                height: ICON_SIZE,
            }),
        // Only the frequency and dongle are remembered, not the window.
        persist_window: false,
        // eframe would otherwise keep the settings in a folder named after the app ID, so
        // they stay where versions without one put them.
        persistence_path: eframe::storage_dir("Deviometry").map(|folder| folder.join("app.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "Deviometry",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc.storage)))),
    )
}
