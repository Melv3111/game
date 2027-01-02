//! The game being played right now.
use crate::game::{Game, Kind};
use crate::marble::Marbles;
use crate::monster::Royale;
use crate::rocket::Rocket;
use crate::rps::Rps;
use crate::traffic::Traffic;

pub enum Any {
    Rocket(Rocket),
    Traffic(Traffic),
    Rps(Rps),
    Marble(Marbles),
    Monster(Royale),
}

#[derive(Clone, Copy)]
pub struct Setup {
    pub kind: Kind,
    pub rounds: u32,
    pub trial: bool,
    pub two_hands: bool,
    pub teams: bool,
}

impl Any {
    pub fn new(s: Setup, players: &[(u32, String)], seed: u64) -> Any {
        match s.kind {
            Kind::Rocket => Any::Rocket(Rocket::new(players, s.rounds, s.trial, seed)),
            Kind::Traffic => Any::Traffic(Traffic::new(players, s.trial, seed)),
            Kind::Rps => Any::Rps(Rps::new(players, s.rounds, s.two_hands, s.teams, s.trial, seed)),
            Kind::Marble => Any::Marble(Marbles::new(players, s.rounds, s.trial, seed)),
            Kind::Monster => Any::Monster(Royale::new(players, s.rounds, s.trial, seed)),
        }
    }

    /// The round (or turn) being played, from 1. The host pauses when it goes up.
    pub fn round_no(&self) -> u32 {
        match self {
            Any::Rocket(g) => g.round,
            Any::Traffic(g) => g.turn,
            Any::Rps(g) => g.round,
            Any::Marble(g) => g.round,
            Any::Monster(g) => g.round,
        }
    }

    pub fn game(&self) -> &dyn Game {
        match self {
            Any::Rocket(g) => g,
            Any::Traffic(g) => g,
            Any::Rps(g) => g,
            Any::Marble(g) => g,
            Any::Monster(g) => g,
        }
    }

    pub fn game_mut(&mut self) -> &mut dyn Game {
        match self {
            Any::Rocket(g) => g,
            Any::Traffic(g) => g,
            Any::Rps(g) => g,
            Any::Marble(g) => g,
            Any::Monster(g) => g,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GAMES;

    fn players(n: u32) -> Vec<(u32, String)> {
        (1..=n).map(|i| (i, format!("P{i}"))).collect()
    }

    /// Every game, real and trial, must finish with bots at any party size.
    #[test]
    fn every_game_finishes() {
        for info in &GAMES {
            for n in [2, 3, 15, 22, 30, 40] {
                for trial in [false, true] {
                    for two_hands in [false, true] {
                        let s = Setup { kind: info.kind, rounds: info.rounds, trial, two_hands, teams: two_hands ^ (n % 2 == 0) };
                        let mut g = Any::new(s, &players(n), 1234 + n as u64);
                        let mut secs = 0.0;
                        while !g.game().over() {
                            for id in 1..=n {
                                g.game_mut().bot_act(id);
                            }
                            g.game_mut().tick(0.05);
                            g.game_mut().take_fx();
                            secs += 0.05;
                            // Views must stay small at every moment, not only at the end.
                            if (secs * 20.0) as u32 % 20 == 0 {
                                let size = serde_json::to_string(&g.game().view(1)).unwrap().len();
                                assert!(size < 15_000, "{} sends {size} bytes", info.name);
                            }
                            assert!(secs < 1500.0, "{} with {n} never ended", info.name);
                        }
                        for id in 1..=n {
                            let v = g.game().view(id);
                            assert!(!v.title.is_empty());
                            assert!(serde_json::to_string(&v).unwrap().len() < 15_000);
                        }
                        if !trial && n == 30 && !two_hands {
                            println!("{}: {n} players, {:.0}s", info.name, secs);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn team_sizes_match_the_plan() {
        for (n, sizes) in [(15, vec![5, 5, 5]), (20, vec![5; 4]), (22, vec![6, 6, 5, 5]), (25, vec![5; 5]), (30, vec![5; 6])] {
            let g = Traffic::new(&players(n), false, 9);
            let mut got: Vec<usize> = (0..g.teams.len()).map(|t| g.drivers.iter().filter(|d| d.team == t).count()).collect();
            got.sort_by(|a, b| b.cmp(a));
            assert_eq!(got, sizes, "{n} players");
        }
    }
}
