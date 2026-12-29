// Canvas-style hairlines. Follow Skia's CPU coverage conventions (SkScan_Antihair,
// SkDraw::modifyPaintForHairlines and SkBlendARGB32) for short, straight segments.
use raqote::{DrawTarget, SolidSource};

// Use full-image coordinates for quantization and clipping so chunk boundaries
// don't get treated as canvas edges.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub width: i32,
    pub height: i32,
    pub left: i32,
    pub top: i32,
}

pub(super) struct Pen<'a> {
    frame: Frame,
    pixels: &'a mut [u32],
    width: i32,
    height: i32,
    /// The target is the whole canvas, not a chunk of it.
    whole: bool,
    color: [u32; 4],
    /// `color` as two pairs of channels, 16 bits each: alpha and green, red and blue.
    pairs: [u32; 2],
}

impl<'a> Pen<'a> {
    pub(super) fn new(dt: &'a mut DrawTarget, frame: Frame, c: &SolidSource, width: f32) -> Self {
        let alpha = (255 * (width * 256.0) as u32) >> 8;
        let color = [255, c.r, c.g, c.b].map(|v| (v as u32 * alpha + 127) / 255);
        Self {
            frame,
            whole: (frame.left, frame.top) == (0, 0)
                && (frame.width, frame.height) == (dt.width(), dt.height()),
            width: dt.width(),
            height: dt.height(),
            pixels: dt.get_data_mut(),
            color,
            pairs: [color[0] << 16 | color[2], color[1] << 16 | color[3]],
        }
    }

    /// Blends one pixel, two channels per multiplication. Channels cannot carry into each other: the
    /// color is premultiplied, so source plus destination stays below `1 << 16`.
    ///
    /// Axis-aligned and clipped segments (`split`) quantize the premultiplied source before compositing.
    #[inline(always)]
    fn mix(&self, dst: &mut u32, coverage: u32, split: bool) {
        const LOW: u32 = 0x00ff00ff;
        let s = coverage + 1;
        let a = self.color[0] * s;
        let (ag, rb) = ((*dst >> 8) & LOW, *dst & LOW);
        *dst = if split {
            let d = 256 - (a >> 8);
            let ag = ((self.pairs[0] * s) >> 8 & LOW) + ((ag * d) >> 8 & LOW);
            let rb = ((self.pairs[1] * s) >> 8 & LOW) + ((rb * d) >> 8 & LOW);
            ag << 8 | rb
        } else {
            let inv = 65535 - a;
            let d = (inv + (inv >> 8)) >> 8;
            let ag = self.pairs[0] * s + ag * d;
            let rb = self.pairs[1] * s + rb * d;
            (ag & !LOW) | (rb >> 8 & LOW)
        };
    }

    /// `segment` for lines well inside the canvas, where nothing needs clipping.
    #[inline(always)]
    fn inner(&mut self, start: (i32, i32), end: (i32, i32), vertical: bool) {
        let run = end.0 - start.0;
        if run == 0 {
            return;
        }
        let slope = ((end.1 - start.1) << 16) / run;
        let width = self.width as usize;
        for col in start.0 >> 6..(end.0 + 63) >> 6 {
            let base = col * 64;
            let length = (end.0.min(base + 64) - start.0.max(base)) as u32;
            let center = ((start.1 as i64) << 10)
                + ((slope as i64 * (base + 32 - start.0) as i64 + 32) >> 6)
                + 32768;
            let frac = ((center >> 8) & 255) as u32;
            let (row, col) = ((center >> 16) as usize, col as usize);
            let (first, second) = if vertical {
                let i = col * width + row;
                (i - 1, i)
            } else {
                let i = row * width + col;
                (i - width, i)
            };
            let split = slope == 0;
            let mut pixel = self.pixels[first];
            self.mix(&mut pixel, ((255 - frac) * length) >> 6, split);
            self.pixels[first] = pixel;
            let mut pixel = self.pixels[second];
            self.mix(&mut pixel, (frac * length) >> 6, split);
            self.pixels[second] = pixel;
        }
    }

