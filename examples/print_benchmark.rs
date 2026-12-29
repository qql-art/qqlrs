//! Run with `cargo run --locked --release --example print_benchmark`.
//! Optionally pass a directory of reference PNGs named by token ID.
use anyhow::{ensure, Result};
use qql::{art, color::ColorDb, config::Config};
use std::{path::PathBuf, time::Instant};

fn main() -> Result<()> {
    let reference = std::env::args_os().nth(1).map(PathBuf::from);
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../compatibility/minted.json"))?;
    println!("token,single_seconds,parallel_seconds");
    for id in [237, 200, 198, 103, 248, 326, 284, 77, 219, 234, 5, 337] {
        let mut seed = [0; 32];
        hex::decode_to_slice(&fixture["seeds"][id - 1].as_str().unwrap()[2..], &mut seed)?;
        let render = |chunks: &str| -> Result<_> {
            let config = Config {
                chunks: chunks.parse()?,
                ..Default::default()
            };
            let start = Instant::now();
            let db = ColorDb::from_bundle();
            let data = art::draw(&seed, &db, &config, 9600, |_| {});
            Ok((start.elapsed().as_secs_f64(), data.canvas))
        };
        let (single, image) = render("1x1")?;
        let (parallel, tiled) = render("2x4")?;
        ensure!(
            image.get_data() == tiled.get_data(),
            "chunk mismatch on #{id}"
        );
        drop(tiled);
        if let Some(dir) = &reference {
            let old = image::open(dir.join(format!("{id}.png")))?.into_rgba8();
            ensure!(
                old.dimensions() == (9600, 12000),
                "wrong reference size on #{id}"
            );
            for (i, (&argb, px)) in image.get_data().iter().zip(old.pixels()).enumerate() {
                let [a, r, g, b] = argb.to_be_bytes();
                ensure!(
                    [r, g, b, a] == px.0,
                    "reference mismatch on #{id} at pixel {i}"
                );
            }
        }
        println!("{id},{single:.4},{parallel:.4}");
    }
    Ok(())
}
