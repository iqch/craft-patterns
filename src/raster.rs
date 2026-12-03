// Copyright (c) 2026 craft-patterns contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

use crate::{sample_scalar, Pattern, Sampler};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    BufferTooSmall,
    InvalidPixelScale,
    DimensionsOverflow,
}

/// Render a horizontal span of rows into an existing f32 plane (no allocation).
///
/// Coordinates use absolute host pixels: `(origin + pixel) * pixel_scale`.
/// Tile/ROI subdivision therefore cannot reset the generator's origin. Output is
/// tightly packed with no implicit allocation; the caller owns parallelism.
pub fn render_scalar_into(
    pattern: Pattern,
    sampler: &Sampler,
    origin: [i32; 2],
    size: [usize; 2],
    pixel_scale: f32,
    output: &mut [f32],
) -> Result<(), RenderError> {
    if !pixel_scale.is_finite() || pixel_scale <= 0.0 {
        return Err(RenderError::InvalidPixelScale);
    }
    let Some(count) = size[0].checked_mul(size[1]) else {
        return Err(RenderError::DimensionsOverflow);
    };
    if output.len() < count {
        return Err(RenderError::BufferTooSmall);
    }
    for (row, pixels) in output[..count].chunks_exact_mut(size[0].max(1)).enumerate() {
        for (column, pixel) in pixels.iter_mut().enumerate() {
            let x = ((origin[0] as i64) + column as i64) as f32 * pixel_scale;
            let y = ((origin[1] as i64) + row as i64) as f32 * pixel_scale;
            *pixel = sample_scalar(pattern, [x, y], sampler);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roi_is_bitwise_identical_to_cropped_whole() {
        let s = Sampler {
            period: Some([1.0, 1.0]),
            ..Sampler::default()
        };
        for pattern in Pattern::ALL {
            let mut whole = [0.0; 32 * 24];
            let mut roi = [0.0; 9 * 7];
            render_scalar_into(pattern, &s, [0, 0], [32, 24], 0.02, &mut whole).unwrap();
            render_scalar_into(pattern, &s, [11, 7], [9, 7], 0.02, &mut roi).unwrap();
            for y in 0..7 {
                for x in 0..9 {
                    assert_eq!(
                        whole[(y + 7) * 32 + x + 11].to_bits(),
                        roi[y * 9 + x].to_bits(),
                        "{:?}",
                        pattern
                    );
                }
            }
        }
    }

    #[test]
    fn zoomed_roi_is_bitwise_identical_to_cropped_whole() {
        let sampler = Sampler {
            zoom: 2.25,
            seed: 71,
            ..Sampler::default()
        };
        for pattern in Pattern::ALL {
            let mut full = [0.0; 24 * 20];
            let mut roi = [0.0; 7 * 8];
            render_scalar_into(pattern, &sampler, [0, 0], [24, 20], 0.03, &mut full).unwrap();
            render_scalar_into(pattern, &sampler, [11, 4], [7, 8], 0.03, &mut roi).unwrap();
            for row in 0..8 {
                for col in 0..7 {
                    assert_eq!(
                        roi[row * 7 + col].to_bits(),
                        full[(4 + row) * 24 + col + 11].to_bits(),
                        "{:?}",
                        pattern
                    );
                }
            }
        }
    }

    #[test]
    fn returns_error_for_short_buffer() {
        let mut plane = [0.0; 1];
        assert_eq!(
            render_scalar_into(
                Pattern::Perlin,
                &Sampler::default(),
                [0, 0],
                [2, 2],
                1.0,
                &mut plane
            ),
            Err(RenderError::BufferTooSmall)
        );
    }

    #[test]
    fn empty_region_is_a_noop() {
        let mut plane = [];
        assert_eq!(
            render_scalar_into(
                Pattern::Perlin,
                &Sampler::default(),
                [0, 0],
                [0, 5],
                1.0,
                &mut plane
            ),
            Ok(())
        );
    }
}

/// Render an ROI as `[dx, dy]` values in row-major order, without allocation.
/// As with scalar output, the vector field is sampled at absolute host coordinates.
pub fn render_vector_into(
    pattern: Pattern,
    mode: crate::VectorMode,
    sampler: &Sampler,
    origin: [i32; 2],
    size: [usize; 2],
    pixel_scale: f32,
    output: &mut [[f32; 2]],
) -> Result<(), RenderError> {
    if !pixel_scale.is_finite() || pixel_scale <= 0.0 {
        return Err(RenderError::InvalidPixelScale);
    }
    let Some(count) = size[0].checked_mul(size[1]) else {
        return Err(RenderError::DimensionsOverflow);
    };
    if output.len() < count {
        return Err(RenderError::BufferTooSmall);
    }
    for (row, pixels) in output[..count].chunks_exact_mut(size[0].max(1)).enumerate() {
        for (column, pixel) in pixels.iter_mut().enumerate() {
            let x = ((origin[0] as i64) + column as i64) as f32 * pixel_scale;
            let y = ((origin[1] as i64) + row as i64) as f32 * pixel_scale;
            *pixel = crate::sample_vector(pattern, mode, [x, y], sampler);
        }
    }
    Ok(())
}

#[cfg(test)]
mod vector_tests {
    use super::*;

    #[test]
    fn roi_vectors_match_whole_image() {
        let sampler = Sampler {
            seed: 71,
            zoom: 2.25,
            ..Sampler::default()
        };
        let mut full = [[0.0; 2]; 32 * 20];
        let mut roi = [[0.0; 2]; 7 * 8];
        for mode in [
            crate::VectorMode::Independent,
            crate::VectorMode::Gradient,
            crate::VectorMode::Curl,
        ] {
            render_vector_into(
                Pattern::Fbm,
                mode,
                &sampler,
                [0, 0],
                [32, 20],
                0.01,
                &mut full,
            )
            .unwrap();
            render_vector_into(
                Pattern::Fbm,
                mode,
                &sampler,
                [13, 4],
                [7, 8],
                0.01,
                &mut roi,
            )
            .unwrap();
            for row in 0..8 {
                for col in 0..7 {
                    assert_eq!(roi[row * 7 + col], full[(4 + row) * 32 + col + 13]);
                }
            }
        }
    }
}
