// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Safe access to the bundled RTL-SDR Blog driver.
//!
//! The bias tee has no function here on purpose: the bundled driver switches it
//! off when a dongle is opened. The driver's "offset tuning" also controls it,
//! so that must not be added either.

use std::ffi::{CStr, c_char, c_int, c_uchar, c_void};
use std::io;
use std::ptr::null_mut;

type Callback = extern "C" fn(*mut c_uchar, u32, *mut c_void);

unsafe extern "C" {
    fn rtlsdr_get_device_count() -> u32;
    fn rtlsdr_get_device_name(index: u32) -> *const c_char;
    fn rtlsdr_get_device_usb_strings(
        index: u32,
        manufacturer: *mut c_char,
        product: *mut c_char,
        serial: *mut c_char,
    ) -> c_int;
    fn rtlsdr_open(dev: *mut *mut c_void, index: u32) -> c_int;
    fn rtlsdr_close(dev: *mut c_void) -> c_int;
    fn rtlsdr_set_center_freq(dev: *mut c_void, freq: u32) -> c_int;
    fn rtlsdr_get_center_freq(dev: *mut c_void) -> u32;
    fn rtlsdr_get_tuner_gains(dev: *mut c_void, gains: *mut c_int) -> c_int;
    fn rtlsdr_set_tuner_gain_mode(dev: *mut c_void, manual: c_int) -> c_int;
    fn rtlsdr_set_tuner_gain(dev: *mut c_void, gain: c_int) -> c_int;
    fn rtlsdr_get_tuner_gain(dev: *mut c_void) -> c_int;
    fn rtlsdr_set_agc_mode(dev: *mut c_void, on: c_int) -> c_int;
    fn rtlsdr_set_sample_rate(dev: *mut c_void, rate: u32) -> c_int;
    fn rtlsdr_reset_buffer(dev: *mut c_void) -> c_int;
    fn rtlsdr_read_async(
        dev: *mut c_void,
        callback: Callback,
        context: *mut c_void,
        buffers: u32,
        length: u32,
    ) -> c_int;
    fn rtlsdr_cancel_async(dev: *mut c_void) -> c_int;
}

/// Bytes per USB buffer: 27 ms at 2.4 MS/s. Must be a multiple of 512.
const BUFFER_LEN: u32 = 128 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub index: u32,
    pub product: String,
    /// Empty if the dongle could not be opened, for example because it is in use.
    pub serial: String,
}

/// Dongles plugged in now.
pub fn devices() -> Vec<DeviceInfo> {
    let count = unsafe { rtlsdr_get_device_count() };
    (0..count)
        .map(|index| {
            // The driver requires 256 bytes for each string.
            let mut text = [[0 as c_char; 256]; 3];
            let [manufacturer, product, serial] = &mut text;
            let result = unsafe {
                rtlsdr_get_device_usb_strings(
                    index,
                    manufacturer.as_mut_ptr(),
                    product.as_mut_ptr(),
                    serial.as_mut_ptr(),
                )
            };
            let string = |p: *const c_char| {
                unsafe { CStr::from_ptr(p) }
                    .to_string_lossy()
                    .trim()
                    .to_string()
            };
            if result == 0 {
                DeviceInfo {
                    index,
                    product: string(product.as_ptr()),
                    serial: string(serial.as_ptr()),
                }
            } else {
                DeviceInfo {
                    index,
                    product: string(unsafe { rtlsdr_get_device_name(index) }),
                    serial: String::new(),
                }
            }
        })
        .collect()
}

pub struct Device(*mut c_void);

// SAFETY: the driver is made to be controlled from one thread while another
// streams; its own rtl_tcp works that way. libusb does its own locking.
unsafe impl Send for Device {}
unsafe impl Sync for Device {}

fn check(result: c_int, what: &str) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("{what} (driver error {result}).")))
    }
}

impl Device {
    /// Open a dongle with automatic gain off.
    pub fn open(index: u32) -> io::Result<Self> {
        let mut dev = null_mut();
        let result = unsafe { rtlsdr_open(&mut dev, index) };
        check(
            result,
            "Can't open the dongle. Check that it is plugged in, that no other program \
             is using it, and that its USB driver is installed",
        )?;
        let device = Self(dev);
        unsafe {
            check(rtlsdr_set_agc_mode(dev, 0), "Can't switch off the AGC")?;
            check(
                rtlsdr_set_tuner_gain_mode(dev, 1),
                "Can't set the gain to manual",
            )?;
        }
        Ok(device)
    }

    pub fn set_sample_rate(&self, rate: u32) -> io::Result<()> {
        let result = unsafe { rtlsdr_set_sample_rate(self.0, rate) };
        check(result, "Can't set the sample rate")
    }

    pub fn set_frequency(&self, hz: u32) -> io::Result<()> {
        let result = unsafe { rtlsdr_set_center_freq(self.0, hz) };
        check(result, "Can't tune to that frequency")
    }

    pub fn frequency(&self) -> u32 {
        unsafe { rtlsdr_get_center_freq(self.0) }
    }

    /// Set the gain in tenths of a decibel.
    pub fn set_gain(&self, gain: i32) -> io::Result<()> {
        let result = unsafe { rtlsdr_set_tuner_gain(self.0, gain) };
        check(result, "Can't set the gain")
    }

    pub fn gain(&self) -> i32 {
        unsafe { rtlsdr_get_tuner_gain(self.0) }
    }

    /// Gain steps the tuner offers, in tenths of a decibel.
    pub fn gains(&self) -> Vec<i32> {
        let count = unsafe { rtlsdr_get_tuner_gains(self.0, null_mut()) };
        let mut gains = vec![0; count.max(0) as usize];
        if !gains.is_empty() {
            unsafe { rtlsdr_get_tuner_gains(self.0, gains.as_mut_ptr()) };
        }
        gains
    }

    /// Needed once before streaming.
    pub fn reset_buffer(&self) -> io::Result<()> {
        let result = unsafe { rtlsdr_reset_buffer(self.0) };
        check(result, "Can't start the dongle")
    }

    /// Pass interleaved 8-bit IQ to `receive` until [`cancel`](Self::cancel) is
    /// called from another thread or the dongle is unplugged.
    pub fn stream<F: FnMut(&[u8])>(&self, mut receive: F) {
        extern "C" fn forward<F: FnMut(&[u8])>(data: *mut c_uchar, len: u32, context: *mut c_void) {
            // SAFETY: `context` is the closure below, which outlives the streaming.
            let receive = unsafe { &mut *context.cast::<F>() };
            receive(unsafe { std::slice::from_raw_parts(data, len as usize) });
        }
        let context = (&raw mut receive).cast();
        unsafe { rtlsdr_read_async(self.0, forward::<F>, context, 0, BUFFER_LEN) };
    }

    pub fn cancel(&self) {
        unsafe { rtlsdr_cancel_async(self.0) };
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { rtlsdr_close(self.0) };
    }
}
