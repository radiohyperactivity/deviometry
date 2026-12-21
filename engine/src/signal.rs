// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Signal-to-noise estimate from the envelope of the channel IQ.

/// Accumulates envelope moments. FM has a constant envelope, so any variation
/// is noise, interference, or a carrier that came or went mid-window. All three
/// lower the figure, which makes it a good test of whether to trust a reading.
#[derive(Default)]
pub struct EnvelopeSnr {
    m2: f64,
    m4: f64,
    n: usize,
}

impl EnvelopeSnr {
    pub fn push(&mut self, power: f32) {
        let p = power as f64;
        self.m2 += p;
        self.m4 += p * p;
        self.n += 1;
    }

    /// SNR in the channel bandwidth (second/fourth-moment method), limited to
    /// -20..60 dB. Beyond that the estimate itself is not meaningful.
    pub fn db(&self) -> f64 {
        if self.n == 0 || self.m2 <= 0.0 {
            return -20.0;
        }
        let m2 = self.m2 / self.n as f64;
        let m4 = self.m4 / self.n as f64;
        let signal = (2.0 * m2 * m2 - m4).max(0.0).sqrt();
        let noise = (m2 - signal).max(m2 * 1e-7);
        (10.0 * (signal / noise).max(1e-3).log10()).clamp(-20.0, 60.0)
    }
}
