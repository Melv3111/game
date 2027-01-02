//! The browser side: hosting, joining, and the loop that runs the game.
mod art;
mod scene;
mod ui;

use crate::any::{Any, Setup};
use crate::game::{info, Fx, COLORS, GAMES};
use crate::lobby::Lobby;
use crate::view::{Action, ToHost, ToPhone, View};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[wasm_bindgen(raw_module = "../glue.js")]
extern "C" {
    fn host_open(id: &str);
    fn join_open(host: &str);
    fn net_send(conn: &str, data: &str);
    fn net_close();
    fn sfx(name: &str);
    fn fullscreen(id: &str);
    fn leave_fullscreen();
    fn enter_fullscreen(id: &str);
    fn toggle_mute() -> bool;
    fn toggle_music() -> bool;
    /// Which loop should be playing ("" for none) and how hurried it is.
    fn music(track: &str, speed: f32);
    fn dark_saved() -> bool;
    fn set_theme(dark: bool);
    fn buzz();
    /// Puts a bot into someone's room over its own short connection.
    fn lobby_bot(host: &str, hello: &str);
}

const PREFIX: &str = "mel-games-v1-";

#[derive(PartialEq, Clone, Copy)]
pub enum Screen {
    /// The picker with every game.
    Home,
    /// One game's page, before hosting it.
    About(usize),
    Host,
    Phone,
}

pub struct Host {
    pub code: String,
    pub open: bool,
    pub lobby: Lobby,
    /// connection id -> player id
    pub conns: HashMap<String, u32>,
    /// Last view sent to each player, so phones only hear about changes.
    sent: HashMap<u32, String>,
    pub setup: Setup,
    pub game: Option<Any>,
    /// The round just finished, while waiting for "Next round".
    pub hold: Option<u32>,
    /// Traffic Jam teams, shown in the lobby before the game starts.
    pub teams: HashMap<u32, usize>,
    /// The host's own seat, if they are playing too.
    pub seat: Option<u32>,
    tries: u32,
    next_push: f64,
    next_ping: f64,
}

#[derive(Default)]
pub struct Client {
    pub code: String,
    pub name: String,
    pub joined: bool,
    pub view: View,
    /// When the countdown in `view` ends.
    pub deadline: f64,
    heard: f64,
    retry_at: f64,
    retries: u32,
}

/// What the player has chosen in the monster form but not sent yet.
pub struct Draft {
    pub color: u8,
    pub body: u8,
    pub name: String,
}

pub struct App {
    pub screen: Screen,
    pub host: Option<Host>,
    pub client: Client,
    pub draft: Draft,
    pub help: Option<usize>,
    /// The F8 panel: a bot creator on the host, a lobby joiner everywhere else.
    pub bots_open: bool,
    pub bot_name: String,
    pub bot_code: String,
    pub bot_count: usize,
    pub bot_note: String,
    /// Whether the phone's standings list is unfolded.
    pub show_board: bool,
    pub status: String,
    pub muted: bool,
    pub music_off: bool,
    /// Last countdown second that was beeped.
    counted: u32,
    pub scene: scene::Scene,
    last: f64,
    next_ui: f64,
    /// A game is on and has no winner yet.
    playing: bool,
    /// The last frame was between rounds.
    held: bool,
    /// When to drop out of full screen after a round or game.
    leave_full: Option<f64>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|a| {
        if let Ok(mut a) = a.try_borrow_mut() {
            if let Some(app) = a.as_mut() {
                f(app);
            }
        }
    });
}

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a browser window")
}
pub fn document() -> web_sys::Document {
    window().document().expect("a document")
}
pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}
fn random() -> f64 {
    js_sys::Math::random()
}
fn seed() -> u64 {
    (random() * 9e15) as u64 ^ (js_sys::Date::now() as u64)
}

fn store(key: &str) -> String {
    window().session_storage().ok().flatten().and_then(|s| s.get_item(key).ok().flatten()).unwrap_or_default()
}
fn keep(key: &str, value: &str) {
    if let Some(s) = window().session_storage().ok().flatten() {
        let _ = s.set_item(key, value);
    }
}

fn query(name: &str) -> Option<String> {
    let search = window().location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == name).then(|| v.to_string())
    })
}

/// The address people type to join.
pub fn site() -> String {
    let l = window().location();
    let path = l.pathname().unwrap_or_default().replace("index.html", "");
    format!("{}{}", l.host().unwrap_or_default(), path.trim_end_matches('/'))
}

