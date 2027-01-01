//! RPS Royale 2.0: the same rules as the first version, but phones never receive
//! the moving pieces, which is what made rounds one and two lag.
use crate::game::{choice, Fx, Game};
use crate::traffic::{TEAM_COLORS, TEAM_NAMES};
use crate::rng::Rng;
use crate::view::{Action, Dot, Pad, View};

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;
const PICK_SECS: f32 = 16.0;
const POWER: u32 = 30;
const SWITCH: u32 = 50;
const HAUNT: u32 = 60;
const PICKUP_EVERY: f32 = 4.0;

/// One per round, on one of your pieces. Each round you are offered two.
pub const POWERS: [(&str, &str); 6] = [
    ("Shield", "Survives one loss"),
    ("Turbo", "Moves much faster"),
    ("Giant", "Big and hard to avoid"),
    ("Ghost", "Untouchable for the first 8 seconds"),
    ("Bomb", "Takes its killer down with it"),
    ("Joker", "Beats any hand once"),
];
const SHIELD: u8 = 0;
const TURBO: u8 = 1;
const GIANT: u8 = 2;
const GHOST: u8 = 3;
const BOMB: u8 = 4;
const JOKER: u8 = 5;

/// Twists that hit a whole round.
pub const EVENTS: [(&str, &str); 5] = [
    ("", ""),
    ("Reverse", "Everything flips: scissors beats rock, rock beats paper, paper beats scissors"),
    ("Frenzy", "Everyone moves far faster"),
    ("Big heads", "Every piece is huge"),
    ("Pillars", "Obstacles block the middle"),
];
pub const PILLARS: [(f32, f32, f32); 3] = [(560.0, 380.0, 80.0), (1360.0, 380.0, 80.0), (960.0, 760.0, 100.0)];
/// Things that drop into the arena: shield, freeze everyone else, new hand.
pub const PICKUPS: [&str; 3] = ["Shield", "Freeze", "Swap"];
const BOUNCE_SECS: f32 = 25.0;
const DUEL_SECS: f32 = 8.0;
const REVEAL_SECS: f32 = 4.0;
const STEP: f32 = 0.02;
pub const HANDS: [&str; 3] = ["🪨", "📄", "✂️"];
const NAMES: [&str; 3] = ["Rock", "Paper", "Scissors"];
const SLOT: u32 = 10;
const KEEP: u32 = 20;

/// Does hand `a` beat hand `b`?
pub fn beats(a: u8, b: u8) -> bool {
    (a + 3 - b) % 3 == 1
}

pub fn shrink(age: f32) -> f32 {
    ((age - 7.0) / 13.0).clamp(0.0, 1.0) * 0.34
}

