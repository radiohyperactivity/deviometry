// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Compiles the bundled RTL-SDR driver and libusb into the program.

use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=vendor");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let usb = Path::new("vendor/libusb");
    let rtl = Path::new("vendor/rtl-sdr-blog");

    // The driver goes first: some linkers need a library before the ones it uses.
    let mut driver = cc::Build::new();
    driver
        .warnings(false)
        .define("rtlsdr_STATIC", None)
        .include(rtl.join("include"))
        .include(usb.join("libusb"));
    if os == "linux" {
        // Take the dongle over from the kernel's TV receiver driver.
        driver.define("DETACH_KERNEL_DRIVER", None);
    }
    for file in [
        "librtlsdr",
        "tuner_e4k",
        "tuner_fc0012",
        "tuner_fc0013",
        "tuner_fc2580",
        "tuner_r82xx",
    ] {
        driver.file(rtl.join("src").join(file).with_extension("c"));
    }
    driver.compile("rtlsdr_bundled");

    let (config, platform): (&str, &[&str]) = match os.as_str() {
        "windows" => (
            "windows",
            &[
                "events_windows",
                "threads_windows",
                "windows_common",
                "windows_usbdk",
                "windows_winusb",
            ],
        ),
        "macos" => ("macos", &["events_posix", "threads_posix", "darwin_usb"]),
        "linux" => (
            "linux",
            &[
                "events_posix",
                "threads_posix",
                "linux_usbfs",
                "linux_netlink",
            ],
        ),
        other => panic!("the bundled RTL-SDR driver is not set up for {other}"),
    };
    let mut libusb = cc::Build::new();
    libusb
        .warnings(false)
        .include(usb.join("config").join(config))
        .include(usb.join("libusb"));
    for file in ["core", "descriptor", "hotplug", "io", "strerror", "sync"] {
        libusb.file(usb.join("libusb").join(file).with_extension("c"));
    }
    for file in platform {
        libusb.file(usb.join("libusb/os").join(file).with_extension("c"));
    }
    libusb.compile("usb_bundled");

    if os == "macos" {
        for framework in ["IOKit", "CoreFoundation", "Security"] {
            println!("cargo::rustc-link-lib=framework={framework}");
        }
    }
}
