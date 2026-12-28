use std::ops::RangeInclusive;

use crate::{
    config::Config,
    math::{dist, dist_lower_bound, dist_upper_bound},
};

const NUM_SECTORS: usize = 50;

struct Indexer {
    start: f64,
    length: f64,
}

impl Indexer {
    pub fn new(start: f64, stop: f64) -> Self {
        let length = (stop - start) / NUM_SECTORS as f64;
        Indexer { start, length }
    }

    pub fn index(&self, value: f64) -> usize {
        let index = f64::floor((value - self.start) / self.length) as usize;
        index.clamp(0, NUM_SECTORS - 1)
    }
}

pub struct Sectors {
    fast_collisions: bool,
    ix: Indexer,
    iy: Indexer,
    sectors: Box<[[Sector; NUM_SECTORS]; NUM_SECTORS]>,
    /// The collider that was in the way last time, tried first next time.
    last_hit: Option<Collider>,
    use_shortcuts: bool,
}

#[derive(Debug, Copy, Clone)]
pub struct Collider {
    pub position: (f64, f64),
    pub radius: f64,
}

const LANES: usize = 8;

/// Rounded copies of a few colliders, to test them all at once.
#[derive(Debug, Clone)]
struct Block {
    x: [f32; LANES],
    y: [f32; LANES],
    radius: [f32; LANES],
}

/// Colliders of one grid cell. A quick `f32` test with room for rounding picks the few that may be in
/// the way, and only those get the real test.
#[derive(Debug, Clone)]
struct Sector {
    all: Vec<Collider>,
    blocks: Vec<Block>,
}

impl Sector {
    const fn new() -> Self {
        Sector {
            all: Vec::new(),
            blocks: Vec::new(),
        }
    }

    fn push(&mut self, c: Collider) {
        let k = self.all.len() % LANES;
        if k == 0 {
            self.blocks.push(Block {
                x: [0.0; LANES],
                y: [0.0; LANES],
                radius: [f32::NEG_INFINITY; LANES], // never close
            });
        }
        let block = self.blocks.last_mut().unwrap();
        block.x[k] = c.position.0 as f32;
        block.y[k] = c.position.1 as f32;
        block.radius[k] = c.radius as f32;
        self.all.push(c);
    }

    #[inline]
    fn find(&self, fast_collisions: bool, c: &Collider) -> Option<Collider> {
        // Positions reach a few thousand, so `f32` is off by less than 0.001 and `ROOM` is ample.
        const ROOM: f32 = 0.05;
        let (x, y) = (c.position.0 as f32, c.position.1 as f32);
        let radius = c.radius as f32 + ROOM;
        for (b, block) in self.blocks.iter().enumerate() {
            let mut close = [0u32; LANES];
            let mut any = 0;
            for k in 0..LANES {
                let (dx, dy, r) = (block.x[k] - x, block.y[k] - y, block.radius[k] + radius);
                close[k] = (r >= 0.0) as u32 & (dx * dx + dy * dy <= r * r) as u32;
                any |= close[k];
            }
            if any == 0 {
                continue;
            }
            for k in 0..LANES {
                if close[k] != 0 {
                    let other = &self.all[b * LANES + k];
                    if collides(fast_collisions, c, other) {
                        return Some(*other);
                    }
                }
            }
        }
        None
    }
}

impl Sectors {
    pub fn new(config: &Config, left: f64, right: f64, top: f64, bottom: f64) -> Self {
        let ix = Indexer::new(f64::min(left, right), f64::max(left, right));
        let iy = Indexer::new(f64::min(top, bottom), f64::max(top, bottom));
        let sectors = {
            const EMPTY_SECTOR: Sector = Sector::new();
            let vec_of_arrays = vec![[EMPTY_SECTOR; NUM_SECTORS]; NUM_SECTORS];
            let slice_of_arrays = vec_of_arrays.into_boxed_slice();
            slice_of_arrays.try_into().unwrap()
        };
        Sectors {
            fast_collisions: config.fast_collisions,
            ix,
            iy,
            sectors,
            last_hit: None,
            use_shortcuts: true,
        }
    }

    /// Tests whether the given collider can be included in this sector grid without any
    /// collisions, and adds it if it can. Returns whether the collider was added.
    pub fn test_and_add(&mut self, collider: Collider) -> bool {
        // QQL uses small virtual coordinates, but callers can supply arbitrary
        // values. Beyond this range f32 rounding can exceed ROOM. Once a large
        // collider enters the grid, later queries must also use the exact path.
        const LIMIT: f64 = 4096.0;
        self.use_shortcuts &= collider.position.0.abs() <= LIMIT
            && collider.position.1.abs() <= LIMIT
            && collider.radius.abs() <= LIMIT;
        if let Some(other) = self.last_hit.filter(|_| self.use_shortcuts) {
            // Neighbors on a flow line mostly run into the same collider. With this much overlap the two
            // also share a sector, and rounding cannot change the answer.
            let (dx, dy) = (
                collider.position.0 - other.position.0,
                collider.position.1 - other.position.1,
            );
            let radius = collider.radius + other.radius;
            if collider.radius >= 0.0
                && other.radius >= 0.0
                && dx * dx + dy * dy < radius * radius - 1.0
            {
                return false;
            }
        }
        let Some(affected) = self.affected(&collider) else {
            // Colliders affecting no sectors never collide and don't need to be added to anything.
            // We can't actually iterate over this because colliders with very negative radii can
            // have `y_max > y_min` and thus panic in the slice dereference.
            return true;
        };
        let fast_collisions = self.fast_collisions;
        let use_shortcuts = self.use_shortcuts;
        let mut hit = None;
        'search: for sector in self.sectors(&affected) {
            hit = if use_shortcuts {
                sector.find(fast_collisions, &collider)
            } else {
                sector
                    .all
                    .iter()
                    .copied()
                    .find(|other| collides(fast_collisions, &collider, other))
            };
            if hit.is_some() {
                break 'search;
            }
        }
        if hit.is_some() {
            self.last_hit = hit;
            return false;
        }
        // OK: no collisions.
        for sector in self.sectors(&affected) {
            sector.push(collider);
        }
        true
    }

    /// Precondition: `collider.radius` must be non-negative.
    fn affected(&self, collider: &Collider) -> Option<Affected> {
        let x_min = self.ix.index(collider.position.0 - collider.radius);
        let x_max = self.ix.index(collider.position.0 + collider.radius);
        if x_min > x_max {
            return None;
        }

        let y_min = self.iy.index(collider.position.1 - collider.radius);
        let y_max = self.iy.index(collider.position.1 + collider.radius);
        if y_min > y_max {
            return None;
        }

        Some(Affected {
            xs: x_min..=x_max,
            ys: y_min..=y_max,
        })
    }

    fn sectors(&mut self, affected: &Affected) -> impl Iterator<Item = &mut Sector> {
        let (x_min, x_max) = (*affected.xs.start(), *affected.xs.end());
        let (y_min, y_max) = (*affected.ys.start(), *affected.ys.end());
        self.sectors[x_min..=x_max]
            .iter_mut()
            .flat_map(move |row| row[y_min..=y_max].iter_mut())
    }
}

