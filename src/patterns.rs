// Copyright (c) 2026 craft-patterns contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

use crate::noise;
use std::f32::consts::TAU;

/// Built-in scalar generators. All return a value in [0, 1].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    Value,
    Perlin,
    Worley,
    CellularSecond,
    VoronoiEdge,
    VoronoiCells,
    Fbm,
    Billow,
    Ridged,
    Turbulence,
    Clouds,
    Marble,
    Wood,
    Bark,
    Grunge,
    Scratches,
    Checker,
    Stripes,
    Bricks,
    Hexagons,
    Halftone,
    Truchet,
    Waves,
    Gradient,
    DomainWarp,
}

impl Pattern {
    pub const ALL: [Self; 25] = [
        Self::Value,
        Self::Perlin,
        Self::Worley,
        Self::CellularSecond,
        Self::VoronoiEdge,
        Self::VoronoiCells,
        Self::Fbm,
        Self::Billow,
        Self::Ridged,
        Self::Turbulence,
        Self::Clouds,
        Self::Marble,
        Self::Wood,
        Self::Bark,
        Self::Grunge,
        Self::Scratches,
        Self::Checker,
        Self::Stripes,
        Self::Bricks,
        Self::Hexagons,
        Self::Halftone,
        Self::Truchet,
        Self::Waves,
        Self::Gradient,
        Self::DomainWarp,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Value => "Value",
            Self::Perlin => "Perlin",
            Self::Worley => "Worley",
            Self::CellularSecond => "Cellular F2",
            Self::VoronoiEdge => "Voronoi Edge",
            Self::VoronoiCells => "Voronoi Cells",
            Self::Fbm => "FBM",
            Self::Billow => "Billow",
            Self::Ridged => "Ridged",
            Self::Turbulence => "Turbulence",
            Self::Clouds => "Clouds",
            Self::Marble => "Marble",
            Self::Wood => "Wood",
            Self::Bark => "Bark",
            Self::Grunge => "Grunge",
            Self::Scratches => "Scratches",
            Self::Checker => "Checker",
            Self::Stripes => "Stripes",
            Self::Bricks => "Bricks",
            Self::Hexagons => "Hexagons",
            Self::Halftone => "Halftone",
            Self::Truchet => "Truchet",
            Self::Waves => "Waves",
            Self::Gradient => "Gradient",
            Self::DomainWarp => "Domain Warp",
        }
    }
}

/// Sampling controls, independent of the host's image size and FPS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sampler {
    pub seed: u32,
    /// Spatial frequency in cycles/lattice units per one input coordinate unit.
    pub frequency: f32,
    /// Uniform zoom: 2.0 doubles feature size; applied before rotation/offset.
    /// Invalid values fall back to 1.0; finite positive values clamp to 0.001..=1000.
    pub zoom: f32,
    /// Counterclockwise rotation in degrees in mathematical XY coordinates.
    /// Applied after zoom, about [0,0] (clockwise on Y-down raster displays).
    pub rotate: f32,
    /// Translation in input field coordinate units, applied after zoom/rotate.
    pub offset: [f32; 2],
    /// Number of fractal octaves (clamped to 1..=12).
    pub octaves: u8,
    pub lacunarity: f32,
    pub gain: f32,
    /// Sample time in **frame units** with optional fractional frame, not seconds.
    pub time: f32,
    /// Coordinate-space period (X,Y); exact value repetition, independent of ROI.
    pub period: Option<[f32; 2]>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self {
            seed: 0,
            frequency: 6.0,
            zoom: 1.0,
            rotate: 0.0,
            offset: [0.0, 0.0],
            octaves: 5,
            lacunarity: 2.0,
            gain: 0.5,
            time: 0.0,
            period: None,
        }
    }
}

/// How a scalar field becomes a 2-component displacement signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorMode {
    /// Two decorrelated scalar samples, mapped from [0,1] to [-1,1].
    Independent,
    /// The spatial gradient (dx,dy) of the selected scalar pattern.
    Gradient,
    /// 2D curl (dy,-dx), whose divergence is approximately zero away from sharp edges.
    Curl,
}

#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn fract(x: f32) -> f32 {
    x - x.floor()
}

#[inline]
fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    noise::cell_hash(x, y, 0, seed)
}

