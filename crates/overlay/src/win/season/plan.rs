//! Where everything hangs: a pine garland with ornaments (Christmas), or bare
//! branches with pumpkins (Halloween). Worked out once per screen, in its own
//! pixels; the same screen always gets the same one.
//!
//! The top edge stays very thin and the sides start small, so tab titles and a
//! window's own buttons can be read. The big pieces stand on the taskbar.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::super::vine::{Rng, unit};
use super::Kind;

/// The pictures, in the order they lie in the season's sheet.
mod xmas {
    pub const SPRIG: u32 = 0;
    pub const BALL: u32 = 4;
    pub const BELL: u32 = 8;
    pub const CONE: u32 = 9;
    pub const BOW: u32 = 10;
    pub const HOLLY: u32 = 11;
    pub const COUNT: u32 = 13;
}
mod hallow {
    pub const PUMPKIN: u32 = 0;
    pub const LIT: u32 = 3;
    pub const TWIG: u32 = 6;
    pub const OAK: u32 = 9;
    pub const SPIDER: u32 = 11;
    pub const WEB: u32 = 12;
    pub const BAT: u32 = 13;
    pub const COUNT: u32 = 21;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::win) enum Season {
    Christmas,
    Halloween,
}

impl Season {
    /// How many pictures its sheet holds.
    pub fn pictures(self) -> u32 {
        match self {
            Self::Christmas => xmas::COUNT,
            Self::Halloween => hallow::COUNT,
        }
    }

    /// Where a picture is held (fractions of it), and the part that isn't empty.
    fn picture(self, n: u32) -> ([f64; 2], [f64; 4]) {
        match self {
            Self::Christmas => match n {
                xmas::SPRIG..xmas::BALL => ([0.5, 0.89], [0.2, 0.03, 0.8, 0.89]),
                xmas::BALL..xmas::BELL => ([0.5, 0.035], [0.11, 0.02, 0.89, 0.95]),
                xmas::BELL => ([0.5, 0.09], [0.09, 0.07, 0.91, 0.91]),
                xmas::CONE => ([0.5, 0.09], [0.21, 0.08, 0.8, 0.98]),
                xmas::BOW => ([0.5, 0.34], [0.02, 0.04, 0.98, 0.88]),
                _ => ([0.5, 0.58], [0.06, 0.1, 0.98, 0.69]),
            },
            Self::Halloween => match n {
                hallow::PUMPKIN..hallow::TWIG => ([0.5, 0.79], [0.12, 0.07, 0.88, 0.85]),
                hallow::TWIG..hallow::OAK => ([0.5, 0.87], [0.07, 0.23, 0.81, 0.89]),
                hallow::OAK..hallow::SPIDER => ([0.5, 0.88], [0.27, 0.11, 0.8, 0.89]),
                hallow::SPIDER => ([0.5, 0.73], [0.18, 0.0, 0.82, 0.85]),
                hallow::WEB => ([0.0, 0.0], [0.0, 0.0, 0.91, 0.85]),
                _ => ([0.5, 0.5], [0.04, 0.27, 0.96, 0.73]),
            },
        }
    }
}

/// Where a pumpkin is held when it hangs: by its stem.
const BY_THE_STEM: [f64; 2] = [0.545, 0.15];
/// This far from the edge (units) the glow round a candle has faded out; the
/// same number is in `season.wgsl`.
const HALO_END: f64 = 112.0;
/// How far a hanging thing swings (radians).
const SWING: f64 = 0.105;
/// Flakes fall this near the edge (units), also in `season.wgsl`.
const SNOW: f64 = 95.0;

/// One thing to draw, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::win) struct Thing {
    pub kind: Kind,
    pub picture: u32,
    /// The point it's held at (px), the picture's side (px), its turn.
    pub at: [f64; 2],
    pub size: f64,
    pub turn: f64,
    pub hold: [f64; 2],
    pub flip: bool,
    /// How far along the walk it opens, 0..1.
    pub along: f64,
    /// Its own swaying (radians), and where in its movement it starts.
    pub sway: f64,
    pub phase: f64,
    /// The string it hangs on (px); 0 = it doesn't hang.
    pub string: f64,
    /// What else its kind needs, see `season.wgsl`.
    pub more: [f64; 4],
    layer: u8,
}