pub fn join_url(code: &str) -> String {
    let l = window().location();
    format!("{}{}?code={code}", l.origin().unwrap_or_default(), l.pathname().unwrap_or_default())
}

#[wasm_bindgen]
pub fn start() {
    let mut app = App {
        screen: Screen::Home,
        host: None,
        client: Client::default(),
        draft: Draft { color: (random() * 8.0) as u8, body: (random() * 3.0) as u8, name: String::new() },
        help: None,
        bots_open: false,
        bot_name: String::new(),
        bot_code: String::new(),
        bot_count: 5,
        bot_note: String::new(),
        show_board: false,
        status: String::new(),
        muted: false,
        music_off: false,
        counted: 0,
        scene: scene::Scene::new(),
        last: now(),
        next_ui: 0.0,
        playing: false,
        held: false,
        leave_full: None,
    };
    let night = dark_saved();
    art::set_dark(night);
    set_theme(night);
    // A reload in the middle of a party goes straight back in.
    let (code, name) = (store("code"), store("name"));
    let scanned = query("code").filter(|c| c.len() == 4 && c.bytes().all(|b| b.is_ascii_digit()));
    app.client.code = scanned.clone().unwrap_or_default();
    app.client.name = name.clone();
    if !code.is_empty() && !name.is_empty() && scanned.map_or(true, |c| c == code) {
        app.client.code = code;
        app.screen = Screen::Phone;
        connect(&mut app);
    }
    ui::render(&mut app);
    APP.with(|a| *a.borrow_mut() = Some(app));
    listen();
}

fn listen() {
    let click = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(|e: web_sys::MouseEvent| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let Ok(Some(el)) = el.closest("[data-ui]") else { return };
        let cmd = el.get_attribute("data-ui").unwrap_or_default();
        let rect = el.get_bounding_client_rect();
        let at = (
            (e.client_x() as f64 - rect.left()) / rect.width().max(1.0),
            (e.client_y() as f64 - rect.top()) / rect.height().max(1.0),
        );
        with_app(|app| {
            command(app, &cmd, at);
            ui::render(app);
        });
    });
    let _ = document().add_event_listener_with_callback("click", click.as_ref().unchecked_ref());
    click.forget();

    let input = Closure::<dyn FnMut(web_sys::Event)>::new(|e: web_sys::Event| {
        let Some(el) = e.target() else { return };
        with_app(|app| {
            if let Some(i) = el.dyn_ref::<web_sys::HtmlInputElement>() {
                match i.id().as_str() {
                    "name" => app.client.name = i.value(),
                    "botName" => app.bot_name = i.value(),
                    "botCode" => app.bot_code = i.value(),
                    "code" => app.client.code = i.value(),
                    "monsterName" => app.draft.name = i.value(),
                    "playToo" => set_playing(app, i.checked()),
                    "teams" => {
                        if let Some(h) = app.host.as_mut() {
                            h.setup.teams = i.checked();
                        }
                    }
                    "twoHands" => {
                        if let Some(h) = app.host.as_mut() {
                            h.setup.two_hands = i.checked();
                        }
                    }
                    _ => {}
                }
            } else if let Some(s) = el.dyn_ref::<web_sys::HtmlSelectElement>() {
                if s.id() == "botCount" {
                    app.bot_count = s.value().parse().unwrap_or(5);
                }
                if let (Some(h), "rounds") = (app.host.as_mut(), s.id().as_str()) {
                    h.setup.rounds = s.value().parse().unwrap_or(5);
                }
            }
            ui::render(app);
        });
    });
    let _ = document().add_event_listener_with_callback("input", input.as_ref().unchecked_ref());
    input.forget();

    let key = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
        with_app(|app| {
            match e.key().as_str() {
                "Escape" => {
                    app.help = None;
                    app.bots_open = false;
                }
                "F8" => {
                    e.prevent_default();
                    app.bots_open = !app.bots_open;
                    app.bot_note.clear();
                    if app.bot_code.is_empty() {
                        app.bot_code = app.client.code.clone();
                    }
                    if app.bots_open {
                        leave_fullscreen();
                    }
                }
                "Enter" if app.bots_open => command(app, if app.screen == Screen::Host { "botadd" } else { "botsend" }, (0.0, 0.0)),
                "Enter" if matches!(app.screen, Screen::Home | Screen::About(_)) => command(app, "join", (0.0, 0.0)),
                _ => return,
            }
            ui::render(app);
        });
    });
    let _ = document().add_event_listener_with_callback("keydown", key.as_ref().unchecked_ref());
    key.forget();
}

