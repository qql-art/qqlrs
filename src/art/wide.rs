// Coverage math adapted for QQL's closed polylines from Skia (SkStroke,
// SkStrokerPriv, SkAnalyticEdge and SkScan_AAAPath). See LICENSE-SKIA.
// Copyright 2006, 2008, 2016 The Android Open Source Project
// Copyright (c) 2011 Google Inc. All rights reserved.
use std::ops::Range;

type Point = (f32, f32);
const ONE: i64 = 65536;

// Canvas's default miter limit, measured in half-widths from a vertex.
// Keep the early viewport rejection and the generated outline in agreement.
pub(super) const MITER_LIMIT: f32 = 10.0;

fn offset(p: Point, n: Point, k: f32) -> Point {
    (p.0 + n.0 * k, p.1 + n.1 * k)
}
fn scaled(p: Point, r: f32) -> Point {
    let length = ((p.0 as f64).powi(2) + (p.1 as f64).powi(2)).sqrt();
    let k = (r as f64 / length) as f32;
    (p.0 * k, p.1 * k)
}

// QQL walks ellipses clockwise. The outer join is a miter. The inner
// contour goes through the vertex on sharp turns to prevent gaps.
fn outlines(points: &[Point], radius: f32, outer: &mut Vec<Point>, inner: &mut Vec<Point>) {
    outer.clear();
    inner.clear();
    if points.len() < 3 {
        return;
    }
    let mut prev = points[0];
    let mut normals = None;
    for &p in points.iter().skip(1).chain(points.first()) {
        let d = (p.1 - prev.1, prev.0 - p.0);
        if d.0.abs().max(d.1.abs()) < 1. / 16384. {
            continue;
        }
        let n = scaled(d, 1.);
        if let Some((_, last)) = normals {
            join(outer, inner, prev, last, n, radius);
        } else {
            normals = Some((n, n));
            outer.push(offset(prev, n, radius));
            inner.push(offset(prev, n, -radius));
        }
        outer.push(offset(p, n, radius));
        inner.push(offset(p, n, -radius));
        normals.as_mut().unwrap().1 = n;
        prev = p;
    }
    if let Some((first, last)) = normals {
        join(outer, inner, prev, last, first, radius)
    }
    inner.reverse();
}
fn join(a: &mut Vec<Point>, b: &mut Vec<Point>, v: Point, n: Point, m: Point, r: f32) {
    let dot = n.0 * m.0 + n.1 * m.1;
    if (1. - dot).abs() <= 1. / 4096. {
        return;
    }
    let cos_half = ((1. + dot) * 0.5).sqrt();
    if cos_half >= MITER_LIMIT.recip() {
        let mid = scaled((n.0 + m.0, n.1 + m.1), r / cos_half);
        *a.last_mut().unwrap() = offset(v, mid, 1.);
    } else {
        // Bevel instead of extending an unbounded miter at a sharp turn.
        a.push(offset(v, m, r));
    }
    b.push(v);
    b.push(offset(v, m, -r));
}

// X and slope use 16 fractional bits. Y is in quarter pixels.
#[derive(Clone, Copy)]
struct Edge {
    top: i64,
    bottom: i64,
    x: i64,
    dx: i64,
    dy: i64,
    winding: i32,
}
// Use the same truncated reciprocal as the CPU rasterizer for small deltas.
fn ratio(a: i64, b: i64) -> i64 {
    if (8..1024).contains(&b.abs()) && a.abs() < 4096 {
        (a * ((1 << 22) / b)) >> 6
    } else {
        (a << 16) / b
    }
}
fn edges(path: &[Point], out: &mut Vec<Edge>) {
    // A small viewport can be millions of pixels down the virtual canvas.
    // Keep global coordinates wide through snapping and quarter-row stepping.
    let snap = |(x, y): Point| (((x * 256.) as i64) << 8, ((y * 256.) as i64 + 32) >> 6);
    let mut last = snap(*path.last().unwrap());
    for &p in path {
        let next = snap(p);
        let ((x, top), (end, bottom), winding) = if last.1 < next.1 {
            (last, next, 1)
        } else {
            (next, last, -1)
        };
        last = next;
        if top == bottom {
            continue;
        }
        let run = (end - x) >> 10;
        let rise = (bottom - top) * 16;
        let dx = ratio(run, rise);
        let dy = if dx == 0 {
            i32::MAX as i64
        } else if dx.abs() < 1024 {
            (1 << 22) / dx.abs()
        } else {
            ratio(rise, run).abs()
        };
        // Merging vertical runs also prevents unnecessary subdivisions on the opposite edge.
        if dx == 0 {
            if let Some(last) = out
                .last_mut()
                .filter(|e| e.dx == 0 && e.x == x && e.winding == winding)
            {
                if bottom == last.top {
                    last.top = top;
                    continue;
                }
                if top == last.bottom {
                    last.bottom = bottom;
                    continue;
                }
            }
        }
        out.push(Edge {
            top,
            bottom,
            x,
            dx,
            dy,
            winding,
        });
    }
}
fn ceil(v: i64) -> i64 {
    (v + ONE - 1) >> 16
}
fn triangle(base: i64, dy: i64) -> i64 {
    (((base >> 11) * (base >> 11) * (dy >> 11)) >> 8) & 255
}

