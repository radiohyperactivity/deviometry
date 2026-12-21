// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Streaming chain from wide IQ to one [`Reading`] per window.

use crate::complex::Complex32;
use crate::ctcss::{self, Ctcss};
use crate::deviation::{self, Deviation};
use crate::dsp::{Fir, Mixer, low_pass};
use crate::signal::EnvelopeSnr;
use std::f64::consts::TAU;
use std::fmt;

/// Channel filter: flat to +/-22 kHz, -6 dB at +/-25 kHz (50 kHz wide).
const CHANNEL_PASS: f64 = 22e3;
const CHANNEL_STOP: f64 = 28e3;
const CHANNEL_BANDWIDTH: f64 = 50e3;
/// Rate after the first decimation. High enough that the discriminator's
/// one-sample averaging loses only 0.1 % at 5 kHz.
const CHANNEL_RATE: f64 = 200e3;
/// Offsets up to this are left alone; the channel filter has ample room.
const RETUNE_ABOVE: f64 = 1e3;
const ACQUIRE_S: f64 = 0.05;
/// Where the audio filter reaches full attenuation, relative to its passband edge.
const AUDIO_STOP: f64 = 1.4;
/// Below this channel SNR, noise adds noticeably to the peak readings.
pub const MIN_SNR_DB: f64 = 30.0;
const MAX_CLIPPED: f64 = 1e-4;
/// Channel samples summarised by each trace point.
const TRACE_STEP: usize = 10;

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// IQ sample rate, 200 kS/s or more.
    pub sample_rate: f64,
    /// Where the signal sits relative to the tuned centre. Keep it well away
    /// from zero (e.g. 250 kHz) so the DC spike falls outside the channel.
    pub signal_offset: f64,
    /// Highest modulating frequency passed after demodulation. Noise in the
    /// peak readings rises steeply with this.
    pub audio_bandwidth: f64,
    /// Length of each measurement window in seconds.
    pub window: f64,
}

