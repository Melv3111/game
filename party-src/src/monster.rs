//! Monster Royale: build a monster, pick upgrades, watch them brawl,
//! and settle the last two with a three-hit showdown.
//! Numbers that are still up for decision are the constants and tables below.
use crate::game::{Fx, Game, COLORS};
use crate::rng::Rng;
use crate::view::{Action, Card, Choice, View};
use std::collections::HashMap;

pub const DEFAULT_ROUNDS: u32 = 5;
pub const HITS_TO_WIN: u8 = 4;
const BUILD_SECS: f32 = 60.0;
const UPGRADE_SECS: f32 = 15.0;
const RESULT_SECS: f32 = 6.0;
const MOVE_SECS: f32 = 10.0;
const DRUM_SECS: f32 = 3.0;
const REVEAL_SECS: f32 = 3.5;
/// After this long everyone starts taking damage, so a brawl always ends.
const SUDDEN_DEATH: f32 = 30.0;
/// The ring of fire starts closing after this long.
const RING_START: f32 = 7.0;
/// Share of full health a survivor gets back between rounds without resting.
const RECOVER: f32 = 0.4;
const STANCE: u32 = 10;
const REST: u32 = 20;
const REROLL: u32 = 21;
const UNLEASH: u32 = 30;
pub const SUPER: u8 = 3;

/// Battle plans, picked every round: name and what it does.
pub const STANCES: [(&str, &str); 5] = [
    ("Brawl", "Fight whoever is closest"),
    ("Berserk", "Hit 30% harder, take 25% more"),
    ("Turtle", "Take 35% less, hit 25% softer, crawl"),
    ("Vulture", "Chase the weakest and finish them"),
    ("Hunter", "Chase the body you beat, run fast"),
];

/// Pairs of upgrades that unlock something extra.
pub const COMBOS: [(u8, u8, &str, &str); 5] = [
    (WINGS, CLAWS, "Falcon", "attacks even faster"),
    (FIRE, BOOM, "Inferno", "breathes fire twice as often"),
    (IRON, SPIKES, "Fortress", "double spike damage"),
    (FISTS, FANGS, "Brute", "hits 25% harder"),
    (PHOENIX, HEART, "Undying", "gets up with most of its health"),
];

/// Each body's once-a-round power, fired from the phone.
pub const SPECIALS: [(&str, &str); 3] = [
    ("Ground slam", "Hurt and stun everyone close"),
    ("Dash strike", "Jump to the weakest and hit twice as hard"),
    ("Needle burst", "Spikes fly at everyone nearby"),
];
const SNACKS_PER_MONSTER: u8 = 2;

pub const ARENA: (f32, f32, f32, f32) = (60.0, 170.0, 1860.0, 1000.0);
pub fn center() -> (f32, f32) {
    ((ARENA.0 + ARENA.2) / 2.0, (ARENA.1 + ARENA.3) / 2.0)
}


pub struct Body {
    pub name: &'static str,
    pub desc: &'static str,
    hp: f32,
    speed: f32,
    hit: f32,
    every: f32,
    dodge: f32,
    thorns: f32,
    beats: u8,
}

pub const BODIES: [Body; 3] = [
    Body { name: "Chunky", desc: "Takes many hits but slow. Beats Spiky.", hp: 124.0, speed: 95.0, hit: 12.0, every: 1.0, dodge: 0.0, thorns: 0.0, beats: 2 },
    Body { name: "Speedy", desc: "Dodges and strikes first, but fragile. Beats Chunky.", hp: 123.0, speed: 190.0, hit: 14.0, every: 0.75, dodge: 0.32, thorns: 0.0, beats: 0 },
    Body { name: "Spiky", desc: "Hurts attackers, weak attacks. Beats Speedy.", hp: 126.0, speed: 130.0, hit: 11.0, every: 0.95, dodge: 0.0, thorns: 5.0, beats: 1 },
];
const BEATS_BONUS: f32 = 1.3;

pub struct Upgrade {
    pub name: &'static str,
    pub desc: &'static str,
}

pub const FISTS: u8 = 0;
pub const WINGS: u8 = 1;
pub const FIRE: u8 = 2;
pub const BOOM: u8 = 3;
pub const HEART: u8 = 4;
pub const IRON: u8 = 5;
pub const FANGS: u8 = 6;
pub const SPIKES: u8 = 7;
pub const CLAWS: u8 = 8;
pub const PHOENIX: u8 = 9;

pub const UPGRADES: [Upgrade; 10] = [
    Upgrade { name: "Giant fists", desc: "Hits 40% harder" },
    Upgrade { name: "Wings", desc: "Much faster, dodges more" },
    Upgrade { name: "Fire breath", desc: "Burns from a distance" },
    Upgrade { name: "Boom belly", desc: "Explodes when beaten" },
    Upgrade { name: "Extra heart", desc: "35% more health" },
    Upgrade { name: "Iron skin", desc: "Takes 20% less damage" },
    Upgrade { name: "Vampire fangs", desc: "Heals when it hits" },
    Upgrade { name: "Spike coat", desc: "Hurts whoever hits it" },
    Upgrade { name: "Turbo claws", desc: "Attacks faster" },
    Upgrade { name: "Second wind", desc: "Gets back up once each round" },
];

pub const MOVES: [(&str, &str, &str); 4] = [
    ("Smash", "👊", "Beats Grab"),
    ("Block", "🛡️", "Beats Smash"),
    ("Grab", "🤲", "Beats Block"),
    ("Super", "⚡", "Once only. Beats all three and counts double"),
];

