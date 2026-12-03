# craft-patterns

Small Rust library for **procedural scalar and two-component vector fields** used in
image effects, displacement, compositing and masks. This is not a material editor,
a node graph, a PBR system or a texture-painting application.

- **25 scalar pattern presets**, using value/Perlin/Worley noise, fractal combinations,
  cellular/Voronoi distances, geometric grids, marbling, wood, grunge, scratches,
  truchet arcs, and domain warping.
- **Three vector modes**: independently sampled channels, gradient and 2D curl.
- Uniform **`zoom`** control for all patterns and vector fields; `1.0` keeps original
  results, values above `1.0` enlarge details, below `1.0` reduce them.
- Independent of display, input images and render buffers: compute any pixel by its
  **absolute coordinates**, or write an arbitrary ROI into an existing f32 or `[f32; 2]` slice.
- Optional seamless periodic sampling for *all* presets. Period is measured in input
  coordinate units (not in pixels or tiles).
- Stateless deterministic sampling controlled by `seed`. `time` is a **floating-point
  frame coordinate**, NOT a number of seconds and NOT converted using FPS.
- `std` only: **no external crates, GUI, GPU runtime or C++ toolchain required**.

The crate is MIT OR Apache-2.0; see [NOTICE](NOTICE), [LICENSE-MIT](LICENSE-MIT)
and [LICENSE-APACHE](LICENSE-APACHE). The core hash/value/Perlin/Worley noise in
`src/noise.rs` is adapted from
[TextureCraft](https://github.com/storytold/texturecraft) and retains attribution.

## Quick start

```toml
[dependencies]
craft-patterns = { git = "https://github.com/iqch/craft-patterns.git", branch = "main" }
```

```rust
use craft_patterns::{sample_scalar, sample_vector, Pattern, Sampler, VectorMode};

fn main() {
    let settings = Sampler {
        seed: 42,
        frequency: 4.0,
        zoom: 2.0, // twice as large; anchored at [0, 0] in input coordinates
        time: 17.25, // frame 17 + subframe 0.25; never seconds
        period: None,
        ..Sampler::default()
    };
    let mask = sample_scalar(Pattern::Fbm, [0.12, 0.34], &settings);
    let delta = sample_vector(Pattern::Fbm, VectorMode::Curl, [0.12, 0.34], &settings);
    println!("mask={mask} displacement-field={delta:?}");
}
```

The returned scalar is in `[0,1]`, and the two components of a vector field are
bounded to `[-1,1]`. **The caller decides the displacement amplitude** in pixels,
compositing-space units, or any other units. These are *field samples*, not rendered
material color, and no sampling of an input image happens in this crate.

## Built-in generators

| Group | Pattern values |
| --- | --- |
| Basic noise | `Value`, `Perlin`, `Worley`, `CellularSecond` |
| Cellular | `VoronoiEdge`, `VoronoiCells` |
| Fractals | `Fbm`, `Billow`, `Ridged`, `Turbulence`, `Clouds` |
| Organic | `Marble`, `Wood`, `Bark`, `Grunge`, `Scratches` |
| Geometric | `Checker`, `Stripes`, `Bricks`, `Hexagons`, `Halftone`, `Truchet`, `Waves`, `Gradient` |
| Coordinate deformation | `DomainWarp` |

`Pattern::ALL` enumerates all 25 identifiers. Some are lightweight variants of
the same mathematical primitives; they are not 25 independent noise algorithms.

## Zoom (CP-R06)

`Sampler.zoom: f32` is a uniform, dimensionless zoom applied consistently to
all 25 scalar patterns and all three vector modes. Default: **`1.0`**.

- `zoom = 2.0` doubles feature size; `zoom = 0.5` halves it.
- Effective spatial frequency is `frequency / zoom`; **frame-based `time` does
  not change** with zoom. The pattern's origin `[0,0]` remains fixed, so the host
  can choose a different zoom pivot by translating its input coordinates.
- Positive finite zoom is clamped to `0.001..=1000.0`; non-finite, zero and
  negative values fall back to `1.0`.
- The optional `period` is still in **unzoomed input-coordinate units**; the
  same period and ROI coordinates remain valid at every zoom level.
- `Gradient` and `Curl` use the effective spatial frequency for their finite-
  difference normalization, so zoom changes their spatial features consistently.
- **Rust API compatibility:** this adds a field to public `Sampler` struct.
  Integrations that construct all fields explicitly must add `zoom: 1.0` (or
  update their constructors to use `..Sampler::default()`). In the Compositor
  UI expose this as a positive, animatable numeric parameter with default `1.0`.

## Sample or render an ROI

```rust
use craft_patterns::{render_scalar_into, Pattern, Sampler};

fn main() {
    let mut output = vec![0.0; 64 * 48];
    render_scalar_into(
        Pattern::Marble,
        &Sampler::default(),
        [128, 96],  // absolute pixel origin in the host image
        [64, 48],   // ROI width and height
        1.0 / 512.0, // input-coordinate units per pixel
        &mut output,
    ).unwrap();
}
```

`render_vector_into` is the corresponding function for vector ROIs (`&mut [[f32; 2]]`).
Using the same settings, `pixel_scale`, and **absolute origin** on each ROI gives
the same samples as cropping a full image. The caller handles parallel execution,
colorization, image reads, filtering and host-specific boundary rules.

For seamless fields set e.g. `period: Some([1.0, 1.0])`. The optional four-corner
periodization makes even intrinsically nonperiodic patterns repeat; it may soften
features near the seams. `Gradient` and `Curl` derive directional signals from
finite differences and should be used primarily with smoothly varying patterns.

## Development / Windows pipeline

From the **root of the craft-patterns repository**, run:

```cmd
scripts\build\build.cmd release
scripts\build\build.cmd local
scripts\build\build.cmd debug
scripts\build\build.cmd check
scripts\build\build.cmd test
```

Without an argument the mode is `release`. The launcher delegates to
`scripts/build/build.ps1`; both scripts must be present.

| Mode | Cargo action |
| --- | --- |
| `release` | `cargo build --release --all-targets` |
| `local` | `cargo build --offline --all-targets` (cached local debug build) |
| `debug` | `cargo build --all-targets` |
| `check` | `cargo check --all-targets` |
| `test` | `cargo test --all-targets` |

Build output goes directly to the console. The scripts print elapsed time and
propagate the actual exit code. They never delete existing binaries or `target`.
Default `CARGO_BUILD_JOBS` is `4` for release and `8` otherwise; an explicitly set
positive environment value takes precedence.

You can also run Rust tools directly:

```cmd
cargo fmt --all -- --check
cargo test --all-targets
cargo run --release --example gallery -- patterns.ppm
```

The `gallery` example writes a simple uncompressed PPM contact sheet, avoiding
image encoder dependencies. Preview it in any viewer that supports PPM.

## Integrating with Craft Compositor

Always use the **current published Git `main` branch** from
https://github.com/iqch/craft-patterns. A `Cargo.lock` will still pin one commit
for a reproducible build; refresh deliberately with `cargo update -p craft-patterns`
and commit the resolved lockfile after testing. The crate must be published in
its own repository before another project can resolve the Git dependency.

The host should keep separate node responsibilities: generator nodes expose scalar
or vector field data; existing warp/displace/effects nodes consume those results.
The host supplies absolute image coordinates, `frame` and fractional `time` using
its existing contract; it should not reinterpret time as seconds.

## Current scope / non-goals

No standalone renderer or node graph, Substance SBS interpreter, PBR channels,
MaterialCraft dependency, GPU shader parity, image-input tile distribution,
compositor node registration, or host-specific ROI scheduling is shipped here.
