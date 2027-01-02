//! Marble Drop: pick a start point, place a bumper, watch the marbles fall.
//! All physics runs on the host. Phones only get a still picture of the board.
use crate::game::{choice, Fx, Game, COLORS};
use crate::rng::Rng;
use crate::view::{Action, Dot, Pad, View};

pub const W: f32 = 1600.0;
pub const H: f32 = 2200.0;
pub const FINISH: f32 = H - 60.0;
pub const MARBLE_R: f32 = 20.0;
pub const PEG_R: f32 = 11.0;
pub const BUMPER_R: f32 = 33.0;
const COLOR_SECS: f32 = 20.0;
const AIM_SECS: f32 = 15.0;
const BUMPER_SECS: f32 = 15.0;
const REVEAL_EACH: f32 = 0.25;
const RESULT_SECS: f32 = 8.0;
const DROP_LIMIT: f32 = 45.0;
const STEP: f32 = 1.0 / 240.0;
const GRAVITY: f32 = 750.0;
const MAX_SPEED: f32 = 1000.0;
pub const STAR_POINTS: u32 = 5;
pub const HOLE_REACH: f32 = 210.0;
const GADGET: u32 = 40;
const BOOST: u32 = 50;
/// What you can drop on the board.
pub const GADGETS: [(&str, &str); 3] = [
    ("Bumper", "Bounces marbles hard"),
    ("Launcher", "Fires them back up"),
    ("Black hole", "Drags in whoever passes"),
];
/// Finish gates, left to right: bonus points. Shuffled every round.
pub const GATES: [i32; 5] = [0, 5, 15, -8, 5];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Color,
    Aim,
    Bumper,
    Reveal,
    Drop,
    Results,
    Over,
}

pub struct Marble {
    pub id: u32,
    pub name: String,
    pub color: u8,
    pub colored: bool,
    pub start: Option<f32>,
    pub bumper: Option<(f32, f32)>,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    /// Finishing place this round, from 1.
    pub place: Option<u32>,
    pub score: u32,
    stuck: f32,
    pub gadget: u8,
    /// The mid-drop kick has not been used.
    pub boost: bool,
    pub stars: u32,
    /// Bonus from the finish gate this round.
    pub gate: i32,
}

#[derive(Clone, Copy)]
pub struct Spinner {
    pub x: f32,
    pub y: f32,
    pub len: f32,
    pub speed: f32,
}

pub struct Marbles {
    rng: Rng,
    pub phase: Phase,
    pub left: f32,
    pub age: f32,
    pub round: u32,
    pub rounds: u32,
    trial: bool,
    pub marbles: Vec<Marble>,
    pub pegs: Vec<(f32, f32)>,
    pub spinners: Vec<Spinner>,
    /// Ramps off both walls, so there is no free fall down an edge: x1, y1, x2, y2.
    pub ledges: Vec<(f32, f32, f32, f32)>,
    /// Gadgets revealed so far: where, whose, and which kind.
    pub bumpers: Vec<(f32, f32, usize, u8)>,
    pub stars: Vec<(f32, f32)>,
    pub gates: [i32; 5],
    /// Time in the drop, which also turns the spinners.
    pub clock: f32,
    /// Below 1 during the slow-motion ending.
    pub slow: f32,
    finished: u32,
    carry: f32,
    fx: Vec<Fx>,
}

impl Marbles {
    pub fn new(players: &[(u32, String)], rounds: u32, trial: bool, seed: u64) -> Self {
        let rng = Rng::new(seed);
        let mut g = Marbles {
            rng,
            phase: Phase::Color,
            left: COLOR_SECS,
            age: 0.0,
            round: 0,
            rounds: if trial { 1 } else { rounds.max(1) },
            trial,
            marbles: vec![],
            pegs: vec![],
            spinners: vec![],
            ledges: vec![],
            bumpers: vec![],
            stars: vec![],
            gates: GATES,
            clock: 0.0,
            slow: 1.0,
            finished: 0,
            carry: 0.0,
            fx: vec![],
        };
        for (id, name) in players {
            g.join(*id, name);
        }
        g.build_board();
        g
    }