    // Wide strokes only. The rasterizer already clipped this pixel to the
    // tile. Match SkFastFourByteInterp's 0..256 scale and single rounding.
    pub(super) fn wide(&mut self, x: i32, y: i32, alpha: u8, pair: bool) {
        let coverage = u32::from(alpha);
        if !pair {
            return self.blend(x, y, coverage, true);
        }
        let (x, y) = (x - self.frame.left, y - self.frame.top);
        debug_assert!((0..self.width).contains(&x) && (0..self.height).contains(&y));
        debug_assert_eq!(self.color[0], 255);
        let dst = &mut self.pixels[y as usize * self.width as usize + x as usize];
        let s = coverage + (coverage >> 7);
        let mix = |src: u32, bg: u32| -> u32 { (src * s + bg * (256 - s)) >> 8 };
        let ag = mix(self.pairs[0], (*dst >> 8) & 0x00ff00ff);
        let rb = mix(self.pairs[1], *dst & 0x00ff00ff);
        *dst = ((ag & 0x00ff00ff) << 8) | (rb & 0x00ff00ff);
    }

    pub(super) fn blend(&mut self, x: i32, y: i32, coverage: u32, split: bool) {
        let (x, y) = (x - self.frame.left, y - self.frame.top);
        if x < 0 || x >= self.width || y < 0 || y >= self.height {
            return;
        }
        let dst = &mut self.pixels[y as usize * self.width as usize + x as usize];
        if coverage == 255 && self.color[0] == 255 {
            *dst = u32::from_be_bytes(self.color.map(|v| v as u8));
            return;
        }
        let mut pixel = *dst;
        self.mix(&mut pixel, coverage, split);
        self.pixels[y as usize * self.width as usize + x as usize] = pixel;
    }

    // Clip before quantizing. A segment just outside the canvas can
    // still contribute coverage to the first or last pixel.
    fn line(&mut self, mut a: (f32, f32), mut b: (f32, f32)) {
        let right = self.frame.width as f32 + 1.;
        let bottom = self.frame.height as f32 + 1.;
        if (a.0.min(b.0) < -1.
            || a.1.min(b.1) < -1.
            || a.0.max(b.0) > right
            || a.1.max(b.1) > bottom)
            && (!clip(&mut a.1, &mut a.0, &mut b.1, &mut b.0, bottom)
                || !clip(&mut a.0, &mut a.1, &mut b.0, &mut b.1, right))
        {
            return;
        }
        let fixed = |(x, y): (f32, f32)| ((x * 64.) as i32, (y * 64.) as i32);
        self.segment(fixed(a), fixed(b))
    }

    // Walk whole pixels on the dominant axis. Endpoints have 6 fractional
    // bits. Intercepts use 16 fractional bits so the two neighbor coverages
    // are quantized only after the slope is evaluated at the pixel center.
    fn segment(&mut self, from: (i32, i32), to: (i32, i32)) {
        // Fast path: a single chunk, three pixels from every edge, and a color that is never opaque.
        let inside = |p: (i32, i32)| {
            p.0 >= 192
                && p.1 >= 192
                && p.0 <= (self.width - 3) * 64
                && p.1 <= (self.height - 3) * 64
        };
        if self.whole && self.color[0] != 255 && inside(from) && inside(to) {
            let (a, b) = (from, to);
            return if (b.1 - a.1).abs() >= (b.0 - a.0).abs() {
                let (a, b) = ((a.1, a.0), (b.1, b.0));
                let (a, b) = if a.0 > b.0 { (b, a) } else { (a, b) };
                self.inner(a, b, true)
            } else {
                let (a, b) = if a.0 > b.0 { (b, a) } else { (a, b) };
                self.inner(a, b, false)
            };
        }
        let clipped = |p: (i32, i32)| {
            p.0 < 64
                || p.1 < 64
                || p.0 > (self.frame.width - 1) * 64
                || p.1 > (self.frame.height - 1) * 64
        };
        let split = clipped(from) || clipped(to);
        let vertical = (to.1 - from.1).abs() >= (to.0 - from.0).abs();
        let orient = |(x, y)| if vertical { (y, x) } else { (x, y) };
        let (mut start, mut end) = (orient(from), orient(to));
        if start.0 > end.0 {
            std::mem::swap(&mut start, &mut end)
        }
        let run = end.0 - start.0;
        if run == 0 {
            return;
        }
        let slope = ((end.1 - start.1) << 16) / run;
        let (cols, rows) = orient((self.frame.width, self.frame.height));
        let left = (start.0 >> 6).max(0);
        let right = ((end.0 + 63) >> 6).min(cols);
        if left >= right {
            return;
        }
        let intercept = |col: i32| {
            ((start.1 as i64) << 10) + ((slope as i64 * (col * 64 + 32 - start.0) as i64 + 32) >> 6)
        };
        // Only use the clipped blend when the antialiasing footprint
        // (1.5 px in either direction) actually needs the clip wrapper.
        let split = split && {
            let (lo, hi) = (intercept(left), intercept(right - 1));
            let top = ((start.1.min(end.1) >> 6) - 1).max(0);
            let bottom = (((start.1.max(end.1) + 63) >> 6) + 1).min(rows);
            lo.min(hi) < ((top as i64) << 16) + (3 << 15)
                || lo.max(hi) > ((bottom as i64) << 16) - (3 << 15)
        };
        for col in left..right {
            let base = col * 64;
            let length = (end.0.min(base + 64) - start.0.max(base)) as u32;
            let center = intercept(col) + 32768;
            let frac = ((center >> 8) & 255) as u32;
            for (row, amount) in [((center >> 16) - 1, 255 - frac), (center >> 16, frac)] {
                let (x, y) = orient((col, row as i32));
                self.blend(x, y, (amount * length) >> 6, slope == 0 || split);
            }
        }
    }
}

