// Copyright (C) 2026 Claude and Bård Bjerke Johannessen
// SPDX-License-Identifier: GPL-3.0-only

//! The app's icon, drawn here so there is no image file to keep in step: a wave between two
//! dashed lines at its peaks, like the hold lines on the trace.

const BACKGROUND: [f32; 3] = [255.0, 120.0, 40.0];
const WAVE: [f32; 3] = [255.0, 255.0, 255.0];
const LINES: [f32; 3] = [60.0, 25.0, 5.0];

/// Corner radius, and the wave's height either side of the middle, as parts of the width.
const CORNER: f32 = 0.22;
const AMPLITUDE: f32 = 0.23;
const WAVE_WIDTH: f32 = 0.085;
const LINE_WIDTH: f32 = 0.05;
/// Space between the wave's peaks and the lines.
const GAP: f32 = 0.04;
/// Where the wave and lines start and end across the icon.
const LEFT: f32 = 0.13;
const RIGHT: f32 = 0.87;
/// Four dashes across, with gaps half as long.
const DASH: f32 = (RIGHT - LEFT) / 5.5;
/// Below this size the lines would only be specks, so they are left out.
const LINES_FROM: u32 = 32;
/// Points along the wave, to measure distances to.
const POINTS: usize = 400;

/// The icon as RGBA bytes, `size` pixels square.
pub fn rgba(size: u32) -> Vec<u8> {
    padded(size, 0.0)
}

/// Space around the icon on macOS, as a part of the width: Apple's icons fill 824 of 1024.
#[allow(dead_code)] // Used by the macOS icon tool only.
pub const MACOS_MARGIN: f32 = 100.0 / 1024.0;

/// The icon with `margin` of clear space on each side.
pub fn padded(size: u32, margin: f32) -> Vec<u8> {
    // Points along one full cycle of the wave, to measure distances to.
    let wave: Vec<(f32, f32)> = (0..=POINTS)
        .map(|i| {
            let x = LEFT + (RIGHT - LEFT) * i as f32 / POINTS as f32;
            let phase = std::f32::consts::TAU * (x - LEFT) / (RIGHT - LEFT);
            (x, 0.5 - AMPLITUDE * phase.sin())
        })
        .collect();
    // Several samples in each pixel smooth the edges.
    const SAMPLES: u32 = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for column in 0..size {
            let (mut colour, mut cover) = ([0f32; 3], 0f32);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let at = |i: u32, s: u32| {
                        let along = (i as f32 + (s as f32 + 0.5) / SAMPLES as f32) / size as f32;
                        (along - margin) / (1.0 - 2.0 * margin)
                    };
                    let (x, y) = (at(column, sx), at(row, sy));
                    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                        continue;
                    }
                    let shown = (size as f32 * (1.0 - 2.0 * margin)) as u32;
                    if let Some(c) = sample(x, y, &wave, shown >= LINES_FROM) {
                        (0..3).for_each(|i| colour[i] += c[i]);
                        cover += 1.0;
                    }
                }
            }
            let n = (SAMPLES * SAMPLES) as f32;
            for c in colour {
                out.push((c / cover.max(1.0)).round() as u8);
            }
            out.push((255.0 * cover / n).round() as u8);
        }
    }
    out
}

/// The colour at one point, or `None` outside the rounded square.
fn sample(x: f32, y: f32, wave: &[(f32, f32)], lines: bool) -> Option<[f32; 3]> {
    let (dx, dy) = (
        (x - 0.5).abs() - (0.5 - CORNER),
        (y - 0.5).abs() - (0.5 - CORNER),
    );
    if dx > 0.0 && dy > 0.0 && dx.hypot(dy) > CORNER {
        return None;
    }
    // Only the points near x can be close enough.
    let per_point = (RIGHT - LEFT) / POINTS as f32;
    let middle = ((x - LEFT) / per_point).round() as isize;
    let reach = (WAVE_WIDTH / per_point).ceil() as isize;
    let near_wave = (middle - reach..=middle + reach)
        .filter_map(|i| wave.get(usize::try_from(i).ok()?))
        .any(|&(wx, wy)| (x - wx).hypot(y - wy) < WAVE_WIDTH / 2.0);
    if near_wave {
        return Some(WAVE);
    }
    let offset = AMPLITUDE + WAVE_WIDTH / 2.0 + GAP + LINE_WIDTH / 2.0;
    let on_line = [0.5 - offset, 0.5 + offset]
        .iter()
        .any(|line| (y - line).abs() < LINE_WIDTH / 2.0);
    let dash = ((x - LEFT) / (1.5 * DASH)).rem_euclid(1.0) < 1.0 / 1.5;
    if lines && on_line && dash && (LEFT..=RIGHT).contains(&x) {
        return Some(LINES);
    }
    Some(BACKGROUND)
}