#[inline]
fn fractal(point: [f32; 3], s: &Sampler, shape: fn(f32) -> f32) -> f32 {
    let mut p = point;
    let mut amplitude = 1.0;
    let mut sum = 0.0;
    let mut weight = 0.0;
    let lacunarity = if s.lacunarity.is_finite() {
        s.lacunarity.clamp(1.0, 8.0)
    } else {
        2.0
    };
    let gain = if s.gain.is_finite() {
        s.gain.clamp(0.0, 0.99)
    } else {
        0.5
    };
    for octave in 0..s.octaves.clamp(1, 12) {
        let v = noise::perlin(p, s.seed.wrapping_add((octave as u32).wrapping_mul(7919)));
        sum += shape(v) * amplitude;
        weight += amplitude;
        p = [
            p[0] * lacunarity + 17.13,
            p[1] * lacunarity + 13.17,
            p[2] * lacunarity + 7.31,
        ];
        amplitude *= gain;
    }
    (sum / weight).clamp(0.0, 1.0)
}

fn normalized_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() && zoom > 0.0 {
        zoom.clamp(0.001, 1000.0)
    } else {
        1.0
    }
}

/// Input coordinates are transformed in this exact order: Zoom, Rotate, Offset.
/// Periodic wrapping remains in the host's original XY space (see sample_scalar).
#[inline]
fn transform_xy(xy: [f32; 2], s: &Sampler) -> [f32; 2] {
    let scaled = [
        xy[0] / normalized_zoom(s.zoom),
        xy[1] / normalized_zoom(s.zoom),
    ];
    let angle = if s.rotate.is_finite() {
        s.rotate.rem_euclid(360.0).to_radians()
    } else {
        0.0
    };
    let (sin, cos) = angle.sin_cos();
    let offset_x = if s.offset[0].is_finite() {
        s.offset[0]
    } else {
        0.0
    };
    let offset_y = if s.offset[1].is_finite() {
        s.offset[1]
    } else {
        0.0
    };
    [
        scaled[0] * cos - scaled[1] * sin + offset_x,
        scaled[0] * sin + scaled[1] * cos + offset_y,
    ]
}

