// Coverage math adapted for QQL's closed polylines from Skia (SkStroke,
// SkStrokerPriv, SkAnalyticEdge and SkScan_AAAPath). See LICENSE-SKIA.
// Copyright 2006, 2008, 2016 The Android Open Source Project
// Copyright (c) 2011 Google Inc. All rights reserved.
type Point = (f32, f32);
const ONE: i64 = 65536;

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
fn outlines(points: &[Point], radius: f32) -> (Vec<Point>, Vec<Point>) {
    if points.len() < 3 {
        return (vec![], vec![]);
    }
    let mut outer = Vec::with_capacity(points.len() + 1);
    let mut inner = Vec::with_capacity(points.len() + 1);
    let mut prev = points[0];
    let mut normals = None;
    for &p in points.iter().skip(1).chain(points.first()) {
        let d = (p.1 - prev.1, prev.0 - p.0);
        if d.0.abs().max(d.1.abs()) < 1. / 16384. {
            continue;
        }
        let n = scaled(d, 1.);
        if let Some((_, last)) = normals {
            join(&mut outer, &mut inner, prev, last, n, radius);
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
        join(&mut outer, &mut inner, prev, last, first, radius)
    }
    inner.reverse();
    (outer, inner)
}
fn join(a: &mut [Point], b: &mut Vec<Point>, v: Point, n: Point, m: Point, r: f32) {
    let dot = n.0 * m.0 + n.1 * m.1;
    if (1. - dot).abs() <= 1. / 4096. {
        return;
    }
    let mid = scaled((n.0 + m.0, n.1 + m.1), r / ((1. + dot) * 0.5).sqrt());
    *a.last_mut().unwrap() = offset(v, mid, 1.);
    b.push(v);
    b.push(offset(v, m, -r));
}

// X and slope use 16 fractional bits. Y is in quarter pixels.
#[derive(Clone, Copy)]
struct Edge {
    top: i32,
    bottom: i32,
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
    let snap = |(x, y): Point| (((x * 256.) as i64) << 8, ((y * 256.) as i32 + 32) >> 6);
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
        let rise = i64::from(bottom - top) * 16;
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
    ((base >> 11) * (base >> 11) * (dy >> 11) >> 8) & 255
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
            return ((lo + hi) >> 9) * full >> 8;
        }
        let inside = (2 * ONE - lo - hi) >> 9;
        return full
            - if full == 255 {
                inside
            } else {
                inside * full >> 8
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
        return ((hi * dy >> 16) * hi) >> 25;
    }
    if lo >= 0 {
        return full - triangle(ONE - lo, dy);
    }
    ((((hi - ONE) * dy >> 16) + (dy >> 1)) >> 8).clamp(0, full)
}
fn span(line: &mut [u8], base: i64, left: Edge, right: Edge, shift: u32) {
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
    for col in (l >> 16).max(base)..ceil(rr).min(base + line.len() as i64) {
        let x = col * ONE;
        let alpha = if l >> 16 == ceil(rr) - 1 {
            let v = (r + rr - l - ll) >> 9;
            if full == 255 {
                v
            } else {
                v * full >> 8
            }
        } else {
            full - outside(l - x, ll - x, left.dy, full, overlap)
                - outside(x + ONE - rr, x + ONE - r, right.dy, full, overlap)
        };
        let slot = &mut line[(col - base) as usize];
        *slot = slot.saturating_add(alpha.clamp(0, 255) as u8);
    }
}
pub(super) fn coverage(points: &[Point], width: f32, mut emit: impl FnMut(i32, i32, u8)) {
    let (a, b) = outlines(points, width * 0.5);
    if a.is_empty() {
        return;
    }
    // Small paths use a byte mask. Larger paths use runs that snap coverage
    // near transparent or opaque to the endpoint before compositing.
    let mut xmin = f32::INFINITY;
    let mut xmax = f32::NEG_INFINITY;
    let mut ymin = f32::INFINITY;
    let mut ymax = f32::NEG_INFINITY;
    for &(x, y) in a.iter().chain(&b) {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    let width = (xmax.ceil() - xmin.floor()) as i64;
    let height = (ymax.ceil() - ymin.floor()) as i64;
    let mask = width <= 32 && ((width + 3) & !3) * height <= 1024;
    let mut all = Vec::with_capacity(a.len() + b.len());
    edges(&a, &mut all);
    edges(&b, &mut all);
    if all.is_empty() {
        return;
    }
    all.sort_by_key(|e| (e.top, e.x, e.dx));
    let mut y = all[0].top;
    let l = all.iter().map(|e| e.x >> 16).min().unwrap() - 2;
    let r = all.iter().map(|e| ceil(e.x)).max().unwrap() + 2;
    let mut buf = vec![0u8; (r - l) as usize];
    let mut active = Vec::<Edge>::new();
    let mut pending = all.as_slice();
    while !pending.is_empty() || !active.is_empty() {
        while pending.first().is_some_and(|e| e.top == y) {
            active.push(pending[0]);
            pending = &pending[1..]
        }
        active.sort_by_key(|e| (e.x, e.dx));
        let mut next = (y | 3) + 1;
        if let Some(e) = pending.first() {
            next = next.min(e.top)
        }
        for e in &active {
            next = next.min(e.bottom)
        }
        if next - y == 3 {
            next = y + 1
        }
        // Each step integrates a whole, half or quarter pixel of height.
        let shift = 2 - (next - y).trailing_zeros();
        // Fill using nonzero winding. The reversed inner contour opens the hole.
        let mut winding = 0;
        let mut start = None;
        for e in &mut active {
            if winding == 0 {
                start = Some(*e)
            }
            winding += e.winding;
            if winding == 0 {
                span(&mut buf, l, start.unwrap(), *e, shift)
            }
            e.x += e.dx >> shift;
        }
        active.retain(|e| e.bottom > next);
        if next % 4 == 0 || active.is_empty() && pending.is_empty() {
            for (i, alpha) in buf.iter_mut().enumerate() {
                let mut v = *alpha;
                if !mask {
                    if v < 8 {
                        v = 0
                    } else if v > 247 {
                        v = 255
                    }
                }
                if v > 0 {
                    emit(l as i32 + i as i32, y >> 2, v)
                }
                *alpha = 0;
            }
        }
        y = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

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
            coverage(&points, 1.274, |x, y, v| {
                total += u32::from(v);
                if y == 127 {
                    center.push((x, v))
                }
            });
            assert_eq!(center, row);
            assert_eq!(total, expected);
        }
    }
}
