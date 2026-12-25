//! Where the vine grows: two thorny stems wound round the screen's edge, with
//! roses, buds, leaves and thorns. Worked out once per screen, in its own
//! pixels; the same screen always gets the same vine.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Flowers, leaves and thorns against the stem's own scale.
const SMALL: f64 = 0.54;

/// The pictures, in the order they lie in `sprites.png`.
const ROSE: u32 = 0;
const BUD: u32 = 3;
const LEAF: u32 = 5;
const THORN: u32 = 8;

/// Where a picture is held (fractions of it), and the part that isn't empty.
fn kind(picture: u32) -> ([f64; 2], [f64; 4]) {
    match picture {
        ROSE..BUD => ([0.5, 0.52], [0.16, 0.14, 0.85, 0.95]),
        BUD..LEAF => ([0.5, 0.925], [0.26, 0.16, 0.74, 0.95]),
        LEAF..THORN => ([0.37, 0.92], [0.28, 0.15, 0.71, 0.9]),
        _ => ([0.5, 0.816], [0.31, 0.02, 0.84, 0.82]),
    }
}

/// One picture on the vine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::win) struct Bit {
    pub picture: u32,
    /// The point it's held at (px), the picture's side (px), its turn.
    pub at: [f64; 2],
    pub size: f64,
    pub turn: f64,
    pub hold: [f64; 2],
    pub flip: bool,
    /// How far along the vine it opens, 0..1.
    pub along: f64,
    /// Its own swaying: how far (radians), how fast, from where.
    pub sway: f64,
    pub speed: f64,
    pub phase: f64,
    layer: u8,
}

impl Bit {
    /// How dark its shadow is.
    pub fn shade(&self) -> f64 {
        if self.picture >= THORN { 0.3 } else { 0.5 }
    }
}

/// One stem: points along its middle, with the direction there.
pub(in crate::win) struct Stem {
    pub points: Vec<([f64; 2], f64)>,
    /// Its picture's height (px) and how often that repeats round the screen.
    pub height: f64,
    pub laps: f64,
}

pub(in crate::win) struct Plan {
    /// Drawn in this order: `bits[..under]`, stem 1, stem 0, `bits[under..]`.
    pub stems: [Stem; 2],
    pub bits: Vec<Bit>,
    pub under: usize,
    /// How far a shadow falls to the right (px); twice that far down.
    pub drop: f64,
}

/// The vine's own unit: one pixel on a 1080-line screen.
pub(in crate::win) fn unit(size: (u32, u32)) -> f64 {
    (f64::from(size.0.min(size.1)) / 1080.0).max(0.62)
}

/// A small seeded random number generator (mulberry32), 0..1.
pub(in crate::win) struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    /// -k..k
    pub fn around(&mut self, k: f64) -> f64 {
        (self.next() - 0.5) * 2.0 * k
    }
    pub fn one_of(&mut self, first: u32, n: u32) -> u32 {
        first + ((self.next() * f64::from(n)) as u32).min(n - 1)
    }
}

/// A walk round the screen, `inset` px inside its edge with round corners,
/// wandering gently from side to side.
struct Route {
    inset: f64,
    corner: f64,
    w: f64,
    h: f64,
    /// Its whole length (px).
    long: f64,
    wander: f64,
    waves: [(f64, f64, f64); 3],
}

impl Route {
    fn new(size: (f64, f64), u: f64, inset: f64, wander: f64, seed: u32) -> Self {
        let mut r = Rng(seed);
        let corner = 60.0 * u;
        let (w, h) = (size.0 - 2.0 * inset, size.1 - 2.0 * inset);
        let long = 2.0 * (w + h) - 8.0 * corner + TAU * corner;
        // Whole waves only, so the end meets the start.
        let waves = [(330.0, 0.6), (145.0, 0.3), (74.0, 0.12)]
            .map(|(px, amp)| ((long / (px * u)).round(), amp, r.next() * TAU));
        Self {
            inset,
            corner,
            w,
            h,
            long,
            wander,
            waves,
        }
    }

    /// The place and direction `s` px along, without the wandering.
    fn flat(&self, s: f64) -> ([f64; 2], f64) {
        let (i, r) = (self.inset, self.corner);
        let (x1, y1) = (i + self.w, i + self.h);
        let sides = [
            ([i + r, i], 0.0, self.w),
            ([x1, i + r], FRAC_PI_2, self.h),
            ([x1 - r, y1], PI, self.w),
            ([i, y1 - r], PI + FRAC_PI_2, self.h),
        ];
        let mut s = s.rem_euclid(self.long);
        let bend = FRAC_PI_2 * r;
        for ([x, y], d, long) in sides {
            let long = long - 2.0 * r;
            let (sin, cos) = d.sin_cos();
            if s < long {
                return ([x + cos * s, y + sin * s], d);
            }
            s -= long;
            if s < bend {
                let a = s / r;
                let middle = [x + cos * long - sin * r, y + sin * long + cos * r];
                let (ps, pc) = (d - FRAC_PI_2 + a).sin_cos();
                return ([middle[0] + pc * r, middle[1] + ps * r], d + a);
            }
            s -= bend;
        }
        ([i + r, i], 0.0)
    }

