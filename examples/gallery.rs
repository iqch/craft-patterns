//! Run `cargo run --release --example gallery -- output.ppm` for a contact sheet.
use craft_patterns::{sample_scalar, Pattern, Sampler};
use std::{
    fs::File,
    io::{BufWriter, Write},
};

fn main() -> std::io::Result<()> {
    let file = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "craft-patterns-gallery.ppm".to_owned());
    let cell = 128;
    let cols = 5;
    let patterns = Pattern::ALL;
    let rows = patterns.len().div_ceil(cols);
    let (width, height) = (cell * cols, cell * rows);
    let mut image = BufWriter::new(File::create(&file)?);
    write!(image, "P6\n{} {}\n255\n", width, height)?;
    let s = Sampler {
        seed: 7,
        ..Sampler::default()
    };
    for y in 0..height {
        for x in 0..width {
            let col = x / cell;
            let row = y / cell;
            let pattern = patterns[row * cols + col];
            let local = [
                (x % cell) as f32 / cell as f32,
                (y % cell) as f32 / cell as f32,
            ];
            let value = sample_scalar(pattern, local, &s);
            let byte = (value * 255.0).round() as u8;
            image.write_all(&[byte, byte, byte])?;
        }
    }
    image.flush()?;
    println!(
        "Wrote {} patterns to {} (P6 PPM, {}x{})",
        patterns.len(),
        file,
        width,
        height
    );
    Ok(())
}