    /// A fresh board every round: pegs, spinners, stars and finish gates.
    fn build_board(&mut self) {
        let rng = &mut self.rng;
        let mut pegs = vec![];
        for row in 0..14 {
            let y = 330.0 + row as f32 * 125.0;
            let offset = if row % 2 == 0 { 75.0 } else { 150.0 };
            let mut x = offset;
            while x < W - 40.0 {
                pegs.push((x + rng.range(-30.0, 30.0), y + rng.range(-24.0, 24.0)));
                x += 150.0;
            }
        }
        let layouts: [&[(f32, f32, f32)]; 3] = [
            &[(420.0, 700.0, 110.0), (1180.0, 700.0, 110.0), (800.0, 1180.0, 110.0), (340.0, 1620.0, 110.0), (1260.0, 1620.0, 110.0)],
            &[(800.0, 620.0, 220.0), (380.0, 1150.0, 150.0), (1220.0, 1150.0, 150.0), (800.0, 1700.0, 220.0)],
            &[(260.0, 600.0, 100.0), (800.0, 850.0, 100.0), (1340.0, 600.0, 100.0), (500.0, 1350.0, 100.0), (1100.0, 1350.0, 100.0), (800.0, 1750.0, 130.0)],
        ];
        self.spinners = layouts[self.round as usize % 3]
            .iter()
            .enumerate()
            .map(|(i, &(x, y, len))| Spinner { x, y, len, speed: if i % 2 == 0 { 2.4 } else { -2.4 } * 110.0 / len.max(110.0) })
            .collect();
        // Pegs would trap marbles against a spinner.
        let spinners = &self.spinners;
        pegs.retain(|p| spinners.iter().all(|s| (p.0 - s.x).hypot(p.1 - s.y) > s.len + 55.0));
        self.ledges = (0..10)
            .map(|i| {
                let y = 320.0 + i as f32 * 175.0 + rng.range(-30.0, 30.0);
                let (len, drop) = (rng.range(130.0, 230.0), rng.range(70.0, 120.0));
                let left = (i + self.round as usize) % 2 == 0;
                if left { (0.0, y, len, y + drop) } else { (W, y, W - len, y + drop) }
            })
            .collect();
        // The other wall gets its own set, offset in height.
        let mirrored: Vec<_> = self.ledges.iter().map(|l| (W - l.0, l.1 + 95.0, W - l.2, l.3 + 95.0)).filter(|l| l.3 < FINISH - 130.0).collect();
        self.ledges.extend(mirrored);
        let ledges = &self.ledges;
        pegs.retain(|p| ledges.iter().all(|&l| {
            let (x, y) = nearest(l, p.0, p.1);
            (p.0 - x).hypot(p.1 - y) > PEG_R + 2.0 * MARBLE_R + 10.0
        }));
        self.pegs = pegs;
        self.stars = (0..8).map(|i| (rng.range(100.0, W - 100.0), 450.0 + i as f32 * 200.0 + rng.range(-50.0, 50.0))).collect();
        self.gates = GATES;
        for i in (1..self.gates.len()).rev() {
            self.gates.swap(i, rng.below(i + 1));
        }
    }

    fn enter(&mut self, phase: Phase, secs: f32) {
        self.phase = phase;
        self.left = secs;
        self.age = 0.0;
    }

    pub fn double(&self) -> bool {
        !self.trial && self.rounds > 1 && self.round == self.rounds
    }

    fn next_round(&mut self) {
        self.round += 1;
        self.bumpers.clear();
        for m in &mut self.marbles {
            m.start = None;
            m.bumper = None;
            m.place = None;
            m.boost = true;
            m.stars = 0;
            m.gate = 0;
        }
        self.build_board();
        if self.double() {
            self.fx.push(Fx::Callout("Double points".into()));
        }
        self.enter(Phase::Aim, AIM_SECS);
    }