#[cold]
fn clip(a: &mut f32, u: &mut f32, b: &mut f32, v: &mut f32, max: f32) -> bool {
    if a.min(*b) > max || a.max(*b) < -1. {
        return false;
    }
    let delta = *b as f64 - *a as f64;
    let project = |t: f32| {
        if delta.abs() < 1. / 4096. {
            (*u + *v) * 0.5
        } else {
            (*u as f64 + (t as f64 - *a as f64) * (*v as f64 - *u as f64) / delta) as f32
        }
    };
    let x = a.clamp(-1., max);
    let y = b.clamp(-1., max);
    let start = if *a == x { *u } else { project(x) };
    if *b != y {
        *v = project(y)
    }
    *u = start;
    *a = x;
    *b = y;
    true
}

pub(super) fn ring(
    dt: &mut DrawTarget,
    frame: Frame,
    color: &SolidSource,
    width: f32,
    step: f64,
    vertex: impl Fn(f64) -> (f32, f32),
) {
    let mut pen = Pen::new(dt, frame, color, width);
    let start = vertex(0.0);
    let mut prev = start;
    let mut theta = step;
    while theta < std::f64::consts::TAU {
        let next = vertex(theta);
        pen.line(prev, next);
        prev = next;
        theta += step;
    }
    pen.line(prev, start);
    // p5 v1.2 appends the first vertex twice on CLOSE. Skia's round cap
    // on that zero-length final line extends left by half a unit disk's
    // area, and closing the path traces the extension in reverse.
    let cap = (start.0 - std::f32::consts::FRAC_PI_8, start.1);
    pen.line(start, cap);
    pen.line(cap, start);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blend one channel at a time, as in qqlrs 0.2.0.
    fn blend_by_channel(dst: u32, color: [u32; 4], coverage: u32, split: bool) -> u32 {
        let mut channels = dst.to_be_bytes();
        let s = coverage + 1;
        let a = color[0] * s;
        let d = if split {
            256 - (a >> 8)
        } else {
            let inv = 65535 - a;
            (inv + (inv >> 8)) >> 8
        };
        for (v, c) in channels.iter_mut().zip(color) {
            let src = c * s;
            let dest = *v as u32 * d;
            *v = if split {
                ((src >> 8) + (dest >> 8)) as u8
            } else {
                ((src + dest) >> 8) as u8
            };
        }
        u32::from_be_bytes(channels)
    }

    #[test]
    fn paired_blend_matches_single_channels() {
        let frame = Frame {
            width: 4,
            height: 4,
            left: 0,
            top: 0,
        };
        for width in [0.004, 0.1, 0.152, 0.5, 0.9, 1.0] {
            // The channels cover every combination of a color value and a canvas value.
            for value in 0..=255u8 {
                let color = SolidSource {
                    r: value,
                    g: 255 - value,
                    b: 255,
                    a: 255,
                };
                let mut dt = DrawTarget::new(4, 4);
                let pen = Pen::new(&mut dt, frame, &color, width);
                for under in 0..=255u8 {
                    let dst = u32::from_be_bytes([255, under, under, 255 - under]);
                    for coverage in [0, 1, 63, 64, 127, 128, 200, 254, 255] {
                        for split in [false, true] {
                            let mut pixel = dst;
                            pen.mix(&mut pixel, coverage, split);
                            assert_eq!(pixel, blend_by_channel(dst, pen.color, coverage, split));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn unclipped_segments_match_general_path() {
        let color = SolidSource {
            r: 30,
            g: 140,
            b: 220,
            a: 255,
        };
        let frame = Frame {
            width: 40,
            height: 40,
            left: 0,
            top: 0,
        };
        let draw = |fast: bool| {
            let mut dt = DrawTarget::new(40, 40);
            dt.clear(SolidSource {
                r: 210,
                g: 200,
                b: 190,
                a: 255,
            });
            let mut pen = Pen::new(&mut dt, frame, &color, 0.3);
            assert!(pen.whole);
            pen.whole = fast;
            let mut rng = crate::rand::Rng::from_seed(b"segments");
            for _ in 0..20_000 {
                let mut p = || rng.uniform(150.0, 2400.0) as i32;
                let from = (p(), p());
                let mut q = |v: i32| v + rng.uniform(-150.0, 150.0) as i32;
                let to = (q(from.0), q(from.1));
                pen.segment(from, to);
            }
            dt.into_vec()
        };
        assert_eq!(draw(true), draw(false));
    }

    #[test]
    fn chrome_fractional_coverage() {
        // Chrome 159, CPU Canvas2D. Repeated 0.152 px lines on #d2d2d2.
        // Sloped and horizontal segments use different rounding paths.
        for (dy, expected) in [(6, 232), (0, 220)] {
            let mut dt = DrawTarget::new(10, 10);
            dt.clear(SolidSource {
                r: 210,
                g: 210,
                b: 210,
                a: 255,
            });
            let frame = Frame {
                width: 10,
                height: 10,
                left: 0,
                top: 0,
            };
            let color = SolidSource {
                r: 240,
                g: 240,
                b: 240,
                a: 255,
            };
            let mut pen = Pen::new(&mut dt, frame, &color, 0.152);
            for _ in 0..25 {
                pen.segment((288, 288), (313, 288 + dy));
            }
            assert_eq!(
                dt.get_data()[44].to_be_bytes(),
                [255, expected, expected, expected]
            );
        }
    }

    #[test]
    fn clips_before_rounding_at_left_edge() {
        // QQL #20 used to differ only here, by one channel level.
        let seed =
            hex_literal::hex!("e5675377efd5416a7984780ac0cc5f835ecc8acc9739e3525e57ffff10c11315");
        let db = crate::color::ColorDb::from_bundle();
        let config = crate::config::Config::default();
        let data = crate::art::draw(&seed, &db, &config, 800, |_| {});
        assert_eq!(data.canvas.get_data()[17 * 800], 0xff2a466c);
    }

    #[test]
    fn chrome_canvas_edges_and_chunk_boundaries() {
        // Samples from the frozen 800 × 1000 JavaScript reference for QQL #5.
        let seed =
            hex_literal::hex!("d4151a376367a140315ed1b4e945dbc4cdbab509fd985a3615c5ffff10e2630c");
        let db = crate::color::ColorDb::from_bundle();
        let config = crate::config::Config {
            chunks: "2x2".parse().unwrap(),
            ..Default::default()
        };
        let data = crate::art::draw(&seed, &db, &config, 800, |_| {});
        for (offset, expected) in [
            (0, 0xffb0b4b7),
            (300, 0xffbac6c2),
            (799, 0xffeac29e),
            (400400, 0xffbea082),
            (320359, 0xfff1d09a),
            (799999, 0xffb49a94),
        ] {
            assert_eq!(
                data.canvas.get_data()[offset],
                expected,
                "at pixel {offset}"
            );
        }
    }
}