/// A branch: points along its middle, with the direction and height there.
pub(in crate::win) struct Branch {
    pub points: Vec<([f64; 2], f64, f64)>,
    /// How often its picture repeats round the screen.
    pub laps: f64,
}

/// One bat and the way it flies.
pub(in crate::win) struct Bat {
    route: Route,
    from: f64,
    n: f64,
    size: f64,
}

pub(in crate::win) struct Plan {
    pub season: Season,
    /// Under everything, in this order.
    pub branches: Vec<Branch>,
    pub things: Vec<Thing>,
    pub bats: Vec<Bat>,
    /// One pixel on a 1080-line screen.
    pub unit: f64,
    /// Where things stand: the taskbar's top edge (px from the top).
    floor: f64,
}

/// A walk round the screen: `inset` px inside its edge (`up` at the top) with
/// round corners, wandering gently from side to side.
struct Route {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    corner: f64,
    /// Its whole length (px).
    long: f64,
    wander: f64,
    /// Above this it wanders only half as far.
    calm: f64,
    waves: [(f64, f64, f64); 2],
}

/// How a walk goes, in units.
struct Way {
    inset: f64,
    up: f64,
    wander: f64,
    corner: f64,
    seed: u32,
}

/// A place on a walk.
#[derive(Clone, Copy)]
struct Spot {
    x: f64,
    y: f64,
    /// The way it goes there, with and without the wandering.
    turn: f64,
    flat: f64,
}

impl Spot {
    fn side(&self) -> bool {
        self.flat.sin().abs() > 0.5
    }
}

impl Route {
    fn new(size: (f64, f64), u: f64, way: &Way) -> Self {
        let mut r = Rng(way.seed);
        let corner = way.corner * u;
        let (x0, y0) = (way.inset * u, way.up * u);
        let (x1, y1) = (size.0 - x0, size.1 - x0);
        let long = 2.0 * (x1 - x0 + y1 - y0) - 8.0 * corner + TAU * corner;
        // Whole waves only, so the end meets the start.
        let waves = [(260.0, 0.65), (110.0, 0.35)]
            .map(|(px, amp)| ((long / (px * u)).round(), amp, r.next() * TAU));
        Self {
            x0,
            y0,
            x1,
            y1,
            corner,
            long,
            wander: way.wander * u,
            calm: size.1 * 0.05,
            waves,
        }
    }

    /// The place and direction `s` px along, without the wandering.
    fn flat(&self, s: f64) -> ([f64; 2], f64) {
        let r = self.corner;
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        let sides = [
            ([self.x0 + r, self.y0], 0.0, w),
            ([self.x1, self.y0 + r], FRAC_PI_2, h),
            ([self.x1 - r, self.y1], PI, w),
            ([self.x0, self.y1 - r], -FRAC_PI_2, h),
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
        ([self.x0 + r, self.y0], 0.0)
    }

    fn point(&self, s: f64) -> [f64; 2] {
        let ([x, y], a) = self.flat(s);
        let lap = TAU * s / self.long;
        let off: f64 = self
            .waves
            .iter()
            .map(|(n, amp, phase)| amp * (n * lap + phase).sin())
            .sum::<f64>()
            * self.wander
            * if y < self.calm { 0.5 } else { 1.0 };
        [x - a.sin() * off, y + a.cos() * off]
    }

    fn at(&self, s: f64) -> Spot {
        let p = self.point(s);
        let q = self.point(s + 2.0);
        Spot {
            x: p[0],
            y: p[1],
            turn: (q[1] - p[1]).atan2(q[0] - p[0]),
            flat: self.flat(s).1,
        }
    }

    /// How far along (0..1) it passes nearest to a place.
    fn nearest(&self, x: f64, y: f64) -> f64 {
        let far = |k: &u32| {
            let p = self.point(f64::from(*k) / 240.0 * self.long);
            (p[0] - x).powi(2) + (p[1] - y).powi(2)
        };
        let k = (0..240).min_by(|a, b| far(a).total_cmp(&far(b)));
        f64::from(k.unwrap_or(0)) / 240.0
    }

    /// The branch along it, thinner where a window's buttons are.
    fn branch(&self, u: f64, height: f64) -> Branch {
        let n = (self.long / (2.5 * u)).ceil() as usize;
        let point = |k: usize| {
            let p = self.at(self.long * k as f64 / n as f64);
            let thin = 0.5 + 0.5 * ((p.y - 40.0 * u) / (120.0 * u)).clamp(0.0, 1.0);
            ([p.x, p.y], p.turn, height * thin)
        };
        Branch {
            points: (0..=n).map(point).collect(),
            laps: (self.long / (height * 12.0)).round().max(1.0),
        }
    }
}

/// Everything on one screen, being put together.
struct Garden {
    season: Season,
    u: f64,
    w: f64,
    h: f64,
    floor: f64,
    /// For the layout; `phase` only says where a movement starts.
    r: Rng,
    phase: Rng,
    main: Route,
    things: Vec<Thing>,
}

/// Something on the garland. Sizes in units.
struct New {
    picture: u32,
    x: f64,
    y: f64,
    size: f64,
    turn: f64,
    layer: u8,
}

impl Garden {
    fn top(&self, p: &Spot) -> bool {
        p.y < self.h * 0.1 && !p.side()
    }

