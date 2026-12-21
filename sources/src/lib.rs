// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Where IQ comes from: RTL-SDR dongles.

mod auto_gain;
pub mod rtl;

use engine::Complex32;
use std::io;

/// A stream of IQ, scaled so the ADC limits are +/-1.
pub trait Source: Send {
    fn sample_rate(&self) -> f64;

    /// Wait for the next block of samples.
    fn read(&mut self) -> io::Result<Vec<Complex32>>;

    /// What happened just before the samples last read, if anything. Clears it.
    fn interruption(&mut self) -> Option<Interruption> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interruption {
    /// Samples were lost because they were not read in time.
    Lost,
    /// Frequency or gain changed.
    Retuned,
}

/// Convert the RTL-SDR's interleaved unsigned 8-bit IQ, with full scale as +/-1.
pub fn from_cu8(bytes: &[u8]) -> Vec<Complex32> {
    let scale = |b: u8| (b as f32 - 127.5) / 127.5;
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[i, q]| Complex32::new(scale(i), scale(q)))
        .collect()
}