fn raw(pattern: Pattern, xy: [f32; 2], s: &Sampler) -> f32 {
    let freq = if s.frequency.is_finite() {
        s.frequency.abs().max(0.0001)
    } else {
        6.0
    };
    let transformed = transform_xy(xy, s);
    let x = transformed[0] * freq;
    let y = transformed[1] * freq;
    let t = s.time;
    let p = [x, y, t];
    let seed = s.seed;
    let n = || noise::perlin(p, seed);
    let f = || fractal(p, s, |v| v);
    match pattern {
        Pattern::Value => noise::value(p, seed),
        Pattern::Perlin => n(),
        Pattern::Worley => noise::worley(p, seed),
        Pattern::CellularSecond => noise::cellular(p, seed).1,
        Pattern::VoronoiEdge => {
            let (f1, f2, _) = noise::cellular(p, seed);
            (f2 - f1).clamp(0.0, 1.0)
        }
        Pattern::VoronoiCells => noise::cellular(p, seed).2,
        Pattern::Fbm => f(),
        Pattern::Billow => fractal(p, s, |v| (v * 2.0 - 1.0).abs()),
        Pattern::Ridged => fractal(p, s, |v| 1.0 - (v * 2.0 - 1.0).abs()),
        Pattern::Turbulence => {
            // Warp the sampling position before applying an absolute-value fractal.
            let dx = noise::value([x * 0.55 + 13.0, y * 0.55, t], seed ^ 0x13) - 0.5;
            let dy = noise::value([x * 0.55, y * 0.55 - 11.0, t], seed ^ 0x37) - 0.5;
            fractal([x + dx * 3.0, y + dy * 3.0, t], s, |v| {
                (v * 2.0 - 1.0).abs()
            })
        }
        Pattern::Clouds => smoothstep(0.23, 0.77, f()),
        Pattern::Marble => {
            let phase = x * 0.85 + (f() - 0.5) * 7.5;
            0.5 + 0.5 * phase.sin()
        }
        Pattern::Wood => {
            let rings = (x * x + y * y).sqrt() * 0.63 + (f() - 0.5) * 2.0;
            0.5 + 0.5 * (TAU * rings).cos()
        }
        Pattern::Bark => {
            let flow = x * 0.32 + 1.8 * (f() - 0.5);
            (0.5 + 0.5 * (TAU * flow).cos()) * (0.45 + 0.55 * n())
        }
        Pattern::Grunge => {
            let patches = smoothstep(0.38, 0.65, f());
            (patches * 0.75 + noise::worley(p, seed ^ 0x9930) * 0.25).clamp(0.0, 1.0)
        }
        Pattern::Scratches => {
            // Sparse, seed-dependent vertical incisions with ragged, noise-displaced centers.
            let warp = (noise::value([x * 0.7, y * 2.3, t], seed ^ 0x77) - 0.5) * 0.35;
            let sx = x + warp;
            let column = sx.floor() as i32;
            let distance = (fract(sx) - hash2(column, 0, seed)).abs();
            let enabled = hash2(column, 1, seed) > 0.55;
            let segment = noise::value([0.0, y * 1.8, t], seed ^ (column as u32));
            if enabled {
                (1.0 - smoothstep(0.008, 0.07, distance)) * smoothstep(0.24, 0.38, segment)
            } else {
                0.0
            }
        }
        Pattern::Checker => ((x.floor() as i32 + y.floor() as i32).rem_euclid(2)) as f32,
        Pattern::Stripes => {
            smoothstep(0.41, 0.49, fract(x)) * (1.0 - smoothstep(0.51, 0.59, fract(x)))
        }
        Pattern::Bricks => {
            let row = y.floor() as i32;
            let bx = x + if row.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
            let fx = fract(bx);
            let fy = fract(y);
            let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
            smoothstep(0.025, 0.085, edge) * (0.77 + 0.23 * hash2(bx.floor() as i32, row, seed))
        }
        Pattern::Hexagons => {
            // Voronoi over a triangular lattice gives hexagonal regions.
            const HEIGHT: f32 = 0.866_025_4;
            let row = (y / HEIGHT).round() as i32;
            let mut nearest = f32::MAX;
            let mut next = f32::MAX;
            for j in (row - 1)..=(row + 1) {
                let shift = if j.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
                let col = (x - shift).round() as i32;
                for i in (col - 1)..=(col + 1) {
                    let dx = x - (i as f32 + shift);
                    let dy = y - j as f32 * HEIGHT;
                    let d = dx * dx + dy * dy;
                    if d < nearest {
                        next = nearest;
                        nearest = d;
                    } else if d < next {
                        next = d;
                    }
                }
            }
            smoothstep(0.015, 0.065, next.sqrt() - nearest.sqrt())
        }
        Pattern::Halftone => {
            let dx = fract(x) - 0.5;
            let dy = fract(y) - 0.5;
            let radius = 0.26 + 0.1 * (noise::perlin([x * 0.12, y * 0.12, t], seed) - 0.5);
            1.0 - smoothstep(radius - 0.025, radius + 0.025, (dx * dx + dy * dy).sqrt())
        }
        Pattern::Truchet => {
            let ix = x.floor() as i32;
            let iy = y.floor() as i32;
            let fx = fract(x);
            let fy = fract(y);
            let flipped = hash2(ix, iy, seed) >= 0.5;
            let (ax, ay, bx, by) = if flipped {
                (0.0, 1.0, 1.0, 0.0)
            } else {
                (0.0, 0.0, 1.0, 1.0)
            };
            let da = ((fx - ax).powi(2) + (fy - ay).powi(2)).sqrt();
            let db = ((fx - bx).powi(2) + (fy - by).powi(2)).sqrt();
            1.0 - smoothstep(0.065, 0.105, (da - 0.5).abs().min((db - 0.5).abs()))
        }
        Pattern::Waves => 0.5 + 0.5 * (TAU * (y * 0.55 + 0.2 * (TAU * x * 0.28).sin())).sin(),
        Pattern::Gradient => fract(x),
        Pattern::DomainWarp => {
            let dx = noise::perlin([x + 29.0, y - 7.0, t], seed ^ 0x41) - 0.5;
            let dy = noise::perlin([x - 13.0, y + 31.0, t], seed ^ 0xA3) - 0.5;
            noise::perlin([x + dx * 4.0, y + dy * 4.0, t], seed)
        }
    }
}

