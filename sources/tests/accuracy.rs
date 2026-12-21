// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! End-to-end accuracy against synthetic FM of known deviation.

mod synth;

use engine::{Complex32, Config, Engine, Reading};
use sources::from_cu8;
use std::f64::consts::TAU;
use synth::{Tone, to_cu8};

const RATE: f64 = 2.4e6;
const TUNING: f64 = 250e3;
const AMPLITUDE: f64 = 0.7;
/// Long enough for acquisition, settling and one full window.
const SECONDS: f64 = 1.1;

fn tone(freq: f64, deviation: f64) -> Tone {
    Tone { freq, deviation }
}

fn fm(offset: f64, tones: &[Tone]) -> Vec<Complex32> {
    synth::tones(RATE, SECONDS, TUNING + offset, AMPLITUDE, tones)
}

fn read(iq: &[Complex32]) -> Reading {
    let mut engine = Engine::new(Config::new(RATE, TUNING)).unwrap();
    engine.push(iq).readings[0]
}

fn read_8bit(iq: &[Complex32]) -> Reading {
    read(&from_cu8(&to_cu8(iq)))
}

#[track_caller]
fn close(what: &str, got: f64, want: f64, tolerance: f64) {
    assert!(
        (got - want).abs() <= tolerance,
        "{what}: got {got:.2}, want {want:.2} +/- {tolerance:.2}"
    );
}

#[test]
fn clean_tones_within_one_percent() {
    for deviation in [500.0, 1500.0, 2500.0, 3500.0, 5000.0, 7500.0, 10000.0] {
        for freq in [300.0, 1000.0, 3000.0] {
            let r = read(&fm(0.0, &[tone(freq, deviation)]));
            println!(
                "{deviation:6} Hz at {freq:4} Hz: +{:.1} -{:.1} avg {:.1} rms {:.1} snr {:.0}",
                r.total.peak_pos, r.total.peak_neg, r.total.average_peak, r.total.rms, r.snr_db
            );
            let tolerance = deviation * 0.01;
            close("peak +", r.total.peak_pos, deviation, tolerance);
            close("peak -", r.total.peak_neg, deviation, tolerance);
            close("average peak", r.total.average_peak, deviation, tolerance);
            close("99.9% +", r.total.percentile_pos, deviation, tolerance);
            close("99.9% -", r.total.percentile_neg, deviation, tolerance);
            close("rms", r.total.rms, deviation / 2f64.sqrt(), tolerance);
            assert!(r.quality.ok(), "{:?}", r.quality);
            assert!(r.ctcss.is_none());
        }
    }
}

#[test]
fn carrier_offset_is_reported_and_does_not_affect_deviation() {
    for offset in [-12000.0, -2250.0, 0.0, 400.0, 6000.0] {
        let r = read(&fm(offset, &[tone(1000.0, 5000.0)]));
        println!(
            "offset {offset}: {:.2}, +{:.1}",
            r.carrier_offset, r.total.peak_pos
        );
        close("offset", r.carrier_offset, offset, 2.0);
        close("peak +", r.total.peak_pos, 5000.0, 50.0);
        close("peak -", r.total.peak_neg, 5000.0, 50.0);
        assert!(r.quality.ok());
    }
}

/// Independent check of the generator: the carrier component of tone FM is
/// J0(deviation / tone), which vanishes at 2.4048.
#[test]
fn generator_matches_bessel_function() {
    let j0 = |x: f64| -> f64 {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..40 {
            term *= -(x / 2.0).powi(2) / (k * k) as f64;
            sum += term;
        }
        sum
    };
    let freq = 2000.0; // whole cycles in the window, so the average is exact
    for beta in [0.5, 1.0, 2.404826, 3.5, 5.0] {
        let iq = synth::tones(RATE, 0.1, 0.0, 1.0, &[tone(freq, beta * freq)]);
        let carrier = iq.iter().map(|z| z.re as f64).sum::<f64>() / iq.len() as f64;
        println!("beta {beta}: carrier {carrier:.6}, J0 {:.6}", j0(beta));
        close("carrier", carrier, j0(beta), 1e-5);
    }
}

#[test]
fn reads_the_bessel_null_correctly() {
    for (freq, deviation) in [(2079.2, 5000.0), (1039.6, 2500.0)] {
        let r = read(&fm(0.0, &[tone(freq, deviation)]));
        close("peak +", r.total.peak_pos, deviation, deviation * 0.01);
    }
}

