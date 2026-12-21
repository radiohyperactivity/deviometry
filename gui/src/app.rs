// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! The window: receiver settings on the left, readings above the trace.

use crate::status::{self, Light, has_signal};
use crate::trace::{self, HOLD, SPANS};
use crate::worker::{Live, Status, Worker};
use eframe::egui::{self, Color32, DragValue, Grid, RichText, Slider, Ui};
use engine::Reading;
use sources::rtl::{self, DeviceInfo, RtlSource};
use std::sync::{Arc, Mutex};

pub struct App {
    dongles: Vec<DeviceInfo>,
    /// Position in `dongles`.
    dongle: usize,
    settings: Arc<Mutex<rtl::Settings>>,
    worker: Option<Worker>,
    span: f64,
}

impl App {
    pub fn new() -> Self {
        Self {
            dongles: rtl::devices(),
            dongle: 0,
            settings: Arc::default(),
            worker: None,
            span: 0.01,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        // Release the dongle before opening it again.
        self.worker = None;
        let Some(dongle) = self.dongles.get(self.dongle) else {
            return;
        };
        let (index, settings) = (dongle.index, self.settings.clone());
        let open = move || Ok(Box::new(RtlSource::open(index, settings)?) as _);
        let ctx = ctx.clone();
        let wake = move || ctx.request_repaint();
        self.worker = Some(Worker::start(open, rtl::SIGNAL_OFFSET as f64, wake));
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        let running = self.running();
        self.dongle_choice(ui, running);
        ui.add_space(8.0);
        receiver_settings(ui, &mut self.settings.lock().unwrap());
        ui.add_space(12.0);
        if running {
            if ui.button("Stop").clicked() {
                self.worker = None;
            }
        } else {
            let start = egui::Button::new("Start");
            if ui.add_enabled(!self.dongles.is_empty(), start).clicked() {
                self.start(ui.ctx());
            }
        }
        ui.add_space(8.0);
        let live = self.worker.as_ref().map(|w| w.live.lock().unwrap());
        status::show(ui, &status::summary(live.as_deref()));
    }

    fn running(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| {
            let status = &w.live.lock().unwrap().status;
            matches!(status, Status::Opening | Status::Running)
        })
    }

    fn find_dongles(&mut self) {
        self.dongles = rtl::devices();
        self.dongle = 0;
    }

    fn dongle_choice(&mut self, ui: &mut Ui, running: bool) {
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.label("Dongle");
                if ui.button("Refresh").clicked() {
                    self.find_dongles();
                }
            });
            if self.dongles.is_empty() {
                ui.label("No RTL-SDR dongle found.");
                return;
            }
            let name = |d: &DeviceInfo| format!("{} ({})", d.product, d.serial);
            egui::ComboBox::from_id_salt("dongle")
                .width(ui.available_width())
                .selected_text(name(&self.dongles[self.dongle]))
                .show_ui(ui, |ui| {
                    for (i, d) in self.dongles.iter().enumerate() {
                        ui.selectable_value(&mut self.dongle, i, name(d));
                    }
                });
        });
    }

    fn readings(&mut self, ui: &mut Ui) {
        // When stopped, show the same layout without values.
        let live = match &self.worker {
            Some(worker) => worker.live.clone(),
            None => Arc::new(Mutex::new(Live::new())),
        };
        let mut live = live.lock().unwrap();
        let reading = live.reading.filter(has_signal);
        let trusted = reading.is_some_and(|r| r.quality.ok());
        let too_wide = reading.is_some_and(|r| r.quality.outside_channel);

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let colour = if too_wide {
                Light::Doubtful.colour(ui)
            } else if trusted {
                ui.visuals().strong_text_color()
            } else {
                ui.visuals().weak_text_color()
            };
            let hint = if too_wide {
                "The signal is wider than the 50 kHz channel, so the peaks may be wrong."
            } else if reading.is_some() && !trusted {
                "Not reliable at the moment. The value marked in amber shows why."
            } else {
                ""
            };
            big(
                ui,
                "Peak +",
                reading.map(|r| r.total.peak_pos),
                colour,
                hint,
            );
            big(
                ui,
                "Peak −",
                reading.map(|r| r.total.peak_neg),
                colour,
                hint,
            );
            ui.separator();
            let hint = "Highest reliable peak since the last reset";
            big(ui, "Hold +", live.hold.map(|h| h.0), HOLD, hint);
            big(ui, "Hold −", live.hold.map(|h| h.1), HOLD, hint);
            if ui.button("Reset hold").clicked() {
                live.hold = None;
            }
        });
        ui.add_space(6.0);
        details(ui, reading, live.reading);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Trace");
            for (span, name) in SPANS {
                ui.selectable_value(&mut self.span, span, name);
            }
        });
        trace::plot(ui, &live.trace, self.span, live.hold, !trusted);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("settings")
            .default_size(270.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });
        egui::CentralPanel::default().show(ui, |ui| self.readings(ui));
    }
}

