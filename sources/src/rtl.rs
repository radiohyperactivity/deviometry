// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Live IQ from an RTL-SDR dongle.

use crate::auto_gain::AutoGain;
use crate::{Interruption, Source, from_cu8};
use engine::Complex32;
use rtlsdr::Device;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use rtlsdr::{DeviceInfo, devices};

pub const RATE: u32 = 2_400_000;
/// The dongle is tuned this far below the signal, clear of its DC spike.
pub const SIGNAL_OFFSET: u32 = 250_000;
/// Gain steps of the tuners in the V3, V4 and V4L, in tenths of a decibel.
pub const GAINS: [i32; 29] = [
    0, 9, 14, 27, 37, 77, 87, 125, 144, 157, 166, 197, 207, 229, 254, 280, 297, 328, 338, 364, 372,
    386, 402, 421, 434, 439, 445, 480, 496,
];

/// Blocks waiting to be measured before new ones are dropped: about 0.4 s.
const QUEUE: usize = 16;
/// Samples ignored after a change while the tuner settles and old ones clear.
const SETTLE: Duration = Duration::from_millis(60);
const NO_DATA: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Signal frequency in hertz.
    pub frequency: u32,
    /// Let the source choose `gain`, which it then updates.
    pub auto_gain: bool,
    /// One of [`GAINS`].
    pub gain: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            frequency: 145_900_000,
            auto_gain: true,
            // The signal is expected to be strong, so start low.
            gain: 0,
        }
    }
}

pub struct RtlSource {
    device: Arc<Device>,
    settings: Arc<Mutex<Settings>>,
    applied: Settings,
    auto_gain: AutoGain,
    blocks: Receiver<Vec<u8>>,
    lost: Arc<AtomicBool>,
    interruption: Option<Interruption>,
    thread: Option<JoinHandle<()>>,
}

impl RtlSource {
    /// Later changes to `settings` are followed while running.
    pub fn open(index: u32, settings: Arc<Mutex<Settings>>) -> io::Result<Self> {
        let device = Arc::new(Device::open(index)?);
        let applied = *settings.lock().unwrap();
        device.set_sample_rate(RATE)?;
        apply(&device, applied)?;
        device.reset_buffer()?;

        let (sender, blocks) = sync_channel(QUEUE);
        let lost = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (device, lost) = (device.clone(), lost.clone());
            move || {
                device.stream(|bytes| {
                    if let Err(TrySendError::Full(_)) = sender.try_send(bytes.to_vec()) {
                        lost.store(true, Ordering::Relaxed);
                    }
                });
            }
        });
        Ok(Self {
            device,
            settings,
            applied,
            auto_gain: AutoGain::default(),
            blocks,
            lost,
            interruption: None,
            thread: Some(thread),
        })
    }

    fn next_block(&self) -> io::Result<Vec<u8>> {
        self.blocks.recv_timeout(NO_DATA).map_err(|e| {
            io::Error::other(match e {
                RecvTimeoutError::Timeout => "The dongle is not sending any data.",
                RecvTimeoutError::Disconnected => {
                    "The dongle stopped sending data. Was it unplugged?"
                }
            })
        })
    }
}

fn apply(device: &Device, s: Settings) -> io::Result<()> {
    device.set_frequency(s.frequency.saturating_sub(SIGNAL_OFFSET))?;
    device.set_gain(s.gain)
}

impl Source for RtlSource {
    fn sample_rate(&self) -> f64 {
        RATE as f64
    }

    fn read(&mut self) -> io::Result<Vec<Complex32>> {
        let wanted = *self.settings.lock().unwrap();
        if (wanted.frequency, wanted.gain) != (self.applied.frequency, self.applied.gain) {
            apply(&self.device, wanted)?;
            self.applied = wanted;
            self.auto_gain = AutoGain::default();
            let start = Instant::now();
            while start.elapsed() < SETTLE {
                self.next_block()?;
            }
            self.lost.store(false, Ordering::Relaxed);
            self.interruption = Some(Interruption::Retuned);
        }
        let block = self.next_block()?;
        if self.lost.swap(false, Ordering::Relaxed) && self.interruption.is_none() {
            self.interruption = Some(Interruption::Lost);
        }
        let iq = from_cu8(&block);
        if wanted.auto_gain
            && let Some(gain) = self.auto_gain.update(&iq, wanted.gain)
        {
            let mut settings = self.settings.lock().unwrap();
            // Unless the user has just taken over.
            if settings.auto_gain {
                settings.gain = gain;
            }
        }
        Ok(iq)
    }

    fn interruption(&mut self) -> Option<Interruption> {
        self.interruption.take()
    }
}

impl Drop for RtlSource {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            // Cancelling does nothing until streaming is under way, so keep asking.
            while !thread.is_finished() {
                self.device.cancel();
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{Config, Engine};

    /// Run with a dongle plugged in: `cargo test -p sources -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs an RTL-SDR dongle"]
    fn live_capture() {
        let found = devices();
        println!("{found:#?}");
        assert!(!found.is_empty(), "no dongle found");
        for info in found {
            let settings = Arc::new(Mutex::new(Settings {
                auto_gain: false,
                ..Settings::default()
            }));
            let mut source = RtlSource::open(info.index, settings.clone()).unwrap();
            assert_eq!(source.device.gains(), GAINS);
            let mut engine = Engine::new(Config::new(RATE as f64, SIGNAL_OFFSET as f64)).unwrap();
            for _ in 0..10 {
                source.read().unwrap();
            }
            let (start, mut samples, mut readings) = (Instant::now(), 0, Vec::new());
            while start.elapsed() < Duration::from_secs(4) {
                let iq = source.read().unwrap();
                assert_eq!(source.interruption(), None);
                samples += iq.len();
                readings.extend(engine.push(&iq).readings);
            }
            let rate = samples as f64 / start.elapsed().as_secs_f64();
            println!("{}: {:.3} MS/s", info.product, rate / 1e6);
            for r in &readings {
                println!("  ADC peak {:.3}, SNR {:.1} dB", r.adc_peak, r.snr_db);
            }
            assert!((rate / RATE as f64 - 1.0).abs() < 0.02);
            assert!(readings.len() >= 3);

            *settings.lock().unwrap() = Settings {
                frequency: 433_500_000,
                gain: 297,
                auto_gain: false,
            };
            source.read().unwrap();
            assert_eq!(source.interruption(), Some(Interruption::Retuned));
            assert_eq!(source.device.frequency(), 433_250_000);
            assert_eq!(source.device.gain(), 297);

            settings.lock().unwrap().auto_gain = true;
            let (start, mut changes) = (Instant::now(), Vec::new());
            while start.elapsed() < Duration::from_secs(5) {
                source.read().unwrap();
                if source.interruption() == Some(Interruption::Retuned) {
                    changes.push((start.elapsed().as_millis(), source.device.gain()));
                }
            }
            println!("  automatic gain changes (ms, 0.1 dB): {changes:?}");
            assert!(changes.len() < 8);
            assert_eq!(settings.lock().unwrap().gain, source.device.gain());
        }
    }

    #[test]
    fn missing_dongle_is_an_error() {
        assert!(RtlSource::open(999, Arc::default()).is_err());
    }
}
