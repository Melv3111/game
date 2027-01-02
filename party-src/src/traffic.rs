//! Traffic Jam: teams race, and every player secretly picks a road each turn.
use crate::game::{choice, Fx, Game, COLORS};
use crate::rng::Rng;
use crate::view::{Action, View};

pub const TRACK: f32 = 24.0;
const PICK_SECS: f32 = 15.0;
const REVEAL_SECS: f32 = 7.0;
const MAX_TURNS: u32 = 20;
/// Roads: name, distance, and the share of all players that jams it.
pub const ROADS: [(&str, f32, f32); 3] =
    [("Highway", 5.0, 0.40), ("Street", 3.0, 0.55), ("Alley", 2.0, 2.0)];
const JAMMED: f32 = 1.0;
const BLOCK: u32 = 10;
pub const TEAM_NAMES: [&str; 6] = ["Red", "Orange", "Yellow", "Green", "Blue", "Violet"];
pub const TEAM_COLORS: [u8; 6] = [0, 1, 2, 3, 5, 6];

pub fn team_color(t: usize) -> &'static str {
    COLORS[TEAM_COLORS[t] as usize]
}

/// About 5 per team, at most 6 teams.
pub fn team_count(players: usize) -> usize {
    (players / 5).clamp(2, 6)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Pick,
    Reveal,
    Over,
}

pub struct Driver {
    pub id: u32,
    pub name: String,
    pub team: usize,
    pub road: Option<u8>,
    pub gained: f32,
    last: f32,
}

pub struct Team {
    pub pos: f32,
    pub before: f32,
    pub roadblock: bool,
    /// The road this team is shutting this turn.
    pub blocking: Option<u8>,
}

pub struct Traffic {
    rng: Rng,
    pub phase: Phase,
    pub left: f32,
    pub age: f32,
    pub turn: u32,
    trial: bool,
    pub drivers: Vec<Driver>,
    pub teams: Vec<Team>,
    /// Last turn: how many took each road and whether it jammed.
    pub counts: [usize; 3],
    pub jammed: [bool; 3],
    /// Last turn's roadblocks: (road, team that got blocked).
    pub blocked: Vec<(u8, usize)>,
    pub winner: Option<usize>,
    fx: Vec<Fx>,
}

impl Traffic {
    pub fn new(players: &[(u32, String)], trial: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut order = players.to_vec();
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        let n = team_count(order.len());
        let mut g = Traffic {
            rng,
            phase: Phase::Pick,
            left: PICK_SECS,
            age: 0.0,
            turn: 1,
            trial,
            drivers: vec![],
            teams: (0..n).map(|_| Team { pos: 0.0, before: 0.0, roadblock: true, blocking: None }).collect(),
            counts: [0; 3],
            jammed: [false; 3],
            blocked: vec![],
            winner: None,
            fx: vec![],
        };
        for (id, name) in &order {
            g.join(*id, name);
        }
        g
    }

    fn size(&self, t: usize) -> usize {
        self.drivers.iter().filter(|d| d.team == t).count()
    }

    /// The team out in front, if anyone has moved.
    pub fn leader(&self) -> Option<usize> {
        let best = (0..self.teams.len()).max_by(|&a, &b| self.teams[a].pos.total_cmp(&self.teams[b].pos))?;
        (self.teams[best].pos > 0.0).then_some(best)
    }

    pub fn mvp(&self) -> Option<&Driver> {
        let w = self.winner?;
        self.drivers.iter().filter(|d| d.team == w).max_by(|a, b| a.gained.total_cmp(&b.gained))
    }

