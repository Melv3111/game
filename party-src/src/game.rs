//! What every game shares, so the lobby can swap games without anyone rejoining.
use crate::view::{Action, Choice, View};

pub const COLORS: [&str; 8] = [
    "#e5484d", "#f76b15", "#ffc53d", "#46a758", "#00a2c7", "#3e63dd", "#8e4ec6", "#e93d82",
];

/// Things the big screen animates and the speakers play.
#[derive(Clone)]
pub enum Fx {
    Hit { x: f32, y: f32 },
    Dodge { x: f32, y: f32 },
    Fire { from: (f32, f32), to: (f32, f32) },
    Boom { x: f32, y: f32 },
    Out { x: f32, y: f32, name: String },
    Throw { banana: bool, to: (f32, f32), by: String },
    /// A big name callout in the middle of the big screen.
    Callout(String),
    /// Someone leaves the rocket.
    Chute { x: f32, y: f32, name: String },
    Tick,
    Dash { from: (f32, f32), to: (f32, f32) },
    Burst { x: f32, y: f32 },
    Drumroll,
    Clash,
    Fanfare,
    /// A sound effect by name (see glue.js).
    Sfx(&'static str),
    /// Words that float up from a spot.
    Pop { x: f32, y: f32, text: &'static str },
    /// A hand that flies to pieces.
    Shards { x: f32, y: f32, glyph: &'static str },
}

pub trait Game {
    fn act(&mut self, id: u32, action: &Action);
    fn tick(&mut self, dt: f32);
    /// The host's "hurry up" button.
    fn skip(&mut self);
    /// Someone joined after the game started.
    fn join(&mut self, _id: u32, _name: &str) {}
    /// What one phone shows.
    fn view(&self, id: u32) -> View;
    fn bot_act(&mut self, id: u32);
    fn over(&self) -> bool;
    fn take_fx(&mut self) -> Vec<Fx>;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Rocket,
    Traffic,
    Rps,
    Marble,
    Monster,
}

pub struct Info {
    pub kind: Kind,
    pub slug: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    pub prize: &'static str,
    /// Default number of rounds, or 0 if the game sets its own length.
    pub rounds: u32,
    pub how: &'static [&'static str],
}

/// In the plan's running order.
pub const GAMES: [Info; 5] = [
    Info {
        kind: Kind::Rocket, slug: "rocket", name: "Rocket Escape", prize: "₱50 per game", rounds: 5,
        tagline: "Bet your points, then bail before it blows",
        how: &[
            "Everyone's on the same rocket. Bet some of your points before each launch.",
            "The multiplier climbs on the big screen. Tap Bail to jump off and win your bet times that number.",
            "If it blows up while you're still on, you lose the bet.",
            "Most points after the last round wins.",
        ],
    },
    Info {
        kind: Kind::Traffic, slug: "traffic", name: "Traffic Jam", prize: "₱20 each for the winning team, ₱50 for its MVP", rounds: 0,
        tagline: "Race your team without all piling onto one road",
        how: &[
            "You're on a team. Each turn, pick a road in secret.",
            "Highway moves you 5. If more than 40% of all players take it, it jams and you get 1.",
            "Street moves 3 and jams over 55%. Alley always moves 2.",
            "Plan out loud. You can betray the plan.",
            "Your team gets one roadblock a game, to shut a road on whoever's winning.",
            "Your car moves by your team's average. The winner's MVP is whoever covered the most distance.",
        ],
    },
    Info {
        kind: Kind::Rps, slug: "rps", name: "RPS Royale 2.0", prize: "₱50 per game", rounds: 5,
        tagline: "Rock paper scissors as an all-out brawl",
        how: &[
            "You get two pieces. Pick a hand for each and tap where it starts.",
            "Pieces bounce around the big screen. Rock beats scissors, scissors beats paper, paper beats rock.",
            "A beaten piece is gone. Lose both and you're out.",
            "Each round, put one power on a piece: Shield, Turbo, Giant, Ghost, Bomb or Joker.",
            "While pieces move, you can switch your hand once. Watch the big screen and time it.",
            "From round 2, each round has a twist: Reverse, Frenzy, Big heads or Pillars.",
            "Most knockouts wears the crown. Take it down and your next pieces start shielded.",
            "Team battle: teammates can't hurt each other. Last team standing wins.",
            "Only a few players can go out each round, and the arena shrinks.",
            "The last two duel face to face.",
            "Lost yourself? Tap Find me on your phone and the big screen points at you.",
        ],
    },
    Info {
        kind: Kind::Marble, slug: "marble", name: "Marble Drop", prize: "₱50 per game", rounds: 5,
        tagline: "Drop your marble, trap everyone else",
        how: &[
            "Pick a color. Each round, secretly tap where your marble starts at the top.",
            "Then place one trap: a bumper, a launcher or a black hole. They appear one at a time.",
            "While marbles fall, hit Kick once to shoot yours downward.",
            "Grab stars for 5 points. The gate you finish through adds or takes points.",
            "Marbles fall past pegs and spinners. Finish earlier, get more points.",
            "The last round is worth double.",
            "Lost yourself? Tap Find me on your phone and the big screen points at you.",
        ],
    },
    Info {
        kind: Kind::Monster, slug: "monster", name: "Monster Royale", prize: "₱50 per game, 2 games", rounds: 5,
        tagline: "Build a monster and watch it fight",
        how: &[
            "Make a monster: color, body and name. Chunky beats Spiky, Spiky beats Speedy, Speedy beats Chunky.",
            "Each round, pick 1 of 3 upgrades, or rest. Wounds carry over, so resting matters. Some pairs make a combo.",
            "Pick a battle plan: brawl, berserk, turtle, vulture or hunter.",
            "Your monster fights on its own, but you fire its special once per round. Timing wins.",
            "A ring of fire closes in. Coins from surviving and knockouts buy new upgrade choices.",
            "Knocked out? Back a survivor, then feed them a snack or throw a banana peel at a rival.",
            "The last two become giants. Smash beats Grab, Grab beats Block, Block beats Smash. One Super each beats all three.",
            "Four hits wins.",
            "Lost yourself? Tap Find me on your phone and the big screen points at you.",
        ],
    },
];

pub fn info(kind: Kind) -> &'static Info {
    GAMES.iter().find(|g| g.kind == kind).expect("every kind is listed")
}

pub fn choice(label: impl Into<String>, desc: impl Into<String>, action: Action, on: bool) -> Choice {
    Choice { label: label.into(), desc: desc.into(), action, on, group: String::new() }
}
