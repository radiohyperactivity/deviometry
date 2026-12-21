// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! What the app is doing, in a word or two.

use crate::worker::{Live, Status};
use eframe::egui::{Color32, Sense, Ui, Vec2};
use engine::Reading;

/// Below this there is nothing to measure, only noise.
const NO_SIGNAL_DB: f64 = 10.0;

pub fn has_signal(r: &Reading) -> bool {
    r.snr_db >= NO_SIGNAL_DB
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Idle,
    Good,
    Doubtful,
    Fault,
}

impl Light {
    pub fn colour(self, ui: &Ui) -> Color32 {
        // Amber needs to be darker to be readable on a light background.
        match (self, ui.visuals().dark_mode) {
            (Light::Idle, _) => ui.visuals().weak_text_color(),
            (Light::Good, _) => Color32::from_rgb(50, 170, 80),
            (Light::Doubtful, true) => Color32::from_rgb(240, 190, 40),
            (Light::Doubtful, false) => Color32::from_rgb(160, 105, 0),
            (Light::Fault, _) => Color32::from_rgb(214, 60, 50),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Summary {
    pub light: Light,
    pub text: &'static str,
    pub detail: Option<String>,
}

/// `live` is `None` when stopped.
pub fn summary(live: Option<&Live>) -> Summary {
    let plain = |light, text| Summary {
        light,
        text,
        detail: None,
    };
    let Some(live) = live else {
        return plain(Light::Idle, "Stopped");
    };
    match &live.status {
        Status::Opening => return plain(Light::Idle, "Starting"),
        Status::Failed(e) => {
            return Summary {
                light: Light::Fault,
                text: "Dongle error",
                detail: Some(e.clone()),
            };
        }
        Status::Running => {}
    }
    let Some(r) = &live.reading else {
        return plain(Light::Idle, "Starting");
    };
    let (light, text) = if r.quality.ok() {
        (Light::Good, "Measuring")
    } else if has_signal(r) || r.quality.clipped {
        // Clipping without a signal here means something else is too strong.
        (Light::Doubtful, "Check signal")
    } else {
        (Light::Idle, "No signal")
    };
    let lost = "Samples lost. The computer may be too busy.";
    Summary {
        light,
        text,
        detail: r.quality.gap.then(|| lost.into()),
    }
}

pub fn show(ui: &mut Ui, summary: &Summary) {
    let colour = summary.light.colour(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 5.0, colour);
        ui.strong(summary.text);
    });
    if let Some(detail) = &summary.detail {
        ui.label(detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{Complex32, Config, Engine};

    /// A real reading of an unmodulated carrier, to adjust as each case needs.
    fn reading() -> Reading {
        let mut engine = Engine::new(Config::new(240e3, 50e3)).unwrap();
        let iq: Vec<Complex32> = (0..300_000)
            .map(|i| (std::f32::consts::TAU * (i * 5 % 24) as f32 / 24.0).sin_cos())
            .map(|(s, c)| Complex32::new(0.5 * c, 0.5 * s))
            .collect();
        engine.push(&iq).readings[0]
    }

    fn light_for(change: impl Fn(&mut Reading)) -> (Light, &'static str) {
        let mut live = Live::new();
        live.status = Status::Running;
        let mut r = reading();
        change(&mut r);
        live.reading = Some(r);
        let s = summary(Some(&live));
        assert_eq!(s.detail.is_some(), r.quality.gap);
        (s.light, s.text)
    }

    #[test]
    fn readings_give_the_right_light() {
        assert_eq!(light_for(|_| ()), (Light::Good, "Measuring"));
        let doubtful = (Light::Doubtful, "Check signal");
        assert_eq!(light_for(|r| r.quality.clipped = true), doubtful);
        assert_eq!(light_for(|r| r.quality.outside_channel = true), doubtful);
        assert_eq!(light_for(|r| r.quality.gap = true), doubtful);
        let weak = |snr_db| {
            move |r: &mut Reading| {
                r.snr_db = snr_db;
                r.quality.low_snr = true;
            }
        };
        assert_eq!(light_for(weak(20.0)), doubtful);
        assert_eq!(light_for(weak(-5.0)), (Light::Idle, "No signal"));
        let overloaded = |r: &mut Reading| {
            weak(-5.0)(r);
            r.quality.clipped = true;
        };
        assert_eq!(light_for(overloaded), doubtful);
    }

    #[test]
    fn states_without_a_reading() {
        assert_eq!(summary(None).text, "Stopped");
        let mut live = Live::new();
        assert_eq!(summary(Some(&live)).text, "Starting");
        live.status = Status::Running;
        assert_eq!(summary(Some(&live)).text, "Starting");
        live.status = Status::Failed("why".into());
        let s = summary(Some(&live));
        assert_eq!((s.light, s.detail), (Light::Fault, Some("why".into())));
    }
}