    fn start_drop(&mut self) {
        let mut order: Vec<usize> = (0..self.marbles.len()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, self.rng.below(i + 1));
        }
        for (n, &i) in order.iter().enumerate() {
            let x = self.marbles[i].start.unwrap_or_else(|| self.rng.range(60.0, W - 60.0));
            let m = &mut self.marbles[i];
            // Stack them a little so the same start point does not overlap.
            m.x = x.clamp(MARBLE_R, W - MARBLE_R);
            m.y = 180.0 - (n % 4) as f32 * 45.0;
            m.vx = self.rng.range(-20.0, 20.0);
            m.vy = 0.0;
            m.stuck = 0.0;
        }
        self.clock = 0.0;
        self.carry = 0.0;
        self.slow = 1.0;
        self.finished = 0;
        self.fx.push(Fx::Drumroll);
        self.enter(Phase::Drop, DROP_LIMIT);
    }

    fn finish(&mut self, i: usize) {
        self.finished += 1;
        let place = self.finished;
        let n = self.marbles.len() as u32;
        let twice = if self.double() { 2 } else { 1 };
        let gate = self.gates[((self.marbles[i].x / W * 5.0) as usize).min(4)];
        let m = &mut self.marbles[i];
        m.place = Some(place);
        m.gate = gate;
        let points = ((n + 1 - place + m.stars * STAR_POINTS) as i32 + gate).max(0) as u32;
        m.score += points * twice;
        let (x, text) = (m.x, if gate >= 10 { "Jackpot" } else if gate < 0 { "Ouch" } else { "In" });
        self.fx.push(Fx::Sfx(if gate >= 10 { "jackpot" } else if gate < 0 { "sad" } else { "finish" }));
        self.fx.push(Fx::Pop { x, y: FINISH - 90.0, text });
        let m = &self.marbles[i];
        if place <= 3 {
            let medal = ["🥇", "🥈", "🥉"][place as usize - 1];
            self.fx.push(Fx::Callout(format!("{medal} {}", m.name)));
        }
    }

    fn step(&mut self, dt: f32) {
        self.clock += dt;
        let mut near = vec![];
        for m in self.marbles.iter_mut().filter(|m| m.place.is_none()) {
            m.vy += GRAVITY * dt;
            let speed = m.vx.hypot(m.vy);
            if speed > MAX_SPEED {
                m.vx *= MAX_SPEED / speed;
                m.vy *= MAX_SPEED / speed;
            }
            m.x += m.vx * dt;
            m.y += m.vy * dt;
            if m.x < MARBLE_R {
                m.x = MARBLE_R;
                m.vx = m.vx.abs() * 0.6;
            }
            if m.x > W - MARBLE_R {
                m.x = W - MARBLE_R;
                m.vx = -m.vx.abs() * 0.6;
            }
            for &(px, py) in &self.pegs {
                if (m.y - py).abs() < MARBLE_R + PEG_R {
                    bounce(m, px, py, MARBLE_R + PEG_R, 0.55, 0.0);
                }
            }
            // Only the nearest black hole pulls, and more weakly than gravity,
            // so it bends a marble's path but can never hold it.
            let mut hole: Option<(f32, f32, f32)> = None;
            for &(bx, by, _, kind) in &self.bumpers {
                let d = (bx - m.x).hypot(by - m.y);
                match kind {
                    0 => bounce(m, bx, by, MARBLE_R + BUMPER_R, 0.9, 300.0),
                    1 => {
                        if d < MARBLE_R + BUMPER_R && m.vy > -200.0 {
                            m.vy = -780.0;
                            m.vx += (m.x - bx) * 6.0;
                        }
                    }
                    _ => {
                        if d < HOLE_REACH && d > 1.0 && hole.map_or(true, |h| d < h.2) {
                            hole = Some((bx, by, d));
                        }
                    }
                }
            }
            if let Some((bx, by, d)) = hole {
                let pull = 650.0 * (1.0 - d / HOLE_REACH);
                m.vx += (bx - m.x) / d * pull * dt;
                m.vy += (by - m.y) / d * pull * dt;
            }
            for &(bx, by, _, kind) in &self.bumpers {
                if (bx - m.x).hypot(by - m.y) < BUMPER_R + MARBLE_R + 2.0 {
                    near.push((kind, bx, by));
                }
            }
            for &l in &self.ledges {
                let (x, y) = nearest(l, m.x, m.y);
                bounce(m, x, y, MARBLE_R + 7.0, 0.45, 0.0);
            }
            for s in &self.spinners {
                let (sin, cos) = (self.clock * s.speed).sin_cos();
                let t = ((m.x - s.x) * cos + (m.y - s.y) * sin).clamp(-s.len, s.len);
                bounce(m, s.x + cos * t, s.y + sin * t, MARBLE_R + 8.0, 0.5, s.speed.abs() * t.abs() * 0.5);
            }
        }
        for (kind, x, y) in near {
            self.fx.push(Fx::Sfx(["spring", "launcher", "warp"][kind as usize % 3]));
            if kind < 2 {
                self.fx.push(Fx::Hit { x, y });
            }
        }
        for i in 0..self.marbles.len() {
            for j in i + 1..self.marbles.len() {
                let (head, tail) = self.marbles.split_at_mut(j);
                let (a, b) = (&mut head[i], &mut tail[0]);
                if a.place.is_some() || b.place.is_some() {
                    continue;
                }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let d2 = dx * dx + dy * dy;
                let min = MARBLE_R * 2.0;
                if d2 >= min * min || d2 < 0.0001 {
                    continue;
                }
                let d = d2.sqrt();
                let (nx, ny, push) = (dx / d, dy / d, (min - d) / 2.0);
                a.x -= nx * push;
                a.y -= ny * push;
                b.x += nx * push;
                b.y += ny * push;
                let along = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
                if along > 0.0 {
                    let k = along * 0.8;
                    a.vx -= k * nx;
                    a.vy -= k * ny;
                    b.vx += k * nx;
                    b.vy += k * ny;
                }
            }
        }
        for i in 0..self.marbles.len() {
            let m = &mut self.marbles[i];
            if m.place.is_some() {
                continue;
            }
            m.stuck = if m.vx.hypot(m.vy) < 40.0 { m.stuck + dt } else { 0.0 };
            if m.stuck > 1.0 {
                m.stuck = 0.0;
                m.vx = self.rng.range(-220.0, 220.0);
                m.vy = -150.0;
            }
            if let Some(k) = self.stars.iter().position(|s| (s.0 - m.x).hypot(s.1 - m.y) < MARBLE_R + 26.0) {
                let (x, y) = self.stars.remove(k);
                m.stars += 1;
                self.fx.push(Fx::Hit { x, y });
                self.fx.push(Fx::Sfx("star"));
                self.fx.push(Fx::Pop { x, y, text: "+5" });
            }
            if m.y >= FINISH {
                self.finish(i);
            }
        }
    }

    /// Leading marbles first: the finished, then whoever is lowest.
    pub fn race_order(&self) -> Vec<&Marble> {
        let mut v: Vec<&Marble> = self.marbles.iter().collect();
        v.sort_by(|a, b| {
            a.place.unwrap_or(u32::MAX).cmp(&b.place.unwrap_or(u32::MAX)).then(b.y.total_cmp(&a.y))
        });
        v
    }

    pub fn standings(&self) -> Vec<&Marble> {
        let mut v: Vec<&Marble> = self.marbles.iter().collect();
        v.sort_by_key(|m| (std::cmp::Reverse(m.score), m.place.unwrap_or(u32::MAX)));
        v
    }

    fn pad(&self, id: u32, aiming: bool) -> Pad {
        let dot = |x: f32, y: f32, r: f32, color: &str, label: &str| Dot {
            x: x as u16,
            y: y as u16,
            r: r as u16,
            color: color.into(),
            label: label.into(),
        };
        let mut dots: Vec<Dot> = self.pegs.iter().map(|p| dot(p.0, p.1, PEG_R * 1.6, "#a1a1a6", "")).collect();
        dots.extend(self.spinners.iter().map(|s| dot(s.x, s.y, s.len, "#1c1c1e22", "↻")));
        dots.extend(self.bumpers.iter().map(|b| dot(b.0, b.1, BUMPER_R, ["#f76b15", "#46a758", "#8e4ec6"][b.3 as usize], "")));
        dots.extend(self.stars.iter().map(|s| dot(s.0, s.1, 30.0, "#ffc53d", "★")));
        for (k, g) in self.gates.iter().enumerate() {
            let color = if *g < 0 { "#e5484d" } else if *g > 0 { "#46a758" } else { "#8884" };
            dots.push(dot(W / 5.0 * (k as f32 + 0.5), FINISH - 10.0, 60.0, color, &format!("{g:+}")));
        }
        if !aiming {
            // Starts are out in the open now, so traps can be aimed at people.
            dots.extend(self.marbles.iter().filter(|m| m.id != id).filter_map(|m| {
                m.start.map(|x| dot(x, 180.0, 26.0, COLORS[m.color as usize], &m.name.chars().take(3).collect::<String>()))
            }));
        }
        if let Some(m) = self.marbles.iter().find(|m| m.id == id) {
            let color = COLORS[m.color as usize];
            if let Some(x) = m.start {
                dots.push(dot(x, 140.0, 55.0, color, "▼"));
            }
            if let Some((x, y)) = m.bumper {
                dots.push(dot(x, y, BUMPER_R, color, "you"));
            }
        }
        Pad { w: W as u16, h: H as u16, tap_h: if aiming { 260 } else { (FINISH - 150.0) as u16 }, dots, lines: self.ledges.iter().map(|l| [l.0 as u16, l.1 as u16, l.2 as u16, l.3 as u16]).collect() }
    }
}