// Area excluded by a sloped edge, measured from the left of a pixel.
// Reflect the right hand edge to reuse the same integration.
fn outside(lo: i64, hi: i64, dy: i64, full: i64, overlap: bool) -> i64 {
    if lo >= ONE {
        return full;
    }
    if hi <= 0 {
        return 0;
    }
    let n = ceil(hi) - (lo >> 16);
    if n == 1 {
        if overlap {
            return (((lo + hi) >> 9) * full) >> 8;
        }
        let inside = (2 * ONE - lo - hi) >> 9;
        return full
            - if full == 255 {
                inside
            } else {
                (inside * full) >> 8
            };
    }
    if n == 2 {
        return if lo >= 0 {
            full - triangle(ONE - lo, dy)
        } else {
            triangle(hi, dy)
        };
    }
    if hi <= ONE {
        return (((hi * dy) >> 16) * hi) >> 25;
    }
    if lo >= 0 {
        return full - triangle(ONE - lo, dy);
    }
    (((((hi - ONE) * dy) >> 16) + (dy >> 1)) >> 8).clamp(0, full)
}
#[derive(Default, Clone, Copy)]
struct Coverage {
    alpha: u8,
    // Full-height, two-pixel edge spans use Canvas's direct interpolation.
    pair: bool,
}

// Quarter-row spans can overlap. Accumulate first, then composite each pixel
// once. Keeping a range on each side of the ring skips the transparent hole.
// A span crossing the midpoint belongs to the left range in its entirety.
struct Row<'a> {
    line: &'a mut [Coverage],
    base: i64,
    touched: [Range<usize>; 2],
}
impl Row<'_> {
    fn span(&mut self, left: Edge, right: Edge, shift: u32) {
        let base = self.base;
        let line = &mut self.line;
        let (mut l, mut r) = (left.x, right.x);
        let mut ll = l + (left.dx >> shift);
        let mut rr = r + (right.dx >> shift);
        if ll > rr {
            ll = (l.max(rr) + r.min(ll)) / 2;
            rr = ll
        }
        if l == r && ll == rr {
            return;
        }
        if l > ll {
            std::mem::swap(&mut l, &mut ll)
        }
        if r > rr {
            std::mem::swap(&mut r, &mut rr)
        }
        let full = (256 >> shift).min(255);
        let overlap = ceil(ll) > r >> 16;
        let from = (l >> 16).max(base);
        let to = ceil(rr).min(base + line.len() as i64);
        if from >= to {
            return;
        }
        let lo = (from - base) as usize;
        let hi = (to - base) as usize;
        let range = &mut self.touched[usize::from(lo >= line.len() / 2)];
        range.start = range.start.min(lo);
        range.end = range.end.max(hi);
        let direct = shift == 0 && !overlap;
        let left_pair = direct && ceil(ll) - (l >> 16) == 2;
        let right_pair = direct && ceil(rr) - (r >> 16) == 2;
        for (col, slot) in (from..to).zip(&mut line[lo..hi]) {
            let x = col * ONE;
            // Both sloped edges are outside this pixel for the whole step.
            let alpha = if ll <= x && x + ONE <= r {
                full
            } else if l >> 16 == ceil(rr) - 1 {
                let v = (r + rr - l - ll) >> 9;
                if full == 255 {
                    v
                } else {
                    (v * full) >> 8
                }
            } else {
                full - outside(l - x, ll - x, left.dy, full, overlap)
                    - outside(x + ONE - rr, x + ONE - r, right.dy, full, overlap)
            };
            slot.alpha = slot.alpha.saturating_add(alpha.clamp(0, 255) as u8);
            slot.pair = (left_pair && x < ll) || (right_pair && x + ONE > r);
        }
    }

    fn flush(
        &mut self,
        y: i32,
        mask: bool,
        full_row: bool,
        emit: &mut impl FnMut(i32, i32, u8, bool),
    ) {
        // Avoid visiting the same pixel twice if the ranges meet near a pole.
        self.touched[1].start = self.touched[1].start.max(self.touched[0].end);
        for range in &mut self.touched {
            for i in range.clone() {
                let Coverage { alpha: mut v, pair } = std::mem::take(&mut self.line[i]);
                // Only accumulated runs snap near-transparent or opaque values.
                if !mask && !full_row {
                    if v < 8 {
                        continue;
                    }
                    if v > 247 {
                        v = 255;
                    }
                }
                if v > 0 {
                    emit(self.base as i32 + i as i32, y, v, pair && !mask);
                }
            }
            *range = self.line.len()..0;
        }
    }
}