#[test]
fn ctcss_is_separated_from_voice() {
    for (freq, level) in [
        (67.0, 350.0),
        (100.0, 500.0),
        (151.4, 700.0),
        (250.3, 600.0),
    ] {
        let voice = synth::voice(RATE, SECONDS, 3000.0);
        let max = voice.iter().copied().fold(0.0, f64::max);
        let min = voice.iter().copied().fold(0.0, f64::min);
        let mixed: Vec<f64> = voice
            .iter()
            .enumerate()
            .map(|(i, v)| v + level * (TAU * freq * i as f64 / RATE).cos())
            .collect();
        let r = read(&synth::modulated(RATE, TUNING, AMPLITUDE, &mixed));
        let t = r.ctcss.expect("tone not found");
        println!(
            "CTCSS {freq}/{level}: {:.2} Hz, dev {:.1}; voice +{:.1} (true {max:.1}) -{:.1} (true {:.1}); total +{:.1} -{:.1}",
            t.freq,
            t.deviation,
            r.voice.peak_pos,
            r.voice.peak_neg,
            -min,
            r.total.peak_pos,
            r.total.peak_neg
        );
        close("tone frequency", t.freq, freq, 0.2);
        close("tone deviation", t.deviation, level, level * 0.02);
        assert_eq!(t.nearest_standard(), freq);
        close("voice +", r.voice.peak_pos, max, max * 0.01);
        close("voice -", r.voice.peak_neg, -min, -min * 0.01);
        assert!(r.total.peak_pos > max);
    }
}

#[test]
fn voice_alone_is_not_mistaken_for_ctcss() {
    let voice = synth::voice(RATE, SECONDS, 4500.0);
    let r = read(&synth::modulated(RATE, TUNING, AMPLITUDE, &voice));
    assert!(r.ctcss.is_none(), "{:?}", r.ctcss);
    // The percentile figure is expected to read low on voice.
    println!(
        "voice: peak +{:.0}, 99.9% +{:.0}",
        r.total.peak_pos, r.total.percentile_pos
    );
    assert!(r.total.percentile_pos < r.total.peak_pos);
}

#[test]
fn eight_bit_samples_are_accurate() {
    for amplitude in [0.05, 0.2, 0.9] {
        let iq = synth::tones(RATE, SECONDS, TUNING, amplitude, &[tone(1000.0, 2500.0)]);
        let r = read_8bit(&iq);
        println!(
            "8-bit, amplitude {amplitude}: +{:.1} -{:.1} snr {:.1}",
            r.total.peak_pos, r.total.peak_neg, r.snr_db
        );
        close("peak +", r.total.peak_pos, 2500.0, 25.0);
        close("peak -", r.total.peak_neg, 2500.0, 25.0);
        assert!(r.quality.ok(), "{:?}", r.quality);
    }
}

#[test]
fn clipping_is_flagged() {
    let iq = synth::tones(RATE, SECONDS, TUNING, 1.5, &[tone(1000.0, 2500.0)]);
    let r = read_8bit(&iq);
    println!("clipped: +{:.1} -{:.1}", r.total.peak_pos, r.total.peak_neg);
    assert!(r.quality.clipped);
}

#[test]
fn noise_effect_and_snr_estimate() {
    let clean = fm(0.0, &[tone(1000.0, 5000.0)]);
    for snr in [50.0, 40.0, 35.0, 30.0, 25.0, 20.0, 15.0, 10.0] {
        let mut iq = clean.clone();
        synth::add_noise(&mut iq, RATE, AMPLITUDE, snr, 50e3, 42);
        let r = read(&iq);
        println!(
            "snr {snr}: est {:.1}, peak +{:.0} -{:.0}, 99.9% +{:.0}, avg {:.0}, noise {:.1}",
            r.snr_db,
            r.total.peak_pos,
            r.total.peak_neg,
            r.total.percentile_pos,
            r.total.average_peak,
            r.noise
        );
        close("snr", r.snr_db, snr, 1.0);
        // Skip exactly 30 dB, which is the flag's threshold.
        if snr != 30.0 {
            assert_eq!(r.quality.low_snr, snr < 30.0);
        }
        if snr >= 30.0 {
            close("peak +", r.total.peak_pos, 5000.0, 150.0);
        }
    }
}

/// The estimated noise deviation should match what an unmodulated carrier shows.
#[test]
fn noise_estimate_matches_unmodulated_carrier() {
    let mut iq = fm(0.0, &[]);
    synth::add_noise(&mut iq, RATE, AMPLITUDE, 35.0, 50e3, 7);
    let r = read(&iq);
    println!("noise rms {:.2}, estimate {:.2}", r.total.rms, r.noise);
    close("noise", r.noise, r.total.rms, r.total.rms * 0.15);
}

