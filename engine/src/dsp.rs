// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Filters and oscillator.

use crate::complex::Complex32;
use std::f64::consts::PI;
use std::ops::{AddAssign, Mul};

/// Linear-phase low-pass with unity DC gain and about 80 dB stopband.
/// Flat (within about 0.01 %) to `pass_hz`, fully attenuated from `stop_hz`.
pub fn low_pass(rate: f64, pass_hz: f64, stop_hz: f64) -> Vec<f32> {
    const ATTEN_DB: f64 = 80.0;
    let beta = 0.1102 * (ATTEN_DB - 8.7);
    let transition = 2.0 * PI * (stop_hz - pass_hz) / rate;
    let order = ((ATTEN_DB - 8.0) / (2.285 * transition)).ceil() as usize;
    let len = (order + 1) | 1; // odd, so the delay is a whole number of samples
    let mid = (len / 2) as f64;
    let cutoff = (pass_hz + stop_hz) / 2.0 / rate;
    let taps: Vec<f64> = (0..len)
        .map(|i| {
            let x = i as f64 - mid;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let r = x / mid;
            sinc * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt())
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter().map(|t| (t / sum) as f32).collect()
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-12 {
        term *= (x / (2.0 * k)).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}

/// Dot product, in lanes so the compiler can vectorise it.
pub fn dot<T>(samples: &[T], taps: &[f32]) -> T
where
    T: Copy + Default + AddAssign + Mul<f32, Output = T>,
{
    let mut lanes = [T::default(); 8];
    let (s, s_rest) = samples.as_chunks::<8>();
    let (t, t_rest) = taps.as_chunks::<8>();
    let mut acc = T::default();
    for (&a, &b) in s_rest.iter().zip(t_rest) {
        acc += a * b;
    }
    for (a, b) in s.iter().zip(t) {
        for i in 0..8 {
            lanes[i] += a[i] * b[i];
        }
    }
    for l in lanes {
        acc += l;
    }
    acc
}

/// Streaming FIR filter that keeps one output in every `decimation`.
/// The taps must be symmetric, as those from [`low_pass`] are.
pub struct Fir<T> {
    taps: Vec<f32>,
    /// Each sample is stored twice so the history is always one contiguous slice.
    history: Vec<T>,
    pos: usize,
    decimation: usize,
    count: usize,
}

impl<T> Fir<T>
where
    T: Copy + Default + AddAssign + Mul<f32, Output = T>,
{
    pub fn new(taps: Vec<f32>, decimation: usize) -> Self {
        Self {
            history: vec![T::default(); taps.len() * 2],
            taps,
            pos: 0,
            decimation,
            count: 0,
        }
    }

    pub fn taps(&self) -> usize {
        self.taps.len()
    }

    pub fn push(&mut self, x: T) -> Option<T> {
        let n = self.taps.len();
        self.history[self.pos] = x;
        self.history[self.pos + n] = x;
        self.pos = (self.pos + 1) % n;
        self.count += 1;
        if self.count < self.decimation {
            return None;
        }
        self.count = 0;
        Some(dot(&self.history[self.pos..self.pos + n], &self.taps))
    }
}

/// Oscillator that shifts a signal down by `freq_hz`, phase-continuous when retuned.
pub struct Mixer {
    rate: f64,
    phasor: (f64, f64),
    step: (f64, f64),
    count: u32,
}

impl Mixer {
    pub fn new(rate: f64, freq_hz: f64) -> Self {
        let mut m = Self {
            rate,
            phasor: (1.0, 0.0),
            step: (1.0, 0.0),
            count: 0,
        };
        m.tune(freq_hz);
        m
    }

    pub fn tune(&mut self, freq_hz: f64) {
        let (s, c) = (-2.0 * PI * freq_hz / self.rate).sin_cos();
        self.step = (c, s);
    }

    pub fn mix(&mut self, x: Complex32) -> Complex32 {
        let (c, s) = self.phasor;
        let (dc, ds) = self.step;
        self.phasor = (c * dc - s * ds, c * ds + s * dc);
        self.count += 1;
        if self.count == 4096 {
            self.count = 0;
            let k = 1.0 / self.phasor.0.hypot(self.phasor.1);
            self.phasor = (self.phasor.0 * k, self.phasor.1 * k);
        }
        x * Complex32::new(c as f32, s as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_pass_is_flat_then_deep() {
        let taps = low_pass(200e3, 5e3, 7e3);
        let mid = (taps.len() / 2) as f64;
        let gain = |f: f64| -> f64 {
            taps.iter()
                .enumerate()
                .map(|(i, &t)| t as f64 * (2.0 * PI * f / 200e3 * (i as f64 - mid)).cos())
                .sum()
        };
        for i in 0..=50 {
            let f = i as f64 * 100.0;
            assert!((gain(f) - 1.0).abs() < 3e-4, "{f} Hz: {}", gain(f));
        }
        for i in 0..900 {
            let f = 7.1e3 + i as f64 * 100.0;
            assert!(gain(f).abs() < 2e-4, "{f} Hz: {}", gain(f));
        }
    }
}
