// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! Recent deviation history and its plot.

use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::VecDeque;

pub const SPANS: [(f64, &str); 4] = [
    (0.01, "10 ms"),
    (0.1, "100 ms"),
    (1.0, "1 s"),
    (10.0, "10 s"),
];
const KEEP_S: f64 = 10.5;
/// Spans up to this are lined up on a rising zero crossing, so tones stand still.
const TRIGGER_BELOW_S: f64 = 0.1;

pub const HOLD: Color32 = Color32::from_rgb(160, 110, 225);
const TRACE: Color32 = Color32::from_rgb(40, 140, 220);

pub struct Trace {
    rate: f64,
    points: VecDeque<(f32, f32)>,
    /// Points ever received, so column edges stay put as the trace scrolls.
    total: usize,
}

impl Trace {
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            points: VecDeque::new(),
            total: 0,
        }
    }

    pub fn extend(&mut self, new: &[(f32, f32)]) {
        self.points.extend(new);
        self.total += new.len();
        let keep = (self.rate * KEEP_S) as usize;
        let excess = self.points.len().saturating_sub(keep);
        self.points.drain(..excess);
    }

    /// The latest `span` seconds as at most about `columns` (position, low, high)
    /// entries, where position runs from 0 to 1.
    pub fn columns(&self, span: f64, columns: usize) -> Vec<(f32, f32, f32)> {
        let wanted = ((span * self.rate) as usize).max(1);
        let end = self.points.len();
        let mut start = end.saturating_sub(wanted);
        if span <= TRIGGER_BELOW_S {
            let centre = |i: usize| self.points[i].0 + self.points[i].1;
            let earliest = start.saturating_sub(wanted).max(1);
            start = (earliest..=start)
                .rev()
                .find(|&i| i < end && centre(i - 1) < 0.0 && centre(i) >= 0.0)
                .unwrap_or(start);
        }
        let end = end.min(start + wanted);
        let step = wanted.div_ceil(columns.max(1));
        // Align to the running count so a peak does not hop between columns.
        let first = self.total - self.points.len();
        let mut out: Vec<(f32, f32, f32)> = Vec::new();
        let mut current = usize::MAX;
        for (i, &(lo, hi)) in self.points.iter().enumerate().take(end).skip(start) {
            let column = (first + i) / step;
            match out.last_mut() {
                Some(c) if column == current => {
                    c.1 = c.1.min(lo);
                    c.2 = c.2.max(hi);
                }
                _ => out.push(((i - start) as f32 / wanted as f32, lo, hi)),
            }
            current = column;
        }
        out
    }
}

/// Smallest round scale that fits `peak`, in hertz.
fn scale_for(peak: f32) -> f32 {
    [3e3, 6e3, 12e3]
        .into_iter()
        .find(|s| peak * 1.05 <= *s)
        .unwrap_or(24e3)
}