/// One click on anything with `data-ui="verb:argument"`.
fn command(app: &mut App, cmd: &str, at: (f64, f64)) {
    let (verb, arg) = cmd.split_once(':').unwrap_or((cmd, ""));
    let n: usize = arg.parse().unwrap_or(0);
    match verb {
        "home" => {
            if app.screen == Screen::Host || app.screen == Screen::Phone {
                leave(app);
            }
            app.screen = Screen::Home;
            app.status.clear();
        }
        "about" if n < GAMES.len() => app.screen = Screen::About(n),
        "help" => app.help = Some(n.min(GAMES.len() - 1)),
        "close" => app.help = None,
        "mute" => app.muted = toggle_mute(),
        "music" => app.music_off = toggle_music(),
        "theme" => {
            let night = !art::dark();
            art::set_dark(night);
            set_theme(night);
        }
        "host" => start_hosting(app, n.min(GAMES.len() - 1)),
        "join" => {
            let code = app.client.code.trim().to_string();
            if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_digit()) {
                app.status = "Type the 4-digit code from the big screen".into();
            } else if app.client.name.trim().is_empty() {
                app.status = "Type your name first".into();
            } else {
                app.client.code = code;
                app.client.retries = 0;
                app.screen = Screen::Phone;
                connect(app);
            }
        }
        "game" => {
            if let Some(h) = app.host.as_mut().filter(|h| h.game.is_none()) {
                if let Some(g) = GAMES.get(n) {
                    h.setup.kind = g.kind;
                    h.setup.rounds = g.rounds;
                }
            }
        }
        "begin" | "trial" => begin(app, verb == "trial"),
        "next" => {
            if let Some(h) = app.host.as_mut().filter(|h| h.hold.is_some()) {
                h.hold = None;
                if h.seat.is_none() {
                    enter_fullscreen("stage");
                }
                sfx("go");
            }
        }
        "shuffle" => {
            if let Some(h) = app.host.as_mut() {
                h.teams.clear();
                deal_teams(h);
                sfx("start");
            }
        }
        "skip" => {
            if let Some(g) = app.host.as_mut().filter(|h| h.hold.is_none()).and_then(|h| h.game.as_mut()) {
                g.game_mut().skip();
            }
        }
        "lobby" => {
            if let Some(h) = app.host.as_mut() {
                h.game = None;
                h.hold = None;
            }
            app.scene.reset();
        }
        "full" => fullscreen("stage"),
        "kick" => {
            if let Some(h) = app.host.as_mut() {
                h.lobby.remove(n as u32);
            }
        }
        // Buttons from the current phone view.
        "choice" => {
            if let Some(c) = current_view(app).and_then(|v| v.choices.get(n).cloned()) {
                buzz();
                send(app, c.action);
                sfx("pop");
            }
        }
        "pad" => {
            if let Some(p) = current_view(app).and_then(|v| v.pad) {
                let x = (at.0 * p.w as f64).clamp(0.0, p.w as f64);
                let y = (at.1 * p.h as f64).clamp(0.0, p.h as f64);
                if y <= p.tap_h as f64 {
                    send(app, Action::Spot(x as u16, y as u16));
                    sfx("pop");
                }
            }
        }
        "color" => app.draft.color = n as u8,
        "body" => app.draft.body = n as u8,
        "find" => {
            buzz();
            send(app, Action::Find);
        }
        "botclose" => app.bots_open = false,
        "board" => app.show_board = !app.show_board,
        "botadd" | "botclear" => {
            let Some(h) = app.host.as_mut() else { return };
            if h.game.is_some() {
                app.bot_note = "End the game first".into();
                return;
            }
            if verb == "botclear" {
                h.lobby.players.retain(|p| !p.bot);
            } else if !app.bot_name.trim().is_empty() {
                h.lobby.add_bot(&app.bot_name, 0);
                sfx("join");
            } else {
                for _ in 0..app.bot_count {
                    h.lobby.add_bot("", (random() * 44.0) as usize);
                }
                sfx("join");
            }
            app.bot_note = format!("{} bots in the room", h.lobby.players.iter().filter(|p| p.bot).count());
        }
        "botsend" => {
            let code = app.bot_code.trim().to_string();
            if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_digit()) {
                app.bot_note = "Type the 4-digit code".into();
            } else {
                let hello = ToHost::Hello { name: app.bot_name.trim().to_string(), token: String::new(), bot: true };
                if let Ok(s) = serde_json::to_string(&hello) {
                    app.bot_note = "Sending your bot…".into();
                    lobby_bot(&format!("{PREFIX}{code}"), &s);
                }
            }
        }
        "ready" => {
            let d = &app.draft;
            let action = Action::Build { color: d.color, body: d.body, name: d.name.clone() };
            send(app, action);
        }
        _ => {}
    }
}

