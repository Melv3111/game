//! What goes over the wire. A phone gets only its own `View`, and only when it changes.
//! Any game can fill in a `View`, so the phone screen is shared by all of them.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Action {
    Build { color: u8, body: u8, name: String },
    Upgrade(u8),
    Back(u32),
    Snack,
    Banana,
    Move(u8),
    /// A numbered button; each game says what the numbers mean.
    Choose(u32),
    /// A tap on the phone's board, in board units.
    Spot(u16, u16),
    /// "Find me": point this player out on the big screen.
    Find,
    /// Toggles "I'm ready" between games.
    ReadyUp,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum ToHost {
    Hello {
        name: String,
        token: String,
        /// Sent by the lobby joiner: this seat plays itself.
        #[serde(default)]
        bot: bool,
    },
    Act(Action),
}

#[derive(Serialize, Deserialize, Debug)]
pub enum ToPhone {
    Welcome,
    Full,
    Ping,
    View(Box<View>),
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct View {
    /// Index into `game::GAMES`, for the header and How to play.
    pub game: u8,
    pub title: String,
    pub sub: String,
    pub secs: u32,
    /// Show the "make your monster" form.
    pub build: bool,
    pub me: Option<Card>,
    /// A large readout, such as your points or your team.
    pub big: String,
    /// A color stripe for your team or marble (index into the shared palette).
    pub color: Option<u8>,
    pub pad: Option<Pad>,
    pub choices: Vec<Choice>,
    pub news: Vec<String>,
    /// Your name in the standings.
    pub you: String,
    /// Set while the big screen can point you out: the color you have there.
    pub find: Option<String>,
    /// Standings: name and a short status.
    pub board: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Card {
    pub name: String,
    pub color: u8,
    pub body: u8,
    pub upgrades: Vec<u8>,
    pub hp: u8,
    pub alive: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Choice {
    pub label: String,
    pub desc: String,
    pub action: Action,
    pub on: bool,
    /// Heading shown above the first choice of a group.
    pub group: String,
}

/// A still picture of a board that the phone can tap. Nothing on it moves.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Pad {
    pub w: u16,
    pub h: u16,
    /// Only taps above this line count.
    pub tap_h: u16,
    pub dots: Vec<Dot>,
    /// Walls and ramps: x1, y1, x2, y2.
    pub lines: Vec<[u16; 4]>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Dot {
    pub x: u16,
    pub y: u16,
    pub r: u16,
    pub color: String,
    pub label: String,
}