    fn resolve(&mut self) {
        for d in &mut self.drivers {
            if d.road.is_none() {
                d.road = Some(self.rng.below(3) as u8);
            }
        }
        let total = self.drivers.len().max(1) as f32;
        for r in 0..3 {
            self.counts[r] = self.drivers.iter().filter(|d| d.road == Some(r as u8)).count();
            self.jammed[r] = self.counts[r] as f32 > ROADS[r].2 * total;
        }
        let leader = self.leader();
        self.blocked = self
            .teams
            .iter()
            .filter_map(|t| t.blocking)
            .filter_map(|road| leader.map(|l| (road, l)))
            .collect();
        for d in &mut self.drivers {
            let road = d.road.unwrap_or(2) as usize;
            let shut = self.blocked.contains(&(road as u8, d.team));
            d.last = if shut { 0.0 } else if self.jammed[road] { JAMMED } else { ROADS[road].1 };
            d.gained += d.last;
        }
        for t in 0..self.teams.len() {
            let size = self.size(t).max(1) as f32;
            let sum: f32 = self.drivers.iter().filter(|d| d.team == t).map(|d| d.last).sum();
            self.teams[t].before = self.teams[t].pos;
            self.teams[t].pos += sum / size;
            self.teams[t].blocking = None;
        }
        for r in 0..3 {
            if self.jammed[r] {
                self.fx.push(Fx::Callout(format!("{} jam", ROADS[r].0)));
            }
        }
        self.fx.push(Fx::Drumroll);
        self.fx.push(Fx::Sfx(if self.jammed.iter().any(|&j| j) { "honk" } else { "engine" }));
        if !self.blocked.is_empty() {
            self.fx.push(Fx::Sfx("barrier"));
        }
        self.phase = Phase::Reveal;
        self.left = REVEAL_SECS;
        self.age = 0.0;
    }

    fn finished(&self) -> bool {
        self.trial || self.turn >= MAX_TURNS || self.teams.iter().any(|t| t.pos >= TRACK)
    }
}

impl Game for Traffic {
    /// Latecomers join the smallest team.
    fn join(&mut self, id: u32, name: &str) {
        if self.drivers.iter().any(|d| d.id == id) {
            return;
        }
        let team = (0..self.teams.len()).min_by_key(|&t| self.size(t)).unwrap_or(0);
        self.drivers.push(Driver { id, name: name.into(), team, road: None, gained: 0.0, last: 0.0 });
    }

    fn act(&mut self, id: u32, action: &Action) {
        let leader = self.leader();
        let Some(d) = self.drivers.iter_mut().find(|d| d.id == id) else { return };
        if self.phase != Phase::Pick {
            return;
        }
        match action {
            Action::Choose(n) if *n < 3 => d.road = Some(*n as u8),
            Action::Choose(n) if (BLOCK..BLOCK + 3).contains(n) => {
                let taken = self.teams.iter().any(|t| t.blocking.is_some());
                let t = &mut self.teams[d.team];
                if !taken && t.roadblock && leader.is_some_and(|l| l != d.team) {
                    t.roadblock = false;
                    t.blocking = Some((*n - BLOCK) as u8);
                }
            }
            _ => {}
        }
    }

    fn tick(&mut self, dt: f32) {
        self.age += dt;
        self.left -= dt;
        match self.phase {
            Phase::Pick => {
                // The full planning time only ends early once everyone is in.
                let all = !self.drivers.is_empty() && self.drivers.iter().all(|d| d.road.is_some());
                if self.left <= 0.0 || (all && self.age > 6.0) {
                    self.resolve();
                }
            }
            Phase::Reveal => {
                if self.left <= 0.0 {
                    if self.finished() {
                        let best = (0..self.teams.len()).max_by(|&a, &b| self.teams[a].pos.total_cmp(&self.teams[b].pos));
                        self.winner = best.filter(|_| !self.trial);
                        self.phase = Phase::Over;
                        self.fx.push(Fx::Fanfare);
                    } else {
                        self.turn += 1;
                        for d in &mut self.drivers {
                            d.road = None;
                        }
                        self.phase = Phase::Pick;
                        self.left = PICK_SECS;
                        self.age = 0.0;
                    }
                }
            }
            Phase::Over => {}
        }
    }

    fn skip(&mut self) {
        if self.phase != Phase::Over {
            self.left = 0.0;
        }
    }