/// The view this device is playing from, whether it is a phone or a playing host.
pub fn current_view(app: &App) -> Option<View> {
    match app.screen {
        Screen::Phone => Some(app.client.view.clone()),
        Screen::Host => {
            let h = app.host.as_ref()?;
            Some(view_for(h, h.seat?))
        }
        _ => None,
    }
}

fn send(app: &mut App, action: Action) {
    if app.screen == Screen::Host {
        if let Some(h) = app.host.as_mut().filter(|h| h.hold.is_none()) {
            if let (Some(seat), Some(g)) = (h.seat, h.game.as_mut()) {
                g.game_mut().act(seat, &action);
            }
        }
    } else if let Ok(s) = serde_json::to_string(&ToHost::Act(action)) {
        net_send("", &s);
    }
}

fn start_hosting(app: &mut App, n: usize) {
    let code = format!("{}", 1000 + (random() * 9000.0) as u32);
    let g = &GAMES[n];
    app.host = Some(Host {
        code: code.clone(),
        open: false,
        lobby: Lobby::default(),
        conns: HashMap::new(),
        sent: HashMap::new(),
        setup: Setup { kind: g.kind, rounds: g.rounds, trial: false, two_hands: false, teams: false },
        game: None,
        hold: None,
        teams: HashMap::new(),
        seat: None,
        tries: 0,
        next_push: 0.0,
        next_ping: 0.0,
    });
    app.screen = Screen::Host;
    app.status = "Creating your room…".into();
    app.scene.reset();
    host_open(&format!("{PREFIX}{code}"));
}

fn set_playing(app: &mut App, on: bool) {
    let name = app.client.name.clone();
    let Some(h) = app.host.as_mut() else { return };
    match (on, h.seat) {
        (true, None) => {
            let name = if name.trim().is_empty() { "Host".to_string() } else { name };
            if let Some(id) = h.lobby.join(&name, "host-seat") {
                h.seat = Some(id);
                let name = h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                if let Some(g) = h.game.as_mut() {
                    g.game_mut().join(id, &name);
                }
            }
        }
        (false, Some(id)) => {
            h.lobby.remove(id);
            h.seat = None;
        }
        _ => {}
    }
}

fn begin(app: &mut App, trial: bool) {
    let Some(h) = app.host.as_mut() else { return };
    // People who closed the page do not play.
    if !all_ready(h) {
        return;
    }
    h.lobby.players.retain(|p| p.online);
    deal_teams(h);
    let players: Vec<(u32, String)> = h.lobby.players.iter().map(|p| (p.id, p.name.clone())).collect();
    h.setup.trial = trial;
    let mut game = Any::new(h.setup, &players, seed());
    // Keep the teams everyone saw in the lobby.
    match &mut game {
        Any::Traffic(t) => {
            for d in &mut t.drivers {
                if let Some(&team) = h.teams.get(&d.id) {
                    d.team = team;
                }
            }
        }
        Any::Rps(r) if r.teams => {
            for f in &mut r.fighters {
                if let Some(&team) = h.teams.get(&f.id) {
                    f.team = team;
                }
            }
        }
        _ => {}
    }
    h.game = Some(game);
    h.hold = None;
    for p in &mut h.lobby.players {
        p.ready = false;
    }
    sfx("start");
    app.scene.reset();
    app.scene.open_title();
    // A host who is also playing needs the controller under the screen.
    if h.seat.is_none() {
        enter_fullscreen("stage");
    }
}

fn leave(app: &mut App) {
    net_close();
    app.host = None;
    app.client.joined = false;
    app.client.view = View::default();
    keep("code", "");
    app.scene.reset();
}

fn connect(app: &mut App) {
    let c = &mut app.client;
    c.name = crate::lobby::clean_name(&c.name);
    c.joined = false;
    c.heard = now();
    c.retry_at = 0.0;
    keep("code", &c.code);
    keep("name", &c.name);
    app.status = "Joining…".into();
    join_open(&format!("{PREFIX}{}", c.code));
}

fn token() -> String {
    let mut t = store("token");
    if t.is_empty() {
        t = format!("{:x}{:x}", seed(), seed());
        keep("token", &t);
    }
    t
}