#[test]
fn noise_alone_and_interrupted_signal_are_flagged() {
    let mut noise = vec![Complex32::default(); (RATE * SECONDS) as usize];
    synth::add_noise(&mut noise, RATE, 0.1, 0.0, 50e3, 3);
    let r = read(&noise);
    assert!(r.quality.low_snr, "noise: {:.1} dB", r.snr_db);

    let mut keyed = noise;
    let signal = fm(0.0, &[tone(1000.0, 3000.0)]);
    let start = keyed.len() / 2;
    keyed[start..].copy_from_slice(&signal[start..]);
    let r = read(&keyed);
    assert!(r.quality.low_snr, "keyed: {:.1} dB", r.snr_db);
}

#[test]
fn deviation_beyond_the_channel_is_flagged() {
    let r = read(&fm(0.0, &[tone(1000.0, 20000.0)]));
    assert!(r.quality.outside_channel);
}

#[test]
fn block_size_does_not_matter_and_gaps_are_flagged() {
    let iq = synth::tones(RATE, 2.2, TUNING, AMPLITUDE, &[tone(1000.0, 3000.0)]);
    let whole = Engine::new(Config::new(RATE, TUNING))
        .unwrap()
        .push(&iq)
        .readings;
    let mut engine = Engine::new(Config::new(RATE, TUNING)).unwrap();
    let mut parts = Vec::new();
    for (i, block) in iq.chunks(16_381).enumerate() {
        if i == 50 {
            engine.mark_gap();
        }
        parts.extend(engine.push(block).readings);
    }
    assert_eq!((whole.len(), parts.len()), (2, 2));
    for (a, b) in whole.iter().zip(&parts) {
        assert_eq!(a.total, b.total);
    }
    assert!(parts[0].quality.gap && !parts[1].quality.gap);
}

#[test]
fn other_sample_rates_work() {
    for rate in [250e3, 1.024e6, 2.048e6] {
        let tuning = rate / 5.0;
        let iq = synth::tones(rate, SECONDS, tuning, AMPLITUDE, &[tone(1000.0, 5000.0)]);
        let r = Engine::new(Config::new(rate, tuning))
            .unwrap()
            .push(&iq)
            .readings[0];
        close("peak +", r.total.peak_pos, 5000.0, 50.0);
    }
}

#[test]
fn bad_settings_are_rejected() {
    assert!(Engine::new(Config::new(100e3, 0.0)).is_err());
    assert!(Engine::new(Config::new(RATE, 1.3e6)).is_err());
    assert!(Engine::new(Config::new(f64::NAN, 0.0)).is_err());
}

#[test]
fn faster_than_real_time() {
    let iq = synth::tones(RATE, 3.0, TUNING, AMPLITUDE, &[tone(1000.0, 3000.0)]);
    let mut engine = Engine::new(Config::new(RATE, TUNING)).unwrap();
    let start = std::time::Instant::now();
    engine.push(&iq);
    let load = start.elapsed().as_secs_f64() / 3.0;
    println!("processing load: {:.1} % of real time", load * 100.0);
    assert!(load < 1.0);
}

#[test]
fn trace_follows_the_modulation() {
    let iq = synth::tones(RATE, 2.2, TUNING, AMPLITUDE, &[tone(1000.0, 3000.0)]);
    let mut engine = Engine::new(Config::new(RATE, TUNING)).unwrap();
    let trace = engine.push(&iq).trace;
    assert!((2.1..2.2).contains(&(trace.len() as f64 / engine.trace_rate())));
    let low = trace.iter().map(|p| p.0).fold(0.0, f32::min) as f64;
    let high = trace.iter().map(|p| p.1).fold(0.0, f32::max) as f64;
    close("trace high", high, 3000.0, 30.0);
    close("trace low", low, -3000.0, 30.0);
}

#[test]
fn dc_spike_is_rejected() {
    let mut iq = synth::tones(RATE, SECONDS, TUNING, 0.1, &[tone(1000.0, 3000.0)]);
    for z in &mut iq {
        *z += Complex32::new(0.3, -0.2);
    }
    let r = read_8bit(&iq);
    close("peak +", r.total.peak_pos, 3000.0, 30.0);
    close("peak -", r.total.peak_neg, 3000.0, 30.0);
    assert!(r.quality.ok(), "{:?}", r.quality);
}
