// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! The window: a setup view, replaced by the measuring view after Start.

use crate::status::{self, Light, has_signal};
use crate::trace::{self, HOLD, SPANS};
use crate::worker::{Live, Status, Worker};
use eframe::egui::{self, Align, Button, Color32, DragValue, Grid, Layout, RichText, Ui};
use engine::Reading;
use sources::rtl::{self, DeviceInfo, RtlSource};
use std::sync::{Arc, Mutex};

/// Keys for what is remembered between sessions.
const FREQUENCY: &str = "frequency";
const DONGLE: &str = "dongle";

pub struct App {
    dongles: Vec<DeviceInfo>,
    /// Position in `dongles`.
    dongle: usize,
    settings: Arc<Mutex<rtl::Settings>>,
    /// Measuring while this is set, even after a failure, so the error stays in view.
    worker: Option<Worker>,
    span: f64,
    /// Show the other values in place of the trace.
    more: bool,
}

impl App {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut settings = rtl::Settings::default();
        let remembered = |key| storage.and_then(|s| s.get_string(key));
        if let Some(hz) = remembered(FREQUENCY).and_then(|f| f.parse().ok()) {
            settings.frequency = hz;
        }
        let dongles = rtl::devices();
        let dongle = position(&dongles, remembered(DONGLE));
        Self {
            dongles,
            dongle,
            settings: Arc::new(Mutex::new(settings)),
            worker: None,
            span: 0.01,
            more: false,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some(dongle) = self.dongles.get(self.dongle) else {
            return;
        };
        let (index, settings) = (dongle.index, self.settings.clone());
        let open = move || Ok(Box::new(RtlSource::open(index, settings)?) as _);
        let ctx = ctx.clone();
        let wake = move || ctx.request_repaint();
        self.worker = Some(Worker::start(open, rtl::SIGNAL_OFFSET as f64, wake));
    }

    fn find_dongles(&mut self) {
        let serial = self.dongles.get(self.dongle).map(|d| d.serial.clone());
        self.dongles = rtl::devices();
        self.dongle = position(&self.dongles, serial);
    }