/// The color a player has on the big screen, while they have something to point at.
fn find_color(game: &Any, id: u32) -> Option<&'static str> {
    if game.game().over() {
        return None;
    }
    match game {
        Any::Rps(g) => g.fighters.iter().find(|f| f.id == id && f.lives > 0).map(|f| {
            if g.teams { crate::traffic::team_color(f.team) } else { COLORS[id as usize % 8] }
        }),
        Any::Marble(g) => g.marbles.iter().find(|m| m.id == id).map(|m| COLORS[m.color as usize]),
        Any::Monster(g) => g.monster(id).filter(|m| m.alive).map(|m| COLORS[m.color as usize]),
        _ => None,
    }
}

/// Two or more people, and every phone has pressed Ready. Bots and a playing host always are.
pub fn all_ready(h: &Host) -> bool {
    h.lobby.players.iter().filter(|p| p.online).count() >= 2 && waiting_on(h) == 0
}

pub fn waiting_on(h: &Host) -> usize {
    h.lobby.players.iter().filter(|p| p.online && !p.bot && !p.ready && Some(p.id) != h.seat).count()
}

/// How many teams the game picked in the lobby will have, if it has any.
pub fn lobby_teams(h: &Host) -> Option<usize> {
    let n = h.lobby.players.iter().filter(|p| p.online).count();
    match h.setup.kind {
        crate::game::Kind::Traffic => Some(crate::traffic::team_count(n)),
        crate::game::Kind::Rps if h.setup.teams && n > 2 => Some(crate::rps::team_count(n)),
        _ => None,
    }
}

/// Keep the lobby's teams even as people come and go.
fn deal_teams(h: &mut Host) {
    let ids: Vec<u32> = h.lobby.players.iter().filter(|p| p.online).map(|p| p.id).collect();
    let Some(count) = lobby_teams(h) else { return };
    h.teams.retain(|id, &mut t| ids.contains(id) && t < count);
    let size = |teams: &HashMap<u32, usize>, t: usize| teams.values().filter(|&&v| v == t).count();
    for &id in &ids {
        if !h.teams.contains_key(&id) {
            let least = (0..count).map(|t| size(&h.teams, t)).min().unwrap_or(0);
            let open: Vec<usize> = (0..count).filter(|&t| size(&h.teams, t) == least).collect();
            h.teams.insert(id, open[(random() * open.len() as f64) as usize % open.len()]);
        }
    }
    let sizes: Vec<usize> = (0..count).map(|t| size(&h.teams, t)).collect();
    let spread = sizes.iter().max().unwrap_or(&0) - sizes.iter().min().unwrap_or(&0);
    if spread > 1 {
        h.teams.clear();
        deal_teams(h);
    }
}

fn view_for(h: &Host, id: u32) -> View {
    let n = GAMES.iter().position(|g| g.kind == h.setup.kind).unwrap_or(0);
    let mut v = match &h.game {
        Some(g) => g.game().view(id),
        None => View {
            title: "You're in".into(),
            sub: format!("Waiting for the host to start {}", info(h.setup.kind).name),
            big: h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default(),
            board: h
                .lobby
                .players
                .iter()
                .map(|p| {
                    let ready = p.bot || p.ready || Some(p.id) == h.seat;
                    (p.name.clone(), if !p.online { "away" } else if ready { "ready" } else { "waiting" }.into())
                })
                .collect(),
            ..View::default()
        },
    };
    v.game = n as u8;
    v.find = h.game.as_ref().filter(|_| h.hold.is_none()).and_then(|g| find_color(g, id)).map(String::from);
    if let (Some(done), Some(_)) = (h.hold, &h.game) {
        let what = if h.setup.kind == crate::game::Kind::Traffic { "Turn" } else { "Round" };
        v.title = format!("{what} {done} done");
        v.sub = "Waiting for the host to start the next one".into();
        v.secs = 0;
        v.build = false;
        v.pad = None;
        v.choices.clear();
    }
    let between = h.game.as_ref().map_or(true, |g| g.game().over());
    if between && Some(id) != h.seat {
        if let Some(p) = h.lobby.players.iter().find(|p| p.id == id) {
            let label = if p.ready { "Ready. Tap to undo" } else { "I'm ready" };
            v.choices.push(crate::game::choice(label, "", Action::ReadyUp, p.ready));
        }
    }
    if h.game.is_none() && lobby_teams(h).is_some() {
        if let Some(&team) = h.teams.get(&id) {
            let mates: Vec<&str> = h.lobby.players.iter().filter(|p| p.id != id && h.teams.get(&p.id) == Some(&team)).map(|p| p.name.as_str()).collect();
            v.color = Some(crate::traffic::TEAM_COLORS[team]);
            v.big = format!("{} team", crate::traffic::TEAM_NAMES[team]);
            v.news = vec![format!("With you: {}", mates.join(", "))];
        }
    }
    v.you = match &h.game {
        Some(Any::Monster(g)) => g.monster(id).map(|m| m.name.clone()),
        Some(Any::Traffic(g)) => g.drivers.iter().find(|d| d.id == id).map(|d| format!("{} team", crate::traffic::TEAM_NAMES[d.team])),
        _ => h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()),
    }
    .unwrap_or_default();
    v
}

