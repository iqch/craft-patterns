//! Small, dependency-free procedural scalar and vector fields for renderers.
//!
//! * Sampling is stateless and deterministic: no mutable global state or tile cache.
//! * `time` is an arbitrary floating-point frame value, NOT seconds.
//! * Pixel coordinates are supplied by the caller; frame numbering and FPS are not inferred.
//! * Scalar samples are clamped to [0, 1]; vector samples use normalized field units.
//! * `period` sets an exact periodic boundary in the supplied coordinate space.
//! * `zoom` uniformly scales pattern details about the input coordinate origin (default 1.0).
//!
//! This crate is independent of Craft Compositor, GUI and PBR materials.

pub mod noise;
mod patterns;
mod raster;

pub use patterns::{sample_scalar, sample_vector, Pattern, Sampler, VectorMode};
pub use raster::{render_scalar_into, render_vector_into, RenderError};