/// Invariant: only constructed with `xs` and `ys` as well-formed ranges (i.e., that won't panic on
/// slicing).
#[derive(Debug)]
struct Affected {
    xs: RangeInclusive<usize>,
    ys: RangeInclusive<usize>,
}

fn collides(fast_collisions: bool, c1: &Collider, c2: &Collider) -> bool {
    if fast_collisions {
        collides_fast(c1, c2)
    } else {
        collides_dist(c1, c2)
    }
}

fn collides_fast(c1: &Collider, c2: &Collider) -> bool {
    let (x1, y1) = c1.position;
    let (x2, y2) = c2.position;
    let radius = c1.radius + c2.radius;
    if radius < 0.0 {
        return false;
    }
    let dx = x1 - x2;
    let dy = y1 - y2;
    dx * dx + dy * dy <= radius * radius
}

fn collides_dist(c1: &Collider, c2: &Collider) -> bool {
    let p1 = c1.position;
    let p2 = c2.position;
    let radius = c1.radius + c2.radius;
    if dist_lower_bound(p1, p2) > radius {
        return false;
    }
    if dist_upper_bound(p1, p2) <= radius {
        return true;
    }
    dist(p1, p2) <= radius
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The search without any shortcut, as in qqlrs 0.2.0.
    struct Plain {
        fast_collisions: bool,
        cells: Vec<Vec<Collider>>,
    }

    impl Plain {
        fn test_and_add(&mut self, sectors: &Sectors, c: Collider) -> bool {
            let Some(affected) = sectors.affected(&c) else {
                return true;
            };
            let cells: Vec<usize> = affected
                .xs
                .flat_map(|x| affected.ys.clone().map(move |y| x * NUM_SECTORS + y))
                .collect();
            let hit = |k: &usize| {
                self.cells[*k]
                    .iter()
                    .any(|other| collides(self.fast_collisions, &c, other))
            };
            if cells.iter().any(hit) {
                return false;
            }
            for k in cells {
                self.cells[k].push(c);
            }
            true
        }
    }

    #[test]
    fn large_coordinates_do_not_hide_overlaps() {
        for fast_collisions in [false, true] {
            let config = Config {
                fast_collisions,
                ..Default::default()
            };
            let mut sectors = Sectors::new(&config, 99_999_900.0, 100_000_100.0, -100.0, 100.0);
            let circle = |x| Collider {
                position: (x, 0.0),
                radius: 1.0,
            };
            // These centers round to f32 values eight units apart.
            assert!(sectors.test_and_add(circle(100_000_003.9)));
            assert!(!sectors.test_and_add(circle(100_000_004.1)));
            assert!(sectors.test_and_add(circle(100_000_007.0)));
        }
    }

    #[test]
    fn shortcuts_do_not_change_collisions() {
        for fast_collisions in [false, true] {
            let config = Config {
                fast_collisions,
                ..Default::default()
            };
            let mut sectors = Sectors::new(&config, -100.0, 2100.0, -125.0, 2625.0);
            let mut plain = Plain {
                fast_collisions,
                cells: vec![Vec::new(); NUM_SECTORS * NUM_SECTORS],
            };
            let mut rng = crate::rand::Rng::from_seed(b"sectors");
            let mut added = 0;
            for _ in 0..2_000 {
                // Short walks like flow lines, some of them outside the grid, with a few negative radii.
                let (mut x, mut y) = (rng.uniform(-300.0, 2300.0), rng.uniform(-300.0, 2800.0));
                let (dx, dy) = (rng.uniform(-4.0, 4.0), rng.uniform(-4.0, 4.0));
                let radius = *rng.wc(&[(3.0, 6), (12.5, 4), (60.0, 1), (-2.0, 1), (-90.0, 1)]);
                for _ in 0..100 {
                    let c = Collider {
                        position: (x, y),
                        radius,
                    };
                    let expected = plain.test_and_add(&sectors, c);
                    assert_eq!(sectors.test_and_add(c), expected, "{c:?}");
                    added += expected as usize;
                    x += dx;
                    y += dy;
                }
            }
            assert!(added > 1_000 && added < 150_000, "{added} added");
        }
    }
}