/// Sizes built into the Windows program, for Explorer, shortcuts and the taskbar.
const WINDOWS_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// The icon in the compiled resource format that Microsoft's linker accepts directly.
#[allow(dead_code)] // Used by the build script only.
pub fn windows_resource() -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let mut res = Vec::new();
    // Every entry starts with this header; the file starts with an empty entry.
    let mut entry = |kind: u16, id: u16, data: &[u8]| {
        res.extend((data.len() as u32).to_le_bytes());
        res.extend(32u32.to_le_bytes());
        res.extend(
            [0xFFFF, kind, 0xFFFF, id]
                .iter()
                .flat_map(|w| w.to_le_bytes()),
        );
        res.extend([0u8; 16]);
        res.extend(data);
        res.resize(res.len().next_multiple_of(4), 0);
    };
    entry(0, 0, &[]);
    let mut group = vec![0, 0, 1, 0];
    group.extend((WINDOWS_SIZES.len() as u16).to_le_bytes());
    for (id, &size) in (1u16..).zip(WINDOWS_SIZES.iter()) {
        let image = bitmap(size);
        entry(RT_ICON, id, &image);
        let byte = if size >= 256 { 0 } else { size as u8 };
        group.extend([byte, byte, 0, 0]);
        group.extend([1u16, 32].iter().flat_map(|w| w.to_le_bytes()));
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    entry(RT_GROUP_ICON, 1, &group);
    res
}

/// The icon as a Windows `.ico` file, with the same sizes as the program, for the installer.
#[allow(dead_code)] // Used by the Windows icon tool only.
pub fn windows_ico() -> Vec<u8> {
    let images: Vec<Vec<u8>> = WINDOWS_SIZES.iter().map(|&size| bitmap(size)).collect();
    let mut ico = vec![0, 0, 1, 0];
    ico.extend((images.len() as u16).to_le_bytes());
    // Each image follows the directory: a 6-byte header and 16 bytes for each entry.
    let mut offset = 6 + 16 * images.len() as u32;
    for (&size, image) in WINDOWS_SIZES.iter().zip(&images) {
        let byte = if size >= 256 { 0 } else { size as u8 };
        ico.extend([byte, byte, 0, 0]);
        ico.extend([1u16, 32].iter().flat_map(|w| w.to_le_bytes()));
        ico.extend((image.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        ico.extend(image);
    }
    ico
}

/// One icon image as a Windows bitmap: a header, the pixels from the bottom row up in BGRA
/// order, then an empty transparency mask, since the alpha channel already gives it.
fn bitmap(size: u32) -> Vec<u8> {
    let pixels = rgba(size);
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    for v in [40, size, size * 2] {
        out.extend(v.to_le_bytes());
    }
    out.extend([1u16, 32].iter().flat_map(|w| w.to_le_bytes()));
    out.extend([0u32; 6].iter().flat_map(|v| v.to_le_bytes()));
    for row in pixels.chunks(size as usize * 4).rev() {
        for p in row.chunks(4) {
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.resize(out.len() + (mask_row * size) as usize, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_resource_is_well_formed() {
        let res = windows_resource();
        assert_eq!(res.len() % 4, 0);
        // The empty first entry, then the first icon image.
        assert_eq!(&res[..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        assert_eq!(u32::from_le_bytes(res[36..40].try_into().unwrap()), 32);
    }

    #[test]
    fn windows_ico_is_well_formed() {
        let ico = windows_ico();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, WINDOWS_SIZES.len() as u8, 0]);
        // The last image ends exactly at the end of the file.
        let last = 6 + 16 * (WINDOWS_SIZES.len() - 1);
        let field = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(field(last + 12) + field(last + 8), ico.len());
    }

    #[test]
    fn corners_are_clear_and_middle_is_filled() {
        let size = 32;
        let icon = rgba(size);
        assert_eq!(icon.len(), (size * size * 4) as usize);
        let alpha = |x: u32, y: u32| icon[((y * size + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(size - 1, size - 1), 0);
        assert_eq!(alpha(size / 2, 1), 255);
    }

    /// Writes raw RGBA previews to the target folder: `cargo test -p gui -- --ignored`.
    #[test]
    #[ignore = "writes preview files"]
    fn write_previews() {
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let path = format!("{}/../target/icon-{size}.rgba", env!("CARGO_MANIFEST_DIR"));
            std::fs::write(path, rgba(size)).unwrap();
        }
    }
}