/// Which of two showdown moves lands a hit: Some(0), Some(1) or a clash.
pub fn duel_winner(a: u8, b: u8) -> Option<usize> {
    let beats = |x, y| matches!((x, y), (0, 2) | (2, 1) | (1, 0)) || (x == SUPER && y != SUPER);
    if beats(a, b) {
        Some(0)
    } else if beats(b, a) {
        Some(1)
    } else {
        None
    }
}

#[derive(Clone)]
pub struct Monster {
    /// Player id.
    pub id: u32,
    pub owner: String,
    pub name: String,
    pub color: u8,
    pub body: u8,
    pub upgrades: Vec<u8>,
    pub ready: bool,
    pub alive: bool,
    pub hp: f32,
    pub x: f32,
    pub y: f32,
    pub stun: f32,
    /// Seconds since it last attacked or was hit, for the animation.
    pub lunge: f32,
    pub flash: f32,
    cooldown: f32,
    breath: f32,
    revived: bool,
    snacks: u8,
    offer: Vec<u8>,
    picked: bool,
    pub kos: u32,
    pub stance: u8,
    pub coins: u32,
    /// The special has not been used this round.
    pub charged: bool,
}

impl Monster {
    pub fn combo(&self, n: usize) -> bool {
        let (a, b, ..) = COMBOS[n];
        self.upgrades.contains(&a) && self.upgrades.contains(&b)
    }
    pub fn count(&self, u: u8) -> f32 {
        self.upgrades.iter().filter(|&&x| x == u).count() as f32
    }
    fn stats(&self) -> &'static Body {
        &BODIES[self.body as usize]
    }
    pub fn max_hp(&self) -> f32 {
        self.stats().hp * (1.0 + 0.35 * self.count(HEART))
    }
    /// Monsters grow as they collect upgrades.
    pub fn radius(&self) -> f32 {
        let base = if self.body == 0 { 40.0 } else { 34.0 };
        base + 3.0 * self.upgrades.len().min(8) as f32
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Build,
    Upgrade,
    Fight,
    Results,
    Move,
    Drum,
    Reveal,
    Over,
}

#[derive(Default)]
pub struct Showdown {
    pub pair: [u32; 2],
    pub score: [u8; 2],
    pub moves: [Option<u8>; 2],
    /// Who landed the last hit.
    pub last: Option<usize>,
    pub used_super: [bool; 2],
    /// Every move revealed so far, for the mind games.
    pub history: [Vec<u8>; 2],
}

pub struct Royale {
    rng: Rng,
    pub phase: Phase,
    /// Seconds left in a timed phase.
    pub left: f32,
    /// Seconds spent in this phase.
    pub age: f32,
    pub round: u32,
    pub rounds: u32,
    pub trial: bool,
    pub monsters: Vec<Monster>,
    /// Beaten monsters, first out first.
    pub outs: Vec<u32>,
    pub out_this_round: Vec<u32>,
    target: usize,
    settled: f32,
    backing: HashMap<u32, u32>,
    threw: Vec<u32>,
    news: HashMap<u32, Vec<String>>,
    pub showdown: Showdown,
    pub winner: Option<u32>,
    pub fx: Vec<Fx>,
}

impl Royale {
    pub fn new(players: &[(u32, String)], rounds: u32, trial: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let monsters = players
            .iter()
            .map(|(id, owner)| Monster {
                id: *id,
                owner: owner.clone(),
                name: owner.clone(),
                color: rng.below(COLORS.len()) as u8,
                body: rng.below(BODIES.len()) as u8,
                upgrades: vec![],
                ready: false,
                alive: true,
                hp: 1.0,
                x: 0.0,
                y: 0.0,
                stun: 0.0,
                lunge: 9.0,
                flash: 9.0,
                cooldown: 0.0,
                breath: 0.0,
                revived: false,
                snacks: 0,
                offer: vec![],
                picked: false,
                kos: 0,
                stance: 0,
                coins: 1,
                charged: false,
            })
            .collect();
        let mut g = Royale {
            rng,
            phase: Phase::Build,
            left: BUILD_SECS,
            age: 0.0,
            round: 0,
            rounds: if trial { 1 } else { rounds.max(1) },
            trial,
            monsters,
            outs: vec![],
            out_this_round: vec![],
            target: 2,
            settled: 0.0,
            backing: HashMap::new(),
            threw: vec![],
            news: HashMap::new(),
            showdown: Showdown::default(),
            winner: None,
            fx: vec![],
        };
        for i in 0..g.monsters.len() {
            g.monsters[i].hp = g.monsters[i].max_hp();
        }
        g
    }

    pub fn monster(&self, id: u32) -> Option<&Monster> {
        self.monsters.iter().find(|m| m.id == id)
    }
    fn index(&self, id: u32) -> Option<usize> {
        self.monsters.iter().position(|m| m.id == id)
    }
    pub fn alive(&self) -> usize {
        self.monsters.iter().filter(|m| m.alive).count()
    }
    fn tell(&mut self, id: u32, what: impl Into<String>) {
        let list = self.news.entry(id).or_default();
        list.insert(0, what.into());
        list.truncate(3);
    }
    fn enter(&mut self, phase: Phase, secs: f32) {
        self.phase = phase;
        self.left = secs;
        self.age = 0.0;
    }

    /// Stance, rest or reroll between rounds.
    fn plan(&mut self, id: u32, n: u32) {
        let Some(i) = self.index(id) else { return };
        if !self.monsters[i].alive {
            return;
        }
        if (STANCE..STANCE + STANCES.len() as u32).contains(&n) {
            self.monsters[i].stance = (n - STANCE) as u8;
        } else if n == REST && !self.monsters[i].picked {
            let m = &mut self.monsters[i];
            m.hp = m.max_hp();
            m.coins += 1;
            m.picked = true;
        } else if n == REROLL && !self.monsters[i].picked && self.monsters[i].coins > 0 {
            self.monsters[i].coins -= 1;
            self.offer(i);
        }
    }

