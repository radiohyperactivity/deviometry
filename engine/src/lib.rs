// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! FM measurement engine. Knows nothing about dongles, files or displays.
//!
//! ```text
//! wide IQ -> shift + decimate -> recentre -> channel filter -> channel IQ
//!         -> discriminator -> audio low-pass -> frequency -> measurements
//! ```
//!
//! All frequencies and deviations are in hertz. There is no de-emphasis:
//! it would make the reading depend on the modulating frequency.

pub mod complex;
pub mod ctcss;
pub mod deviation;
pub mod dsp;
pub mod pipeline;
pub mod signal;

pub use complex::Complex32;
pub use pipeline::{Config, ConfigError, Engine, Output, Quality, Quantity, Reading};
