//! RPS Royale 2.0: the same rules as the first version, but phones never receive
//! the moving pieces, which is what made rounds one and two lag.
use crate::game::{choice, Fx, Game};
use crate::rng::Rng;
use crate::view::{Action, Dot, Pad, View};

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;
const PICK_SECS: f32 = 10.0;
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
}

pub struct Piece {
    pub owner: u32,
    pub hand: u8,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub dead: bool,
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
    pub face: Vec<u32>,
    /// How many more players may go out this round.
    quota: u32,
    out: Vec<u32>,
    carry: f32,
    fx: Vec<Fx>,
}

impl Rps {
    pub fn new(players: &[(u32, String)], rounds: u32, two_hands: bool, trial: bool, seed: u64) -> Self {
        let fighters = players
            .iter()
            .map(|(id, name)| Fighter {
                id: *id, name: name.clone(), lives: 2,
                picks: [None; 2], spots: [None; 2], pick: None, slot: 0,
            })
            .collect();
        let mut g = Rps {
            rng: Rng::new(seed),
            phase: Phase::Pick,
            left: PICK_SECS,
            age: 0.0,
            round: 0,
            rounds: if trial { 1 } else { rounds.max(1) },
            two_hands,
            trial,
            fighters,
            pieces: vec![],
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

    fn clear_picks(&mut self) {
        for f in &mut self.fighters {
            f.picks = [None; 2];
            f.spots = [None; 2];
            f.pick = None;
            f.slot = 0;
        }
    }

    fn next_round(&mut self) {
        if self.alive() <= 2 && !(self.trial && self.round == 0) {
            return self.duel();
        }
        self.clear_picks();
        self.pieces.clear();
        self.face.clear();
        self.round += 1;
        self.enter(Phase::Pick, PICK_SECS);
    }

    fn duel(&mut self) {
        self.face = self.fighters.iter().filter(|f| f.lives > 0).map(|f| f.id).collect();
        if self.face.len() < 2 {
            return self.win();
        }
        self.clear_picks();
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
                self.pieces.push(Piece { owner: f.id, hand, x, y, vx: a.cos() * 110.0, vy: a.sin() * 110.0, dead: false });
            }
        }
        let rounds_left = (self.rounds + 1).saturating_sub(self.round).max(1);
        self.quota = (self.alive() as u32).saturating_sub(2).div_ceil(rounds_left).max(1);
        self.carry = 0.0;
        self.enter(Phase::Bounce, BOUNCE_SECS);
    }

    fn step(&mut self, dt: f32, age: f32) {
        let r = radius(self.pieces.iter().filter(|p| !p.dead).count());
        let speed = if age > 15.0 { 1.0 + (age - 15.0) * 0.1 } else { 1.0 };
        let (left, top) = (W * shrink(age), H * shrink(age));
        for p in self.pieces.iter_mut().filter(|p| !p.dead) {
            p.x += p.vx * speed * dt;
            p.y += p.vy * speed * dt;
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
        }
        if age < 1.5 {
            return;
        }
        for i in 0..self.pieces.len() {
            for j in i + 1..self.pieces.len() {
                let (a, b) = (&self.pieces[i], &self.pieces[j]);
                if a.dead || b.dead {
                    continue;
                }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                if dx.abs() >= r * 2.0 || dy.abs() >= r * 2.0 {
                    continue;
                }
                let d = dx.hypot(dy);
                if d >= r * 2.0 {
                    continue;
                }
                if a.owner == b.owner || a.hand == b.hand || self.quota < 1 || self.alive() < 3 {
                    let (nx, ny) = if d > 0.0 { (dx / d, dy / d) } else { (1.0, 0.0) };
                    let along = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
                    if along > 0.0 {
                        self.pieces[i].vx -= along * nx;
                        self.pieces[i].vy -= along * ny;
                        self.pieces[j].vx += along * nx;
                        self.pieces[j].vy += along * ny;
                    }
                } else {
                    let loser = if beats(a.hand, b.hand) { j } else { i };
                    let (x, y, owner) = (self.pieces[loser].x, self.pieces[loser].y, self.pieces[loser].owner);
                    self.pieces[loser].dead = true;
                    let Some(f) = self.find(owner) else { continue };
                    self.fighters[f].lives = self.fighters[f].lives.saturating_sub(1);
                    self.fx.push(Fx::Boom { x, y });
                    if self.fighters[f].lives == 0 {
                        self.quota -= 1;
                        self.out.push(owner);
                        self.fx.push(Fx::Out { x, y, name: self.fighters[f].name.clone() });
                    }
                }
            }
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

impl Game for Rps {
    fn act(&mut self, id: u32, action: &Action) {
        let (phase, two) = (self.phase, self.two_hands);
        let in_face = self.face.contains(&id);
        let Some(i) = self.find(id) else { return };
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
                while self.carry >= STEP && self.alive() > 2 {
                    self.carry -= STEP;
                    let age = self.age - self.carry;
                    self.step(STEP, age);
                }
                let live: Vec<u8> = self.pieces.iter().filter(|p| !p.dead).map(|p| p.hand).collect();
                let stale = self.age > 3.0 && live.iter().all(|&h| Some(&h) == live.first());
                if self.alive() <= 2 || self.left <= 0.0 || stale || self.quota < 1 {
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
        if f.lives == 0 {
            v.sub = format!("You're out. {} still playing", self.alive());
            return v;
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
                let dots = (0..slots)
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
                v.pad = Some(Pad { w: W as u16, h: H as u16, tap_h: H as u16, dots });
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
        if self.rng.f() > 0.03 {
            return;
        }
        let Some(i) = self.find(id) else { return };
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