    fn offer(&mut self, i: usize) {
        let mut pool: Vec<u8> = (0..UPGRADES.len() as u8).collect();
        self.monsters[i].offer = (0..3).map(|_| pool.remove(self.rng.below(pool.len()))).collect();
    }

    /// The once-a-round special. When to press it is the whole game.
    fn unleash(&mut self, id: u32) {
        let Some(i) = self.index(id) else { return };
        let m = &self.monsters[i];
        if !m.alive || !m.charged || m.stun > 0.0 || self.age < 1.5 || self.alive() <= self.target {
            return;
        }
        let (x, y, body, name) = (m.x, m.y, m.body as usize, m.name.clone());
        let hit = m.stats().hit * (1.0 + 0.4 * m.count(FISTS));
        self.monsters[i].charged = false;
        self.fx.push(Fx::Callout(format!("{name}: {}", SPECIALS[body].0)));
        self.fx.push(Fx::Sfx(["slam", "zap", "needles"][body % 3]));
        let near = |g: &Royale, reach: f32| -> Vec<usize> {
            (0..g.monsters.len())
                .filter(|&j| j != i && g.monsters[j].alive && (g.monsters[j].x - x).hypot(g.monsters[j].y - y) < reach)
                .collect()
        };
        match body {
            0 => {
                self.fx.push(Fx::Boom { x, y });
                for j in near(self, 250.0) {
                    self.monsters[j].stun = 1.0;
                    self.damage(j, 12.0, Some(i));
                }
            }
            1 => {
                let weakest = (0..self.monsters.len())
                    .filter(|&j| j != i && self.monsters[j].alive)
                    .min_by(|&a, &b| self.monsters[a].hp.total_cmp(&self.monsters[b].hp));
                if let Some(j) = weakest {
                    let (tx, ty) = (self.monsters[j].x, self.monsters[j].y);
                    self.fx.push(Fx::Dash { from: (x, y), to: (tx, ty) });
                    self.monsters[i].x = tx - 50.0;
                    self.monsters[i].y = ty;
                    self.monsters[i].lunge = 0.0;
                    self.damage(j, hit * 3.0, Some(i));
                }
            }
            _ => {
                self.fx.push(Fx::Burst { x, y });
                for j in near(self, 300.0) {
                    self.damage(j, 30.0, Some(i));
                }
            }
        }
    }

    /// How far the safe ring reaches right now, as half width and half height.
    pub fn ring(&self) -> (f32, f32) {
        let t = ((self.age - RING_START) / (SUDDEN_DEATH - RING_START)).clamp(0.0, 1.0);
        (1150.0 - 850.0 * t, 640.0 - 440.0 * t)
    }

    /// A knocked out player (or a latecomer) helps the monster they back. Once per round.
    fn throw(&mut self, id: u32, banana: bool) {
        if self.monster(id).is_some_and(|m| m.alive) || self.threw.contains(&id) {
            return;
        }
        let Some(fan) = self.backing.get(&id).copied().and_then(|t| self.index(t)) else { return };
        if !self.monsters[fan].alive {
            return;
        }
        let by = self.monster(id).map_or_else(|| "The crowd".into(), |m| m.owner.clone());
        let target = if banana {
            let (x, y) = (self.monsters[fan].x, self.monsters[fan].y);
            let near = (0..self.monsters.len())
                .filter(|&j| j != fan && self.monsters[j].alive)
                .min_by(|&a, &b| {
                    let d = |j: usize| (self.monsters[j].x - x).powi(2) + (self.monsters[j].y - y).powi(2);
                    d(a).total_cmp(&d(b))
                });
            let Some(j) = near else { return };
            self.monsters[j].stun = 2.5;
            let pid = self.monsters[j].id;
            self.tell(pid, format!("You slipped on {by}'s banana peel"));
            j
        } else {
            let m = &mut self.monsters[fan];
            if m.snacks >= SNACKS_PER_MONSTER {
                return;
            }
            m.snacks += 1;
            m.hp = (m.hp + m.max_hp() * 0.25).min(m.max_hp());
            let pid = m.id;
            self.tell(pid, format!("{by} threw you a snack"));
            fan
        };
        self.threw.push(id);
        let to = (self.monsters[target].x, self.monsters[target].y);
        self.fx.push(Fx::Throw { banana, to, by });
    }

    fn next_round(&mut self) {
        let alive = self.alive();
        if alive <= 2 && !self.trial {
            return self.start_showdown();
        }
        self.round += 1;
        self.threw.clear();
        self.out_this_round.clear();
        for m in &mut self.monsters {
            if !m.alive {
                continue;
            }
            m.picked = false;
            m.hp = (m.hp + m.max_hp() * RECOVER).min(m.max_hp());
            if self.round > 1 {
                m.coins += 1;
            }
        }
        for i in 0..self.monsters.len() {
            if self.monsters[i].alive {
                self.offer(i);
            }
        }
        self.enter(Phase::Upgrade, UPGRADE_SECS);
    }

