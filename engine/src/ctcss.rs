// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! CTCSS (sub-audible tone) detection and measurement.

use crate::dsp::{dot, low_pass};
use std::f64::consts::TAU;

/// Standard tones, including the common non-EIA ones.
pub const TONES: [f64; 50] = [
    67.0, 69.3, 71.9, 74.4, 77.0, 79.7, 82.5, 85.4, 88.5, 91.5, 94.8, 97.4, 100.0, 103.5, 107.2,
    110.9, 114.8, 118.8, 123.0, 127.3, 131.8, 136.5, 141.3, 146.2, 150.0, 151.4, 156.7, 159.8,
    162.2, 165.5, 167.9, 171.3, 173.8, 177.3, 179.9, 183.5, 186.2, 189.9, 192.8, 196.6, 199.5,
    203.5, 206.5, 210.7, 218.1, 225.7, 229.1, 233.6, 241.8, 250.3,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctcss {
    /// Measured frequency, not rounded to a standard tone.
    pub freq: f64,
    /// Peak deviation of the tone alone.
    pub deviation: f64,
    phase: f64,
}

impl Ctcss {
    pub fn nearest_standard(&self) -> f64 {
        TONES
            .into_iter()
            .min_by(|a, b| (a - self.freq).abs().total_cmp(&(b - self.freq).abs()))
            .unwrap()
    }

    /// Subtract the tone, leaving voice only.
    pub fn remove_from(&self, dev: &[f32], rate: f64) -> Vec<f32> {
        dev.iter()
            .enumerate()
            .map(|(i, &x)| {
                let angle = TAU * self.freq * i as f64 / rate + self.phase;
                x - (self.deviation * angle.cos()) as f32
            })
            .collect()
    }
}

const BAND: (f64, f64) = (60.0, 260.0);
const MIN_DEVIATION: f64 = 50.0;
/// Share of the sub-audible power that must sit in one tone.
const MIN_PURITY: f64 = 0.6;

/// Find a steady tone in the sub-audible band. Needs a window of about 1 s to
/// separate neighbouring tones.
pub fn measure(dev: &[f32], rate: f64) -> Option<Ctcss> {
    let (low, step) = decimate(dev, rate);
    let low_rate = rate / step as f64;
    let n = low.len();
    let duration = n as f64 / low_rate;
    let hann: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
        .collect();
    let gain: f64 = hann.iter().sum::<f64>() / 2.0;

    // Complex amplitude of a sinusoid at `f`, referred to the window start.
    let project = |f: f64| -> (f64, f64) {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, (&x, &w)) in low.iter().zip(&hann).enumerate() {
            let (s, c) = (TAU * f * i as f64 / low_rate).sin_cos();
            re += x as f64 * w * c;
            im -= x as f64 * w * s;
        }
        (re / gain, im / gain)
    };
    let magnitude = |f: f64| {
        let (re, im) = project(f);
        re.hypot(im)
    };

    let bin = 1.0 / duration;
    let bins: Vec<(f64, f64)> = (0..)
        .map(|i| BAND.0 + i as f64 * bin)
        .take_while(|&f| f <= BAND.1)
        .map(|f| (f, magnitude(f).powi(2)))
        .collect();
    let &(coarse, _) = bins.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let total: f64 = bins.iter().map(|b| b.1).sum();
    let near: f64 = bins
        .iter()
        .filter(|b| (b.0 - coarse).abs() < 2.5 * bin)
        .map(|b| b.1)
        .sum();

    // The Hann main lobe has a single maximum within one bin of the coarse peak.
    let (mut a, mut b) = (coarse - bin, coarse + bin);
    while b - a > 1e-3 {
        let (p, q) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if magnitude(p) < magnitude(q) {
            a = p;
        } else {
            b = q;
        }
    }
    let freq = (a + b) / 2.0;
    let (re, im) = project(freq);
    let deviation = re.hypot(im);
    (deviation >= MIN_DEVIATION && near >= MIN_PURITY * total).then_some(Ctcss {
        freq,
        deviation,
        phase: im.atan2(re),
    })
}

/// Zero-phase low-pass and decimation to about 4 kS/s. Samples whose filter
/// would overrun the window are left at zero; the Hann weighting is negligible there.
fn decimate(dev: &[f32], rate: f64) -> (Vec<f32>, usize) {
    let step = ((rate / 4000.0) as usize).max(1);
    let taps = low_pass(rate, 300.0, rate / step as f64 - 300.0);
    let half = taps.len() / 2;
    let out = (0..dev.len() / step)
        .map(|k| {
            let mid = k * step;
            if mid < half || mid + half >= dev.len() {
                0.0
            } else {
                dot(&dev[mid - half..=mid + half], &taps)
            }
        })
        .collect();
    (out, step)
}
