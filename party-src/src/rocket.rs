//! Rocket Escape: one rocket for everyone. Bet, then bail before it explodes.
use crate::game::{choice, Fx, Game};
use crate::rng::Rng;
use crate::view::{Action, View};

pub const START_POINTS: u32 = 1000;
/// Nobody drops below this, so a bad round never ends your night.
pub const FLOOR: u32 = 100;
pub const MAX_MULT: f32 = 20.0;
const GROWTH: f32 = 0.12;
const BET_SECS: f32 = 12.0;
const BOOM_SECS: f32 = 6.0;
/// Bet buttons, as a percentage of your points.
const BETS: [u32; 4] = [10, 25, 50, 100];
const BAIL: u32 = 1000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Bet,
    Fly,
    Boom,
    Over,
}

pub struct Rider {
    pub id: u32,
    pub name: String,
    pub points: u32,
    pub bet: u32,
    /// The multiplier they jumped at.
    pub bailed: Option<f32>,
    auto: f32,
}

pub struct Rocket {
    rng: Rng,
    pub phase: Phase,
    pub left: f32,
    pub age: f32,
    pub round: u32,
    pub rounds: u32,
    pub riders: Vec<Rider>,
    pub mult: f32,
    crash: f32,
    fx: Vec<Fx>,
}

impl Rocket {
    pub fn new(players: &[(u32, String)], rounds: u32, trial: bool, seed: u64) -> Self {
        let mut g = Rocket {
            rng: Rng::new(seed),
            phase: Phase::Bet,
            left: BET_SECS,
            age: 0.0,
            round: 0,
            rounds: if trial { 1 } else { rounds.max(1) },
            riders: vec![],
            mult: 1.0,
            crash: 1.0,
            fx: vec![],
        };
        for (id, name) in players {
            g.join(*id, name);
        }
        g.next_round();
        g
    }

    fn next_round(&mut self) {
        self.round += 1;
        self.phase = Phase::Bet;
        self.left = BET_SECS;
        self.age = 0.0;
        self.mult = 1.0;
        for r in &mut self.riders {
            r.points = r.points.max(FLOOR);
            r.bet = 0;
            r.bailed = None;
        }
    }

    fn launch(&mut self) {
        // No bet means the smallest one, so everyone is on board.
        for r in &mut self.riders {
            if r.bet == 0 {
                r.bet = (r.points * BETS[0] / 100).max(1);
                r.points -= r.bet;
            }
        }
        // Heavy tail: most flights are short, a few go very high.
        self.crash = (0.96 / (1.0 - self.rng.f())).clamp(1.0, MAX_MULT);
        self.phase = Phase::Fly;
        self.age = 0.0;
        self.fx.push(Fx::Sfx("launch"));
    }

    fn bail(&mut self, i: usize) {
        let r = &mut self.riders[i];
        if r.bailed.is_some() || r.bet == 0 {
            return;
        }
        r.bailed = Some(self.mult);
        r.points += (r.bet as f32 * self.mult) as u32;
        let n = self.rng.f();
        self.fx.push(Fx::Sfx("coin"));
        self.fx.push(Fx::Chute { x: 760.0 + n * 400.0, y: 520.0, name: r.name.clone() });
    }

    pub fn standings(&self) -> Vec<&Rider> {
        let mut v: Vec<&Rider> = self.riders.iter().collect();
        v.sort_by(|a, b| b.points.cmp(&a.points));
        v
    }
}

impl Game for Rocket {
    fn join(&mut self, id: u32, name: &str) {
        if self.riders.iter().all(|r| r.id != id) {
            self.riders.push(Rider { id, name: name.into(), points: START_POINTS, bet: 0, bailed: None, auto: 2.0 });
        }
    }