/// Send each phone its view if anything on it changed.
fn push_views(h: &mut Host) {
    for (conn, &id) in &h.conns {
        let v = view_for(h, id);
        // The countdown ticks on the phone, so it alone is not news unless it jumps.
        let bucket = v.secs;
        let mut same = v.clone();
        same.secs = 0;
        let key = serde_json::to_string(&(&same, bucket > 0)).unwrap_or_default();
        if h.sent.get(&id) != Some(&key) {
            if let Ok(s) = serde_json::to_string(&ToPhone::View(Box::new(v))) {
                net_send(conn, &s);
                h.sent.insert(id, key);
            }
        }
    }
}

/// For testing alone: type `bots(10)` in the browser console on the host's page.
/// `bots(0)` takes them out again.
#[wasm_bindgen]
pub fn bots(count: usize) -> String {
    let mut said = "Host a game first, then run this again".to_string();
    with_app(|app| {
        if let Some(h) = app.host.as_mut() {
            if h.game.is_some() {
                said = "End the game first, then run this again".into();
                return;
            }
            h.lobby.players.retain(|p| !p.bot);
            for _ in 0..count.min(crate::lobby::MAX_PLAYERS) {
                h.lobby.add_bot("", (random() * 44.0) as usize);
            }
            said = format!("{} test bots in the room", h.lobby.players.iter().filter(|p| p.bot).count());
            ui::render(app);
        }
    });
    said
}

/// Everything the network tells us. `a` is a connection or error name, `data` a message.
#[wasm_bindgen]
pub fn net_event(kind: &str, a: &str, data: &str) {
    with_app(|app| {
        match kind {
            "host-open" => {
                if let Some(h) = app.host.as_mut() {
                    h.open = true;
                    app.status.clear();
                    let bots = query("bots").and_then(|b| b.parse::<usize>().ok()).unwrap_or(0);
                    for _ in h.lobby.players.iter().filter(|p| p.bot).count()..bots.min(crate::lobby::MAX_PLAYERS) {
                        h.lobby.add_bot("", (random() * 44.0) as usize);
                    }
                }
            }
            "bot-result" => {
                app.bot_note = match a {
                    "ok" => "Your bot is in the room".into(),
                    "full" => "That room is full".into(),
                    _ => "No room with that code".into(),
                };
            }
            "host-error" => host_error(app, a),
            "conn-data" => from_phone(app, a, data),
            "conn-close" => {
                if let Some(h) = app.host.as_mut() {
                    if let Some(id) = h.conns.remove(a) {
                        // A newer connection may already hold this seat.
                        if !h.conns.values().any(|&v| v == id) {
                            h.lobby.set_offline(id);
                        }
                    }
                }
            }
            "join-open" => {
                let hello = ToHost::Hello { name: app.client.name.clone(), token: token(), bot: false };
                if let Ok(s) = serde_json::to_string(&hello) {
                    net_send("", &s);
                }
            }
            "data" => from_host(app, data),
            "closed" => lost(app, "Lost the host. Trying again…"),
            "join-error" => lost(
                app,
                if a == "peer-unavailable" { "No room with that code" } else { "Connection problem. Trying again…" },
            ),
            _ => {}
        }
        ui::render(app);
    });
}

fn host_error(app: &mut App, error: &str) {
    let Some(h) = app.host.as_mut() else { return };
    if h.open {
        return;
    }
    // Someone else has this code: pick another.
    if error == "unavailable-id" && h.tries < 5 {
        h.tries += 1;
        h.code = format!("{}", 1000 + (random() * 9000.0) as u32);
        host_open(&format!("{PREFIX}{}", h.code));
    } else {
        app.status = format!("Can't reach the connection server ({error}). Check the internet and try again");
    }
}