/// Sample a scalar field at an arbitrary point in host coordinate space.
/// `period` repeats **exact values** across each enabled coordinate boundary via
/// four-corner blending. This also works for nonperiodic bases, but may soften details.
/// Invalid/nonfinite input coordinates produce zero (to avoid NaN propagation).
#[inline]
pub fn sample_scalar(pattern: Pattern, xy: [f32; 2], s: &Sampler) -> f32 {
    if !xy.iter().all(|x| x.is_finite()) || !s.time.is_finite() {
        return 0.0;
    }
    if let Some(period) = s.period {
        if period.iter().all(|p| p.is_finite() && *p > 0.0) {
            let x = xy[0].rem_euclid(period[0]);
            let y = xy[1].rem_euclid(period[1]);
            let wx = smoothstep(0.0, 1.0, x / period[0]);
            let wy = smoothstep(0.0, 1.0, y / period[1]);
            let upper =
                raw(pattern, [x, y], s) * (1.0 - wx) + raw(pattern, [x - period[0], y], s) * wx;
            let lower = raw(pattern, [x, y - period[1]], s) * (1.0 - wx)
                + raw(pattern, [x - period[0], y - period[1]], s) * wx;
            return (upper * (1.0 - wy) + lower * wy).clamp(0.0, 1.0);
        }
    }
    raw(pattern, xy, s).clamp(0.0, 1.0)
}