fn receiver_settings(ui: &mut Ui, settings: &mut rtl::Settings) {
    ui.label("Signal frequency");
    let mut mhz = settings.frequency as f64 / 1e6;
    let field = DragValue::new(&mut mhz)
        .range(1.0..=1700.0)
        .speed(0.0125)
        .fixed_decimals(4)
        .suffix(" MHz")
        // Otherwise the dongle would tune to every partly typed number.
        .update_while_editing(false);
    if ui.add_sized([130.0, 24.0], field).changed() {
        settings.frequency = (mhz * 1e6).round() as u32;
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Gain");
        ui.checkbox(&mut settings.auto_gain, "Automatic");
    });
    let mut step = rtl::GAINS
        .iter()
        .position(|&g| g == settings.gain)
        .unwrap_or(0);
    let slider = Slider::new(&mut step, 0..=rtl::GAINS.len() - 1)
        .custom_formatter(|n, _| format!("{:.1} dB", rtl::GAINS[n as usize] as f64 / 10.0));
    if ui.add_enabled(!settings.auto_gain, slider).changed() {
        settings.gain = rtl::GAINS[step];
    }
    if !settings.auto_gain {
        ui.weak("Aim for an ADC level of about −12 to −3 dBFS.");
    }
}

fn khz(value: f64) -> String {
    format!("{:.2} kHz", value / 1000.0)
}

fn big(ui: &mut Ui, name: &str, value: Option<f64>, colour: Color32, hint: &str) {
    ui.vertical(|ui| {
        ui.set_min_width(135.0);
        ui.label(name);
        let text = RichText::new(value.map_or("–".into(), khz)).size(28.0);
        let label = ui.label(text.strong().color(colour));
        if !hint.is_empty() {
            label.on_hover_text(hint);
        }
    });
}

/// `level` supplies the ADC level, which matters even when there is no signal.
fn details(ui: &mut Ui, reading: Option<Reading>, level: Option<Reading>) {
    let show = |f: &dyn Fn(&Reading) -> String| reading.as_ref().map_or("–".into(), f);
    let tone = |f: &dyn Fn(&engine::ctcss::Ctcss) -> String| {
        reading.map_or("–".into(), |r| r.ctcss.as_ref().map_or("none".into(), f))
    };
    let cells = [
        ("Average peak", show(&|r| khz(r.total.average_peak))),
        ("99.9% peak +", show(&|r| khz(r.total.percentile_pos))),
        ("Voice peak +", show(&|r| khz(r.voice.peak_pos))),
        ("RMS", show(&|r| khz(r.total.rms))),
        ("99.9% peak −", show(&|r| khz(r.total.percentile_neg))),
        ("Voice peak −", show(&|r| khz(r.voice.peak_neg))),
        (
            "Carrier offset",
            show(&|r| format!("{:+} Hz", r.carrier_offset.round() as i64)),
        ),
        ("SNR", show(&|r| format!("{:.0} dB", r.snr_db))),
        ("CTCSS tone", tone(&|t| format!("{:.1} Hz", t.freq))),
        ("Noise (RMS)", show(&|r| format!("{:.0} Hz", r.noise))),
        (
            "ADC level",
            level.map_or("–".into(), |r| {
                format!("{:.0} dBFS", 20.0 * r.adc_peak.max(1e-3).log10())
            }),
        ),
        (
            "CTCSS deviation",
            tone(&|t| format!("{:.0} Hz", t.deviation)),
        ),
    ];
    let low_snr = reading.is_some_and(|r| r.quality.low_snr);
    let clipped = level.is_some_and(|r| r.quality.clipped);
    let problem = |name: &str| match name {
        "SNR" if low_snr => Some(
            "Low signal-to-noise ratio: noise is raising the peaks. \
             Bring the antenna closer or use less attenuation.",
        ),
        "ADC level" if clipped => Some(
            "Clipping: the signal is too strong. \
             Add attenuation or distance, or lower the gain.",
        ),
        _ => None,
    };
    Grid::new("details")
        .num_columns(6)
        .min_col_width(85.0)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for row in cells.chunks(3) {
                for (name, value) in row {
                    ui.label(*name);
                    let value = RichText::new(value).strong();
                    match problem(name) {
                        Some(hint) => {
                            let colour = Light::Doubtful.colour(ui);
                            ui.label(value.color(colour)).on_hover_text(hint);
                        }
                        None => {
                            ui.label(value);
                        }
                    }
                }
                ui.end_row();
            }
        });
}