    fn point(&self, s: f64) -> [f64; 2] {
        let ([x, y], a) = self.flat(s);
        let lap = TAU * s / self.long;
        let off: f64 = self
            .waves
            .iter()
            .map(|(n, amp, phase)| amp * (n * lap + phase).sin())
            .sum::<f64>()
            * self.wander;
        [x - a.sin() * off, y + a.cos() * off]
    }

    /// The place and direction `s` px along.
    fn at(&self, s: f64) -> ([f64; 2], f64) {
        let p = self.point(s);
        let q = self.point(s + 2.0);
        (p, (q[1] - p[1]).atan2(q[0] - p[0]))
    }

    fn stem(&self, u: f64, height: f64) -> Stem {
        let n = (self.long / (2.5 * u)).ceil() as usize;
        Stem {
            points: (0..=n)
                .map(|k| self.at(self.long * k as f64 / n as f64))
                .collect(),
            height,
            laps: (self.long / (height * 12.0)).round().max(1.0),
        }
    }
}

/// Everything on the vine, being put together.
struct Garden {
    r: Rng,
    bits: Vec<Bit>,
    u: f64,
}

struct New {
    picture: u32,
    size: f64,
    turn: f64,
    layer: u8,
    /// Pushed this far into the screen.
    push: f64,
    /// Opens with this place on the vine (px along) instead of its own.
    with: Option<f64>,
}

impl Garden {
    fn add(&mut self, route: &Route, s: f64, new: New) {
        let (p, _) = route.at(s);
        let (_, n) = route.flat(s);
        let sway = match new.picture {
            ROSE..BUD => 0.022,
            THORN.. => 0.0,
            _ => 0.05,
        };
        let phase = self.r.next() * TAU;
        let speed = 0.5 + self.r.next() * 0.5;
        self.bits.push(Bit {
            picture: new.picture,
            at: [p[0] - n.sin() * new.push, p[1] + n.cos() * new.push],
            size: new.size * self.u,
            turn: new.turn,
            hold: kind(new.picture).0,
            flip: self.r.next() < 0.5,
            along: new.with.unwrap_or(s) / route.long,
            sway,
            speed,
            phase,
            layer: new.layer,
        });
    }
}

/// The vine for a screen of this size.
pub(super) fn plan(size: (u32, u32)) -> Plan {
    let u = unit(size);
    let screen = (f64::from(size.0), f64::from(size.1));
    let main = Route::new(screen, u, 18.0 * u, 7.0 * u, 41);
    let side = Route::new(screen, u, 17.0 * u, 13.0 * u, 7);
    let mut g = Garden {
        r: Rng(19),
        bits: Vec::new(),
        u,
    };

    // Roses: uneven gaps. They keep facing up, tipped a little, each in a few
    // leaves.
    let n = (main.long / (430.0 * u)).round().max(7.0) as u32;
    let mut roses = Vec::new();
    for i in 0..n {
        let s = (f64::from(i) + 0.5 + g.r.around(0.27)) / f64::from(n) * main.long;
        roses.push(s);
        let big = i % 3 != 1;
        let size = if big { 168.0 } else { 128.0 } * SMALL * (1.0 + g.r.around(0.08));
        let turn = g.r.around(0.45);
        g.add(
            &main,
            s,
            New {
                picture: ROSE + (i * 2 + u32::from(i > 4)) % 3,
                size,
                turn,
                layer: 3,
                push: if big { 13.0 } else { 8.0 } * u,
                with: None,
            },
        );
        for d in [-1.0, 1.0] {
            if g.r.next() < 0.85 {
                let at = s + d * 34.0 * SMALL * u;
                let picture = g.r.one_of(LEAF, 3);
                let size = (104.0 + g.r.next() * 30.0) * SMALL;
                let turn = main.at(at).1 + d * (FRAC_PI_2 + 0.35) + g.r.around(0.5);
                g.add(
                    &main,
                    at,
                    New {
                        picture,
                        size,
                        turn,
                        layer: 1,
                        push: 0.0,
                        with: Some(s),
                    },
                );
            }
        }
    }

    // Leaves and buds in between, most of them pointing into the screen.
    let clear = |s: f64| {
        roses.iter().all(|q| {
            let e = (q - s).abs();
            e.min(main.long - e) > 62.0 * u
        })
    };
    let mut s = 40.0 * u;
    while s < main.long - 20.0 * u {
        if clear(s) {
            let inwards = if g.r.next() < 0.72 { PI } else { 0.0 };
            let along = main.flat(s).1 + inwards;
            let new = if g.r.next() < 0.36 {
                New {
                    picture: if g.r.next() < 0.6 { BUD } else { BUD + 1 },
                    size: (104.0 + g.r.next() * 26.0) * SMALL,
                    turn: along + g.r.around(0.55),
                    layer: 2,
                    push: 0.0,
                    with: None,
                }
            } else {
                New {
                    picture: g.r.one_of(LEAF, 3),
                    size: (84.0 + g.r.next() * 46.0) * SMALL,
                    turn: along + g.r.around(0.9),
                    layer: if g.r.next() < 0.5 { 1 } else { 2 },
                    push: 0.0,
                    with: None,
                }
            };
            g.add(&main, s, new);
        }
        s += (74.0 + g.r.next() * 100.0) * u;
    }

    // Thorns on both stems.
    for (route, gap, big) in [(&main, 38.0, 1.0), (&side, 50.0, 0.8)] {
        let mut s = 10.0 * u;
        while s < route.long {
            let inwards = if g.r.next() < 0.6 { PI } else { 0.0 };
            let new = New {
                picture: g.r.one_of(THORN, 3),
                size: (64.0 + g.r.next() * 30.0) * SMALL * big,
                turn: route.at(s).1 + inwards + g.r.around(0.42),
                layer: 0,
                push: 0.0,
                with: None,
            };
            g.add(route, s, new);
            s += gap * (0.55 + g.r.next()) * u;
        }
    }

    let mut bits = g.bits;
    bits.sort_by_key(|b| b.layer);
    Plan {
        stems: [main.stem(u, 27.0 * u), side.stem(u, 25.0 * u)],
        under: bits.partition_point(|b| b.layer < 2),
        bits,
        drop: 2.0 * u,
    }
}