    fn start_fight(&mut self) {
        // No pick means a random one.
        for m in &mut self.monsters {
            if m.alive && !m.picked && !m.offer.is_empty() {
                let u = m.offer[self.rng.below(m.offer.len())];
                m.upgrades.push(u);
                m.picked = true;
            }
        }
        let alive = self.alive();
        let rounds_left = (self.rounds + 1).saturating_sub(self.round).max(1) as usize;
        self.target = if self.trial {
            (alive / 2).max(1)
        } else {
            alive - (alive - 2).div_ceil(rounds_left)
        };
        // Spread the survivors over a shuffled grid.
        let mut order: Vec<usize> = (0..self.monsters.len()).filter(|&i| self.monsters[i].alive).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, self.rng.below(i + 1));
        }
        let cols = (order.len() as f32 * 2.0).sqrt().ceil().max(1.0) as usize;
        let rows = order.len().div_ceil(cols).max(1);
        let (x0, y0, x1, y1) = ARENA;
        for (n, &i) in order.iter().enumerate() {
            let jitter = (self.rng.range(-25.0, 25.0), self.rng.range(-25.0, 25.0));
            let cooldown = if self.monsters[i].body == 1 { 0.0 } else { self.rng.range(0.4, 0.8) };
            let m = &mut self.monsters[i];
            m.x = x0 + (x1 - x0) * ((n % cols) as f32 + 0.5) / cols as f32 + jitter.0;
            m.y = y0 + (y1 - y0) * ((n / cols) as f32 + 0.5) / rows as f32 + jitter.1;
            m.cooldown = cooldown;
            m.charged = true;
            m.breath = self.rng.range(1.5, 3.0);
            m.revived = false;
            m.snacks = 0;
            m.stun = 0.0;
        }
        self.settled = 0.0;
        self.enter(Phase::Fight, SUDDEN_DEATH);
    }

    fn fight(&mut self, dt: f32) {
        if self.alive() <= self.target {
            self.settled += dt;
            if self.settled > 2.0 {
                self.enter(Phase::Results, RESULT_SECS);
            }
            return;
        }
        // The first second and a half is for everyone to find their monster.
        if self.age < 1.5 {
            return;
        }
        let n = self.monsters.len();
        for i in 0..n {
            if !self.monsters[i].alive {
                continue;
            }
            let (rx, ry) = self.ring();
            let (cx, cy) = center();
            let outside = ((self.monsters[i].x - cx) / rx).powi(2) + ((self.monsters[i].y - cy) / ry).powi(2) > 1.0;
            if outside {
                self.damage(i, 9.0 * dt, None);
                if !self.monsters[i].alive {
                    continue;
                }
            }
            if self.age > SUDDEN_DEATH {
                let d = (self.age - SUDDEN_DEATH) * 4.0 * dt;
                self.damage(i, d, None);
                if !self.monsters[i].alive {
                    continue;
                }
            }
            {
                let m = &mut self.monsters[i];
                m.cooldown -= dt;
                m.breath -= dt;
                if m.stun > 0.0 {
                    m.stun -= dt;
                    continue;
                }
            }
            let (x, y, r) = (self.monsters[i].x, self.monsters[i].y, self.monsters[i].radius());
            let dist = |m: &Monster| ((m.x - x).powi(2) + (m.y - y).powi(2)).sqrt();
            let (stance, beats) = (self.monsters[i].stance, self.monsters[i].stats().beats);
            // Lower is a better target.
            let want = |o: &Monster| match stance {
                3 => dist(o) + o.hp * 7.0,
                4 if o.body == beats => dist(o) * 0.35,
                _ => dist(o),
            };
            let Some(j) = (0..n)
                .filter(|&j| j != i && self.monsters[j].alive)
                .min_by(|&a, &b| want(&self.monsters[a]).total_cmp(&want(&self.monsters[b])))
            else {
                break;
            };
            let d = dist(&self.monsters[j]);
            let (tx, ty) = (self.monsters[j].x, self.monsters[j].y);
            let reach = r + self.monsters[j].radius() + 12.0;
            let m = &self.monsters[i];
            let speed = m.stats().speed * (1.0 + 0.4 * m.count(WINGS)) * [1.0, 1.1, 0.5, 1.2, 1.35][m.stance as usize];
            if m.count(FIRE) > 0.0 && m.breath <= 0.0 && d < 330.0 {
                let burn = 14.0 * m.count(FIRE);
                self.monsters[i].breath = if self.monsters[i].combo(1) { 1.5 } else { 3.0 };
                self.fx.push(Fx::Fire { from: (x, y), to: (tx, ty) });
                self.damage(j, burn, Some(i));
            }
            // Caught in the fire with nothing in reach: get back inside.
            if outside && d > reach {
                let (hx, hy) = (cx - x, cy - y);
                let l = hx.hypot(hy).max(1.0);
                let m = &mut self.monsters[i];
                m.x += hx / l * speed * dt;
                m.y += hy / l * speed * dt;
            } else if d > reach {
                let step = (speed * dt).min(d - reach);
                let m = &mut self.monsters[i];
                m.x += (tx - x) / d * step;
                m.y += (ty - y) / d * step;
            } else if self.monsters[i].cooldown <= 0.0 && self.monsters[j].alive {
                self.attack(i, j);
            }
        }
        self.separate();
    }

    fn attack(&mut self, i: usize, j: usize) {
        let (a, d) = (&self.monsters[i], &self.monsters[j]);
        let mut hit = a.stats().hit * (1.0 + 0.4 * a.count(FISTS));
        hit *= [1.0, 1.3, 0.75, 1.0, 1.0][a.stance as usize];
        if a.stance == 3 && d.hp < d.max_hp() * 0.5 {
            hit *= 1.3;
        }
        if a.combo(3) {
            hit *= 1.25;
        }
        hit *= [1.0, 1.25, 0.65, 1.0, 1.0][d.stance as usize];
        if a.stats().beats == d.body {
            hit *= BEATS_BONUS;
        }
        hit *= self.rng.range(0.85, 1.15);
        let dodge = (d.stats().dodge + 0.12 * d.count(WINGS)).min(0.5);
        let thorns = (d.stats().thorns + 5.0 * d.count(SPIKES)) * if d.combo(2) { 2.0 } else { 1.0 };
        let leech = 0.35 * a.count(FANGS);
        let every = a.stats().every / (1.0 + 0.3 * a.count(CLAWS) + if a.combo(0) { 0.35 } else { 0.0 });
        let at = (d.x, d.y);
        self.monsters[i].cooldown = every;
        self.monsters[i].lunge = 0.0;
        if self.rng.f() < dodge {
            self.fx.push(Fx::Dodge { x: at.0, y: at.1 });
            return;
        }
        self.fx.push(Fx::Hit { x: at.0, y: at.1 });
        let done = self.damage(j, hit, Some(i));
        let m = &mut self.monsters[i];
        m.hp = (m.hp + done * leech).min(m.max_hp());
        if thorns > 0.0 {
            self.damage(i, thorns, Some(j));
        }
    }

    /// Returns the damage done. Never knocks out more than this round's quota.
    fn damage(&mut self, j: usize, amount: f32, by: Option<usize>) -> f32 {
        if !self.monsters[j].alive {
            return 0.0;
        }
        let quota_met = self.alive() <= self.target;
        let m = &mut self.monsters[j];
        let amount = amount * 0.8f32.powf(m.count(IRON));
        m.flash = if by.is_some() { 0.0 } else { m.flash };
        m.hp -= amount;
        if m.hp > 0.0 {
            return amount;
        }
        if quota_met {
            m.hp = 1.0;
            return amount;
        }
        if m.count(PHOENIX) > 0.0 && !m.revived {
            m.revived = true;
            m.hp = m.max_hp() * if m.combo(4) { 0.8 } else { 0.35 };
            let id = m.id;
            self.tell(id, "Second wind got you back up");
            return amount;
        }
        let (id, x, y, boom, name) = (m.id, m.x, m.y, m.count(BOOM), m.name.clone());
        self.knock_out(id);
        self.fx.push(Fx::Out { x, y, name: name.clone() });
        if let Some(a) = by {
            if a != j {
                self.monsters[a].kos += 1;
                self.monsters[a].coins += 1;
                let (aid, aname) = (self.monsters[a].id, self.monsters[a].name.clone());
                self.tell(aid, format!("You knocked out {name}"));
                self.tell(id, format!("{aname} knocked you out"));
            }
        } else {
            self.tell(id, "Sudden death got you");
        }
        if boom > 0.0 {
            self.fx.push(Fx::Boom { x, y });
            for k in 0..self.monsters.len() {
                let o = &self.monsters[k];
                if o.alive && (o.x - x).powi(2) + (o.y - y).powi(2) < 240.0 * 240.0 {
                    self.damage(k, 35.0 * boom, Some(j));
                }
            }
        }
        amount
    }

    fn knock_out(&mut self, id: u32) {
        if let Some(i) = self.index(id) {
            self.monsters[i].alive = false;
            self.monsters[i].hp = 0.0;
            self.outs.push(id);
            self.out_this_round.push(id);
        }
    }

    fn separate(&mut self) {
        let n = self.monsters.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.monsters[i], &self.monsters[j]);
                if !a.alive || !b.alive {
                    continue;
                }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let d = (dx * dx + dy * dy).sqrt();
                let gap = a.radius() + b.radius() - d;
                if gap <= 0.0 {
                    continue;
                }
                let (nx, ny) = if d > 0.01 { (dx / d, dy / d) } else { (1.0, 0.0) };
                self.monsters[i].x -= nx * gap / 2.0;
                self.monsters[i].y -= ny * gap / 2.0;
                self.monsters[j].x += nx * gap / 2.0;
                self.monsters[j].y += ny * gap / 2.0;
            }
        }
        let (x0, y0, x1, y1) = ARENA;
        for m in &mut self.monsters {
            m.x = m.x.clamp(x0, x1);
            m.y = m.y.clamp(y0, y1);
        }
    }

    fn start_showdown(&mut self) {
        let mut pair = self.monsters.iter().filter(|m| m.alive).map(|m| m.id);
        let (Some(a), Some(b)) = (pair.next(), pair.next()) else {
            self.winner = self.monsters.iter().find(|m| m.alive).map(|m| m.id);
            return self.enter(Phase::Over, 0.0);
        };
        self.showdown = Showdown { pair: [a, b], ..Default::default() };
        self.tell(a, "You are a giant now");
        self.tell(b, "You are a giant now");
        self.fx.push(Fx::Fanfare);
        self.enter(Phase::Move, MOVE_SECS);
    }

    fn reveal(&mut self) {
        let [a, b] = [self.showdown.moves[0].unwrap_or(0), self.showdown.moves[1].unwrap_or(0)];
        self.showdown.last = duel_winner(a, b);
        match self.showdown.last {
            Some(s) => {
                let mv = [a, b][s];
                self.showdown.score[s] += if mv == SUPER { 2 } else { 1 };
                let (w, l) = (self.showdown.pair[s], self.showdown.pair[1 - s]);
                self.tell(w, "Your hit landed");
                self.tell(l, "You got hit");
            }
            None => {
                for id in self.showdown.pair {
                    self.tell(id, "Clash, nobody got hit");
                }
            }
        }
        for (side, mv) in [a, b].into_iter().enumerate() {
            self.showdown.history[side].push(mv);
            if mv == SUPER {
                self.showdown.used_super[side] = true;
            }
        }
        self.fx.push(Fx::Clash);
        self.fx.push(Fx::Sfx(["smash", "block", "grab", "super"][a.max(b) as usize % 4]));
        self.enter(Phase::Reveal, REVEAL_SECS);
    }

    fn card(&self, m: &Monster) -> Card {
        Card {
            name: m.name.clone(),
            color: m.color,
            body: m.body,
            upgrades: m.upgrades.clone(),
            hp: (100.0 * m.hp / m.max_hp()).clamp(0.0, 100.0) as u8,
            alive: m.alive,
        }
    }

    /// Survivors first, then everyone else from last out to first out.
    pub fn standings(&self) -> Vec<&Monster> {
        let mut list: Vec<&Monster> = self.monsters.iter().filter(|m| m.alive).collect();
        list.sort_by_key(|m| (Some(m.id) != self.winner, std::cmp::Reverse(m.kos)));
        list.extend(self.outs.iter().rev().filter_map(|&id| self.monster(id)));
        list
    }
}

