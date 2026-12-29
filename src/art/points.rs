//! Page accepted points so growing the layout never copies the entire image.
//! Each point keeps exact coordinates, two opaque RGB triples and a page-local
//! index into runs of shared attributes. HSB perturbations stay in f64 upstream.
use super::{Bullseye, Collider, Hsb, Point, SolidSource};

const PAGE_SIZE: usize = 1024;
type Color = [u8; 3];

fn rgb(hsb: Hsb) -> Color {
    let c = hsb.to_rgb().to_solid_source();
    [c.r, c.g, c.b]
}

struct Stored {
    position: (f64, f64),
    primary: Color,
    secondary: Color,
    run: u16,
}

#[derive(PartialEq)]
struct Run {
    radius: f64,
    scale: f64,
    bullseye: Bullseye,
}

struct Page {
    first_run: usize,
    points: Vec<Stored>,
}

#[derive(Default)]
pub(super) struct Storage {
    pages: Vec<Page>,
    runs: Vec<Run>,
    len: usize,
}

impl Storage {
    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn push(&mut self, point: Point, radius: f64) {
        let run = Run {
            radius,
            scale: point.scale,
            bullseye: point.bullseye,
        };
        if self.runs.last() != Some(&run) {
            self.runs.push(run);
        }
        let index = self.runs.len() - 1;
        if self.len % PAGE_SIZE == 0 {
            self.pages.push(Page {
                first_run: index,
                points: Vec::with_capacity(PAGE_SIZE),
            });
        }
        let page = self.pages.last_mut().unwrap();
        // At most one new run per point, even when a run spans two pages.
        page.points.push(Stored {
            position: point.position,
            primary: rgb(point.primary_color),
            secondary: rgb(point.secondary_color),
            run: (index - page.first_run).try_into().unwrap(),
        });
        self.len += 1;
    }

    fn get(&self, i: usize) -> (&Stored, &Run) {
        let page = &self.pages[i / PAGE_SIZE];
        let point = &page.points[i % PAGE_SIZE];
        (point, &self.runs[page.first_run + usize::from(point.run)])
    }

    pub(super) fn collider(&self, i: u32) -> Collider {
        let (point, run) = self.get(i as usize);
        Collider {
            position: point.position,
            radius: run.radius,
        }
    }

    pub(super) fn inflate(&mut self, minimum: f64) {
        for run in &mut self.runs {
            run.scale = run.scale.max(minimum);
        }
    }

    pub(super) fn slice(&self) -> Slice<'_> {
        Slice {
            storage: self,
            start: 0,
            end: self.len,
        }
    }
}

// Each tile replays the same range, including animation batches crossing pages.
#[derive(Clone, Copy)]
pub(super) struct Slice<'a> {
    storage: &'a Storage,
    start: usize,
    end: usize,
}
impl<'a> Slice<'a> {
    pub(super) fn split_at(self, n: usize) -> (Self, Self) {
        assert!(n <= self.end - self.start);
        let mid = self.start + n;
        (Self { end: mid, ..self }, Self { start: mid, ..self })
    }
    pub(super) fn iter(self) -> impl Iterator<Item = PaintPoint> + 'a {
        (self.start..self.end).map(move |i| {
            let (point, run) = self.storage.get(i);
            PaintPoint {
                position: point.position,
                scale: run.scale,
                bullseye: run.bullseye,
                primary_color: point.primary,
                secondary_color: point.secondary,
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct PaintPoint {
    pub position: (f64, f64),
    pub scale: f64,
    pub bullseye: Bullseye,
    pub primary_color: Color,
    pub secondary_color: Color,
}

impl PaintPoint {
    pub(super) fn recolor(&mut self, color: Hsb) {
        self.primary_color = rgb(color);
        self.secondary_color = self.primary_color;
    }
    pub(super) fn source(&self, band: usize) -> SolidSource {
        let [r, g, b] = if band % 2 == 0 {
            self.primary_color
        } else {
            self.secondary_color
        };
        SolidSource { r, g, b, a: 255 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append(points: &mut Storage, i: usize, n: f64) {
        points.push(
            Point {
                position: (i as f64, 0.125),
                scale: n,
                primary_color: Hsb(0.0, 100.0, 50.0),
                secondary_color: Hsb(240.0, 100.0, 100.0),
                bullseye: Bullseye {
                    density: 0.375,
                    rings: 3,
                },
            },
            n + 0.25,
        );
    }

    #[test]
    fn page_local_offsets_survive_more_than_u16_max_runs() {
        let mut points = Storage::default();
        let count = usize::from(u16::MAX) + 2 * PAGE_SIZE;
        for i in 0..count {
            append(&mut points, i, i as f64);
        }
        assert_eq!(points.runs.len(), count);
        // Start partway through a page and cross multiple pages, including
        // the boundary where an absolute u16 run index would wrap.
        let start = usize::from(u16::MAX) - PAGE_SIZE - 3;
        let (_, tail) = points.slice().split_at(start);
        assert_eq!(tail.iter().count(), count - start);
        for (i, point) in (start..count).zip(tail.iter()) {
            assert_eq!(point.scale, i as f64);
            assert_eq!(points.collider(i as u32).radius, i as f64 + 0.25);
        }
    }

    #[test]
    fn page_boundaries_preserve_runs_and_animation_slices() {
        assert_eq!(std::mem::size_of::<Stored>(), 24);
        let mut points = Storage::default();
        for i in 0..PAGE_SIZE * 3 {
            // Change every point on the first page, then share one run across
            // both page breaks.
            let n = i.min(PAGE_SIZE - 1) as f64;
            append(&mut points, i, n);
        }
        assert_eq!(points.runs.len(), PAGE_SIZE);
        let (_, tail) = points.slice().split_at(PAGE_SIZE - 1);
        let (batch, rest) = tail.split_at(PAGE_SIZE + 2);
        assert_eq!(rest.iter().count(), PAGE_SIZE - 1);
        for (i, point) in batch.iter().enumerate() {
            let index = PAGE_SIZE - 1 + i;
            assert_eq!(point.position, (index as f64, 0.125));
            assert_eq!(point.scale, (PAGE_SIZE - 1) as f64);
            assert_eq!(point.primary_color, [128, 0, 0]);
            assert_eq!(point.secondary_color, [0, 0, 255]);
            let c = points.collider(index as u32);
            assert_eq!(c.position, point.position);
            assert_eq!(c.radius, point.scale + 0.25);
        }
        points.inflate(0.5);
        assert_eq!(points.slice().iter().next().unwrap().scale, 0.5);
        assert_eq!(points.collider(0).radius, 0.25);
    }
}
