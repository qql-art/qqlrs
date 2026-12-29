use hex_literal::hex;
use qql::{
    art::draw,
    color::ColorDb,
    config::{Animation, Config},
};

const SEED_219: [u8; 32] = hex!("33c9371d25ce44a408f8a6473fbad86bf81e1a17a2e52c90cf66ffff1296712e");
const SEED_103: [u8; 32] = hex!("3612b2e93b49f6c797066ca8c38b7f522b32c7cb3c2858c21d4affff112a014f");

fn same_pixels(expected: &[u32], actual: &[u32]) {
    assert_eq!(expected.len(), actual.len());
    if let Some(i) = expected.iter().zip(actual).position(|(a, b)| a != b) {
        panic!(
            "first mismatch at pixel {i}: {:08x} vs {:08x}",
            expected[i], actual[i]
        );
    }
}

#[test]
fn tiles_use_the_same_pixel_origin_as_the_whole_crop() {
    let db = ColorDb::from_bundle();
    for (width, viewport, chunks) in [
        (803, None, "2x4"),
        (800, Some("0.4005x0.4004+0.123+0.1444"), "2x2"),
        (800, Some("0.421x0.308+0.287+0.115"), "3x5"),
    ] {
        let mut config = Config {
            viewport: viewport.map(|s| s.parse().unwrap()),
            ..Default::default()
        };
        let whole = draw(&SEED_219, &db, &config, width, |_| {});
        config.chunks = chunks.parse().unwrap();
        let tiled = draw(&SEED_219, &db, &config, width, |_| {});
        same_pixels(whole.canvas.get_data(), tiled.canvas.get_data());
    }
}

#[test]
fn both_animation_modes_end_on_the_still_image() {
    let db = ColorDb::from_bundle();
    for (seed, step) in [(SEED_219, 60), (SEED_103, 600)] {
        let still = draw(&seed, &db, &Config::default(), 400, |_| {});
        let batches = (still.num_points + step - 1) / step;
        for eager in [false, true] {
            let config = Config {
                animate: Animation::Points { step: step as u32 },
                chunks: "2x3".parse().unwrap(),
                splatter_immediately: eager,
                ..Default::default()
            };
            let last = batches + usize::from(!eager);
            let mut count = 0;
            let animation = draw(&seed, &db, &config, 400, |frame| {
                assert_eq!(frame.number, Some(count as u32));
                if count == last {
                    same_pixels(still.canvas.get_data(), frame.dt.get_data());
                }
                count += 1;
            });
            assert_eq!(count, last + 1);
            same_pixels(still.canvas.get_data(), animation.canvas.get_data());
            assert_eq!(still.colors_used, animation.colors_used);
        }
    }
}

#[test]
fn small_crop_below_the_old_fixed_point_limit() {
    // QQL #5 at y = 9,000,000. Snapping y * 256 in i32 used to panic in
    // debug builds and silently leave this crop entirely blank in release.
    let seed = hex!("d4151a376367a140315ed1b4e945dbc4cdbab509fd985a3615c5ffff10e2630c");
    let config = Config {
        viewport: Some("0.000008x0.0000064+0.314+0.9".parse().unwrap()),
        ..Default::default()
    };
    let data = draw(&seed, &ColorDb::from_bundle(), &config, 8_000_000, |_| {});
    assert_eq!(data.canvas.get_data()[0], 0xff584332);
}

#[test]
fn empty_layout_animates_only_the_background() {
    let seed = hex!("547263cb2ddea3e6f83a05c06ef0ddfcbef529306ee69f162e49ffff14e928c0");
    let db = ColorDb::from_bundle();
    let still = draw(&seed, &db, &Config::default(), 80, |_| {});
    assert_eq!(still.num_points, 0);
    assert!(still.ring_counts_used.is_empty());
    for eager in [true, false] {
        let config = Config {
            animate: Animation::Points { step: 1023 },
            splatter_immediately: eager,
            ..Default::default()
        };
        let mut frames = 0;
        let result = draw(&seed, &db, &config, 80, |frame| {
            assert_eq!(frame.number, Some(frames));
            same_pixels(still.canvas.get_data(), frame.dt.get_data());
            frames += 1;
        });
        assert_eq!(frames, if eager { 1 } else { 2 });
        same_pixels(still.canvas.get_data(), result.canvas.get_data());
    }
}

#[test]
fn animation_batch_crossing_two_page_breaks_matches_smaller_batches() {
    let seed = hex!("8d92ef3344fcbe73dfd2abb92c1932c17981ed810c81e213a2fcffff10e12328");
    let db = ColorDb::from_bundle();
    for eager in [false, true] {
        let frames = |step, chunks: &str| {
            let config = Config {
                animate: Animation::Points { step },
                chunks: chunks.parse().unwrap(),
                splatter_immediately: eager,
                ..Default::default()
            };
            let mut frames = Vec::new();
            let result = draw(&seed, &db, &config, 160, |frame| {
                frames.push(frame.dt.get_data().to_vec());
            });
            assert_eq!(result.num_points, 3917);
            frames
        };
        let small = frames(1023, "1x1");
        let large = frames(3069, "2x2");
        // After 3069 points the two animations have the same remaining
        // batch, followed by a separate splatter frame in deferred mode.
        assert_eq!(small.len(), large.len() + 2);
        assert_ne!(large[0], large[1]);
        for (a, b) in small[3..].iter().zip(&large[1..]) {
            same_pixels(a, b);
        }
    }
}

#[test]
fn deep_zoom_preserves_miter_tips_across_tile_boundaries() {
    use qql::config::FractionalViewport;
    let db = ColorDb::from_bundle();
    // The rightmost corner of a thick, eight-sided ring extends past its
    // nominal radius plus half the stroke width. Cut through that corner.
    for (width, x, y) in [
        (1_048_576, 1_013_716.0, 873_906.0),
        (460_800, 445_482.0, 384_040.0),
    ] {
        let w = f64::from(width);
        let h = w * 1.25;
        let crop = |left, size, chunks: &str| {
            let cfg = Config {
                viewport: Some(FractionalViewport::from_whlt(
                    size / w,
                    256.0 / h,
                    left / w,
                    (y - 128.0) / h,
                )),
                chunks: chunks.parse().unwrap(),
                ..Default::default()
            };
            draw(&SEED_219, &db, &cfg, width, |_| {}).canvas
        };
        let whole = crop(x - 128.0, 256.0, "1x1");
        let tiled = crop(x - 128.0, 256.0, "2x1");
        same_pixels(whole.get_data(), tiled.get_data());
        let right = crop(x, 128.0, "1x1");
        for (row, half) in whole
            .get_data()
            .chunks_exact(256)
            .zip(right.get_data().chunks_exact(128))
        {
            same_pixels(&row[128..], half);
        }
    }
}