impl Game for Royale {
    fn act(&mut self, id: u32, action: &Action) {
        match (self.phase, action) {
            (Phase::Build, Action::Build { color, body, name }) => {
                if let Some(i) = self.index(id) {
                    let m = &mut self.monsters[i];
                    m.color = (*color as usize % COLORS.len()) as u8;
                    m.body = (*body as usize % BODIES.len()) as u8;
                    m.name = if name.trim().is_empty() { m.owner.clone() } else { crate::lobby::clean_name(name) };
                    m.hp = m.max_hp();
                    m.ready = true;
                }
            }
            (Phase::Upgrade, Action::Upgrade(n)) => {
                if let Some(i) = self.index(id) {
                    let m = &mut self.monsters[i];
                    if m.alive && !m.picked {
                        if let Some(&u) = m.offer.get(*n as usize) {
                            let before = m.max_hp();
                            m.upgrades.push(u);
                            m.picked = true;
                            m.hp += m.max_hp() - before;
                        }
                    }
                }
            }
            (Phase::Upgrade, Action::Choose(n)) => self.plan(id, *n),
            (Phase::Fight, Action::Choose(UNLEASH)) => self.unleash(id),
            (_, Action::Back(t)) => {
                let watching = self.monster(id).map_or(true, |m| !m.alive);
                if watching && self.monster(*t).is_some_and(|m| m.alive) {
                    self.backing.insert(id, *t);
                }
            }
            (Phase::Fight, Action::Snack) => self.throw(id, false),
            (Phase::Fight, Action::Banana) => self.throw(id, true),
            (Phase::Move, Action::Move(mv)) if (*mv as usize) < MOVES.len() => {
                if let Some(side) = self.showdown.pair.iter().position(|&p| p == id) {
                    if *mv != SUPER || !self.showdown.used_super[side] {
                        self.showdown.moves[side] = Some(*mv);
                    }
                }
            }
            _ => {}
        }
    }