impl Config {
    pub fn new(sample_rate: f64, signal_offset: f64) -> Self {
        Self {
            sample_rate,
            signal_offset,
            audio_bandwidth: 5e3,
            window: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfigError(&'static str);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Whether the numbers can be trusted. Says nothing about the transmitter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quality {
    /// The receiver's ADC hit full scale: reduce gain or add attenuation.
    pub clipped: bool,
    /// Weak or interrupted signal, or interference.
    pub low_snr: bool,
    /// The signal reaches the edge of the channel filter.
    pub outside_channel: bool,
    /// Samples were lost during the window.
    pub gap: bool,
}

impl Quality {
    pub fn ok(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// Signal frequency relative to where it was expected.
    pub carrier_offset: f64,
    /// Everything: voice plus any CTCSS.
    pub total: Deviation,
    pub ctcss: Option<Ctcss>,
    /// With the CTCSS tone removed. Same as `total` when there is none.
    pub voice: Deviation,
    pub snr_db: f64,
    /// Estimated RMS deviation contributed by receiver noise.
    pub noise: f64,
    /// Highest I or Q level at the ADC, where 1 is full scale.
    pub adc_peak: f64,
    pub quality: Quality,
}

/// A named value, for front ends that just list or log whatever is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub name: &'static str,
    pub value: f64,
    pub unit: &'static str,
}

impl Reading {
    pub fn quantities(&self) -> Vec<Quantity> {
        let hz = |name, value| Quantity {
            name,
            value,
            unit: "Hz",
        };
        let mut q = vec![
            hz("Peak +", self.total.peak_pos),
            hz("Peak -", self.total.peak_neg),
            hz("Average peak", self.total.average_peak),
            hz("RMS", self.total.rms),
            hz("99.9% peak +", self.total.percentile_pos),
            hz("99.9% peak -", self.total.percentile_neg),
            hz("Carrier offset", self.carrier_offset),
            hz("Noise (RMS)", self.noise),
            Quantity {
                name: "SNR",
                value: self.snr_db,
                unit: "dB",
            },
        ];
        if let Some(tone) = self.ctcss {
            q.extend([
                hz("CTCSS frequency", tone.freq),
                hz("CTCSS deviation", tone.deviation),
                hz("Voice peak +", self.voice.peak_pos),
                hz("Voice peak -", self.voice.peak_neg),
            ]);
        }
        q
    }
}

/// What one call to [`Engine::push`] produced.
#[derive(Clone, Debug, Default)]
pub struct Output {
    /// One per completed window.
    pub readings: Vec<Reading>,
    /// Lowest and highest deviation in successive short intervals, for display.
    /// Zero is the mean frequency of the previous window. Nothing is produced
    /// while the engine is tuning to a signal.
    pub trace: Vec<(f32, f32)>,
}

enum State {
    /// Coarse frequency estimate from the average phase step.
    Acquire {
        sum: (f64, f64),
        n: usize,
    },
    /// Let the filters flush after a retune.
    Settle {
        left: usize,
    },
    Measure,
}

const ACQUIRE: State = State::Acquire {
    sum: (0.0, 0.0),
    n: 0,
};

pub struct Engine {
    rate: f64,
    window_len: usize,
    audio_bandwidth: f64,
    /// Half-amplitude point of the audio filter, midway down its slope.
    audio_cutoff: f64,
    shift: Mixer,
    decimator: Fir<Complex32>,
    recentre: Mixer,
    correction: f64,
    channel: Fir<Complex32>,
    audio: Fir<f32>,
    previous_wide: Complex32,
    previous: Complex32,
    state: State,
    freq: Vec<f32>,
    trace: Vec<(f32, f32)>,
    trace_zero: f32,
    snr: EnvelopeSnr,
    adc_peak: f32,
    clipped: usize,
    received: usize,
    gap: bool,
}

impl Engine {
    pub fn new(config: Config) -> Result<Self, ConfigError> {
        let Config {
            sample_rate,
            signal_offset,
            audio_bandwidth,
            window,
        } = config;
        if !(200e3..=20e6).contains(&sample_rate) {
            return Err(ConfigError("sample rate must be 200 kS/s to 20 MS/s"));
        }
        if !signal_offset.is_finite() || signal_offset.abs() + 30e3 > sample_rate / 2.0 {
            return Err(ConfigError("signal offset is outside the sampled band"));
        }
        if !(1e3..=15e3).contains(&audio_bandwidth) {
            return Err(ConfigError("audio bandwidth must be 1 to 15 kHz"));
        }
        if !(0.1..=10.0).contains(&window) {
            return Err(ConfigError("window must be 0.1 to 10 s"));
        }
        let decimation = (sample_rate / CHANNEL_RATE).round() as usize;
        let rate = sample_rate / decimation as f64;
        Ok(Self {
            rate,
            window_len: (rate * window) as usize,
            audio_bandwidth,
            audio_cutoff: audio_bandwidth * (1.0 + AUDIO_STOP) / 2.0,
            shift: Mixer::new(sample_rate, signal_offset),
            decimator: Fir::new(low_pass(sample_rate, 30e3, rate - 30e3), decimation),
            recentre: Mixer::new(rate, 0.0),
            correction: 0.0,
            channel: Fir::new(low_pass(rate, CHANNEL_PASS, CHANNEL_STOP), 1),
            audio: Fir::new(
                low_pass(rate, audio_bandwidth, audio_bandwidth * AUDIO_STOP),
                1,
            ),
            previous_wide: Complex32::default(),
            previous: Complex32::default(),
            state: ACQUIRE,
            freq: Vec::new(),
            trace: Vec::new(),
            trace_zero: 0.0,
            snr: EnvelopeSnr::default(),
            adc_peak: 0.0,
            clipped: 0,
            received: 0,
            gap: false,
        })
    }

    /// Feed samples in blocks of any size, scaled so the ADC limits are +/-1.
    pub fn push(&mut self, iq: &[Complex32]) -> Output {
        let mut readings = Vec::new();
        for &x in iq {
            self.received += 1;
            let level = x.re.abs().max(x.im.abs());
            self.adc_peak = self.adc_peak.max(level);
            self.clipped += usize::from(level >= 1.0);
            let shifted = self.shift.mix(x);
            if let Some(z) = self.decimator.push(shifted) {
                readings.extend(self.push_decimated(z));
            }
        }
        Output {
            readings,
            trace: std::mem::take(&mut self.trace),
        }
    }

    /// Trace points per second.
    pub fn trace_rate(&self) -> f64 {
        self.rate / TRACE_STEP as f64
    }

    /// Report that the source lost samples, which invalidates the current window.
    pub fn mark_gap(&mut self) {
        self.gap = true;
    }

    /// Drop the current window and look for the signal afresh, after a deliberate
    /// change such as retuning.
    pub fn restart(&mut self) {
        self.state = ACQUIRE;
        self.start_window();
    }

    fn push_decimated(&mut self, z: Complex32) -> Option<Reading> {
        let step = z * self.previous_wide.conj();
        self.previous_wide = z;
        if let State::Acquire { sum, n } = &mut self.state {
            sum.0 += step.re as f64;
            sum.1 += step.im as f64;
            *n += 1;
            if *n >= (self.rate * ACQUIRE_S) as usize {
                let offset = sum.1.atan2(sum.0) * self.rate / TAU;
                self.retune(offset);
            }
            return None;
        }

        let c = self.channel.push(self.recentre.mix(z))?;
        let hz_per_radian = (self.rate / TAU) as f32;
        let f = (c * self.previous.conj()).arg() * hz_per_radian;
        self.previous = c;
        let f = self.audio.push(f)?;

        if let State::Settle { left } = &mut self.state {
            *left -= 1;
            if *left == 0 {
                self.state = State::Measure;
                self.start_window();
            }
            return None;
        }
        self.freq.push(f);
        self.snr.push(c.norm_sqr());
        if self.freq.len().is_multiple_of(TRACE_STEP) {
            let recent = &self.freq[self.freq.len() - TRACE_STEP..];
            let (lo, hi) = recent
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
            self.trace
                .push((lo - self.trace_zero, hi - self.trace_zero));
        }
        (self.freq.len() == self.window_len).then(|| self.finish_window())
    }

    fn retune(&mut self, offset: f64) {
        self.correction = offset;
        self.trace_zero = 0.0;
        self.recentre.tune(offset);
        self.state = State::Settle {
            left: self.channel.taps() + self.audio.taps(),
        };
    }

    fn start_window(&mut self) {
        self.freq.clear();
        self.snr = EnvelopeSnr::default();
        self.adc_peak = 0.0;
        self.clipped = 0;
        self.received = 0;
        self.gap = false;
    }

    fn finish_window(&mut self) -> Reading {
        // Hann-weighted, so a part cycle of a low tone does not bias the mean.
        let n = self.freq.len() as f64;
        let mean = self
            .freq
            .iter()
            .enumerate()
            .map(|(i, &f)| f as f64 * (1.0 - (TAU * i as f64 / n).cos()))
            .sum::<f64>()
            / n;
        for f in &mut self.freq {
            *f -= mean as f32;
        }

        let total = deviation::measure(&self.freq, self.rate);
        let ctcss = ctcss::measure(&self.freq, self.rate);
        let voice = match &ctcss {
            Some(tone) => deviation::measure(&tone.remove_from(&self.freq, self.rate), self.rate),
            None => total,
        };
        let snr_db = self.snr.db();
        // FM noise density rises as f^2; integrate it up to the audio filter's cutoff.
        let noise =
            (self.audio_cutoff.powi(3) / (3.0 * CHANNEL_BANDWIDTH) / 10f64.powf(snr_db / 10.0))
                .sqrt();
        let reach = mean.abs() + total.peak_pos.max(total.peak_neg) + self.audio_bandwidth;
        let reading = Reading {
            carrier_offset: self.correction + mean,
            total,
            ctcss,
            voice,
            snr_db,
            noise,
            adc_peak: self.adc_peak as f64,
            quality: Quality {
                clipped: self.clipped as f64 > MAX_CLIPPED * self.received as f64,
                low_snr: snr_db < MIN_SNR_DB,
                outside_channel: reach > CHANNEL_PASS,
                gap: self.gap,
            },
        };

        self.trace_zero = mean as f32;
        if reading.quality.low_snr {
            self.state = ACQUIRE;
        } else if mean.abs() > RETUNE_ABOVE {
            self.retune(self.correction + mean);
        }
        self.start_window();
        reading
    }
}