fn from_phone(app: &mut App, conn: &str, data: &str) {
    let Some(h) = app.host.as_mut() else { return };
    if data.len() > 600 {
        return;
    }
    match serde_json::from_str::<ToHost>(data) {
        Ok(ToHost::Hello { name, token, bot }) => {
            if token == "host-seat" {
                return;
            }
            if bot {
                let reply = match h.lobby.add_bot(&name, (random() * 44.0) as usize) {
                    Some(id) => {
                        let name = h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                        if let Some(g) = h.game.as_mut() {
                            g.game_mut().join(id, &name);
                        }
                        sfx("join");
                        ToPhone::Welcome
                    }
                    None => ToPhone::Full,
                };
                if let Ok(s) = serde_json::to_string(&reply) {
                    net_send(conn, &s);
                }
                return;
            }
            let Some(id) = h.lobby.join(&name, &token) else {
                if let Ok(s) = serde_json::to_string(&ToPhone::Full) {
                    net_send(conn, &s);
                }
                return;
            };
            h.conns.retain(|_, &mut v| v != id);
            h.conns.insert(conn.to_string(), id);
            h.sent.remove(&id);
            let name = h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
            if let Some(g) = h.game.as_mut() {
                g.game_mut().join(id, &name);
            }
            if let Ok(s) = serde_json::to_string(&ToPhone::Welcome) {
                net_send(conn, &s);
            }
            push_views(h);
            sfx("join");
        }
        Ok(ToHost::Act(Action::ReadyUp)) => {
            let Some(&id) = h.conns.get(conn) else { return };
            if let Some(p) = h.lobby.players.iter_mut().find(|p| p.id == id) {
                p.ready = !p.ready;
                sfx(if p.ready { "ready" } else { "pop" });
            }
            push_views(h);
        }
        Ok(ToHost::Act(Action::Find)) => {
            let (Some(&id), Some(g)) = (h.conns.get(conn), h.game.as_ref()) else { return };
            let Some(color) = find_color(g, id) else { return };
            let name = match g {
                Any::Monster(g) => g.monster(id).map(|m| m.name.clone()),
                _ => h.lobby.players.iter().find(|p| p.id == id).map(|p| p.name.clone()),
            };
            if app.scene.spot(id, &name.unwrap_or_default(), color) {
                sfx("pop");
            }
        }
        Ok(ToHost::Act(action)) => {
            if let (Some(&id), Some(g), None) = (h.conns.get(conn), h.game.as_mut(), h.hold) {
                g.game_mut().act(id, &action);
                push_views(h);
            }
        }
        Err(_) => {}
    }
}

fn from_host(app: &mut App, data: &str) {
    let c = &mut app.client;
    c.heard = now();
    match serde_json::from_str::<ToPhone>(data) {
        Ok(ToPhone::Welcome) => {
            c.joined = true;
            c.retries = 0;
            app.status.clear();
        }
        Ok(ToPhone::Full) => {
            app.status = "The room is full".into();
            leave(app);
            app.screen = Screen::Home;
        }
        Ok(ToPhone::View(v)) => {
            // Buzz when it is your turn to do something.
            if v.title != c.view.title && (!v.choices.is_empty() || v.pad.is_some() || v.build) {
                sfx("turn");
            }
            c.deadline = now() + v.secs as f64 * 1000.0;
            c.view = *v;
        }
        _ => {}
    }
}

fn lost(app: &mut App, why: &str) {
    if app.screen != Screen::Phone {
        return;
    }
    app.client.joined = false;
    app.client.retries += 1;
    app.status = why.into();
    // A wrong code goes straight back to the form.
    let never_in = app.client.view == View::default();
    if never_in && (why.starts_with("No room") || app.client.retries >= 2) || app.client.retries > 8 {
        net_close();
        keep("code", "");
        app.screen = Screen::Home;
        app.client.view = View::default();
        app.status = format!("{}. Check the code and try again", why.trim_end_matches(" Trying again…"));
    } else {
        app.client.retry_at = now() + 2000.0;
    }
}