    /// Down the sides things start small, so the window's own buttons in the
    /// corners stay free.
    fn ramp(&self, p: &Spot, least: f64) -> f64 {
        least + (1.0 - least) * ((p.y - 40.0 * self.u) / (90.0 * self.u)).clamp(0.0, 1.0)
    }

    fn thing(&mut self, kind: Kind, new: &New) -> Thing {
        Thing {
            kind,
            picture: new.picture,
            at: [new.x, new.y],
            size: new.size * self.u,
            turn: new.turn,
            hold: self.season.picture(new.picture).0,
            flip: false,
            along: self.main.nearest(new.x, new.y),
            sway: 0.0,
            phase: self.phase.next() * TAU,
            string: 0.0,
            more: [0.0; 4],
            layer: new.layer,
        }
    }

    /// Adds a picture right after its shadow, and a pumpkin's candle.
    fn put(&mut self, t: Thing, shade: f64) {
        let candle = self.season == Season::Halloween && t.picture < hallow::LIT;
        if candle {
            self.things.push(Thing {
                kind: Kind::Halo,
                ..t
            });
        }
        self.things.push(Thing {
            kind: Kind::Shadow,
            more: [shade, 0.0, 0.0, 0.0],
            ..t
        });
        self.things.push(t);
        if candle {
            self.things.push(Thing {
                kind: Kind::Light,
                picture: t.picture + hallow::LIT,
                ..t
            });
        }
    }

    /// Hangs on a short string, straight down.
    fn hang(&mut self, picture: u32, x: f64, y: f64, size: f64, string: f64) {
        let new = New {
            picture,
            x,
            y,
            size,
            turn: 0.0,
            layer: 3,
        };
        let mut t = self.thing(Kind::Picture, &new);
        t.string = string * self.u;
        let mut color = [0.851, 0.643, 0.255];
        if self.season == Season::Halloween {
            t.hold = BY_THE_STEM;
            color = [0.29, 0.227, 0.2];
        }
        let wide = (0.9 * self.u).max(0.9);
        self.things.push(Thing {
            kind: Kind::Thread,
            more: [color[0], color[1], color[2], wide],
            ..t
        });
        self.put(t, 0.42);
    }

