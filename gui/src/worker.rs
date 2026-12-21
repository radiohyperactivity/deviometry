// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Runs a source through the engine on its own thread.

use crate::trace::Trace;
use engine::{Config, Engine, Reading};
use sources::{Interruption, Source};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Opening,
    Running,
    Failed(String),
}

/// Everything the display shows. Fixed in size, so nothing builds up while the
/// window is hidden.
pub struct Live {
    pub reading: Option<Reading>,
    /// Highest total deviation up and down since the last reset.
    pub hold: Option<(f64, f64)>,
    pub trace: Trace,
    pub status: Status,
}

impl Live {
    pub fn new() -> Self {
        Self {
            reading: None,
            hold: None,
            trace: Trace::new(20_000.0),
            status: Status::Opening,
        }
    }

    fn add(&mut self, r: Reading) {
        // One bad window would otherwise spoil the held peak for good.
        if r.quality.ok() {
            let (up, down) = self.hold.unwrap_or_default();
            self.hold = Some((up.max(r.total.peak_pos), down.max(r.total.peak_neg)));
        }
        self.reading = Some(r);
    }
}

pub struct Worker {
    pub live: Arc<Mutex<Live>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// `open` runs on the new thread, since opening a dongle takes a moment.
    /// `wake` is called whenever there is something new to show.
    pub fn start(
        open: impl FnOnce() -> io::Result<Box<dyn Source>> + Send + 'static,
        signal_offset: f64,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let live = Arc::new(Mutex::new(Live::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (live, stop) = (live.clone(), stop.clone());
            move || {
                if let Err(e) = run(open, signal_offset, &live, &stop, &wake) {
                    live.lock().unwrap().status = Status::Failed(e.to_string());
                    wake();
                }
            }
        });
        Self {
            live,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    open: impl FnOnce() -> io::Result<Box<dyn Source>>,
    signal_offset: f64,
    live: &Mutex<Live>,
    stop: &AtomicBool,
    wake: &impl Fn(),
) -> Result<(), Box<dyn std::error::Error>> {
    let mut source = open()?;
    let mut engine = Engine::new(Config::new(source.sample_rate(), signal_offset))?;
    {
        let mut live = live.lock().unwrap();
        live.trace = Trace::new(engine.trace_rate());
        live.status = Status::Running;
    }
    while !stop.load(Ordering::Relaxed) {
        let iq = source.read()?;
        match source.interruption() {
            Some(Interruption::Lost) => engine.mark_gap(),
            Some(Interruption::Retuned) => {
                engine.restart();
                live.lock().unwrap().reading = None;
            }
            None => {}
        }
        let output = engine.push(&iq);
        {
            let mut live = live.lock().unwrap();
            live.trace.extend(&output.trace);
            for r in output.readings {
                live.add(r);
            }
        }
        wake();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Complex32;
    use std::f64::consts::TAU;
    use std::time::{Duration, Instant};

    const RATE: f64 = 240e3;
    const OFFSET: f64 = 50e3;

    /// 1 kHz tone at 3 kHz deviation, with noise or a failure on demand.
    #[derive(Clone, Default)]
    struct Fake {
        noisy: Arc<AtomicBool>,
        unplugged: Arc<AtomicBool>,
        position: usize,
        random: u32,
    }

    impl Source for Fake {
        fn sample_rate(&self) -> f64 {
            RATE
        }

        fn read(&mut self) -> io::Result<Vec<Complex32>> {
            if self.unplugged.load(Ordering::Relaxed) {
                return Err(io::Error::other("unplugged"));
            }
            std::thread::sleep(Duration::from_millis(1));
            let noise = if self.noisy.load(Ordering::Relaxed) {
                1.2
            } else {
                0.0
            };
            let mut random = || {
                self.random = self
                    .random
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                noise * (self.random as f64 / u32::MAX as f64 - 0.5)
            };
            let start = self.position;
            self.position += 6000;
            Ok((start..self.position)
                .map(|i| {
                    let t = i as f64 / RATE;
                    let phase = (TAU * OFFSET * t) % TAU + 3.0 * (TAU * 1000.0 * t).sin();
                    let re = 0.5 * phase.cos() + random();
                    let im = 0.5 * phase.sin() + random();
                    Complex32::new(re as f32, im as f32)
                })
                .collect())
        }
    }

    fn start(fake: &Fake, offset: f64) -> Worker {
        let source = fake.clone();
        Worker::start(move || Ok(Box::new(source) as _), offset, || ())
    }

    fn wait_for(worker: &Worker, done: impl Fn(&Live) -> bool) {
        let start = Instant::now();
        while !done(&worker.live.lock().unwrap()) {
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn measures_and_holds_only_trustworthy_peaks() {
        let fake = Fake::default();
        let worker = start(&fake, OFFSET);
        wait_for(&worker, |l| l.hold.is_some());
        let (up, down) = worker.live.lock().unwrap().hold.unwrap();
        assert!((up - 3000.0).abs() < 40.0 && (down - 3000.0).abs() < 40.0);

        // Too noisy to trust: shown, but not held.
        fake.noisy.store(true, Ordering::Relaxed);
        wait_for(&worker, |l| l.reading.unwrap().snr_db < 10.0);
        let live = worker.live.lock().unwrap();
        assert!(live.reading.unwrap().total.peak_pos > 3500.0);
        assert!(live.hold.unwrap().0 < 3100.0);
    }

    #[test]
    fn failures_are_reported() {
        let fake = Fake::default();
        let worker = start(&fake, 5e6);
        wait_for(&worker, |l| matches!(l.status, Status::Failed(_)));

        let worker = start(&fake, OFFSET);
        wait_for(&worker, |l| l.status == Status::Running);
        fake.unplugged.store(true, Ordering::Relaxed);
        wait_for(&worker, |l| l.status == Status::Failed("unplugged".into()));
    }
}
