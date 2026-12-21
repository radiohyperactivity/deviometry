// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Chooses the tuner gain from the level at the ADC.

use crate::rtl::GAINS;
use engine::Complex32;

/// Turn the gain down at once above this level (-2 dBFS).
const LOUD: f64 = 0.8;
/// Turn it up when the level stays below this (-14 dBFS).
const QUIET: f64 = 0.2;
/// Level to aim for when turning it up (-8 dBFS). The wide band between
/// the limits keeps the gain still, and so the readings undisturbed.
const TARGET: f64 = 0.4;
/// Gain reductions in tenths of a decibel. How far a clipped signal is over the
/// limit can't be seen, so take a larger step.
const LOUD_STEP: i32 = 60;
const CLIPPED_STEP: i32 = 100;
/// Samples to watch before turning the gain up: 0.5 s.
const PATIENCE: usize = crate::rtl::RATE as usize / 2;
/// Ignore the highest 0.01 % of samples, so brief clicks don't move the gain.
const IGNORED: f64 = 1e-4;

#[derive(Default)]
pub struct AutoGain {
    highest: f64,
    samples: usize,
}

impl AutoGain {
    /// Look at a block received with `gain`. Returns the new gain if it should change.
    pub fn update(&mut self, iq: &[Complex32], gain: i32) -> Option<i32> {
        let level = level(iq);
        self.highest = self.highest.max(level);
        self.samples += iq.len();
        let wanted = if level >= 1.0 {
            gain - CLIPPED_STEP
        } else if level > LOUD {
            gain - LOUD_STEP
        } else if self.samples < PATIENCE {
            return None;
        } else {
            let highest = self.highest.max(1e-3);
            *self = Self::default();
            if highest >= QUIET {
                return None;
            }
            gain + (200.0 * (TARGET / highest).log10()) as i32
        };
        let new = GAINS
            .into_iter()
            .rfind(|&g| g <= wanted)
            .unwrap_or(GAINS[0]);
        if new == gain {
            return None;
        }
        *self = Self::default();
        Some(new)
    }
}

/// Highest I or Q level, apart from brief clicks, where 1 is full scale.
fn level(iq: &[Complex32]) -> f64 {
    let mut counts = [0usize; 129];
    for z in iq {
        let level = z.re.abs().max(z.im.abs()).min(1.0);
        counts[(level * 128.0) as usize] += 1;
    }
    let ignored = (iq.len() as f64 * IGNORED) as usize;
    let mut above = 0;
    for (i, count) in counts.iter().enumerate().rev() {
        above += count;
        if above > ignored {
            return i as f64 / 128.0;
        }
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 65_536;

    /// Signal of `amplitude` at 0 dB gain, as the ADC would see it.
    fn block(amplitude: f64, gain: i32) -> Vec<Complex32> {
        let a = amplitude * 10f64.powf(gain as f64 / 200.0);
        (0..BLOCK)
            .map(|i| (i as f64 * 0.654).sin_cos())
            .map(|(s, c)| {
                Complex32::new(
                    (a * c).clamp(-1.0, 1.0) as f32,
                    (a * s).clamp(-1.0, 1.0) as f32,
                )
            })
            .collect()
    }

    /// Run for `blocks` and return the final gain and the block of the last change.
    fn settle(amplitude: f64, mut gain: i32, blocks: usize) -> (i32, usize) {
        let (mut auto, mut last) = (AutoGain::default(), 0);
        for i in 0..blocks {
            if let Some(new) = auto.update(&block(amplitude, gain), gain) {
                assert!(GAINS.contains(&new));
                (gain, last) = (new, i);
            }
        }
        (gain, last)
    }

    #[test]
    fn settles_from_either_end_and_stays() {
        for amplitude in [0.002, 0.005, 0.01, 0.03, 0.1, 0.3, 0.7] {
            for start in [0, 496] {
                let (gain, last) = settle(amplitude, start, 200);
                let level = amplitude * 10f64.powf(gain as f64 / 200.0);
                assert!(
                    (0.19..=0.81).contains(&level),
                    "{amplitude} from {start}: {level}"
                );
                assert!(
                    last < 60,
                    "{amplitude} from {start}: still moving at {last}"
                );
            }
        }
    }

    #[test]
    fn overload_is_corrected_quickly() {
        // From full gain to a very strong signal in at most six blocks.
        assert!(settle(0.7, 496, 200).1 < 6);
    }

    #[test]
    fn stops_at_the_limits() {
        assert_eq!(settle(3.0, 0, 50), (0, 0));
        assert_eq!(settle(1e-5, 496, 50), (496, 0));
    }

    #[test]
    fn brief_clicks_are_ignored() {
        let mut iq = block(0.4, 0);
        iq[..6].fill(Complex32::new(1.0, 1.0));
        assert_eq!(AutoGain::default().update(&iq, 0), None);
    }
}