/// `dim` greys out the trace. `faint` shows it barely, with this word across it, for when
/// there is no signal and the trace is only noise.
pub fn plot(
    ui: &mut Ui,
    trace: &Trace,
    span: f64,
    hold: Option<(f64, f64)>,
    dim: bool,
    faint: Option<&str>,
) {
    let size = ui.available_size().max(Vec2::new(200.0, 120.0));
    let (outer, _) = ui.allocate_exact_size(size, Sense::hover());
    let rect = Rect::from_min_max(
        outer.min + Vec2::new(48.0, 8.0),
        outer.max - Vec2::splat(8.0),
    );
    let mut columns = trace.columns(span, rect.width() as usize);

    let peak = columns.iter().fold(0f32, |m, c| m.max(-c.1).max(c.2));
    let held = hold.map_or(0.0, |(up, down)| up.max(down) as f32);
    let scale = scale_for(peak.max(held));
    let y = |hz: f32| rect.center().y - hz / scale * rect.height() / 2.0;

    let text = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let font = FontId::proportional(12.0);
    let label = |hz: f32, name: String, colour| {
        let at = Pos2::new(rect.left() - 6.0, y(hz));
        painter.text(at, Align2::RIGHT_CENTER, name, font.clone(), colour);
    };
    painter.hline(rect.x_range(), y(0.0), Stroke::new(1.0, weak));
    label(0.0, "0".into(), text);
    // Labels closer than this would run into each other, so some are left out.
    const ROOM: f32 = 16.0;
    let mut last = 0.0;
    for reference in [2500.0, 5000.0, 10000.0, 20000.0] {
        if reference > scale || y(last) - y(reference) < ROOM {
            continue;
        }
        last = reference;
        for hz in [reference, -reference] {
            painter.hline(rect.x_range(), y(hz), Stroke::new(1.0, weak));
            label(hz, format!("{:+} k", hz / 1000.0), text);
        }
    }

    let clipped = painter.with_clip_rect(rect);
    let colour = match (faint, dim) {
        (Some(_), _) => weak.gamma_multiply(0.35),
        (None, true) => weak,
        (None, false) => TRACE,
    };
    // Few enough points to follow the waveform itself: draw it as a curve.
    if columns.len() * 3 < rect.width() as usize {
        let curve = columns
            .iter()
            .map(|&(x, lo, hi)| Pos2::new(rect.left() + x * rect.width(), y((lo + hi) / 2.0)))
            .collect();
        clipped.add(Shape::line(curve, Stroke::new(2.0, colour)));
        columns.clear();
    }
    // Join each column to the one before, so steep slopes have no gaps.
    let mut previous: Option<(f32, f32)> = None;
    for &(x, lo, hi) in &columns {
        let x = rect.left() + x * rect.width();
        let (mut low, mut high) = (lo, hi);
        if let Some((l, h)) = previous {
            low = low.min(h);
            high = high.max(l);
        }
        previous = Some((lo, hi));
        let width = (rect.width() / columns.len().max(1) as f32).clamp(1.5, 4.0);
        let ends = [Pos2::new(x, y(low) + 0.75), Pos2::new(x, y(high) - 0.75)];
        clipped.line_segment(ends, Stroke::new(width, colour));
    }
    if let Some((up, down)) = hold {
        for hz in [up as f32, -down as f32] {
            let ends = [
                Pos2::new(rect.left(), y(hz)),
                Pos2::new(rect.right(), y(hz)),
            ];
            clipped.extend(Shape::dashed_line(&ends, Stroke::new(1.5, HOLD), 8.0, 5.0));
        }
    }
    if let Some(word) = faint {
        let font = FontId::proportional(18.0);
        painter.text(rect.center(), Align2::CENTER_CENTER, word, font, weak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_keep_peaks_and_memory_is_bounded() {
        let mut t = Trace::new(1000.0);
        t.extend(&vec![(-1.0, 1.0); 50_000]);
        assert_eq!(t.points.len(), 10_500);
        t.extend(&[(-9.0, 7.0)]);
        t.extend(&vec![(-1.0, 1.0); 500]);
        let c = t.columns(1.0, 20);
        assert!(c.len() <= 21, "{}", c.len());
        assert_eq!(c.iter().map(|c| c.1).fold(0.0, f32::min), -9.0);
        assert_eq!(c.iter().map(|c| c.2).fold(0.0, f32::max), 7.0);
    }

    #[test]
    fn short_spans_start_on_a_rising_crossing() {
        let mut t = Trace::new(20_000.0);
        let wave: Vec<(f32, f32)> = (0..5000)
            .map(|i| (i as f32 * 0.0314).sin())
            .map(|v| (v, v))
            .collect();
        for block in wave.chunks(333) {
            t.extend(block);
            if t.points.len() > 500 {
                let c = t.columns(0.01, 500);
                assert!(c[0].1.abs() < 0.04 && c[5].1 > c[0].1);
            }
        }
    }

    #[test]
    fn empty_and_partial_traces_are_fine() {
        let mut t = Trace::new(20_000.0);
        assert!(t.columns(0.01, 100).is_empty());
        t.extend(&[(0.0, 1.0)]);
        assert_eq!(t.columns(0.01, 100).len(), 1);
        assert_eq!(t.columns(10.0, 100).len(), 1);
    }

    #[test]
    fn scale_fits_the_peak() {
        assert_eq!(scale_for(0.0), 3e3);
        assert_eq!(scale_for(5000.0), 6e3);
        assert_eq!(scale_for(9000.0), 12e3);
    }
}