pub(super) struct Clip {
    pub x: Range<i32>,
    pub y: Range<i32>,
}

// Scratch storage belongs to one chunk and is reused for every stroke.
#[derive(Default)]
pub(super) struct Rasterizer {
    pub points: Vec<Point>,
    outer: Vec<Point>,
    inner: Vec<Point>,
    edges: Vec<Edge>,
    active: Vec<Edge>,
    line: Vec<Coverage>,
}

impl Rasterizer {
    pub(super) fn coverage(
        &mut self,
        width: f32,
        clip: Clip,
        mut emit: impl FnMut(i32, i32, u8, bool),
    ) {
        let (a, b) = (&mut self.outer, &mut self.inner);
        outlines(&self.points, width * 0.5, a, b);
        if a.is_empty() {
            return;
        }
        // Small paths use a byte mask. Larger paths use runs that snap coverage
        // near transparent or opaque to the endpoint before compositing.
        let mut xmin = f32::INFINITY;
        let mut xmax = f32::NEG_INFINITY;
        let mut ymin = f32::INFINITY;
        let mut ymax = f32::NEG_INFINITY;
        for &(x, y) in a.iter().chain(b.iter()) {
            xmin = xmin.min(x);
            xmax = xmax.max(x);
            ymin = ymin.min(y);
            ymax = ymax.max(y);
            // A wider path can never use the small mask.
            if xmax.ceil() - xmin.floor() > 32.0 {
                break;
            }
        }
        let width = (xmax.ceil() - xmin.floor()) as i64;
        let height = (ymax.ceil() - ymin.floor()) as i64;
        let mask = width <= 32 && ((width + 3) & !3) * height <= 1024;
        let all = &mut self.edges;
        all.clear();
        edges(a, all);
        edges(b, all);
        if all.is_empty() {
            return;
        }
        // Measure the original contour before culling edges. X bounds and
        // the mask threshold must agree in every chunk.
        let mut l = i64::MAX;
        let mut r = i64::MIN;
        let top = i64::from(clip.y.start) * 4;
        let bottom = i64::from(clip.y.end) * 4;
        let mut first = top;
        let mut outside = false;
        for edge in all.iter() {
            l = l.min(edge.x);
            r = r.max(edge.x);
            if edge.bottom > top {
                first = first.min(edge.top);
            }
            outside |= edge.bottom <= top || edge.top >= bottom;
        }
        let l = (l >> 16) - 2;
        let r = ceil(r) + 2;
        let l = l.max(i64::from(clip.x.start));
        let r = r.min(i64::from(clip.x.end));
        if r <= l {
            return;
        }
        if outside {
            // An edge crossing the top must advance from its original Y.
            // Keep every intervening endpoint because each one can split
            // that advance into differently rounded quarter-pixel steps.
            all.retain(|e| e.bottom > first && e.top < bottom);
            if all.is_empty() {
                return;
            }
        }
        // Sort ties by X and slope just once when they enter the active list.
        all.sort_by_key(|e| e.top);
        let mut y = all[0].top;
        let len = (r - l) as usize;
        if self.line.len() < len {
            self.line.resize(len, Coverage::default());
        }
        let mut row = Row {
            line: &mut self.line[..len],
            base: l,
            touched: [len..0, len..0],
        };
        let active = &mut self.active;
        active.clear();
        let mut pending = all.as_slice();
        while y < bottom && (!pending.is_empty() || !active.is_empty()) {
            while pending.first().is_some_and(|e| e.top == y) {
                active.push(pending[0]);
                pending = &pending[1..]
            }
            active.sort_by_key(|e| (e.x, e.dx));
            let mut next = (y | 3) + 1;
            if let Some(e) = pending.first() {
                next = next.min(e.top)
            }
            for e in active.iter() {
                next = next.min(e.bottom)
            }
            // Skia checks newly inserted edges for a crossing one pixel
            // ahead. Split at the next quarter row even if the segment ends
            // before the predicted crossing. This affects the entire row.
            let crosses = |pair: &[Edge]| {
                let (a, b) = (&pair[0], &pair[1]);
                (a.top == y || b.top == y) && a.x + a.dx > b.x + b.dx
            };
            if next - y == 3 || (next - y > 1 && active.windows(2).any(crosses)) {
                next = y + 1
            }
            // Each step integrates a whole, half or quarter pixel of height.
            let shift = 2 - (next - y).trailing_zeros();
            // Fill using nonzero winding. The reversed inner contour opens the hole.
            let mut winding = 0;
            let mut start = None;
            for e in active.iter_mut() {
                if winding == 0 {
                    start = Some(*e)
                }
                winding += e.winding;
                // Keep advancing above the clip. Rounding each partial step is
                // observable even when the first visible pixel is much later.
                if winding == 0 && y >= top {
                    row.span(start.unwrap(), *e, shift)
                }
                e.x += e.dx >> shift;
            }
            active.retain(|e| e.bottom > next);
            if next % 4 == 0 || active.is_empty() && pending.is_empty() {
                row.flush((y >> 2) as i32, mask, shift == 0, &mut emit);
            }
            y = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn near_reversal_bevels_instead_of_extending_the_miter() {
        let mut outer = vec![(1., 0.)];
        let mut inner = Vec::new();
        join(&mut outer, &mut inner, (0., 0.), (1., 0.), (-1., 0.), 1.);
        assert_eq!(outer, [(1., 0.), (-1., 0.)]);
    }

    #[test]
    fn tiled_coverage_matches_full_rows() {
        let mut raster = Rasterizer::default();
        for (radius, width) in [(120.7, 2.3), (4.1, 1.4), (50.6, 18.0), (2.3, 7.2)] {
            raster.points = (0..173)
                .map(|i| {
                    let t = i as f64 * TAU / 173.;
                    (
                        (93.36 + radius * t.cos()) as f32,
                        (118.19 + radius * 1.03 * t.sin()) as f32,
                    )
                })
                .collect();
            let mut whole = vec![0; 256 * 256];
            raster.coverage(
                width,
                Clip {
                    x: -200..400,
                    y: -200..400,
                },
                |x, y, v, _| {
                    if (0..256).contains(&x) && (0..256).contains(&y) {
                        whole[(y * 256 + x) as usize] = v;
                    }
                },
            );
            let mut tiles = vec![0; 256 * 256];
            for x in [0..13, 13..152, 152..256] {
                for y in [0..52, 52..99, 99..256] {
                    raster.coverage(
                        width,
                        Clip {
                            x: x.clone(),
                            y: y.clone(),
                        },
                        |i, j, v, _| {
                            assert!(x.contains(&i) && y.contains(&j));
                            let slot = &mut tiles[(j * 256 + i) as usize];
                            assert_eq!(*slot, 0);
                            *slot = v;
                        },
                    );
                }
            }
            assert!(whole == tiles, "radius {radius}, width {width}");
        }
    }

    #[test]
    fn print_edges_match_chrome() {
        // CPU Canvas2D, #5773bb over #e5bcba. The first pixel needs a
        // quarter-row split, the second a directly blended two-pixel edge.
        use crate::art::hairline::{Frame, Pen};
        use raqote::{DrawTarget, SolidSource};
        for (radius, x, y, expected) in [(53.41, 142, 178, 0xff7a85ba), (75.41, 63, 86, 0xff5a74ba)]
        {
            let mut r = Rasterizer::default();
            let mut t: f64 = 0.;
            while t < TAU {
                r.points.push((
                    (126.783 + radius * t.cos()) as f32,
                    (127.423 + radius * 1.005 * t.sin()) as f32,
                ));
                t += TAU / (radius * TAU / 4.8);
            }
            let mut dt = DrawTarget::new(1, 1);
            dt.get_data_mut()[0] = 0xffe5bcba;
            let frame = Frame {
                width: 256,
                height: 256,
                left: x,
                top: y,
            };
            let color = SolidSource {
                r: 87,
                g: 115,
                b: 187,
                a: 255,
            };
            let mut pen = Pen::new(&mut dt, frame, &color, 1.);
            r.coverage(
                1.274,
                Clip {
                    x: x..x + 1,
                    y: y..y + 1,
                },
                |x, y, v, pair| pen.wide(x, y, v, pair),
            );
            assert_eq!(dt.get_data()[0], expected);
        }
    }

    #[test]
    fn chrome_ellipse_coverage() {
        // Alpha sums and center scanlines from white on black in CPU Canvas2D.
        // Exercise both the small mask and the run-based rasterizer.
        for (radius, expected, row) in [
            (3.16, 6383, [(123, 254), (124, 71), (129, 184), (130, 143)]),
            (
                20.16,
                41132,
                [(106, 255), (107, 64), (146, 179), (147, 144)],
            ),
            (
                100.41,
                205092,
                [(25, 68), (26, 255), (226, 113), (227, 211)],
            ),
        ] {
            let mut points = vec![];
            let mut t: f64 = 0.;
            while t < TAU {
                points.push((
                    (126.783 + radius * t.cos()) as f32,
                    (127.423 + radius * 1.005 * t.sin()) as f32,
                ));
                t += TAU / (radius * TAU / 0.4);
            }
            let mut total = 0u32;
            let mut center = vec![];
            let mut raster = Rasterizer {
                points,
                ..Default::default()
            };
            raster.coverage(
                1.274,
                Clip {
                    x: 0..256,
                    y: 0..256,
                },
                |x, y, v, _| {
                    total += u32::from(v);
                    if y == 127 {
                        center.push((x, v))
                    }
                },
            );
            assert_eq!(center, row);
            assert_eq!(total, expected);
        }
    }

    // Exercise many subpixel positions, eccentricities, joins, and clip
    // boundaries with a deterministic sequence independent of QQL's RNG.
    #[test]
    fn clipped_ellipses_match_full_coverage() {
        let mut seed: u64 = 7;
        let mut rand = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) as u32 as f64) / (u32::MAX as f64)
        };
        let mut r = Rasterizer::default();
        for i in 0..5000 {
            let w = 1. + rand() * 20.;
            let radius = 0.03 + rand().powi(3) * 300.;
            let rx = radius;
            let ry = radius * (0.97 + rand() * 0.06);
            let (x, y) = (rand() * 412. - 78., rand() * 412. - 78.);
            let step = TAU / (8. + radius * (0.2 + rand() * 4.));
            let mut t: f64 = 0.;
            r.points.clear();
            while t < TAU {
                r.points
                    .push(((x + t.cos() * rx) as f32, (y + t.sin() * ry) as f32));
                t += step;
            }
            let startx = (rand() * 200.) as i32 - 50;
            let starty = (rand() * 200.) as i32 - 50;
            let endx = startx + 1 + (rand() * 350.) as i32;
            let endy = starty + 1 + (rand() * 350.) as i32;
            let clip = Clip {
                x: startx..endx,
                y: starty..endy,
            };
            let mut full = vec![];
            let mut clipped = vec![];
            r.coverage(
                w as f32,
                Clip {
                    x: -512..1024,
                    y: -512..1024,
                },
                |x, y, a, pair| {
                    if clip.x.contains(&x) && clip.y.contains(&y) {
                        full.push((x, y, a, pair))
                    }
                },
            );
            r.coverage(w as f32, clip, |x, y, a, pair| {
                clipped.push((x, y, a, pair))
            });
            assert!(
                full == clipped,
                "{i} {radius} {w} {:?} {:?}",
                full.len(),
                clipped.len()
            );
        }
    }
}
