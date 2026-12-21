// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Deviation statistics over one window.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deviation {
    /// Largest upward excursion from the mean carrier frequency.
    pub peak_pos: f64,
    /// Largest downward excursion, as a positive number.
    pub peak_neg: f64,
    /// Mean of the largest excursion (either direction) in each 50 ms segment.
    pub average_peak: f64,
    pub rms: f64,
    /// Upward excursion exceeded only 0.1 % of the time. Resists noise, but
    /// reads below the true peak on voice, whose highest peaks are brief.
    pub percentile_pos: f64,
    /// Downward counterpart of `percentile_pos`, as a positive number.
    pub percentile_neg: f64,
}

const SEGMENT_S: f64 = 0.05;
const TAIL: f64 = 0.001;

/// `dev` is instantaneous frequency with the carrier offset already removed.
pub fn measure(dev: &[f32], rate: f64) -> Deviation {
    let (peak_pos, peak_neg) = peaks(dev);
    let segment = ((rate * SEGMENT_S) as usize).clamp(1, dev.len());
    let segments = dev.chunks_exact(segment);
    let count = segments.len() as f64;
    let average_peak = segments
        .map(|s| {
            let (p, n) = peaks(s);
            p.max(n)
        })
        .sum::<f64>()
        / count;
    let power: f64 = dev.iter().map(|&x| (x as f64).powi(2)).sum();

    let mut sorted = dev.to_vec();
    let tail = (dev.len() as f64 * TAIL) as usize;
    let low = *sorted.select_nth_unstable_by(tail, f32::total_cmp).1;
    let high = *sorted
        .select_nth_unstable_by(dev.len() - 1 - tail, f32::total_cmp)
        .1;

    Deviation {
        peak_pos,
        peak_neg,
        average_peak,
        rms: (power / dev.len() as f64).sqrt(),
        percentile_pos: high as f64,
        percentile_neg: -low as f64,
    }
}

/// Largest positive and negative excursions, both as positive numbers.
pub fn peaks(dev: &[f32]) -> (f64, f64) {
    let (lo, hi) = dev
        .iter()
        .fold((0f32, 0f32), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    (hi as f64, -lo as f64)
}