    fn sit(&mut self, new: &New) {
        let t = self.thing(Kind::Picture, new);
        self.put(t, 0.42);
    }
}

/// A screen, for the plan.
#[derive(Clone, Copy, Debug)]
pub(in crate::win) struct Screen {
    pub size: (u32, u32),
    pub scale: f64,
    /// How much of its lower edge the taskbar takes (px).
    pub bar: u32,
}

/// The garland for a screen.
pub(in crate::win) fn plan(season: Season, screen: Screen) -> Plan {
    let u = unit(screen.size);
    let (w, h) = (f64::from(screen.size.0), f64::from(screen.size.1));
    let floor = h - (f64::from(screen.bar) - 2.0).max(4.0);
    let (way, seed) = match season {
        Season::Christmas => (
            Way {
                inset: 4.0,
                up: -3.0,
                wander: 2.5,
                corner: 14.0,
                seed: 3,
            },
            12,
        ),
        Season::Halloween => (
            Way {
                inset: 7.0,
                up: 4.0,
                wander: 5.0,
                corner: 14.0,
                seed: 41,
            },
            31,
        ),
    };
    let mut g = Garden {
        season,
        u,
        w,
        h,
        floor,
        r: Rng(seed),
        phase: Rng(5),
        main: Route::new((w, h), u, &way),
        things: Vec::new(),
    };
    // Two small ones beside the resting notch (200 px wide, with room for the
    // drops at its sides).
    let notch = 146.0 * screen.scale + 14.0 * u;
    let (branches, bats) = match season {
        Season::Christmas => {
            christmas(&mut g, notch);
            (Vec::new(), Vec::new())
        }
        Season::Halloween => halloween(&mut g, notch),
    };
    let mut things = g.things;
    things.sort_by_key(|t| t.layer);
    Plan {
        season,
        branches,
        things,
        bats,
        unit: u,
        floor,
    }
}

fn christmas(g: &mut Garden, notch: f64) {
    use xmas::*;
    let (u, w, h, floor) = (g.u, g.w, g.h, g.floor);
    // Pine sprigs lie over each other like shingles, all pointing the way it
    // grows.
    let (mut s, mut i) = (0.0, 0);
    while s < g.main.long {
        let p = g.main.at(s);
        let big = if g.top(&p) {
            0.56
        } else if p.side() {
            1.12 * g.ramp(&p, 0.46)
        } else {
            1.08
        };
        let picture = g.r.one_of(SPRIG, 4);
        let size = (54.0 + g.r.next() * 14.0) * big;
        let lean = if i % 2 == 1 { 0.42 } else { -0.34 };
        let new = New {
            picture,
            x: p.x,
            y: p.y,
            size,
            turn: p.turn + FRAC_PI_2 + lean + g.r.around(0.2),
            layer: 0,
        };
        let mut t = g.thing(Kind::Picture, &new);
        t.flip = g.r.next() < 0.5;
        t.along = s / g.main.long;
        g.put(t, 0.3);
        s += (13.0 + g.r.next() * 5.0) * big * u;
        i += 1;
    }

    // A string of small lights.
    let way = Way {
        inset: 9.0,
        up: 5.0,
        wander: 5.0,
        corner: 14.0,
        seed: 29,
    };
    let wire = Route::new((w, h), u, &way);
    let (mut s, mut i) = (0.0, 0u32);
    while s < wire.long {
        let p = wire.at(s);
        let big = if g.top(&p) { 0.8 } else { 1.0 } + g.r.around(0.15);
        // Four groups take turns; every other one flashes less on the beat.
        let group = f64::from(i % 4);
        let phase = group * 1.57 + p.x / u * 0.002;
        let new = New {
            picture: 0,
            x: p.x,
            y: p.y,
            size: 30.0,
            turn: 0.0,
            layer: 2,
        };
        let mut t = g.thing(Kind::Lamp, &new);
        t.hold = [0.5, 0.5];
        t.along = s / wire.long;
        t.phase = phase;
        t.more = [big, if i % 2 == 1 { 0.5 } else { 1.0 }, 0.0, 0.0];
        g.things.push(t);
        s += (26.0 + g.r.next() * 8.0) * u;
        i += 1;
    }

    g.hang(BALL, w / 2.0 - notch, 6.0 * u, 20.0, 4.0);
    g.hang(BALL + 1, w / 2.0 + notch, 6.0 * u, 20.0, 4.0);
    // The sides carry the bigger ones.
    for (f, picture, size, string) in [
        (0.17, BALL, 40.0, 12.0),
        (0.285, BELL, 38.0, 8.0),
        (0.42, BALL + 1, 34.0, 16.0),
        (0.545, CONE, 46.0, 6.0),
        (0.66, BALL + 3, 44.0, 12.0),
        (0.775, BALL + 2, 34.0, 8.0),
    ] {
        g.hang(picture, 19.0 * u, h * f, size, string);
    }
    for (f, picture, size, string) in [
        (0.15, BALL + 1, 36.0, 10.0),
        (0.255, CONE, 44.0, 6.0),
        (0.39, BALL + 3, 42.0, 14.0),
        (0.515, BALL + 2, 38.0, 8.0),
        (0.63, BELL, 40.0, 10.0),
        (0.755, BALL, 40.0, 12.0),
    ] {
        g.hang(picture, w - 19.0 * u, h * f, size, string);
    }
    for (x, f, turn) in [
        (16.0 * u, 0.355, 1.4),
        (16.0 * u, 0.72, 1.4),
        (w - 16.0 * u, 0.325, -1.4),
        (w - 16.0 * u, 0.69, -1.4),
    ] {
        g.sit(&New {
            picture: HOLLY,
            x,
            y: h * f,
            size: 56.0,
            turn,
            layer: 3,
        });
    }
    // The bottom corners: a bow with holly.
    for d in [1.0, -1.0] {
        let x = |q: f64| if d > 0.0 { q * u } else { w - q * u };
        let new = New {
            picture: HOLLY + 1,
            x: x(58.0),
            y: floor - 14.0 * u,
            size: 62.0,
            turn: d * 0.05,
            layer: 3,
        };
        let mut t = g.thing(Kind::Picture, &new);
        t.flip = d < 0.0;
        g.put(t, 0.42);
        g.sit(&New {
            picture: BOW,
            x: x(36.0),
            y: floor - 50.0 * u,
            size: 78.0,
            turn: d * 0.12,
            layer: 5,
        });
    }
    // Along the bottom, for when the taskbar is hidden.
    for (f, picture, size, up) in [
        (0.17, HOLLY, 54.0, 14.0),
        (0.33, HOLLY + 1, 54.0, 14.0),
        (0.5, BOW, 52.0, 24.0),
        (0.67, HOLLY + 1, 54.0, 14.0),
        (0.83, HOLLY, 54.0, 14.0),
    ] {
        let turn = g.r.around(0.12);
        g.sit(&New {
            picture,
            x: w * f,
            y: h - up * u,
            size,
            turn,
            layer: 3,
        });
    }
    for (f, n) in [
        (0.1, 1),
        (0.25, 0),
        (0.41, 2),
        (0.59, 1),
        (0.75, 0),
        (0.9, 2),
    ] {
        let turn = g.r.around(0.5);
        g.sit(&New {
            picture: BALL + n,
            x: w * f,
            y: h - 30.0 * u,
            size: 30.0,
            turn,
            layer: 3,
        });
    }

    // A little snow near the edge. Each flake falls whole screens per round of
    // the clock, so nothing jumps when that starts over.
    for i in 0..110u32 {
        let mut r = Rng(i * 77 + 5);
        let (x, y) = (r.next(), r.next());
        let radius = (0.6 + r.next() * 1.5) * u.max(1.0);
        let falls = (14.0 + r.next() * 22.0) / 1080.0 * super::ROUND;
        g.things.push(Thing {
            kind: Kind::Flake,
            picture: 0,
            at: [x, y],
            size: radius,
            turn: 0.0,
            hold: [0.5, 0.5],
            flip: false,
            along: 0.0,
            sway: 0.0,
            phase: r.next() * 6.0,
            string: 0.0,
            more: [falls.round() / super::ROUND, 0.0, 0.0, 0.0],
            layer: 9,
        });
    }
}

fn halloween(g: &mut Garden, notch: f64) -> (Vec<Branch>, Vec<Bat>) {
    use hallow::*;
    let (u, w, h, floor) = (g.u, g.w, g.h, g.floor);
    let way = Way {
        inset: 7.0,
        up: 4.0,
        wander: 7.0,
        corner: 14.0,
        seed: 9,
    };
    let second = Route::new((w, h), u, &way);
    let branches = vec![g.main.branch(u, 40.0 * u), second.branch(u, 36.0 * u)];

    // Bare twigs on both branches.
    for on_second in [false, true] {
        let long = if on_second { second.long } else { g.main.long };
        let mut s = 20.0 * u;
        while s < long {
            let p = if on_second { &second } else { &g.main }.at(s);
            let big = if g.top(&p) {
                0.4
            } else if p.side() {
                g.ramp(&p, 0.3)
            } else {
                0.85
            };
            let picture = g.r.one_of(TWIG, 3);
            let size = (66.0 + g.r.next() * 26.0) * big;
            let new = New {
                picture,
                x: p.x,
                y: p.y,
                size,
                turn: p.flat + PI + g.r.around(0.95),
                layer: 0,
            };
            let mut t = g.thing(Kind::Picture, &new);
            t.along = s / long;
            t.flip = g.r.next() < 0.5;
            g.put(t, 0.3);
            s += (40.0 + g.r.next() * 46.0) * u;
        }
    }

    // A cobweb in the left corner. The right one stays free: the buttons that
    // close a window are there.
    let web = New {
        picture: WEB,
        x: 0.0,
        y: 0.0,
        size: 90.0,
        turn: 0.0,
        layer: 1,
    };
    let mut t = g.thing(Kind::Picture, &web);
    t.along = 0.0;
    g.things.push(t);

    // Eyes in the gaps between the pumpkins.
    let mut eyes = Vec::new();
    for (x, f, color) in [
        (27.0 * u, 0.315, [1.0, 0.824, 0.239]),
        (27.0 * u, 0.545, [0.714, 1.0, 0.29]),
        (w - 27.0 * u, 0.39, [1.0, 0.541, 0.165]),
        (w - 27.0 * u, 0.595, [1.0, 0.824, 0.239]),
    ] {
        let new = New {
            picture: 0,
            x,
            y: h * f,
            size: 24.0,
            turn: 0.0,
            layer: 1,
        };
        let mut t = g.thing(Kind::Eyes, &new);
        t.hold = [0.5, 0.5];
        t.phase = g.r.next() * TAU;
        t.more = [color[0], color[1], color[2], 0.0];
        eyes.push(t.at);
        g.things.push(t);
    }

    // The last leaves.
    let mut s = 60.0 * u;
    while s < g.main.long {
        let p = g.main.at(s);
        let by_eyes = eyes
            .iter()
            .any(|e| (e[0] - p.x).hypot(e[1] - p.y) < 50.0 * u);
        if !(g.top(&p) || (p.side() && p.y < 130.0 * u) || by_eyes) {
            let picture = g.r.one_of(OAK, 2);
            let size = 40.0 + g.r.next() * 15.0;
            let inwards = if g.r.next() < 0.75 { PI } else { 0.0 };
            let new = New {
                picture,
                x: p.x,
                y: p.y,
                size,
                turn: p.flat + inwards + g.r.around(1.0),
                layer: 1,
            };
            let mut t = g.thing(Kind::Picture, &new);
            t.along = s / g.main.long;
            t.phase = g.r.next() * TAU;
            t.sway = 0.07;
            t.flip = g.r.next() < 0.5;
            g.put(t, 0.42);
        }
        s += (70.0 + g.r.next() * 110.0) * u;
    }

    // Lanterns: tiny ones beside the notch, bigger down the sides, big ones in
    // the bottom corners looking over the taskbar.
    g.hang(PUMPKIN, w / 2.0 - notch, 7.0 * u, 30.0, 4.0);
    g.hang(PUMPKIN + 1, w / 2.0 + notch, 7.0 * u, 30.0, 4.0);
    for (x, f, n, size, string) in [
        (26.0 * u, 0.2, 1, 54.0, 12.0),
        (26.0 * u, 0.41, 2, 48.0, 16.0),
        (26.0 * u, 0.62, 0, 56.0, 10.0),
        (w - 26.0 * u, 0.27, 0, 54.0, 12.0),
        (w - 26.0 * u, 0.48, 1, 52.0, 10.0),
        (w - 26.0 * u, 0.67, 2, 50.0, 14.0),
    ] {
        g.hang(PUMPKIN + n, x, h * f, size, string);
    }
    let low = h - 6.0 * u;
    for (x, y, n, size, turn, layer) in [
        (46.0 * u, floor, 0, 112.0, 0.05, 5),
        (114.0 * u, floor, 2, 74.0, -0.06, 4),
        (w - 47.0 * u, floor, 1, 110.0, -0.05, 5),
        (w - 115.0 * u, floor, 0, 74.0, 0.07, 4),
        (w * 0.27, low, 2, 62.0, 0.04, 3),
        (w * 0.5, low, 1, 70.0, -0.05, 3),
        (w * 0.72, low, 0, 62.0, 0.06, 3),
    ] {
        g.sit(&New {
            picture: PUMPKIN + n,
            x,
            y,
            size,
            turn,
            layer,
        });
    }

    // A spider on its thread.
    let new = New {
        picture: SPIDER,
        x: w - 58.0 * u,
        y: 6.0 * u,
        size: 44.0,
        turn: PI,
        layer: 6,
    };
    let mut t = g.thing(Kind::Spider, &new);
    t.along = 0.36;
    let wide = (0.8 * u).max(0.8);
    g.things.push(Thing {
        kind: Kind::Silk,
        more: [0.812, 0.776, 0.902, wide],
        ..t
    });
    g.things.push(t);

    // Bats up and down the sides, spread out so there's always one about.
    let mut bats = Vec::new();
    for (i, from) in [0.35, 0.55, 0.75, 0.95, 0.15].into_iter().enumerate() {
        let n = (i % 3) as f64;
        let way = Way {
            inset: 40.0 + n * 9.0,
            up: 40.0 + n * 9.0,
            wander: 12.0,
            corner: 70.0,
            seed: 50 + i as u32,
        };
        let size = (25.0 - n * 4.0) * 2.24;
        let new = New {
            picture: BAT,
            x: 0.0,
            y: 0.0,
            size,
            turn: 0.0,
            layer: 9,
        };
        let mut t = g.thing(Kind::Bat, &new);
        t.along = 0.0;
        t.phase = i as f64 * 1.7;
        t.more = [i as f64, 0.0, 0.0, 0.0];
        g.things.push(t);
        bats.push(Bat {
            route: Route::new((w, h), u, &way),
            from,
            n: i as f64,
            size: size * u,
        });
    }
    (branches, bats)
}

impl Bat {
    /// Where it is (px), its tilt and how much of it shows, `clock` seconds in.
    /// It's only out along the sides, never over a title bar or the taskbar.
    pub fn at(&self, plan: &Plan, clock: f64) -> [f32; 4] {
        let u = plan.unit;
        // Ten laps per round of the clock.
        let lap = (clock * 10.0 / super::ROUND + self.from).rem_euclid(1.0);
        let p = self.route.at(lap * self.route.long);
        let y = p.y + (clock * 2.2 + self.n * 2.0).sin() * 7.0 * u;
        let tilt = (0.3 * p.flat.cos()).clamp(-0.5, 0.5) * 0.6;
        [
            p.x as f32,
            y as f32,
            tilt as f32,
            self.shown(plan, &p) as f32,
        ]
    }