pub fn radius(pieces: usize) -> f32 {
    (170.0 / (pieces.max(1) as f32).sqrt()).clamp(16.0, 30.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Pick,
    Bounce,
    Pause,
    Duel,
    Keep,
    Reveal,
    Over,
}

pub struct Fighter {
    pub id: u32,
    pub name: String,
    pub lives: u8,
    pub picks: [Option<u8>; 2],
    spots: [Option<(f32, f32)>; 2],
    /// The hand they play in the reveal.
    pub pick: Option<u8>,
    slot: usize,
    pub team: usize,
    offer: [u8; 2],
    /// The chosen power and which piece carries it.
    power: Option<(u8, usize)>,
    /// The one live hand switch has not been used this round.
    switch: bool,
    haunted: bool,
    pub kos: u32,
    /// Won by taking out the crowned player: every piece starts shielded.
    bounty: bool,
}

pub struct Piece {
    pub owner: u32,
    pub hand: u8,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub dead: bool,
    pub shield: bool,
    pub turbo: bool,
    pub giant: bool,
    pub ghost: bool,
    pub bomb: bool,
    pub joker: bool,
    /// Seconds during which it cannot be hit or hit others.
    pub safe: f32,
    pub frozen: f32,
}

pub struct Rps {
    rng: Rng,
    pub phase: Phase,
    pub left: f32,
    pub age: f32,
    pub round: u32,
    pub rounds: u32,
    pub two_hands: bool,
    trial: bool,
    pub fighters: Vec<Fighter>,
    pub pieces: Vec<Piece>,
    /// How far the arena has closed in.
    pub zone: f32,
    pub teams: bool,
    pub event: u8,
    pub pickups: Vec<(f32, f32, u8)>,
    next_pickup: f32,
    /// Who last grabbed a drop, and how long the big screen keeps saying so.
    pub grabbed: (String, f32),
    pub face: Vec<u32>,
    /// How many more players may go out this round.
    quota: u32,
    out: Vec<u32>,
    carry: f32,
    fx: Vec<Fx>,
}

impl Rps {
    pub fn new(players: &[(u32, String)], rounds: u32, two_hands: bool, teams: bool, trial: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // 2 teams for a small room, up to 4 for a full one.
        let count = if players.len() < 10 { 2 } else if players.len() < 20 { 3 } else { 4 };
        let mut order: Vec<usize> = (0..players.len()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        let mut fighters: Vec<Fighter> = players
            .iter()
            .map(|(id, name)| Fighter {
                id: *id, name: name.clone(), lives: 2,
                picks: [None; 2], spots: [None; 2], pick: None, slot: 0,
                team: 0, offer: [0, 1], power: None, switch: true, haunted: false, kos: 0, bounty: false,
            })
            .collect();
        for (n, &i) in order.iter().enumerate() {
            fighters[i].team = n % count;
        }
        let mut g = Rps {
            rng,
            teams: teams && players.len() > 2,
            event: 0,
            pickups: vec![],
            next_pickup: 0.0,
            grabbed: (String::new(), 0.0),
            phase: Phase::Pick,
            left: PICK_SECS,
            age: 0.0,
            round: 0,
            rounds: if trial { 1 } else { rounds.max(1) },
            two_hands,
            trial,
            fighters,
            pieces: vec![],
            zone: 0.0,
            face: vec![],
            quota: 0,
            out: vec![],
            carry: 0.0,
            fx: vec![],
        };
        g.next_round();
        g
    }

    pub fn alive(&self) -> usize {
        self.fighters.iter().filter(|f| f.lives > 0).count()
    }
    fn find(&self, id: u32) -> Option<usize> {
        self.fighters.iter().position(|f| f.id == id)
    }
    pub fn name(&self, id: u32) -> &str {
        self.find(id).map_or("", |i| &self.fighters[i].name)
    }
    fn enter(&mut self, phase: Phase, secs: f32) {
        self.phase = phase;
        self.left = secs;
        self.age = 0.0;
    }

    /// True once only one team still has players.
    pub fn one_team(&self) -> bool {
        let mut left = self.fighters.iter().filter(|f| f.lives > 0).map(|f| f.team);
        let first = left.next();
        self.teams && left.all(|t| Some(t) == first)
    }

    /// Whoever has the most knockouts wears the crown.
    pub fn crowned(&self) -> Option<u32> {
        self.fighters.iter().filter(|f| f.lives > 0 && f.kos > 0).max_by_key(|f| f.kos).map(|f| f.id)
    }

    /// Does hand `a` beat hand `b` this round?
    fn wins(&self, a: u8, b: u8) -> bool {
        if self.event == 1 { beats(b, a) } else { beats(a, b) }
    }

    pub fn piece_radius(&self, p: &Piece) -> f32 {
        let r = radius(self.pieces.iter().filter(|p| !p.dead).count());
        r * if p.giant { 1.7 } else { 1.0 } * if self.event == 3 { 1.5 } else { 1.0 }
    }

    fn clear_picks(&mut self) {
        for f in &mut self.fighters {
            f.picks = [None; 2];
            f.spots = [None; 2];
            f.pick = None;
            f.slot = 0;
            f.power = None;
            f.switch = true;
            f.haunted = false;
            let a = self.rng.below(POWERS.len());
            let b = (a + 1 + self.rng.below(POWERS.len() - 1)) % POWERS.len();
            f.offer = [a as u8, b as u8];
        }
    }

    fn next_round(&mut self) {
        if self.one_team() && !self.trial {
            return self.win();
        }
        if self.alive() <= 2 && !(self.trial && self.round == 0) {
            return self.duel();
        }
        self.clear_picks();
        self.pieces.clear();
        self.face.clear();
        self.round += 1;
        // The first round is plain, so everyone learns the basics.
        self.event = if self.round < 2 { 0 } else { 1 + self.rng.below(EVENTS.len() - 1) as u8 };
        if self.event > 0 {
            self.fx.push(Fx::Callout(EVENTS[self.event as usize].0.to_uppercase()));
        }
        self.enter(Phase::Pick, PICK_SECS);
    }

    fn duel(&mut self) {
        self.face = self.fighters.iter().filter(|f| f.lives > 0).map(|f| f.id).collect();
        if self.face.len() < 2 {
            return self.win();
        }
        self.clear_picks();
        self.event = 0;
        self.enter(Phase::Duel, DUEL_SECS);
    }

    fn win(&mut self) {
        self.face = self.fighters.iter().filter(|f| f.lives > 0).map(|f| f.id).collect();
        self.enter(Phase::Over, 0.0);
        self.fx.push(Fx::Fanfare);
    }

    fn launch(&mut self) {
        self.pieces.clear();
        for f in self.fighters.iter().filter(|f| f.lives > 0) {
            for k in 0..f.lives as usize {
                let (x, y) = f.spots[k]
                    .unwrap_or_else(|| (self.rng.range(40.0, W - 40.0), self.rng.range(40.0, H - 60.0)));
                let a = std::f32::consts::FRAC_PI_4
                    + self.rng.below(4) as f32 * std::f32::consts::FRAC_PI_2
                    + self.rng.range(-0.25, 0.25);
                let hand = f.picks[k].unwrap_or_else(|| self.rng.below(3) as u8);
                let has = |p: u8| f.power == Some((p, k)) || (f.power == Some((p, 1)) && f.lives == 1);
                self.pieces.push(Piece {
                    owner: f.id, hand, x, y, vx: a.cos() * 110.0, vy: a.sin() * 110.0, dead: false,
                    shield: has(SHIELD) || f.bounty, turbo: has(TURBO), giant: has(GIANT), ghost: has(GHOST),
                    bomb: has(BOMB), joker: has(JOKER), safe: 0.0, frozen: 0.0,
                });
            }
        }
        let rounds_left = (self.rounds + 1).saturating_sub(self.round).max(1);
        self.quota = (self.alive() as u32).saturating_sub(2).div_ceil(rounds_left).max(1);
        self.carry = 0.0;
        self.zone = 0.0;
        self.pickups.clear();
        self.grabbed.1 = 0.0;
        self.next_pickup = 3.0;
        for f in &mut self.fighters {
            f.bounty = false;
        }
        self.enter(Phase::Bounce, BOUNCE_SECS);
    }

    fn step(&mut self, dt: f32, age: f32) {
        let r = radius(self.pieces.iter().filter(|p| !p.dead).count());
        let rush = if age > 15.0 { 1.0 + (age - 15.0) * 0.1 } else { 1.0 };
        let speed = rush * if self.event == 2 { 1.9 } else { 1.0 };
        self.zone = shrink(age);
        let (left, top) = (W * self.zone, H * self.zone);
        let pillars = self.event == 4;
        for p in self.pieces.iter_mut().filter(|p| !p.dead) {
            p.safe -= dt;
            if p.frozen > 0.0 {
                p.frozen -= dt;
                continue;
            }
            let v = speed * if p.turbo { 1.8 } else { 1.0 };
            p.x += p.vx * v * dt;
            p.y += p.vy * v * dt;
            if p.x < left + r {
                p.x = left + r;
                p.vx = p.vx.abs();
            }
            if p.x > W - left - r {
                p.x = W - left - r;
                p.vx = -p.vx.abs();
            }
            if p.y < top + r {
                p.y = top + r;
                p.vy = p.vy.abs();
            }
            if p.y > H - top - r - 24.0 {
                p.y = H - top - r - 24.0;
                p.vy = -p.vy.abs();
            }
            if pillars {
                for &(cx, cy, cr) in &PILLARS {
                    let (dx, dy) = (p.x - cx, p.y - cy);
                    let d = dx.hypot(dy);
                    if d < cr + r && d > 0.0 {
                        let (nx, ny) = (dx / d, dy / d);
                        p.x = cx + nx * (cr + r);
                        p.y = cy + ny * (cr + r);
                        let into = p.vx * nx + p.vy * ny;
                        if into < 0.0 {
                            p.vx -= 2.0 * into * nx;
                            p.vy -= 2.0 * into * ny;
                        }
                    }
                }
            }
        }
        if age >= self.next_pickup && self.pickups.len() < 3 {
            self.next_pickup = age + PICKUP_EVERY;
            let x = self.rng.range(left + 120.0, W - left - 120.0);
            let y = self.rng.range(top + 120.0, H - top - 140.0);
            self.pickups.push((x, y, self.rng.below(PICKUPS.len()) as u8));
            self.fx.push(Fx::Tick);
        }
        // Drops the arena has shrunk past are gone.
        self.pickups.retain(|&(x, y, _)| x > left && x < W - left && y > top && y < H - top);
        self.grabbed.1 -= dt;
        self.collect();
        if age < 1.5 {
            return;
        }
        for i in 0..self.pieces.len() {
            for j in i + 1..self.pieces.len() {
                let (a, b) = (&self.pieces[i], &self.pieces[j]);
                if a.dead || b.dead || (age < 8.0 && (a.ghost || b.ghost)) {
                    continue;
                }
                let min = self.piece_radius(a) + self.piece_radius(b);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                if dx.abs() >= min || dy.abs() >= min {
                    continue;
                }
                let d = dx.hypot(dy);
                if d >= min {
                    continue;
                }
                let (Some(fa), Some(fb)) = (self.find(a.owner), self.find(b.owner)) else { continue };
                let friends = a.owner == b.owner || (self.teams && self.fighters[fa].team == self.fighters[fb].team);
                let a_wins = if a.joker != b.joker { Some(a.joker) } else if a.hand == b.hand || a.joker { None } else { Some(self.wins(a.hand, b.hand)) };
                let calm = friends || self.quota < 1 || self.alive() < 3 || a.safe > 0.0 || b.safe > 0.0;
                let Some(a_wins) = a_wins.filter(|_| !calm) else {
                    let (nx, ny) = if d > 0.0 { (dx / d, dy / d) } else { (1.0, 0.0) };
                    let along = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
                    if along > 0.0 {
                        self.pieces[i].vx -= along * nx;
                        self.pieces[i].vy -= along * ny;
                        self.pieces[j].vx += along * nx;
                        self.pieces[j].vy += along * ny;
                    }
                    continue;
                };
                let (winner, loser) = if a_wins { (i, j) } else { (j, i) };
                // A joker is spent by using it.
                self.pieces[winner].joker = false;
                if self.pieces[loser].shield {
                    let (x, y) = (self.pieces[loser].x, self.pieces[loser].y);
                    self.pieces[loser].shield = false;
                    self.pieces[loser].safe = 1.0;
                    self.fx.push(Fx::Burst { x, y });
                    continue;
                }
                let bomb = self.pieces[loser].bomb;
                let killer = self.pieces[winner].owner;
                self.kill(loser, killer);
                if bomb && self.quota > 0 && self.alive() > 2 && !self.pieces[winner].dead {
                    let (x, y) = (self.pieces[winner].x, self.pieces[winner].y);
                    let bomber = self.pieces[loser].owner;
                    self.fx.push(Fx::Burst { x, y });
                    self.kill(winner, bomber);
                }
            }
        }
    }

    fn collect(&mut self) {
        let mut taken = vec![];
        for (k, &(x, y, kind)) in self.pickups.iter().enumerate() {
            let hit = self.pieces.iter().position(|p| !p.dead && (p.x - x).hypot(p.y - y) < self.piece_radius(p) + 26.0);
            if let Some(i) = hit {
                taken.push((k, i, kind));
            }
        }
        for &(k, i, kind) in taken.iter().rev() {
            self.pickups.remove(k);
            let owner = self.pieces[i].owner;
            let who = self.name(owner).to_string();
            match kind {
                0 => self.pieces[i].shield = true,
                1 => {
                    for p in self.pieces.iter_mut().filter(|p| p.owner != owner) {
                        p.frozen = 2.0;
                    }
                }
                _ => self.pieces[i].hand = (self.pieces[i].hand + 1) % 3,
            }
            self.grabbed = (format!("{who} grabbed {}", PICKUPS[kind as usize]), 2.0);
            let (x, y) = (self.pieces[i].x, self.pieces[i].y);
            self.fx.push(Fx::Burst { x, y });
        }
    }

    fn kill(&mut self, piece: usize, by: u32) {
        let (x, y, owner) = (self.pieces[piece].x, self.pieces[piece].y, self.pieces[piece].owner);
        let crowned = self.crowned() == Some(owner);
        self.pieces[piece].dead = true;
        let Some(f) = self.find(owner) else { return };
        self.fighters[f].lives = self.fighters[f].lives.saturating_sub(1);
        self.fx.push(Fx::Boom { x, y });
        if let Some(k) = self.find(by) {
            self.fighters[k].kos += 1;
            if crowned {
                self.fighters[k].bounty = true;
                let who = self.fighters[k].name.clone();
                self.fx.push(Fx::Callout(format!("{who} took the crown")));
            }
        }
        if self.fighters[f].lives == 0 {
            self.quota = self.quota.saturating_sub(1);
            self.out.push(owner);
            self.fx.push(Fx::Out { x, y, name: self.fighters[f].name.clone() });
        }
    }

    pub fn standings(&self) -> Vec<&Fighter> {
        let mut v: Vec<&Fighter> = self.fighters.iter().filter(|f| f.lives > 0).collect();
        v.sort_by_key(|f| std::cmp::Reverse(f.lives));
        v.extend(self.out.iter().rev().filter_map(|&id| self.find(id)).map(|i| &self.fighters[i]));
        v
    }

    fn hands_needed(&self) -> usize {
        if self.two_hands { 2 } else { 1 }
    }
}

impl Rps {
    /// What a phone can still do while the pieces are moving.
    fn live(&mut self, i: usize, n: u32) {
        let (id, lives) = (self.fighters[i].id, self.fighters[i].lives);
        if (SWITCH..SWITCH + 3).contains(&n) && lives > 0 && self.fighters[i].switch {
            self.fighters[i].switch = false;
            let mine: Vec<(f32, f32)> = self.pieces.iter_mut().filter(|p| p.owner == id && !p.dead).map(|p| {
                p.hand = (n - SWITCH) as u8;
                (p.x, p.y)
            }).collect();
            for (x, y) in mine {
                self.fx.push(Fx::Burst { x, y });
            }
        } else if n == HAUNT && lives == 0 && !self.fighters[i].haunted {
            let live: Vec<usize> = (0..self.pieces.len()).filter(|&k| !self.pieces[k].dead).collect();
            if live.is_empty() {
                return;
            }
            self.fighters[i].haunted = true;
            let k = live[self.rng.below(live.len())];
            self.pieces[k].hand = (self.pieces[k].hand + 1 + self.rng.below(2) as u8) % 3;
            let (x, y) = (self.pieces[k].x, self.pieces[k].y);
            let who = self.fighters[i].name.clone();
            self.fx.push(Fx::Throw { banana: true, to: (x, y), by: who });
        }
    }
}

impl Game for Rps {
    fn act(&mut self, id: u32, action: &Action) {
        let (phase, two) = (self.phase, self.two_hands);
        let in_face = self.face.contains(&id);
        let Some(i) = self.find(id) else { return };
        if let (Phase::Bounce, Action::Choose(n)) = (phase, action) {
            return self.live(i, *n);
        }
        let f = &mut self.fighters[i];
        if f.lives == 0 {
            return;
        }
        let slots = match phase {
            Phase::Pick => f.lives as usize,
            Phase::Duel if two => 2,
            _ => 1,
        };
        match (phase, action) {
            (Phase::Pick, Action::Choose(n)) | (Phase::Duel, Action::Choose(n)) if *n < 3 => {
                if phase == Phase::Duel && !in_face {
                    return;
                }
                let k = f.slot.min(slots - 1);
                f.picks[k] = Some(*n as u8);
                // Move on to the other piece once this one is ready.
                let ready = |k: usize| f.picks[k].is_some() && (phase == Phase::Duel || f.spots[k].is_some());
                if slots == 2 && ready(k) && !ready(1 - k) {
                    f.slot = 1 - k;
                }
            }
            (Phase::Pick, Action::Choose(n)) | (Phase::Duel, Action::Choose(n)) if (SLOT..SLOT + 2).contains(n) => {
                f.slot = ((*n - SLOT) as usize).min(slots - 1);
            }
            (Phase::Pick, Action::Choose(n)) if (POWER..POWER + POWERS.len() as u32).contains(n) => {
                let power = (*n - POWER) as u8;
                if f.offer.contains(&power) {
                    f.power = Some((power, f.slot.min(slots - 1)));
                }
            }
            (Phase::Pick, Action::Spot(x, y)) => {
                let k = f.slot.min(slots - 1);
                f.spots[k] = Some(((*x as f32).clamp(20.0, W - 20.0), (*y as f32).clamp(20.0, H - 40.0)));
                if slots == 2 && f.picks[k].is_some() && (f.picks[1 - k].is_none() || f.spots[1 - k].is_none()) {
                    f.slot = 1 - k;
                }
            }
            (Phase::Keep, Action::Choose(n)) if in_face && (KEEP..KEEP + 2).contains(n) => {
                f.pick = f.picks[(*n - KEEP) as usize];
            }
            _ => {}
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age += dt;
        self.left -= dt;
        match self.phase {
            Phase::Pick => {
                if self.left <= 0.0 {
                    self.launch();
                }
            }
            Phase::Bounce => {
                self.carry += dt;
                while self.carry >= STEP && self.alive() > 2 && !self.one_team() {
                    self.carry -= STEP;
                    let age = self.age - self.carry;
                    self.step(STEP, age);
                }
                let live: Vec<u8> = self.pieces.iter().filter(|p| !p.dead).map(|p| p.hand).collect();
                let stale = self.age > 3.0 && live.iter().all(|&h| Some(&h) == live.first());
                if self.alive() <= 2 || self.one_team() || self.left <= 0.0 || stale || self.quota < 1 {
                    self.enter(Phase::Pause, 1.5);
                }
            }
            Phase::Pause => {
                if self.left <= 0.0 {
                    if self.trial {
                        self.win();
                    } else {
                        self.next_round();
                    }
                }
            }
            Phase::Duel => {
                let need = self.hands_needed();
                let all = self.face.iter().filter_map(|&id| self.find(id)).all(|i| {
                    self.fighters[i].picks.iter().filter(|p| p.is_some()).count() >= need
                });
                if self.left <= 0.0 || all {
                    for id in self.face.clone() {
                        let Some(i) = self.find(id) else { continue };
                        for k in 0..need {
                            if self.fighters[i].picks[k].is_none() {
                                self.fighters[i].picks[k] = Some(self.rng.below(3) as u8);
                            }
                        }
                        if !self.two_hands {
                            self.fighters[i].pick = self.fighters[i].picks[0];
                        }
                    }
                    if self.two_hands {
                        self.enter(Phase::Keep, DUEL_SECS);
                    } else {
                        self.fx.push(Fx::Drumroll);
                        self.enter(Phase::Reveal, REVEAL_SECS);
                    }
                }
            }
            Phase::Keep => {
                let all = self.face.iter().filter_map(|&id| self.find(id)).all(|i| self.fighters[i].pick.is_some());
                if self.left <= 0.0 || all {
                    for id in self.face.clone() {
                        let Some(i) = self.find(id) else { continue };
                        if self.fighters[i].pick.is_none() {
                            self.fighters[i].pick = self.fighters[i].picks[self.rng.below(2)];
                        }
                    }
                    self.fx.push(Fx::Drumroll);
                    self.enter(Phase::Reveal, REVEAL_SECS);
                }
            }
            Phase::Reveal => {
                if self.left <= 0.0 {
                    let idx: Vec<usize> = self.face.iter().filter_map(|&id| self.find(id)).collect();
                    let (Some(&a), Some(&b)) = (idx.first(), idx.get(1)) else { return self.win() };
                    let (x, y) = (self.fighters[a].pick.unwrap_or(0), self.fighters[b].pick.unwrap_or(0));
                    if x == y {
                        return self.duel();
                    }
                    let loser = if beats(x, y) { b } else { a };
                    self.event = 0;
                    self.fighters[loser].lives = 0;
                    self.out.push(self.fighters[loser].id);
                    self.win();
                }
            }
            Phase::Over => {}
        }
    }

    fn skip(&mut self) {
        if matches!(self.phase, Phase::Pick | Phase::Duel | Phase::Keep) {
            self.left = 0.0;
        }
    }

    fn view(&self, id: u32) -> View {
        let round = match self.phase {
            Phase::Duel | Phase::Keep | Phase::Reveal => "Final duel".into(),
            _ if self.trial => "Trial".into(),
            _ => format!("Round {}", self.round),
        };
        let mut v = View {
            title: round,
            sub: if self.alive() == 1 { "One player left".into() } else { format!("{} players left", self.alive()) },
            board: self
                .standings()
                .iter()
                .map(|f| (f.name.clone(), if f.lives > 0 { "●".repeat(f.lives as usize) } else { "out".into() }))
                .collect(),
            ..View::default()
        };
        if self.phase == Phase::Over {
            if self.teams && !self.trial && self.one_team() {
                if let Some(w) = self.face.first().and_then(|&c| self.find(c)).map(|i| self.fighters[i].team) {
                    let mine = self.find(id).is_some_and(|i| self.fighters[i].team == w);
                    v.title = if mine { "Your team won".into() } else { format!("{} team wins", TEAM_NAMES[w]) };
                    v.sub = String::new();
                    return v;
                }
            }
            let champ = (self.face.len() == 1).then(|| self.face[0]);
            v.title = match champ {
                Some(c) if c == id => "You won".into(),
                Some(c) => format!("{} wins", self.name(c)),
                None => "Trial over".into(),
            };
            return v;
        }
        let Some(i) = self.find(id) else {
            v.sub = "You joined late. You're in the next game".into();
            return v;
        };
        let f = &self.fighters[i];
        if self.teams {
            v.color = Some(TEAM_COLORS[f.team]);
            v.news.push(format!("You are on the {} team. Teammates can't hurt you", TEAM_NAMES[f.team]));
        }
        if self.event > 0 {
            let (name, what) = EVENTS[self.event as usize];
            v.news.push(format!("{name}: {what}"));
        }
        if self.crowned() == Some(id) {
            v.news.push("You wear the crown. Others want it".into());
        }
        if f.lives == 0 {
            v.sub = format!("You're a ghost. {} still playing", self.alive());
            if self.phase == Phase::Bounce && !f.haunted {
                v.choices.push(choice("Haunt", "Change one random piece's hand. Once a round", Action::Choose(HAUNT), false));
            }
            return v;
        }
        if self.phase == Phase::Bounce && f.switch {
            v.sub = "Switch hands once while they move".into();
            for h in 0..3 {
                v.choices.push(choice(format!("{} {}", HANDS[h], NAMES[h]), "", Action::Choose(SWITCH + h as u32), false));
            }
        }
        v.big = if f.lives == 2 { "2 pieces".into() } else { "1 piece".into() };
        let hand_label = |k: usize| f.picks[k].map_or("?", |h| HANDS[h as usize]);
        let in_face = self.face.contains(&id);
        let choosing = self.phase == Phase::Pick || (self.phase == Phase::Duel && in_face);
        if choosing {
            v.secs = self.left.max(0.0).ceil() as u32;
            let slots = if self.phase == Phase::Pick { f.lives as usize } else { self.hands_needed() };
            let slot = f.slot.min(slots - 1);
            v.sub = match (self.phase, slots) {
                (Phase::Pick, 2) => "Pick a hand and tap a spot for both pieces".into(),
                (Phase::Pick, _) => "One piece left. Pick a hand and tap a spot".into(),
                (_, 2) => "Throw two hands".into(),
                _ => "Choose your hand".into(),
            };
            if slots == 2 {
                for k in 0..2 {
                    v.choices.push(choice(format!("Piece {} {}", k + 1, hand_label(k)), "", Action::Choose(SLOT + k as u32), slot == k));
                }
            }
            for h in 0..3 {
                v.choices.push(choice(format!("{} {}", HANDS[h], NAMES[h]), "", Action::Choose(h as u32), f.picks[slot] == Some(h as u8)));
            }
            if self.phase == Phase::Pick {
                let mut dots: Vec<Dot> = (0..slots)
                    .filter_map(|k| {
                        f.spots[k].map(|(x, y)| Dot {
                            x: x as u16,
                            y: y as u16,
                            r: 70,
                            color: "#c8372d33".into(),
                            label: format!("{}{}", k + 1, f.picks[k].map_or("", |h| HANDS[h as usize])),
                        })
                    })
                    .collect();
                if self.event == 4 {
                    dots.extend(PILLARS.iter().map(|&(x, y, r)| Dot { x: x as u16, y: y as u16, r: r as u16, color: "#8d96a6".into(), label: String::new() }));
                }
                for &power in &f.offer {
                    let (name, what) = POWERS[power as usize];
                    let mut c = choice(name, what, Action::Choose(POWER + power as u32), f.power == Some((power, slot)));
                    c.group = "Power for this piece (one per round)".into();
                    v.choices.push(c);
                }
                v.pad = Some(Pad { w: W as u16, h: H as u16, tap_h: H as u16, dots, lines: vec![] });
            }
        } else if self.phase == Phase::Keep && in_face {
            v.secs = self.left.max(0.0).ceil() as u32;
            v.sub = "Keep one hand".into();
            for k in 0..2 {
                if let Some(h) = f.picks[k] {
                    v.choices.push(choice(format!("{} {}", HANDS[h as usize], NAMES[h as usize]), "", Action::Choose(KEEP + k as u32), f.pick == Some(h)));
                }
            }
        }
        v
    }

    fn bot_act(&mut self, id: u32) {
        let Some(i) = self.find(id) else { return };
        if self.phase == Phase::Bounce {
            let roll = self.rng.f();
            if roll < 0.002 {
                let n = if self.fighters[i].lives == 0 { HAUNT } else { SWITCH + self.rng.below(3) as u32 };
                self.act(id, &Action::Choose(n));
            }
            return;
        }
        if self.rng.f() > 0.03 {
            return;
        }
        if self.phase == Phase::Pick && self.fighters[i].power.is_none() && self.fighters[i].lives > 0 {
            let power = self.fighters[i].offer[self.rng.below(2)];
            self.act(id, &Action::Choose(POWER + power as u32));
        }
        let f = &self.fighters[i];
        match self.phase {
            Phase::Pick if f.lives > 0 => {
                let k = f.slot.min(f.lives as usize - 1);
                let action = if f.spots[k].is_none() {
                    Action::Spot(self.rng.range(20.0, W - 20.0) as u16, self.rng.range(20.0, H - 40.0) as u16)
                } else if f.picks[k].is_none() {
                    Action::Choose(self.rng.below(3) as u32)
                } else {
                    return;
                };
                self.act(id, &action);
            }
            Phase::Duel if f.picks[f.slot].is_none() => {
                let n = self.rng.below(3) as u32;
                self.act(id, &Action::Choose(n));
            }
            Phase::Keep if f.pick.is_none() => {
                let n = KEEP + self.rng.below(2) as u32;
                self.act(id, &Action::Choose(n));
            }
            _ => {}
        }
    }

    fn over(&self) -> bool {
        self.phase == Phase::Over
    }
    fn take_fx(&mut self) -> Vec<Fx> {
        std::mem::take(&mut self.fx)
    }
}