    /// Host's "hurry up" button.
    fn skip(&mut self) {
        match self.phase {
            Phase::Build | Phase::Upgrade | Phase::Results | Phase::Move | Phase::Reveal => self.left = 0.0,
            _ => {}
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age += dt;
        self.left -= dt;
        for m in &mut self.monsters {
            m.lunge += dt;
            m.flash += dt;
        }
        match self.phase {
            Phase::Build => {
                let all = self.monsters.iter().all(|m| m.ready);
                if self.left <= 0.0 || (all && self.age > 1.0) {
                    self.next_round();
                }
            }
            Phase::Upgrade => {
                let all = self.monsters.iter().all(|m| !m.alive || m.picked);
                if self.left <= 0.0 || (all && self.age > 1.0) {
                    self.start_fight();
                }
            }
            Phase::Fight => self.fight(dt),
            Phase::Results => {
                if self.left <= 0.0 {
                    if self.trial {
                        self.enter(Phase::Over, 0.0);
                    } else {
                        self.next_round();
                    }
                }
            }
            Phase::Move => {
                let all = self.showdown.moves.iter().all(Option::is_some);
                if self.left <= 0.0 || (all && self.age > 0.5) {
                    for side in 0..2 {
                        if self.showdown.moves[side].is_none() {
                            self.showdown.moves[side] = Some(self.rng.below(3) as u8);
                        }
                    }
                    self.fx.push(Fx::Drumroll);
                    self.enter(Phase::Drum, DRUM_SECS);
                }
            }
            Phase::Drum => {
                if self.left <= 0.0 {
                    self.reveal();
                }
            }
            Phase::Reveal => {
                if self.left <= 0.0 {
                    if let Some(side) = (0..2).find(|&s| self.showdown.score[s] >= HITS_TO_WIN) {
                        let loser = self.showdown.pair[1 - side];
                        self.knock_out(loser);
                        self.winner = Some(self.showdown.pair[side]);
                        self.fx.push(Fx::Fanfare);
                        self.enter(Phase::Over, 0.0);
                    } else {
                        self.showdown.moves = [None, None];
                        self.enter(Phase::Move, MOVE_SECS);
                    }
                }
            }
            Phase::Over => {}
        }
    }

    /// Bots pick at random, so one person can try the whole game.
    /// Bots build toward combos, pick a plan that fits their health, press the
    /// special when it will land, and read their rival in the showdown.
    fn bot_act(&mut self, id: u32) {
        let r = self.rng.f();
        let mine = self.monster(id).map(|m| (m.ready, m.alive, m.picked));
        match (self.phase, mine) {
            (Phase::Build, Some((false, ..))) if r < 0.05 => {
                let action = Action::Build {
                    color: self.rng.below(COLORS.len()) as u8,
                    body: self.rng.below(BODIES.len()) as u8,
                    name: String::new(),
                };
                self.act(id, &action);
            }
            (Phase::Upgrade, Some((_, true, false))) if r < 0.05 => {
                let Some(m) = self.monster(id) else { return };
                let health = m.hp / m.max_hp();
                let mut best = (0u8, -1);
                for (n, &u) in m.offer.iter().enumerate() {
                    let mut score = 0;
                    for c in &COMBOS {
                        let other = if c.0 == u { Some(c.1) } else if c.1 == u { Some(c.0) } else { None };
                        if let Some(o) = other {
                            score = score.max(if m.upgrades.contains(&o) { 3 } else { 1 });
                        }
                    }
                    if score > best.1 {
                        best = (n as u8, score);
                    }
                }
                // Hunter, Vulture or Turtle, by how healthy it is.
                let plan = if health > 0.75 { 4 } else if health > 0.45 { 3 } else { 2 };
                self.act(id, &Action::Choose(STANCE + plan));
                let action = if health < 0.35 { Action::Choose(REST) } else { Action::Upgrade(best.0) };
                self.act(id, &action);
            }
            (Phase::Fight, Some((_, true, _))) if r < 0.03 => {
                let Some(m) = self.monster(id) else { return };
                let others = self.monsters.iter().filter(|o| o.alive && o.id != id);
                let good = if m.body == 1 {
                    others.map(|o| o.hp).fold(f32::MAX, f32::min) < m.stats().hit * 3.5
                } else {
                    others.filter(|o| (o.x - m.x).hypot(o.y - m.y) < 240.0).count() >= 2
                };
                if good || self.age > 12.0 {
                    self.unleash(id);
                }
            }
            (Phase::Move, _) if r < 0.03 && self.showdown.pair.contains(&id) => {
                let side = usize::from(self.showdown.pair[1] == id);
                let seen = &self.showdown.history[1 - side];
                let favourite = (0..3u8).max_by_key(|&mv| seen.iter().filter(|&&s| s == mv).count()).unwrap_or(0);
                let behind = self.showdown.score[1 - side] > self.showdown.score[side];
                let n = if !self.showdown.used_super[side] && (behind || self.rng.f() < 0.2) {
                    SUPER
                } else if !seen.is_empty() && self.rng.f() < 0.65 {
                    // Block beats Smash, Grab beats Block, Smash beats Grab.
                    (favourite + 1) % 3
                } else {
                    self.rng.below(3) as u8
                };
                self.act(id, &Action::Move(n));
            }
            (_, Some((_, false, _))) if r < 0.02 => {
                let backed = self.backing.get(&id).and_then(|&t| self.monster(t)).is_some_and(|m| m.alive);
                if !backed {
                    let strongest = self.monsters.iter().filter(|m| m.alive).max_by(|a, b| a.hp.total_cmp(&b.hp)).map(|m| m.id);
                    if let Some(t) = strongest {
                        self.act(id, &Action::Back(t));
                    }
                } else if self.phase == Phase::Fight && r < 0.002 {
                    let a = if r < 0.001 { Action::Snack } else { Action::Banana };
                    self.act(id, &a);
                }
            }
            _ => {}
        }
    }

    /// Everything one phone shows. No positions: the moving action is on the big screen.
    fn view(&self, id: u32) -> View {
        let me = self.monster(id);
        let alive = me.is_some_and(|m| m.alive);
        let round = if self.trial { "Trial".to_string() } else { format!("Round {}", self.round) };
        let mut v = View {
            secs: self.left.max(0.0).ceil() as u32,
            me: me.map(|m| self.card(m)),
            news: self.news.get(&id).cloned().unwrap_or_default(),
            board: self
                .standings()
                .iter()
                .map(|m| (m.name.clone(), if m.alive { "in".into() } else { "out".into() }))
                .collect(),
            ..View::default()
        };
        let choice = |label: &str, desc: &str, action: Action, on: bool| Choice {
            label: label.into(),
            desc: desc.into(),
            action,
            on,
            group: String::new(),
        };
        let spectator_choices = |v: &mut View| {
            let backed = self.backing.get(&id).and_then(|&t| self.monster(t)).filter(|m| m.alive);
            if let (Some(b), Phase::Fight) = (backed, self.phase) {
                if !self.threw.contains(&id) {
                    v.choices.push(choice("Throw a snack", &format!("Heals {}", b.name), Action::Snack, false));
                    v.choices.push(choice("Throw a banana peel", &format!("Trips whoever is near {}", b.name), Action::Banana, false));
                }
            }
            for m in self.monsters.iter().filter(|m| m.alive) {
                let on = backed.is_some_and(|b| b.id == m.id);
                let label = if on { format!("★ {}", m.name) } else { format!("Back {}", m.name) };
                v.choices.push(choice(&label, BODIES[m.body as usize].name, Action::Back(m.id), on));
            }
        };
        match self.phase {
            Phase::Build => {
                v.title = "Make your monster".into();
                let ready = me.is_some_and(|m| m.ready);
                v.build = me.is_some() && !ready;
                v.sub = if me.is_none() {
                    "You joined late. Back a monster once the fight starts".into()
                } else if ready {
                    "Ready. Watch the big screen".into()
                } else {
                    "Pick a body and a color".into()
                };
            }
            Phase::Upgrade if alive => {
                let m = me.unwrap();
                v.title = format!("{round}: pick an upgrade");
                v.sub = if m.picked { "Locked in. You can still change your battle plan".into() } else { "Grow stronger, or rest and heal".into() };
                v.big = format!("{} coin{}", m.coins, if m.coins == 1 { "" } else { "s" });
                let grouped = |mut c: Choice, group: &str| {
                    c.group = group.into();
                    c
                };
                if !m.picked {
                    for (n, &u) in m.offer.iter().enumerate() {
                        let up = &UPGRADES[u as usize];
                        let combo = COMBOS.iter().find(|c| (c.0 == u && m.upgrades.contains(&c.1)) || (c.1 == u && m.upgrades.contains(&c.0)));
                        let desc = combo.map_or_else(|| up.desc.to_string(), |c| format!("{}. {} combo: {}", up.desc, c.2, c.3));
                        v.choices.push(grouped(choice(up.name, &desc, Action::Upgrade(n as u8), false), "1. Upgrade or rest"));
                    }
                    v.choices.push(grouped(choice("Rest", "Full health and a coin, no upgrade", Action::Choose(REST), false), "1. Upgrade or rest"));
                    if m.coins > 0 {
                        v.choices.push(grouped(choice("New choices", "Costs 1 coin", Action::Choose(REROLL), false), "1. Upgrade or rest"));
                    }
                }
                for (n, (name, desc)) in STANCES.iter().enumerate() {
                    v.choices.push(grouped(choice(name, desc, Action::Choose(STANCE + n as u32), m.stance as usize == n), "2. Battle plan"));
                }
            }
            Phase::Upgrade | Phase::Fight => {
                v.title = if self.phase == Phase::Fight { format!("{round}: fight") } else { round };
                v.sub = if alive {
                    format!("Your monster is fighting. {} left", self.alive())
                } else {
                    format!("You're out. Back a survivor. {} left", self.alive())
                };
                if !alive {
                    spectator_choices(&mut v);
                } else if let (Some(m), Phase::Fight) = (me, self.phase) {
                    if m.charged {
                        let (name, desc) = SPECIALS[m.body as usize];
                        v.choices.push(choice(&format!("Unleash: {name}"), &format!("{desc}. Once per round"), Action::Choose(UNLEASH), false));
                    }
                }
                if self.phase == Phase::Fight {
                    v.secs = 0;
                }
            }
            Phase::Results => {
                v.title = if alive { "You survived".into() } else { format!("{round} over") };
                v.sub = format!("{} monsters left", self.alive());
                v.secs = 0;
            }
            Phase::Move | Phase::Drum | Phase::Reveal => {
                let s = &self.showdown;
                let names: Vec<&str> = s.pair.iter().filter_map(|&p| self.monster(p)).map(|m| m.name.as_str()).collect();
                v.title = "Final showdown".into();
                v.sub = format!("{} {} : {} {}", names.first().unwrap_or(&""), s.score[0], s.score[1], names.get(1).unwrap_or(&""));
                if self.phase != Phase::Move {
                    v.secs = 0;
                }
                if let Some(side) = s.pair.iter().position(|&p| p == id) {
                    let theirs: Vec<&str> = s.history[1 - side].iter().map(|&m| MOVES[m as usize].0).collect();
                    v.news = vec![
                        if theirs.is_empty() { "They have not moved yet".into() } else { format!("Their moves so far: {}", theirs.join(", ")) },
                        if s.used_super[1 - side] { "Their Super is gone".into() } else { "They still have a Super".into() },
                    ];
                    if self.phase == Phase::Move {
                        for (n, (name, _, desc)) in MOVES.iter().enumerate().filter(|(n, _)| *n != SUPER as usize || !s.used_super[side]) {
                            v.choices.push(choice(name, desc, Action::Move(n as u8), s.moves[side] == Some(n as u8)));
                        }
                    }
                } else if !alive {
                    spectator_choices(&mut v);
                }
            }
            Phase::Over => {
                v.secs = 0;
                let champ = self.winner.and_then(|w| self.monster(w));
                v.title = match champ {
                    Some(c) if c.id == id => "You won".into(),
                    Some(c) => format!("{} wins", c.name),
                    None => "Trial over".into(),
                };
                v.sub = match champ {
                    Some(c) if c.name == c.owner => "Champion of the arena".into(),
                    Some(c) => format!("Played by {}", c.owner),
                    None => "Next one's for real".into(),
                };
            }
        }
        v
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

    fn players(n: u32) -> Vec<(u32, String)> {
        (1..=n).map(|i| (i, format!("P{i}"))).collect()
    }

    /// Plays a whole game with bots and returns it with the seconds it took.
    fn play(n: u32, trial: bool, seed: u64) -> (Royale, f32) {
        let mut g = Royale::new(&players(n), DEFAULT_ROUNDS, trial, seed);
        let mut secs = 0.0;
        while g.phase != Phase::Over {
            for id in 1..=n {
                g.bot_act(id);
            }
            g.tick(0.05);
            g.take_fx();
            secs += 0.05;
            assert!(trial || g.alive() >= 2 || g.phase == Phase::Over, "too many knocked out");
            assert!(secs < 1200.0, "game never ended: {:?}", g.phase);
        }
        (g, secs)
    }

    #[test]
    fn full_games_end_with_one_champion() {
        for n in [2, 3, 5, 20, 25, 30, 40] {
            for seed in 1..6 {
                let (g, secs) = play(n, false, seed * 7919);
                assert_eq!(g.alive(), 1, "{n} players");
                assert!(g.winner.is_some());
                assert_eq!(g.standings().len(), n as usize);
                assert!(g.round <= DEFAULT_ROUNDS);
                println!("{n} players: {} rounds, {:.0}s", g.round, secs);
            }
        }
    }

    #[test]
    fn trial_is_one_round_with_no_winner() {
        let (g, _) = play(20, true, 5);
        assert_eq!(g.round, 1);
        assert!(g.winner.is_none());
        assert_eq!(g.alive(), 10);
    }

    #[test]
    fn showdown_moves_beat_in_a_circle() {
        assert_eq!(duel_winner(0, 2), Some(0));
        assert_eq!(duel_winner(0, 1), Some(1));
        assert_eq!(duel_winner(2, 1), Some(0));
        assert_eq!(duel_winner(1, 1), None);
    }

    #[test]
    fn only_watchers_can_back_and_throw() {
        let mut g = Royale::new(&players(4), 2, false, 3);
        g.act(1, &Action::Back(2));
        assert!(g.backing.is_empty());
        g.act(99, &Action::Back(2));
        assert_eq!(g.backing.get(&99), Some(&2));
    }
}