    fn act(&mut self, id: u32, action: &Action) {
        let Some(i) = self.riders.iter().position(|r| r.id == id) else { return };
        match (self.phase, action) {
            (Phase::Bet, Action::Choose(n)) => {
                if let Some(&pct) = BETS.get(*n as usize) {
                    let r = &mut self.riders[i];
                    r.points += r.bet;
                    r.bet = (r.points * pct / 100).max(1).min(r.points);
                    r.points -= r.bet;
                }
            }
            (Phase::Fly, Action::Choose(BAIL)) => self.bail(i),
            _ => {}
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age += dt;
        match self.phase {
            Phase::Bet => {
                self.left -= dt;
                let all = !self.riders.is_empty() && self.riders.iter().all(|r| r.bet > 0);
                if self.left <= 0.0 || (all && self.age > 4.0) {
                    self.fx.push(Fx::Drumroll);
                    self.launch();
                }
            }
            Phase::Fly => {
                let next = (GROWTH * self.age).exp();
                if next >= self.crash {
                    self.mult = self.crash;
                    self.phase = Phase::Boom;
                    self.left = BOOM_SECS;
                    self.fx.push(Fx::Boom { x: 960.0, y: 480.0 });
                } else {
                    if next as u32 > self.mult as u32 {
                        self.fx.push(Fx::Tick);
                    }
                    self.mult = next;
                }
            }
            Phase::Boom => {
                self.left -= dt;
                if self.left <= 0.0 {
                    if self.round >= self.rounds {
                        self.phase = Phase::Over;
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
        if matches!(self.phase, Phase::Bet | Phase::Boom) {
            self.left = 0.0;
        }
    }

    fn view(&self, id: u32) -> View {
        let me = self.riders.iter().find(|r| r.id == id);
        let mut v = View {
            title: format!("Round {} of {}", self.round, self.rounds),
            big: me.map_or_else(String::new, |r| format!("{} pts", r.points)),
            board: self.standings().iter().map(|r| (r.name.clone(), r.points.to_string())).collect(),
            ..View::default()
        };
        let Some(r) = me else { return v };
        match self.phase {
            Phase::Bet => {
                v.secs = self.left.max(0.0).ceil() as u32;
                v.sub = if r.bet > 0 { format!("You bet {}", r.bet) } else { "Place your bet".into() };
                let total = r.points + r.bet;
                for (n, pct) in BETS.iter().enumerate() {
                    let amount = (total * pct / 100).max(1);
                    let label = if *pct == 100 { "All in".into() } else { format!("{pct}%") };
                    v.choices.push(choice(label, format!("{amount} points"), Action::Choose(n as u32), r.bet == amount));
                }
            }
            Phase::Fly => match r.bailed {
                Some(m) => v.sub = format!("You bailed at {m:.2}x and won {}", (r.bet as f32 * m) as u32),
                None => {
                    v.sub = format!("{} points on board", r.bet);
                    v.choices.push(choice("Bail", "Jump now", Action::Choose(BAIL), false));
                }
            },
            Phase::Boom => {
                v.sub = match r.bailed {
                    Some(m) => format!("Safe. You left at {m:.2}x, it blew at {:.2}x", self.mult),
                    None => format!("Boom at {:.2}x. You lost {}", self.mult, r.bet),
                }
            }
            Phase::Over => {
                let top = self.standings();
                v.title = if top.first().is_some_and(|t| t.id == id) { "You won".into() } else { format!("{} wins", top[0].name) };
                v.sub = "Final points".into();
            }
        }
        v
    }

    /// Bots bet by where they stand: leaders play safe, stragglers gamble.
    fn bot_act(&mut self, id: u32) {
        let r = self.rng.f();
        let Some(i) = self.riders.iter().position(|x| x.id == id) else { return };
        match self.phase {
            Phase::Bet if self.riders[i].bet == 0 && r < 0.03 => {
                let mine = self.riders[i].points;
                let ahead = self.riders.iter().filter(|x| x.points > mine).count();
                let share = ahead as f32 / self.riders.len().max(1) as f32;
                let last = self.round >= self.rounds;
                let (n, low, spread) = if share < 0.15 {
                    (0, 1.3, 0.8)
                } else if last {
                    (BETS.len() - 1, 1.8, 2.5)
                } else if share > 0.6 {
                    (2, 1.8, 2.2)
                } else {
                    (1, 1.5, 1.4)
                };
                self.riders[i].auto = low + self.rng.f() * self.rng.f() * spread;
                self.act(id, &Action::Choose(n as u32));
            }
            Phase::Fly if self.mult >= self.riders[i].auto => self.bail(i),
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