    fn shown(&self, plan: &Plan, p: &Spot) -> f64 {
        let u = plan.unit;
        ((p.y - 110.0 * u) / (70.0 * u)).clamp(0.0, 1.0)
            * ((plan.floor - 20.0 * u - p.y) / (50.0 * u)).clamp(0.0, 1.0)
    }
}

impl Plan {
    /// How far into the screen anything of it reaches (px), shadows, light and
    /// swinging included: the glow's windows must be at least this deep.
    pub fn reach(&self, size: (u32, u32)) -> f64 {
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let deep = |x: f64, y: f64| x.min(w - x).min(y).min(h - y);
        let u = self.unit;
        let mut most: f64 = 0.0;
        for t in &self.things {
            match t.kind {
                Kind::Picture | Kind::Shadow => {
                    let part = self.season.picture(t.picture).1;
                    let swing = if t.string > 0.0 { SWING } else { t.sway };
                    for sway in [-swing, 0.0, swing] {
                        let (sin, cos) = (t.turn + sway).sin_cos();
                        let at = [t.at[0] - sin * t.string, t.at[1] + cos * t.string];
                        for (i, j) in (0..=6).flat_map(|i| (0..=6).map(move |j| (i, j))) {
                            let f = |a: f64, b: f64, k: i32| a + (b - a) * f64::from(k) / 6.0;
                            let x = (f(part[0], part[2], i) - t.hold[0]) * t.size;
                            let x = if t.flip { -x } else { x };
                            let y = (f(part[1], part[3], j) - t.hold[1]) * t.size;
                            let q = [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos];
                            most = most.max(deep(q[0], q[1]) + 4.0 * u);
                        }
                    }
                }
                Kind::Halo => most = most.max(HALO_END * u),
                Kind::Lamp | Kind::Eyes => {
                    most = most.max(deep(t.at[0], t.at[1]) + t.size / 2.0);
                }
                Kind::Spider => most = most.max(w - t.at[0] + 3.0 * u + t.size * 0.35),
                Kind::Flake => most = most.max(SNOW * u),
                // Between things that count already.
                Kind::Light | Kind::Thread | Kind::Silk | Kind::Bat => {}
            }
        }
        for b in &self.branches {
            for (p, _, height) in &b.points {
                most = most.max(deep(p[0], p[1]) + height / 2.0);
            }
        }
        for b in &self.bats {
            for k in 0..400 {
                let p = b.route.at(b.route.long * f64::from(k) / 400.0);
                if b.shown(self, &p) > 0.0 {
                    most = most.max(deep(p.x, p.y) + b.size * 0.47);
                }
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

    /// Every season on every screen, without a taskbar and with a big one.
    fn all() -> impl Iterator<Item = (Plan, (u32, u32))> {
        [Season::Christmas, Season::Halloween]
            .into_iter()
            .flat_map(|season| SCREENS.map(|size| (season, size)))
            .flat_map(|(season, size)| [0, 48, 72].map(|bar| (season, size, bar)))
            .map(|(season, size, bar)| {
                let screen = Screen {
                    size,
                    scale: 1.0,
                    bar,
                };
                (plan(season, screen), size)
            })
    }

    #[test]
    fn branches_go_all_the_way_round_and_meet_themselves() {
        for (p, size) in all() {
            assert_eq!(p.branches.is_empty(), p.season == Season::Christmas);
            for b in &p.branches {
                let (first, last) = (b.points[0].0, b.points.last().unwrap().0);
                assert!((first[0] - last[0]).hypot(first[1] - last[1]) < 0.01);
                for q in b.points.windows(2) {
                    let d = (q[0].0[0] - q[1].0[0]).hypot(q[0].0[1] - q[1].0[1]);
                    assert!(d < 2.5 * p.unit * 1.6, "{size:?}: {d}");
                }
            }
        }
    }

    #[test]
    fn everything_sits_near_the_edge() {
        for (p, size) in all() {
            let reach = p.reach(size) / p.unit;
            assert!((95.0..175.0).contains(&reach), "{size:?}: {reach}");
            for t in &p.things {
                assert!((-0.01..1.01).contains(&t.along), "{t:?}");
                assert!(t.picture < p.season.pictures());
            }
        }
    }

    /// Tab titles and window buttons stay readable: only the two small ones by
    /// the notch and the thin web come lower than the top of a tab's text.
    #[test]
    fn the_top_edge_stays_thin() {
        for (p, size) in all() {
            let (w, u) = (f64::from(size.0), p.unit);
            let low = p.things.iter().filter(|t| {
                t.kind == Kind::Picture
                    && t.at[1] < 30.0 * u
                    && (40.0 * u..w - 40.0 * u).contains(&t.at[0])
                    && t.size > 60.0 * 0.7 * u
            });
            assert_eq!(low.count(), 0, "{size:?}");
        }
    }

    #[test]
    fn the_big_ones_stand_on_the_taskbar() {
        let on = |bar| {
            let screen = Screen {
                size: (2560, 1440),
                scale: 1.0,
                bar,
            };
            let p = plan(Season::Halloween, screen);
            let big = p.things.iter().max_by(|a, b| a.size.total_cmp(&b.size));
            big.expect("pumpkins").at[1]
        };
        assert_eq!(on(48), 1394.0);
        assert_eq!(on(0), 1436.0);
    }

    #[test]
    fn bats_stay_off_title_bars_and_the_taskbar() {
        for (p, _) in all() {
            for k in 0..600 {
                let mut about = p.bats.is_empty();
                for b in &p.bats {
                    let [_, y, _, shown] = b.at(&p, f64::from(k) * 1.05);
                    about |= shown > 0.0;
                    if shown > 0.0 {
                        assert!((100.0 * p.unit..p.floor - 10.0 * p.unit).contains(&f64::from(y)));
                    }
                }
                assert!(about, "no bat at {k}");
            }
        }
    }

    #[test]
    fn the_same_screen_gets_the_same_one() {
        let (a, b): (Vec<_>, Vec<_>) = (all().collect(), all().collect());
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.0.things, b.0.things);
        }
    }
}