/// The closest point on a ramp.
fn nearest((x1, y1, x2, y2): (f32, f32, f32, f32), x: f32, y: f32) -> (f32, f32) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let t = (((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x1 + dx * t, y1 + dy * t)
}

/// Bounce off a fixed circle, with an extra kick for bumpers and spinners.
fn bounce(m: &mut Marble, x: f32, y: f32, min: f32, keep: f32, kick: f32) {
    let (dx, dy) = (m.x - x, m.y - y);
    let d2 = dx * dx + dy * dy;
    if d2 >= min * min || d2 < 0.0001 {
        return;
    }
    let d = d2.sqrt();
    let (nx, ny) = (dx / d, dy / d);
    m.x = x + nx * min;
    m.y = y + ny * min;
    let into = m.vx * nx + m.vy * ny;
    if into < 0.0 {
        m.vx -= (1.0 + keep) * into * nx;
        m.vy -= (1.0 + keep) * into * ny;
        m.vx += nx * kick;
        m.vy += ny * kick;
    }
}

impl Game for Marbles {
    fn join(&mut self, id: u32, name: &str) {
        if self.marbles.iter().any(|m| m.id == id) {
            return;
        }
        let color = (self.marbles.len() % COLORS.len()) as u8;
        // A marble that joins during a drop sits this round out.
        let place = (self.phase == Phase::Drop).then_some(u32::MAX);
        self.marbles.push(Marble {
            id, name: name.into(), color, colored: false, start: None, bumper: None,
            x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, place, score: 0, stuck: 0.0,
            gadget: 0, boost: true, stars: 0, gate: 0,
        });
    }

    fn act(&mut self, id: u32, action: &Action) {
        let phase = self.phase;
        let Some(m) = self.marbles.iter_mut().find(|m| m.id == id) else { return };
        match (phase, action) {
            (Phase::Bumper, Action::Choose(n)) if (GADGET..GADGET + 3).contains(n) => m.gadget = (*n - GADGET) as u8,
            (Phase::Drop, Action::Choose(BOOST)) if m.boost && m.place.is_none() => {
                // A kick: down, and off to one side.
                m.boost = false;
                m.vy = 750.0;
                m.vx = self.rng.range(-380.0, 380.0);
                let (x, y) = (m.x, m.y);
                self.fx.push(Fx::Sfx("zap"));
                self.fx.push(Fx::Pop { x, y, text: "Kick" });
                self.fx.push(Fx::Burst { x, y });
            }
            (Phase::Color, Action::Choose(n)) if (*n as usize) < COLORS.len() => {
                m.color = *n as u8;
                m.colored = true;
            }
            (Phase::Aim, Action::Spot(x, _)) => m.start = Some((*x as f32).clamp(40.0, W - 40.0)),
            (Phase::Bumper, Action::Spot(x, y)) => {
                // Not in the start lane or on the finish line.
                m.bumper = Some(((*x as f32).clamp(50.0, W - 50.0), (*y as f32).clamp(300.0, FINISH - 150.0)));
            }
            _ => {}
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age += dt;
        self.left -= dt;
        let all = |f: fn(&Marble) -> bool, m: &[Marble]| !m.is_empty() && m.iter().all(f);
        match self.phase {
            Phase::Color => {
                if self.left <= 0.0 || (all(|m| m.colored, &self.marbles) && self.age > 1.0) {
                    self.next_round();
                }
            }
            Phase::Aim => {
                if self.left <= 0.0 || (all(|m| m.start.is_some(), &self.marbles) && self.age > 3.0) {
                    self.enter(Phase::Bumper, BUMPER_SECS);
                }
            }
            Phase::Bumper => {
                if self.left <= 0.0 || (all(|m| m.bumper.is_some(), &self.marbles) && self.age > 3.0) {
                    let n = self.marbles.iter().filter(|m| m.bumper.is_some()).count();
                    self.enter(Phase::Reveal, n as f32 * REVEAL_EACH + 2.0);
                }
            }
            Phase::Reveal => {
                let shown = (self.age / REVEAL_EACH) as usize;
                let next = self
                    .marbles
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| m.bumper.map(|b| (b.0, b.1, i, m.gadget)))
                    .nth(self.bumpers.len());
                if let Some(b) = next.filter(|_| self.bumpers.len() < shown) {
                    self.bumpers.push(b);
                    self.fx.push(Fx::Tick);
                }
                if self.left <= 0.0 {
                    self.start_drop();
                }
            }
            Phase::Drop => {
                // Slow motion while the winner is about to cross.
                let lead = self.marbles.iter().filter(|m| m.place.is_none()).map(|m| m.y).fold(0.0, f32::max);
                self.slow = if self.finished == 0 && lead > FINISH - 220.0 { 0.35 } else { 1.0 };
                self.carry += dt * self.slow;
                while self.carry >= STEP {
                    self.carry -= STEP;
                    self.step(STEP);
                }
                let done = self.marbles.iter().all(|m| m.place.is_some());
                if done || self.clock > DROP_LIMIT {
                    // Whoever is still falling is placed by how far down they are.
                    let mut rest: Vec<usize> = (0..self.marbles.len()).filter(|&i| self.marbles[i].place.is_none()).collect();
                    rest.sort_by(|&a, &b| self.marbles[b].y.total_cmp(&self.marbles[a].y));
                    for i in rest {
                        self.finish(i);
                    }
                    self.enter(Phase::Results, RESULT_SECS);
                }
            }
            Phase::Results => {
                if self.left <= 0.0 {
                    if self.round >= self.rounds {
                        self.enter(Phase::Over, 0.0);
                        self.fx.push(Fx::Fanfare);
                    } else {
                        self.next_round();
                    }
                }
            }
            Phase::Over => {}
        }
    }

    fn skip(&mut self) {
        match self.phase {
            Phase::Drop => self.clock = DROP_LIMIT + 1.0,
            Phase::Over => {}
            _ => self.left = 0.0,
        }
    }

    fn view(&self, id: u32) -> View {
        let round = if self.trial { "Trial".into() } else { format!("Round {} of {}", self.round.max(1), self.rounds) };
        let mut v = View {
            title: round,
            board: self.standings().iter().map(|m| (m.name.clone(), m.score.to_string())).collect(),
            ..View::default()
        };
        let Some(m) = self.marbles.iter().find(|m| m.id == id) else { return v };
        v.color = Some(m.color);
        v.big = format!("{} pts", m.score);
        if matches!(self.phase, Phase::Color | Phase::Aim | Phase::Bumper) {
            v.secs = self.left.max(0.0).ceil() as u32;
        }
        match self.phase {
            Phase::Color => {
                v.sub = "Pick your marble's color".into();
                for (n, name) in ["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Violet", "Pink"].iter().enumerate() {
                    v.choices.push(choice(*name, "", Action::Choose(n as u32), m.colored && m.color == n as u8));
                }
            }
            Phase::Aim => {
                v.sub = "Tap the top of the board to pick your start. Nobody else sees it".into();
                v.pad = Some(self.pad(id, true));
            }
            Phase::Bumper => {
                v.sub = "Starts are revealed. Pick a trap and put it in a rival's way".into();
                v.pad = Some(self.pad(id, false));
                for (n, (name, desc)) in GADGETS.iter().enumerate() {
                    v.choices.push(choice(*name, *desc, Action::Choose(GADGET + n as u32), m.gadget as usize == n));
                }
            }
            Phase::Reveal => v.sub = "Traps coming in. Watch the big screen".into(),
            Phase::Drop => {
                v.sub = match m.place {
                    Some(p) if p != u32::MAX => format!("You finished number {p}"),
                    Some(_) => "You drop next round".into(),
                    None => "Your marble is falling".into(),
                };
                if m.place.is_none() && m.boost {
                    v.choices.push(choice("Kick", "Shoot downward. Once per drop", Action::Choose(BOOST), false));
                }
            }
            Phase::Results => {
                v.sub = match m.place {
                    Some(p) if p != u32::MAX => format!("Number {p}, {} stars, gate {:+}", m.stars, m.gate),
                    _ => "You drop next round".into(),
                }
            }
            Phase::Over => {
                let top = self.standings();
                v.title = if self.trial {
                    "Trial over".into()
                } else if top[0].id == id {
                    "You won".into()
                } else {
                    format!("{} wins", top[0].name)
                };
                v.sub = "Final points".into();
            }
        }
        v
    }

    /// Bots aim for the best gate by way of a star, trap whoever leads,
    /// and save their kick for when they are headed somewhere bad.
    fn bot_act(&mut self, id: u32) {
        let Some(m) = self.marbles.iter().find(|m| m.id == id) else { return };
        if self.phase == Phase::Drop {
            let gate = self.gates[((m.x / W * 5.0) as usize).min(4)];
            let low = m.y > FINISH * 0.65;
            let stuck = m.vx.abs() + m.vy.abs() < 60.0;
            if m.boost && m.place.is_none() && (stuck || (low && gate <= 0)) && self.rng.f() < 0.05 {
                self.act(id, &Action::Choose(BOOST));
            }
            return;
        }
        if self.rng.f() > 0.03 {
            return;
        }
        let action = match self.phase {
            Phase::Color if !m.colored => Action::Choose(self.rng.below(COLORS.len()) as u32),
            Phase::Aim if m.start.is_none() => {
                let best = (0..5).max_by_key(|&k| self.gates[k]).unwrap_or(2);
                let mut x = (best as f32 + 0.5) * W / 5.0;
                if !self.stars.is_empty() {
                    let star = self.stars[self.rng.below(self.stars.len())];
                    x = x * 0.5 + star.0 * 0.5;
                }
                x += self.rng.range(-140.0, 140.0);
                Action::Spot(x.clamp(40.0, W - 40.0) as u16, 100)
            }
            Phase::Bumper if m.bumper.is_none() => {
                let rival = self.marbles.iter().filter(|o| o.id != id && o.start.is_some()).max_by_key(|o| o.score);
                let x = rival.and_then(|o| o.start).unwrap_or(W / 2.0) + self.rng.range(-120.0, 120.0);
                let kind = GADGET + if self.rng.f() < 0.6 { 2 } else { self.rng.below(2) as u32 };
                self.act(id, &Action::Choose(kind));
                Action::Spot(x.clamp(50.0, W - 50.0) as u16, self.rng.range(450.0, FINISH - 350.0) as u16)
            }
            _ => return,
        };
        self.act(id, &action);
    }

    fn over(&self) -> bool {
        self.phase == Phase::Over
    }
    fn take_fx(&mut self) -> Vec<Fx> {
        std::mem::take(&mut self.fx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hugging a wall must not be a straight drop to the finish.
    #[test]
    fn no_free_fall_down_the_edges() {
        for seed in 1..40u64 {
            for x in [20u16, 40, 1560, 1580] {
                let mut g = Marbles::new(&[(1, "A".into())], 1, false, seed * 7919);
                g.act(1, &Action::Choose(0));
                while g.phase != Phase::Aim {
                    g.tick(0.05);
                }
                g.act(1, &Action::Spot(x, 100));
                while g.phase != Phase::Drop {
                    g.tick(0.05);
                }
                let mut widest = 0.0f32;
                while g.phase == Phase::Drop {
                    g.tick(0.02);
                    let m = &g.marbles[0];
                    widest = widest.max((m.x - x as f32).abs());
                }
                assert!(widest > 90.0, "seed {seed} x {x} stayed on the wall ({widest})");
                assert!(g.clock < DROP_LIMIT, "seed {seed} x {x} got stuck");
            }
        }
    }
}