    fn view(&self, id: u32) -> View {
        let mut order: Vec<usize> = (0..self.teams.len()).collect();
        order.sort_by(|&a, &b| self.teams[b].pos.total_cmp(&self.teams[a].pos));
        let mut v = View {
            title: format!("Turn {}", self.turn),
            board: order
                .iter()
                .map(|&t| (format!("{} team", TEAM_NAMES[t]), format!("{:.1} / {TRACK:.0}", self.teams[t].pos)))
                .collect(),
            ..View::default()
        };
        let Some(d) = self.drivers.iter().find(|d| d.id == id) else { return v };
        let team = &self.teams[d.team];
        v.big = format!("{} team", TEAM_NAMES[d.team]);
        v.color = Some(TEAM_COLORS[d.team]);
        let mates: Vec<&str> = self.drivers.iter().filter(|m| m.team == d.team && m.id != id).map(|m| m.name.as_str()).collect();
        v.news = vec![format!("With you: {}", mates.join(", "))];
        match self.phase {
            Phase::Pick => {
                v.secs = self.left.max(0.0).ceil() as u32;
                v.sub = "Plan out loud, then pick a road in secret".into();
                for (n, r) in ROADS.iter().enumerate() {
                    let desc = match n {
                        0 => "Moves 5. Jams over 40%",
                        1 => "Moves 3. Jams over 55%",
                        _ => "Moves 2. Never jams",
                    };
                    v.choices.push(choice(r.0.to_string(), desc, Action::Choose(n as u32), d.road == Some(n as u8)));
                }
                if let Some(l) = self.leader().filter(|&l| l != d.team) {
                    let taken = self.teams.iter().any(|t| t.blocking.is_some());
                    if team.roadblock && !taken {
                        for (n, r) in ROADS.iter().enumerate() {
                            v.choices.push(choice(
                                format!("Block their {}", r.0),
                                format!("Team's only roadblock, on {}", TEAM_NAMES[l]),
                                Action::Choose(BLOCK + n as u32),
                                false,
                            ));
                        }
                    } else if let Some(b) = team.blocking {
                        v.news.push(format!("Roadblock set on {}", ROADS[b as usize].0));
                    }
                }
            }
            Phase::Reveal => {
                let road = d.road.unwrap_or(2) as usize;
                v.sub = if self.blocked.contains(&(road as u8, d.team)) {
                    format!("Roadblock on the {}! You did not move", ROADS[road].0)
                } else if self.jammed[road] {
                    format!("The {} jammed. You moved {:.0}", ROADS[road].0, d.last)
                } else {
                    format!("You took the {} and moved {:.0}", ROADS[road].0, d.last)
                };
            }
            Phase::Over => match (self.winner, self.mvp()) {
                (Some(w), mvp) => {
                    v.title = if w == d.team { "Your team won".into() } else { format!("{} team wins", TEAM_NAMES[w]) };
                    v.sub = mvp.map_or_else(String::new, |m| {
                        if m.id == id { "You are the MVP".into() } else { format!("MVP: {}", m.name) }
                    });
                }
                _ => {
                    v.title = "Trial over".into();
                    v.sub = "Next one's for real".into();
                }
            },
        }
        v
    }

    /// Bots split their team across the roads so nobody piles onto one,
    /// and save the roadblock for a leader who is pulling away.
    fn bot_act(&mut self, id: u32) {
        if self.phase != Phase::Pick || self.rng.f() >= 0.03 {
            return;
        }
        let Some(d) = self.drivers.iter().find(|d| d.id == id) else { return };
        let (team, road) = (d.team, d.road);
        let seat = self.drivers.iter().filter(|m| m.team == team).position(|m| m.id == id).unwrap_or(0);
        if road.is_none() {
            const PLAN: [u32; 10] = [0, 1, 2, 1, 0, 1, 2, 0, 1, 2];
            let mut n = PLAN[(seat + team * 3 + self.turn as usize) % PLAN.len()];
            if self.rng.f() < 0.15 {
                n = self.rng.below(3) as u32;
            }
            self.act(id, &Action::Choose(n));
        }
        if seat == 0 {
            if let Some(l) = self.leader().filter(|&l| l != team) {
                if self.teams[l].pos - self.teams[team].pos > 2.5 && self.rng.f() < 0.5 {
                    let road = if self.rng.f() < 0.6 { 0 } else { 1 };
                    self.act(id, &Action::Choose(BLOCK + road));
                }
            }
        }
    }

    fn over(&self) -> bool {
        self.phase == Phase::Over
    }
    fn take_fx(&mut self) -> Vec<Fx> {
        std::mem::take(&mut self.fx)
    }
}