/// Bounded 2D signal: multiply by a caller-defined displacement amplitude in pixels/units.
/// Gradient and Curl use dimensionless, frequency-scaled finite differences at absolute coordinates
/// and therefore independent of output ROI. At sharp edges, derivatives are approximate.
#[inline]
pub fn sample_vector(pattern: Pattern, mode: VectorMode, xy: [f32; 2], s: &Sampler) -> [f32; 2] {
    if !xy.iter().all(|x| x.is_finite()) || !s.time.is_finite() {
        return [0.0, 0.0];
    }
    if mode == VectorMode::Independent {
        let mut other = *s;
        other.seed ^= 0x9E37_79B9;
        return [
            sample_scalar(pattern, xy, s) * 2.0 - 1.0,
            sample_scalar(pattern, [xy[0] + 17.31, xy[1] - 31.73], &other) * 2.0 - 1.0,
        ];
    }
    let freq = if s.frequency.is_finite() {
        s.frequency.abs().max(0.0001)
    } else {
        6.0
    };
    // Derivatives are taken in original host axes, including the rotation.
    // The effective spatial frequency is frequency/zoom (CP-R06 contract).
    let effective_freq = freq / normalized_zoom(s.zoom);
    let h = (0.001 / effective_freq).clamp(0.000_01, 0.01);
    let dx = (sample_scalar(pattern, [xy[0] + h, xy[1]], s)
        - sample_scalar(pattern, [xy[0] - h, xy[1]], s))
        / (2.0 * h * effective_freq);
    let dy = (sample_scalar(pattern, [xy[0], xy[1] + h], s)
        - sample_scalar(pattern, [xy[0], xy[1] - h], s))
        / (2.0 * h * effective_freq);
    let field = match mode {
        VectorMode::Gradient => [dx, dy],
        VectorMode::Curl => [dy, -dx],
        VectorMode::Independent => unreachable!(),
    };
    [field[0].clamp(-1.0, 1.0), field[1].clamp(-1.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_patterns_are_finite_and_deterministic() {
        let s = Sampler {
            seed: 19,
            ..Sampler::default()
        };
        for pattern in Pattern::ALL {
            for point in [[0.121, 0.347], [0.0, 0.0], [-0.3, 1.9], [0.91, -0.41]] {
                let v = sample_scalar(pattern, point, &s);
                assert!(
                    v.is_finite() && (0.0..=1.0).contains(&v),
                    "{:?} at {:?}: {}",
                    pattern,
                    point,
                    v
                );
                assert_eq!(v.to_bits(), sample_scalar(pattern, point, &s).to_bits());
            }
        }
    }

    #[test]
    fn periodic_samples_match_across_tile_boundaries() {
        let s = Sampler {
            period: Some([1.0, 2.0]),
            ..Sampler::default()
        };
        for pattern in Pattern::ALL {
            for point in [[0.0, 0.0], [0.17, 0.63], [-0.28, 1.76], [0.99, 1.99]] {
                let a = sample_scalar(pattern, point, &s);
                let b = sample_scalar(pattern, [point[0] + 1.0, point[1] + 2.0], &s);
                assert!((a - b).abs() < 0.0001, "{:?}: {} vs {}", pattern, a, b);
            }
        }
    }

    #[test]
    fn time_is_continuous_and_can_change_the_signal() {
        let a = Sampler {
            time: 1.0,
            ..Sampler::default()
        };
        let b = Sampler { time: 1.125, ..a };
        assert_ne!(
            sample_scalar(Pattern::Perlin, [0.113, 0.59], &a),
            sample_scalar(Pattern::Perlin, [0.113, 0.59], &b)
        );
    }

    #[test]
    fn vectors_have_finite_components() {
        let s = Sampler::default();
        for mode in [
            VectorMode::Independent,
            VectorMode::Gradient,
            VectorMode::Curl,
        ] {
            for pattern in Pattern::ALL {
                let field = sample_vector(pattern, mode, [0.234, 0.781], &s);
                assert!(
                    field
                        .iter()
                        .all(|x| x.is_finite() && (-1.0..=1.0).contains(x)),
                    "{:?}: {:?}",
                    pattern,
                    field
                );
            }
        }
    }
}

#[cfg(test)]
mod spatial_transform_tests {
    use super::*;

    #[test]
    fn defaults_preserve_untransformed_r05_sampling() {
        let original = Sampler::default();
        assert_eq!(original.zoom, 1.0);
        assert_eq!(original.rotate, 0.0);
        assert_eq!(original.offset, [0.0, 0.0]);
        for preset in Pattern::ALL {
            let point = [0.317, -0.194];
            let direct = sample_scalar(preset, point, &original);
            let explicit = Sampler {
                zoom: 1.0,
                rotate: 360.0,
                offset: [0.0, 0.0],
                ..original
            };
            assert_eq!(
                direct.to_bits(),
                sample_scalar(preset, point, &explicit).to_bits(),
                "{preset:?}"
            );
        }
    }

    #[test]
    fn rotate_and_offset_are_applied_after_zoom_for_every_pattern() {
        let sampler = Sampler {
            seed: 23,
            frequency: 3.5,
            zoom: 2.0,
            rotate: 90.0,
            offset: [0.25, -0.5],
            time: 4.25,
            ..Sampler::default()
        };
        let untransformed = Sampler {
            zoom: 1.0,
            rotate: 0.0,
            offset: [0.0, 0.0],
            ..sampler
        };
        let xy = [0.317, 0.269];
        let expected_xy = [-xy[1] / 2.0 + 0.25, xy[0] / 2.0 - 0.5];
        for preset in Pattern::ALL {
            let transformed = sample_scalar(preset, xy, &sampler);
            let reference = sample_scalar(preset, expected_xy, &untransformed);
            assert!((transformed - reference).abs() < 0.0003,
                "wrong Zoom -> Rotate -> Offset transform for {preset:?}: {transformed} vs {reference}");
        }
    }

    #[test]
    fn invalid_transform_values_fall_back_to_neutral() {
        let original = Sampler::default();
        let invalid = Sampler {
            zoom: 0.0,
            rotate: f32::NAN,
            offset: [f32::INFINITY, f32::NEG_INFINITY],
            ..original
        };
        for preset in Pattern::ALL {
            let point = [0.137, 0.296];
            assert_eq!(
                sample_scalar(preset, point, &original).to_bits(),
                sample_scalar(preset, point, &invalid).to_bits(),
                "{preset:?}"
            );
        }
    }

    #[test]
    fn original_period_remains_periodic_after_rotation_and_translation() {
        let s = Sampler {
            zoom: 2.25,
            rotate: 37.0,
            offset: [0.71, -2.13],
            period: Some([1.0, 2.0]),
            time: 7.25,
            ..Sampler::default()
        };
        for preset in Pattern::ALL {
            let a = sample_scalar(preset, [0.13, 0.24], &s);
            let b = sample_scalar(preset, [1.13, 2.24], &s);
            assert!((a - b).abs() < 0.0001, "{preset:?}: {a}, {b}");
        }
    }

    #[test]
    fn rotated_vectors_are_finite_and_time_keeps_frame_units() {
        let s = Sampler {
            zoom: 1.75,
            rotate: -38.0,
            offset: [0.4, 0.3],
            time: 17.25,
            ..Sampler::default()
        };
        for mode in [
            VectorMode::Independent,
            VectorMode::Gradient,
            VectorMode::Curl,
        ] {
            for preset in Pattern::ALL {
                let result = sample_vector(preset, mode, [0.23, 0.41], &s);
                assert!(result
                    .iter()
                    .all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));
            }
        }
        assert_ne!(
            sample_scalar(Pattern::Perlin, [0.23, 0.41], &s),
            sample_scalar(Pattern::Perlin, [0.23, 0.41], &Sampler { time: 17.5, ..s })
        );
    }
}