impl Plan {
    /// How far into the screen anything of it reaches (px), shadows and
    /// swaying included: the glow's windows must be at least this deep.
    pub fn reach(&self, size: (u32, u32)) -> f64 {
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let deep = |x: f64, y: f64| x.min(w - x).min(y).min(h - y);
        let mut most: f64 = 0.0;
        for b in &self.bits {
            let part = kind(b.picture).1;
            for sway in [-b.sway, 0.0, b.sway] {
                let (sin, cos) = (b.turn + sway).sin_cos();
                for (i, j) in (0..=6).flat_map(|i| (0..=6).map(move |j| (i, j))) {
                    let f = |a: f64, b: f64, k: i32| a + (b - a) * f64::from(k) / 6.0;
                    let x = (f(part[0], part[2], i) - b.hold[0]) * b.size;
                    let x = if b.flip { -x } else { x };
                    let y = (f(part[1], part[3], j) - b.hold[1]) * b.size;
                    let at = [b.at[0] + x * cos - y * sin, b.at[1] + x * sin + y * cos];
                    most = most.max(deep(at[0], at[1]) + 2.0 * self.drop + 0.06 * b.size);
                }
            }
        }
        for s in &self.stems {
            for (p, _) in &s.points {
                most = most.max(deep(p[0], p[1]) + s.height / 2.0);
            }
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(u32, u32); 6] = [
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
        (3440, 1440),
        (1080, 1920),
        (1366, 768),
    ];

    #[test]
    fn stems_go_all_the_way_round_and_meet_themselves() {
        for size in SCREENS {
            for s in plan(size).stems {
                let (first, last) = (s.points[0].0, s.points.last().unwrap().0);
                assert!((first[0] - last[0]).hypot(first[1] - last[1]) < 0.01);
                // No jumps on the way, also not in the corners.
                let step = 2.5 * unit(size);
                for p in s.points.windows(2) {
                    let d = (p[0].0[0] - p[1].0[0]).hypot(p[0].0[1] - p[1].0[1]);
                    assert!(d < step * 1.6, "{size:?}: {d}");
                }
            }
        }
    }

    #[test]
    fn everything_sits_near_the_edge_and_stays_small() {
        for size in SCREENS {
            let (p, u) = (plan(size), unit(size));
            let reach = p.reach(size) / u;
            assert!((60.0..125.0).contains(&reach), "{size:?}: {reach}");
            for b in &p.bits {
                assert!(b.size < 120.0 * u, "{size:?}: {b:?}");
                assert!((-0.01..1.01).contains(&b.along));
            }
            assert!(p.bits.iter().filter(|b| b.picture < BUD).count() >= 7);
            assert!(p.under > 0 && p.under < p.bits.len());
        }
    }

    #[test]
    fn the_same_screen_gets_the_same_vine() {
        assert_eq!(plan((1920, 1080)).bits, plan((1920, 1080)).bits);
    }
}