    fn setup(&mut self, ui: &mut Ui) {
        // Enter starts, unless it is confirming a typed frequency.
        let typing = ui.memory(|m| m.focused().is_some());
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Deviometry").size(26.0).strong());
            ui.weak("FM deviation meter for RTL-SDR dongles");
        });
        ui.add_space(24.0);
        Grid::new("setup")
            .num_columns(2)
            .spacing([12.0, 12.0])
            .show(ui, |ui| {
                ui.label("Dongle");
                ui.horizontal(|ui| {
                    if self.dongles.is_empty() {
                        ui.label("No RTL-SDR dongle found.");
                    } else {
                        let name = |d: &DeviceInfo| format!("{} ({})", d.product, d.serial);
                        egui::ComboBox::from_id_salt("dongle")
                            .width(ui.available_width() - 80.0)
                            .selected_text(name(&self.dongles[self.dongle]))
                            .show_ui(ui, |ui| {
                                for (i, d) in self.dongles.iter().enumerate() {
                                    ui.selectable_value(&mut self.dongle, i, name(d));
                                }
                            });
                    }
                    if ui.button("Refresh").clicked() {
                        self.find_dongles();
                    }
                });
                ui.end_row();
                ui.label("Frequency");
                frequency(ui, &mut self.settings.lock().unwrap());
                ui.end_row();
            });
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let start =
                Button::new(RichText::new("Start").size(18.0)).min_size([140.0, 38.0].into());
            let start = ui.add_enabled(!self.dongles.is_empty(), start);
            if start.clicked() || (enter && !typing && start.enabled()) {
                self.start(ui.ctx());
            }
        });
    }

    /// Returns true when the user asks to stop.
    fn bar(&mut self, ui: &mut Ui) -> bool {
        let mut stop = false;
        ui.horizontal(|ui| {
            if !self.more {
                for (span, name) in SPANS {
                    ui.selectable_value(&mut self.span, span, name);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                stop = ui.button("Stop").clicked();
                let other = if self.more { "Trace" } else { "More" };
                if ui.button(other).clicked() {
                    self.more = !self.more;
                }
            });
        });
        stop
    }

    fn measuring(&mut self, ui: &mut Ui, live: &mut Live) {
        let summary = status::summary(Some(live));
        let settings = *self.settings.lock().unwrap();
        let level = live.reading;
        let reading = live.reading.filter(has_signal);
        let trusted = reading.is_some_and(|r| r.quality.ok());
        let too_wide = reading.is_some_and(|r| r.quality.outside_channel);

        ui.horizontal(|ui| {
            status::light(ui, &summary);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.strong(format!("{:.4} MHz", settings.frequency as f64 / 1e6));
            });
        });
        if let Some(detail) = &summary.detail {
            ui.label(detail);
        }
        ui.horizontal(|ui| {
            ui.label("Gain");
            // Not known until the dongle is running and has reported.
            let known = level.is_some() && live.status == Status::Running;
            let gain = format!("{:.1} dB", settings.gain as f64 / 10.0);
            ui.strong(if known { gain } else { "–".into() });
            ui.weak("(automatic)");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clipped = level.is_some_and(|r| r.quality.clipped);
                let adc = level.map_or("–".into(), |r| {
                    format!("{:.0} dBFS", 20.0 * r.adc_peak.max(1e-3).log10())
                });
                value(ui, adc, clipped.then_some(CLIPPING));
                ui.label("ADC level");
            });
        });
        ui.separator();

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
        let held = "Highest reliable peak since the last reset";
        Grid::new("peaks")
            .num_columns(3)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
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
                ui.end_row();
                big(ui, "Hold +", live.hold.map(|h| h.0), HOLD, held);
                big(ui, "Hold −", live.hold.map(|h| h.1), HOLD, held);
                let reset = ui.button("Reset").on_hover_text("Clear the held peaks");
                if reset.clicked() {
                    live.hold = None;
                }
                ui.end_row();
            });
        ui.separator();

        let show = |f: &dyn Fn(&Reading) -> String| reading.as_ref().map_or("–".into(), f);
        let tone = |f: &dyn Fn(&engine::ctcss::Ctcss) -> String| {
            reading.map_or("–".into(), |r| r.ctcss.as_ref().map_or("none".into(), f))
        };
        ui.horizontal(|ui| {
            ui.label("RMS");
            value(ui, show(&|r| khz(r.total.rms)), None);
            ui.add_space(10.0);
            ui.label("SNR");
            let low_snr = reading.is_some_and(|r| r.quality.low_snr);
            let snr = show(&|r| format!("{:.0} dB", r.snr_db));
            value(ui, snr, low_snr.then_some(LOW_SNR));
            ui.add_space(10.0);
            ui.label("CTCSS");
            value(ui, tone(&|t| format!("{:.1} Hz", t.freq)), None);
        });
        ui.add_space(4.0);

        if self.more {
            let cells = [
                ("99.9% peak +", show(&|r| khz(r.total.percentile_pos))),
                ("99.9% peak −", show(&|r| khz(r.total.percentile_neg))),
                ("Voice peak +", show(&|r| khz(r.voice.peak_pos))),
                ("Voice peak −", show(&|r| khz(r.voice.peak_neg))),
                ("Average peak", show(&|r| khz(r.total.average_peak))),
                ("Noise (RMS)", show(&|r| format!("{:.0} Hz", r.noise))),
                (
                    "Carrier offset",
                    show(&|r| format!("{:+} Hz", r.carrier_offset.round() as i64)),
                ),
                (
                    "CTCSS deviation",
                    tone(&|t| format!("{:.0} Hz", t.deviation)),
                ),
            ];
            ui.add_space(6.0);
            Grid::new("more")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    for row in cells.chunks(2) {
                        for (name, text) in row {
                            ui.label(*name);
                            value(ui, text.clone(), None);
                        }
                        ui.end_row();
                    }
                });
        } else {
            let faint = reading.is_none().then_some(summary.text);
            trace::plot(ui, &live.trace, self.span, live.hold, !trusted, faint);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let Some(worker) = &self.worker else {
            egui::Panel::bottom("safety").show(ui, |ui| {
                ui.add_space(6.0);
                ui.weak(
                    "Never connect a transmitter directly to the dongle. Transmit into a \
                     dummy load with a small antenna nearby, or use an attenuator.",
                );
                ui.add_space(6.0);
            });
            egui::CentralPanel::default().show(ui, |ui| self.setup(ui));
            return;
        };
        let live = worker.live.clone();
        let stop = egui::Panel::bottom("bar")
            .show(ui, |ui| {
                ui.add_space(4.0);
                let stop = self.bar(ui);
                ui.add_space(4.0);
                stop
            })
            .inner;
        egui::CentralPanel::default().show(ui, |ui| self.measuring(ui, &mut live.lock().unwrap()));
        if stop {
            // Releases the dongle.
            self.worker = None;
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let frequency = self.settings.lock().unwrap().frequency;
        storage.set_string(FREQUENCY, frequency.to_string());
        if let Some(dongle) = self.dongles.get(self.dongle) {
            storage.set_string(DONGLE, dongle.serial.clone());
        }
    }
}

const LOW_SNR: &str = "Low signal-to-noise ratio: noise is raising the peaks. \
                       Bring the antenna closer or use less attenuation.";
const CLIPPING: &str = "Clipping: the signal is too strong. The gain is lowered automatically; \
                        if this stays, add attenuation or distance.";

/// The dongle with this serial number, or else the first.
fn position(dongles: &[DeviceInfo], serial: Option<String>) -> usize {
    dongles
        .iter()
        .position(|d| Some(&d.serial) == serial.as_ref())
        .unwrap_or(0)
}

fn frequency(ui: &mut Ui, settings: &mut rtl::Settings) {
    let mut mhz = settings.frequency as f64 / 1e6;
    let field = DragValue::new(&mut mhz)
        .range(1.0..=1700.0)
        .speed(0.0125)
        .fixed_decimals(4)
        .suffix(" MHz")
        // Otherwise a partly typed number would be taken as the frequency.
        .update_while_editing(false);
    if ui.add_sized([130.0, 24.0], field).changed() {
        settings.frequency = (mhz * 1e6).round() as u32;
    }
}

fn khz(value: f64) -> String {
    format!("{:.2} kHz", value / 1000.0)
}

/// A value, in amber with an explanation when `problem` is given.
fn value(ui: &mut Ui, text: String, problem: Option<&str>) {
    let text = RichText::new(text).strong();
    match problem {
        Some(hint) => {
            let colour = Light::Doubtful.colour(ui);
            ui.label(text.color(colour)).on_hover_text(hint);
        }
        None => {
            ui.label(text);
        }
    }
}

fn big(ui: &mut Ui, name: &str, value: Option<f64>, colour: Color32, hint: &str) {
    ui.vertical(|ui| {
        ui.set_min_width(140.0);
        ui.label(name);
        let text = RichText::new(value.map_or("–".into(), khz)).size(28.0);
        let label = ui.label(text.strong().color(colour));
        if !hint.is_empty() {
            label.on_hover_text(hint);
        }
    });
}