/// Called every animation frame, and a few times a second when the tab is hidden.
#[wasm_bindgen]
pub fn frame() {
    with_app(|app| {
        let t = now();
        let dt = ((t - app.last) / 1000.0).clamp(0.0, 1.0) as f32;
        app.last = t;
        if let Some(h) = app.host.as_mut() {
            if h.game.is_none() {
                deal_teams(h);
            }
            if let (Some(g), None) = (h.game.as_mut(), h.hold) {
                let bots: Vec<u32> = h.lobby.players.iter().filter(|p| p.bot).map(|p| p.id).collect();
                let mut left = dt;
                let before = g.round_no();
                while left > 0.0 && h.hold.is_none() {
                    let step = left.min(0.05);
                    left -= step;
                    for &id in &bots {
                        g.game_mut().bot_act(id);
                    }
                    g.game_mut().tick(step);
                    // A new round waits for the host.
                    if before > 0 && g.round_no() > before && !g.game().over() {
                        h.hold = Some(before);
                    }
                }
                for fx in g.game_mut().take_fx() {
                    if let Some(sound) = sound_of(&fx) {
                        sfx(sound);
                    }
                    app.scene.fx(&fx, g);
                }
                if h.hold.is_some() {
                    sfx("round");
                    app.scene.celebrate();
                }
            }
            if t >= h.next_push {
                h.next_push = t + 200.0;
                push_views(h);
            }
            if t >= h.next_ping {
                h.next_ping = t + 3000.0;
                if let Ok(s) = serde_json::to_string(&ToPhone::Ping) {
                    for conn in h.conns.keys() {
                        net_send(conn, &s);
                    }
                }
            }
        }
        if app.screen == Screen::Phone {
            let c = &mut app.client;
            if c.retry_at > 0.0 && t >= c.retry_at {
                connect(app);
            } else if t - c.heard > 15000.0 && c.retry_at == 0.0 {
                lost(app, "Lost the host. Trying again…");
            }
        }
        // Out of full screen after every round and game: a few seconds late, so the
        // result is still seen big, or at once if the host ends the game.
        let game = app.host.as_ref().and_then(|h| h.game.as_ref());
        let playing = game.is_some_and(|g| !g.game().over());
        let held = app.host.as_ref().is_some_and(|h| h.hold.is_some());
        if playing && !held {
            app.leave_full = None;
        } else if app.playing && !playing {
            app.leave_full = Some(if game.is_some() { t + 6000.0 } else { t });
        } else if held && !app.held {
            app.leave_full = Some(t + 4000.0);
        } else if game.is_none() && app.leave_full.is_some() {
            app.leave_full = Some(t);
        }
        app.playing = playing;
        app.held = held;
        if app.leave_full.is_some_and(|at| t >= at) {
            app.leave_full = None;
            leave_fullscreen();
        }
        soundtrack(app, t);
        app.scene.draw(app.screen, app.host.as_ref(), dt);
        if t >= app.next_ui {
            app.next_ui = t + 150.0;
            ui::render(app);
        }
    });
}

/// The loop for this moment, and beeps for the last three seconds of any timer.
fn soundtrack(app: &mut App, t: f64) {
    let mut speed = 1.0;
    let mut left = 0;
    let track = match (app.screen, &app.host) {
        (Screen::Host, Some(h)) => match &h.game {
            None => "lobby",
            Some(g) if g.game().over() => "victory",
            Some(_) if h.hold.is_some() => "break",
            Some(g) => {
                left = h.lobby.players.first().map_or(0, |p| g.game().view(p.id).secs);
                if let Any::Rocket(r) = g {
                    speed = 1.0 + (r.mult - 1.0).min(8.0) * 0.07;
                }
                GAMES.iter().find(|i| i.kind == h.setup.kind).map_or("lobby", |i| i.slug)
            }
        },
        (Screen::Phone, _) => {
            if app.client.view.secs > 0 {
                left = ((app.client.deadline - t) / 1000.0).ceil().max(0.0) as u32;
            }
            ""
        }
        _ => "",
    };
    music(track, speed);
    if left != app.counted {
        if (1..=3).contains(&left) {
            sfx("count");
        }
        app.counted = left;
    }
}

fn sound_of(fx: &Fx) -> Option<&'static str> {
    Some(match fx {
        Fx::Hit { .. } => "hit",
        Fx::Dodge { .. } => "swing",
        Fx::Sfx(name) => name,
        Fx::Pop { .. } | Fx::Shards { .. } => return None,
        Fx::Fire { .. } => "fire",
        Fx::Boom { .. } => "boom",
        Fx::Out { .. } => "out",
        Fx::Throw { .. } => "whoosh",
        Fx::Callout(_) => "callout",
        Fx::Chute { .. } => "whoosh",
        Fx::Tick => "tick",
        Fx::Dash { .. } => "whoosh",
        Fx::Burst { .. } => "clash",
        Fx::Drumroll => "drumroll",
        Fx::Clash => "clash",
        Fx::Fanfare => "fanfare",
    })
}

