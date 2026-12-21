// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Synthetic FM of exactly known deviation.

use engine::Complex32;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub freq: f64,
    /// Peak deviation in hertz.
    pub deviation: f64,
}

/// Generate FM with sinusoidal modulation. The phase is the exact integral of
/// the modulation, so the deviation carries no numerical approximation.
pub fn tones(
    rate: f64,
    seconds: f64,
    carrier: f64,
    amplitude: f64,
    tones: &[Tone],
) -> Vec<Complex32> {
    (0..(rate * seconds) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            let phase = tones.iter().fold((TAU * carrier * t) % TAU, |p, m| {
                p + m.deviation / m.freq * (TAU * m.freq * t).sin()
            });
            sample(phase, amplitude)
        })
        .collect()
}

/// Generate FM from any modulating waveform, given as deviation in hertz per sample.
pub fn modulated(rate: f64, carrier: f64, amplitude: f64, deviation: &[f64]) -> Vec<Complex32> {
    let mut phase = 0.0;
    deviation
        .iter()
        .map(|d| {
            let z = sample(phase, amplitude);
            phase = (phase + TAU * (carrier + d) / rate) % TAU;
            z
        })
        .collect()
}

fn sample(phase: f64, amplitude: f64) -> Complex32 {
    let (s, c) = phase.sin_cos();
    Complex32::new((amplitude * c) as f32, (amplitude * s) as f32)
}

/// Voice-like modulation: harmonics of 140 Hz between 300 and 3000 Hz, shaped
/// by syllables at 4 per second, scaled so the largest excursion is `peak`.
/// It repeats every 0.5 s and its positive and negative peaks differ, as in speech.
pub fn voice(rate: f64, seconds: f64, peak: f64) -> Vec<f64> {
    let wave = |t: f64| -> f64 {
        let syllable = 0.55 - 0.45 * (TAU * 4.0 * t).cos();
        let harmonics: f64 = (3..=21)
            .map(|k| {
                let k = k as f64;
                (TAU * 140.0 * k * t + 0.35 * k * k).cos() / (1.0 + (k - 5.0).abs())
            })
            .sum();
        syllable * harmonics
    };
    let period = (rate * 0.5) as usize;
    let one: Vec<f64> = (0..period).map(|i| wave(i as f64 / rate)).collect();
    let scale = peak / one.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
    (0..(rate * seconds) as usize)
        .map(|i| one[i % period] * scale)
        .collect()
}

/// Add white noise for a given SNR in `bandwidth`, for a signal of `amplitude`.
pub fn add_noise(
    iq: &mut [Complex32],
    rate: f64,
    amplitude: f64,
    snr_db: f64,
    bandwidth: f64,
    seed: u64,
) {
    let power = amplitude * amplitude / 10f64.powf(snr_db / 10.0) * rate / bandwidth;
    let sigma = (power / 2.0).sqrt();
    let mut rng = Rng(seed | 1);
    for z in iq {
        // Box-Muller gives two independent Gaussian values, one each for I and Q.
        let r = sigma * (-2.0 * rng.uniform().ln()).sqrt();
        let (s, c) = (TAU * rng.uniform()).sin_cos();
        *z += Complex32::new((r * c) as f32, (r * s) as f32);
    }
}

/// xorshift64*: repeatable, so a failing test fails every time.
struct Rng(u64);

impl Rng {
    /// Uniform in (0, 1].
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        (bits + 1) as f64 / (1u64 << 53) as f64
    }
}

/// Quantise as the RTL-SDR does, limiting at full scale (amplitude 1).
pub fn to_cu8(iq: &[Complex32]) -> Vec<u8> {
    let quantise = |x: f32| (x * 127.5 + 127.5).round().clamp(0.0, 255.0) as u8;
    iq.iter()
        .flat_map(|z| [quantise(z.re), quantise(z.im)])
        .collect()
}
