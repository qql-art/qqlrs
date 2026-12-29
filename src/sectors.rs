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
    fn new(start: f64, stop: f64, n: usize) -> Self {
        let length = (stop - start) / n as f64;
        Indexer { start, length }
    }

    fn range(&self, center: f64, radius: f64, n: usize) -> Option<RangeInclusive<usize>> {
        let index = |v: f64| (((v - self.start) / self.length).floor() as usize).min(n - 1);
        let a = index(center - radius);
        let b = index(center + radius);
        // Wild scales can be negative. The original grid ignores an inverted
        // interval only if it crosses a *50x50* sector boundary (#102, #249).
        // Within that sector, search all the subdivisions it touches.
        let subdivisions = n / NUM_SECTORS;
        if a / subdivisions > b / subdivisions {
            None
        } else {
            Some(a.min(b)..=a.max(b))
        }
    }
}

/// A standalone grid owns its colliders. The renderer instead indexes its
/// existing points, subdividing each original sector four ways per axis.
pub struct Sectors(Grid<Collider, NUM_SECTORS>);
pub(crate) type PointGrid = Grid<u32, { NUM_SECTORS * 4 }>;

pub(crate) struct Grid<T, const N: usize> {
    fast_collisions: bool,
    ix: Indexer,
    iy: Indexer,
    cells: Vec<Vec<T>>,
    last_hit: Option<Collider>,
    negatives: Option<Vec<Vec<T>>>,
}

#[derive(Debug, Copy, Clone)]
pub struct Collider {
    pub position: (f64, f64),
    pub radius: f64,
}

impl Sectors {
    pub fn new(config: &Config, left: f64, right: f64, top: f64, bottom: f64) -> Self {
        Self(Grid::new(config, left, right, top, bottom))
    }

    /// Adds the collider if it does not overlap a previous one.
    pub fn test_and_add(&mut self, collider: Collider) -> bool {
        self.0.test_and_add(collider, collider, |c| c)
    }
}

impl<T: Copy, const N: usize> Grid<T, N> {
    pub(crate) fn new(config: &Config, left: f64, right: f64, top: f64, bottom: f64) -> Self {
        Self {
            fast_collisions: config.fast_collisions,
            ix: Indexer::new(left.min(right), left.max(right), N),
            iy: Indexer::new(top.min(bottom), top.max(bottom), N),
            cells: vec![Vec::new(); N * N],
            last_hit: None,
            negatives: None,
        }
    }

    pub(crate) fn test_and_add(
        &mut self,
        collider: Collider,
        entry: T,
        lookup: impl Fn(T) -> Collider,
    ) -> bool {
        // A flow line often hits the same circle repeatedly. Keep the quick
        // rejection to ordinary QQL coordinates and unambiguous overlaps.
        if N > NUM_SECTORS {
            if let Some(other) = self.last_hit {
                let dx = collider.position.0 - other.position.0;
                let dy = collider.position.1 - other.position.1;
                let radius = collider.radius + other.radius;
                if collider.radius >= 0.0
                    && other.radius >= 0.0
                    && dx * dx + dy * dy < radius * radius - 1.0
                {
                    return false;
                }
            }
        }
        let Some(affected) = self.affected(&collider) else {
            return true;
        };
        // Negative radii can accumulate by the thousands in one cell.
        // Check ordinary circles first. Two negative radii cannot collide.
        let search = |cells: &[Vec<T>]| {
            for i in affected.cells::<N>() {
                for &item in cells[i].iter().rev() {
                    let other = lookup(item);
                    if collides(self.fast_collisions, &collider, &other) {
                        return Some(other);
                    }
                }
            }
            None
        };
        if let Some(other) = search(&self.cells) {
            self.last_hit = Some(other);
            return false;
        }
        let target = if collider.radius < 0. {
            self.negatives
                .get_or_insert_with(|| vec![Vec::new(); N * N])
        } else {
            if self.negatives.as_deref().and_then(search).is_some() {
                return false;
            }
            &mut self.cells
        };
        for i in affected.cells::<N>() {
            target[i].push(entry);
        }
        true
    }

    fn affected(&self, collider: &Collider) -> Option<Affected> {
        Some(Affected {
            xs: self.ix.range(collider.position.0, collider.radius, N)?,
            ys: self.iy.range(collider.position.1, collider.radius, N)?,
        })
    }
}

struct Affected {
    xs: RangeInclusive<usize>,
    ys: RangeInclusive<usize>,
}
impl Affected {
    fn cells<const N: usize>(&self) -> impl Iterator<Item = usize> + '_ {
        self.xs
            .clone()
            .flat_map(move |x| self.ys.clone().map(move |y| x * N + y))
    }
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
            let Some(affected) = sectors.0.affected(&c) else {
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
    fn negative_radii_observe_original_sector_edges() {
        let mut grid = PointGrid::new(&Config::default(), 0.0, 200.0, 0.0, 200.0);
        let mut entries = Vec::new();
        let mut add = |x, radius| {
            let c = Collider {
                position: (x, 2.0),
                radius,
            };
            let ok = grid.test_and_add(c, entries.len() as u32, |i| entries[i as usize]);
            if ok {
                entries.push(c);
            }
            ok
        };
        // x=2 crosses a subdivision only. Both negative circles can be
        // inserted, then they prevent an overlapping positive circle.
        assert!(add(2.0, -0.25));
        assert!(add(2.0, -0.25));
        assert!(!add(2.0, 0.5));
        // x=4 crosses an original boundary. That circle affects no sectors.
        assert!(add(4.0, -0.25));
        assert!(add(4.0, 0.5));
        assert!(add(4.0, -0.125));
        assert!(!add(4.125, -0.0625));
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
            let mut grid = PointGrid::new(&config, -100.0, 2100.0, -125.0, 2625.0);
            let mut accepted = Vec::new();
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
                    assert_eq!(
                        grid.test_and_add(c, added as u32, |i| accepted[i as usize]),
                        expected,
                        "{c:?}"
                    );
                    if expected {
                        accepted.push(c);
                    }
                    added += expected as usize;
                    x += dx;
                    y += dy;
                }
            }
            assert!(added > 1_000 && added < 150_000, "{added} added");
        }
    }
}
