//! The HTML parts: picker, forms, host controls and the phone controller.
//! Each region is rewritten only when its content changes, so taps are never lost.
use super::{art, current_view, document, now, site, App, Screen};
use crate::game::{info, Kind, COLORS, GAMES};
use crate::monster::BODIES;
use crate::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::JsCast;

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, String>> = RefCell::new(HashMap::new());
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Returns true if the region changed.
fn set(id: &'static str, html: String) -> bool {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.get(id) == Some(&html) {
            return false;
        }
        if let Some(el) = document().get_element_by_id(id) {
            el.set_inner_html(&html);
        }
        c.insert(id, html);
        true
    })
}

fn show(id: &str, on: bool) {
    if let Some(el) = document().get_element_by_id(id) {
        let _ = if on { el.remove_attribute("hidden") } else { el.set_attribute("hidden", "") };
    }
}

fn input(id: &str) -> Option<web_sys::HtmlInputElement> {
    document().get_element_by_id(id).and_then(|e| e.dyn_into().ok())
}

pub fn render(app: &mut App) {
    let screen = app.screen;
    show("home", matches!(screen, Screen::Home));
    show("about", matches!(screen, Screen::About(_)));
    show("host", screen == Screen::Host);
    show("pad", screen == Screen::Phone || app.host.as_ref().is_some_and(|h| h.seat.is_some()));
    if let Some(b) = document().body() {
        b.set_class_name(match screen {
            Screen::Host => "hosting",
            Screen::Phone => "phone",
            _ => "browsing",
        });
    }
    set("status", esc(&app.status));
    help(app);
    bot_panel(app);
    set("theme", if art::dark() { "Light mode".into() } else { "Dark mode".into() });
    match screen {
        Screen::Home => {
            show("joinBox", true);
            home();
        }
        Screen::About(n) => {
            show("joinBox", true);
            about(n);
        }
        Screen::Host => {
            show("joinBox", false);
            host(app);
        }
        Screen::Phone => show("joinBox", false),
    }
    // Keep the join fields filled, without fighting the person typing.
    for (id, value) in [("code", &app.client.code), ("name", &app.client.name)] {
        if let Some(i) = input(id) {
            if i.value() != *value {
                i.set_value(value);
            }
        }
    }
    let view = current_view(app);
    controller(app, view);
}

fn bot_panel(app: &App) {
    show("botPanel", app.bots_open);
    if !app.bots_open {
        set("botPanel", String::new());
        return;
    }
    let note = if app.bot_note.is_empty() { String::new() } else { format!("<p class=\"muted\">{}</p>", esc(&app.bot_note)) };
    let html = if app.screen == Screen::Host {
        let options: String = [1, 5, 10, 20]
            .iter()
            .map(|&n| format!("<option value=\"{n}\"{}>{n}</option>", if n == app.bot_count { " selected" } else { "" }))
            .collect();
        format!(
            "<h3>Bot creator</h3><input id=\"botName\" maxlength=\"12\" placeholder=\"Random names\" aria-label=\"Bot name\" autocomplete=\"off\">\
             <label>How many <select id=\"botCount\">{options}</select></label>\
             <div class=\"row\"><button class=\"primary\" data-ui=\"botadd\">Add</button><button data-ui=\"botclear\">Remove all bots</button><button data-ui=\"botclose\">Close</button></div>\
             <p class=\"muted\">Type a name to add one bot called that</p>{note}"
        )
    } else {
        format!(
            "<h3>Lobby joiner</h3><input id=\"botCode\" inputmode=\"numeric\" maxlength=\"4\" placeholder=\"Room code\" aria-label=\"Room code\" autocomplete=\"off\">\
             <input id=\"botName\" maxlength=\"12\" placeholder=\"Random name\" aria-label=\"Bot name\" autocomplete=\"off\">\
             <div class=\"row\"><button class=\"primary\" data-ui=\"botsend\">Send a bot</button><button data-ui=\"botclose\">Close</button></div>{note}"
        )
    };
    if set("botPanel", html) {
        for (id, value) in [("botName", &app.bot_name), ("botCode", &app.bot_code)] {
            if let Some(i) = input(id) {
                i.set_value(value);
            }
        }
    }
}

fn home() {
    let cards: String = GAMES
        .iter()
        .enumerate()
        .map(|(i, g)| {
            format!(
                "<button class=\"card card-{slug}\" data-ui=\"about:{i}\"><canvas class=\"art\" data-art=\"{slug}\" width=\"640\" height=\"320\"></canvas><span class=\"card-text\"><b>{}</b><span>{}</span></span></button>",
                g.name, g.tagline, slug = g.slug
            )
        })
        .collect();
    if set("cards", cards) {
        art::covers();
    }
}

fn about(n: usize) {
    let g = &GAMES[n];
    let how: String = g.how.iter().map(|s| format!("<li>{s}</li>")).collect();
    let changed = set(
        "about",
        format!(
            "<button class=\"link\" data-ui=\"home\">All games</button>\
             <canvas class=\"art hero\" data-art=\"{}\" width=\"640\" height=\"320\"></canvas>\
             <h2>{}</h2><p class=\"muted\">{}</p>\
             <div class=\"row\"><button class=\"primary\" data-ui=\"host:{n}\">Host this game</button>\
             <button data-ui=\"help:{n}\">How to play</button></div>\
             <h3>How it works</h3><ol>{how}</ol>",
            g.slug, g.name, g.tagline
        ),
    );
    if changed {
        art::covers();
    }
}

fn help(app: &App) {
    show("help", app.help.is_some());
    let Some(n) = app.help else {
        set("help", String::new());
        return;
    };
    let g = &GAMES[n];
    let how: String = g.how.iter().map(|s| format!("<li>{s}</li>")).collect();
    set(
        "help",
        format!(
            "<div class=\"sheet\" role=\"dialog\" aria-modal=\"true\" aria-label=\"How to play\">\
             <h2>How to play {}</h2><ol>{how}</ol><p class=\"muted\">Prize: {}</p>\
             <button class=\"primary\" data-ui=\"close\">Got it</button></div>",
            g.name, g.prize
        ),
    );
}

fn host(app: &App) {
    let Some(h) = app.host.as_ref() else { return };
    let n = GAMES.iter().position(|g| g.kind == h.setup.kind).unwrap_or(0);
    let sound = if app.muted { "Sound off" } else { "Sound on" };
    let tunes = if app.music_off { "Music off" } else { "Music on" };
    let bar = if let Some(g) = &h.game {
        let end = if g.game().over() {
            let off = if super::all_ready(h) { String::new() } else { " disabled".into() };
            format!("<button class=\"primary\" data-ui=\"begin\"{off}>Play again{}</button><button class=\"primary\" data-ui=\"lobby\">Pick next game</button>", waiting(h))
        } else if h.hold.is_some() {
            "<button class=\"primary big-next\" data-ui=\"next\">Next round</button><button data-ui=\"lobby\">End game</button>".into()
        } else {
            "<button data-ui=\"skip\">Hurry up</button><button data-ui=\"lobby\">End game</button>".into()
        };
        format!("<div class=\"row\">{end}<button data-ui=\"help:{n}\">How to play</button><button data-ui=\"full\">Full screen</button><button data-ui=\"mute\">{sound}</button><button data-ui=\"music\">{tunes}</button><span class=\"muted\">Code {}</span></div>", h.code)
    } else {
        let tabs: String = GAMES
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let on = if i == n { " on" } else { "" };
                format!("<button class=\"tab{on}\" data-ui=\"game:{i}\">{}</button>", g.name)
            })
            .collect();
        let rounds = if info(h.setup.kind).rounds > 0 {
            let options: &[u32] = if h.setup.kind == Kind::Rps || h.setup.kind == Kind::Marble { &[5, 6, 8, 10, 12] } else { &[3, 4, 5, 6, 8] };
            let list: String = options
                .iter()
                .map(|r| format!("<option value=\"{r}\"{}>{r}</option>", if *r == h.setup.rounds { " selected" } else { "" }))
                .collect();
            format!("<label>Rounds <select id=\"rounds\">{list}</select></label>")
        } else {
            String::new()
        };
        let two = if h.setup.kind == Kind::Rps {
            format!("<label><input type=\"checkbox\" id=\"teams\"{}> Team battle</label><label><input type=\"checkbox\" id=\"twoHands\"{}> Two-hand final</label>", if h.setup.teams { " checked" } else { "" }, if h.setup.two_hands { " checked" } else { "" })
        } else {
            String::new()
        };
        let ready = super::all_ready(h);
        let off = if ready { "" } else { " disabled" };
        let shuffle = if super::lobby_teams(h).is_some() { "<button data-ui=\"shuffle\">Shuffle teams</button>" } else { "" };
                let kicks: String = h
            .lobby
            .players
            .iter()
            .map(|p| format!("<button class=\"chip{}\" data-ui=\"kick:{}\" title=\"Remove\">{} ✕</button>", if p.online { "" } else { " away" }, p.id, esc(&p.name)))
            .collect();
        format!(
            "<div class=\"tabs\">{tabs}</div><div class=\"row\">{rounds}{two}\
             <label><input type=\"checkbox\" id=\"playToo\"{}> I'm playing too</label>\
             {shuffle}<button data-ui=\"trial\"{off}>Trial round</button><button class=\"primary\" data-ui=\"begin\"{off}>Start {}{}</button></div>\
             <div class=\"row\"><button data-ui=\"help:{n}\">How to play</button><button data-ui=\"full\">Full screen</button><button data-ui=\"mute\">{sound}</button><button data-ui=\"music\">{tunes}</button><button data-ui=\"home\">Close room</button><span class=\"muted code-note\">Code {}</span></div>\
             <details><summary>Remove a player</summary><div class=\"row\">{kicks}</div></details>",
            if h.seat.is_some() { " checked" } else { "" },
            info(h.setup.kind).name,
            waiting(h),
            h.code,
        )
    };
    set("bar", bar);
}

/// Why Start is greyed out.
fn waiting(h: &super::Host) -> String {
    match super::waiting_on(h) {
        0 => String::new(),
        n => format!(" ({n} not ready)"),
    }
}

/// The controller. Shown on phones, and under the big screen for a playing host.
fn controller(app: &mut App, view: Option<View>) {
    let Some(v) = view else {
        for id in ["padHead", "padTop", "padFind", "padBuild", "padChoices", "padBoard", "padFoot"] {
            set(id, String::new());
        }
        return;
    };
    let waiting = app.screen == Screen::Phone && v.title.is_empty();
    let g = &GAMES[(v.game as usize).min(GAMES.len() - 1)];
    let n = v.game;
    let leave = if app.screen == Screen::Phone { "<button class=\"link\" data-ui=\"home\">Leave</button>" } else { "" };
    set(
        "padHead",
        format!("{leave}<b>{}</b><button data-ui=\"help:{n}\">How to play</button>", g.name),
    );
    if waiting {
        set("padTop", format!("<h2>Joining room {}…</h2>", esc(&app.client.code)));
        for id in ["padFind", "padBuild", "padChoices", "padBoard", "padFoot"] {
            set(id, String::new());
        }
        return;
    }
    let secs = if app.screen == Screen::Phone {
        ((app.client.deadline - now()) / 1000.0).ceil().max(0.0) as u32
    } else {
        v.secs
    };
    let timer = if v.secs > 0 && secs > 0 { format!("<span class=\"timer\">{secs}</span>") } else { String::new() };
    let stripe = v.color.map_or_else(String::new, |c| format!(" style=\"border-top:8px solid {}\"", COLORS[c as usize % 8]));
    let big = if v.big.is_empty() { String::new() } else { format!("<div class=\"big\">{}</div>", esc(&v.big)) };
    let monster = v.me.as_ref().filter(|_| !v.build).map_or_else(String::new, |m| {
        let ups: String = m
            .upgrades
            .iter()
            .filter_map(|&u| crate::monster::UPGRADES.get(u as usize))
            .map(|u| format!("<span class=\"chip\">{}</span>", u.name))
            .collect();
        format!(
            "<div class=\"me{}\"><canvas data-monster=\"{},{},{}\" width=\"240\" height=\"240\"></canvas><div><b>{}</b><span class=\"muted\">{}</span><div class=\"hp\"><i style=\"width:{}%\"></i></div><div class=\"chips\">{ups}</div></div></div>",
            if m.alive { "" } else { " out" },
            m.color,
            m.body,
            m.upgrades.iter().map(|u| u.to_string()).collect::<Vec<_>>().join("."),
            esc(&m.name),
            BODIES[m.body as usize % 3].name,
            m.hp,
        )
    });
    let news: String = v.news.iter().map(|s| format!("<li>{}</li>", esc(s))).collect();
    // Your own device only: a playing host is already looking at the big screen.
    let find = v.find.as_ref().filter(|_| app.screen == Screen::Phone).map_or_else(String::new, |c| {
        format!(
            "<div class=\"find\" style=\"--mine:{}\"><i></i><span>You're this color, named <b>{}</b></span><button data-ui=\"find\">Find me</button></div>",
            esc(c),
            esc(&v.you),
        )
    });
    // Its own region, so a changing health bar never swallows the tap.
    set("padFind", find);
    if set(
        "padTop",
        format!("<div class=\"status-card\"{stripe}>{timer}<h2>{}</h2><p>{}</p>{big}{monster}<ul class=\"news\">{news}</ul></div>", esc(&v.title), esc(&v.sub)),
    ) {
        art::portraits();
    }

    let build = if v.build {
        let colors: String = (0..COLORS.len())
            .map(|i| {
                let on = if i as u8 == app.draft.color { " on" } else { "" };
                format!("<button class=\"swatch{on}\" style=\"background:{}\" data-ui=\"color:{i}\" aria-label=\"Color {}\"></button>", COLORS[i], i + 1)
            })
            .collect();
        let bodies: String = BODIES
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let on = if i as u8 == app.draft.body { " on" } else { "" };
                format!(
                    "<button class=\"body{on}\" data-ui=\"body:{i}\"><canvas data-monster=\"{},{i},\" width=\"200\" height=\"200\"></canvas><b>{}</b><span>{}</span></button>",
                    app.draft.color, b.name, b.desc
                )
            })
            .collect();
        format!(
            "<div class=\"swatches\">{colors}</div><div class=\"bodies\">{bodies}</div>\
             <input id=\"monsterName\" maxlength=\"12\" placeholder=\"Monster name\" aria-label=\"Monster name\" autocomplete=\"off\">\
             <button class=\"primary wide\" data-ui=\"ready\">Ready</button>"
        )
    } else {
        String::new()
    };
    if set("padBuild", build) {
        if let Some(i) = input("monsterName") {
            i.set_value(&app.draft.name);
        }
        art::portraits();
    }

    let mut choices = String::new();
    let mut board_svg = String::new();
    let tall = v.pad.as_ref().is_some_and(|p| p.h > p.w);
    if let Some(p) = &v.pad {
        let dots: String = p
            .dots
            .iter()
            .map(|d| {
                let label = if d.label.is_empty() {
                    String::new()
                } else {
                    format!("<text x=\"{}\" y=\"{}\" font-size=\"{}\">{}</text>", d.x, d.y, d.r.max(40), esc(&d.label))
                };
                format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>{label}", d.x, d.y, d.r, esc(&d.color))
            })
            .collect();
        let zone = if p.tap_h < p.h {
            format!("<rect class=\"zone\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\"/>", p.w, p.tap_h)
        } else {
            String::new()
        };
        let lines: String = p
            .lines
            .iter()
            .map(|l| format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#8d96a6\" stroke-width=\"24\" stroke-linecap=\"round\"/>", l[0], l[1], l[2], l[3]))
            .collect();
        board_svg = format!("<svg class=\"board-pad{}\" data-ui=\"pad\" viewBox=\"0 0 {} {}\" role=\"button\" aria-label=\"Tap to place\">{zone}{lines}{dots}</svg>", if tall { " tall" } else { "" }, p.w, p.h);
    }
    // Buttons go above a tall board, so they are not buried under it.
    if !tall {
        choices += &board_svg;
    }
    let mut group = String::new();
    let mut buttons = String::new();
    for (i, c) in v.choices.iter().enumerate() {
        if c.group != group {
            group = c.group.clone();
            buttons += &format!("<h3>{}</h3>", esc(&group));
        }
        let on = if c.on { " on" } else { "" };
        let desc = if c.desc.is_empty() { String::new() } else { format!("<span>{}</span>", esc(&c.desc)) };
        let big = if c.label == "Bail" || c.label.starts_with("Unleash") || c.label == "Kick" {
            " bail"
        } else if c.action == crate::view::Action::ReadyUp {
            " ready"
        } else if crate::rps::HANDS.iter().any(|h| c.label.starts_with(h)) {
            " third"
        } else if tall {
            " third"
        } else if v.game == 2 || v.game == 4 {
            " half"
        } else {
            ""
        };
        buttons += &format!("<button class=\"choice{on}{big}\" data-ui=\"choice:{i}\"><b>{}</b>{desc}</button>", esc(&c.label));
    }
    if !buttons.is_empty() {
        // Short labels and long lists of names sit side by side.
        let many = v.choices.len() > 4 && v.choices.iter().all(|c| c.group.is_empty());
        let grid = if many || v.choices.iter().all(|c| c.desc.is_empty()) && v.game != 2 { "choices grid" } else { "choices" };
        choices += &format!("<div class=\"{grid}\">{buttons}</div>");
    }
    if tall {
        choices += &board_svg;
    }
    set("padChoices", choices);

    let rows: String = v
        .board
        .iter()
        .enumerate()
        .map(|(i, (name, what))| {
            let you = if *name == v.you { " class=\"you\"" } else { "" };
            format!("<li{you}><i>{}</i><span>{}</span><b>{}</b></li>", i + 1, esc(name), esc(what))
        })
        .collect();
    // Folded to your own line, so the buttons stay on screen.
    let lobby = v.choices.iter().any(|c| c.action == crate::view::Action::ReadyUp) && v.title == "You're in";
    let mine = if lobby {
        format!("{} players", v.board.len())
    } else {
        v.board.iter().position(|(name, _)| *name == v.you).map_or_else(String::new, |i| format!("You're {} of {}", i + 1, v.board.len()))
    };
    let board = if v.board.is_empty() {
        String::new()
    } else {
        let (arrow, list) = if app.show_board { ("▾", format!("<ol class=\"standings\">{rows}</ol>")) } else { ("▸", String::new()) };
        format!("<button class=\"fold\" data-ui=\"board\" aria-expanded=\"{}\"><b>{arrow} Standings</b><span>{mine}</span></button>{list}", app.show_board)
    };
    set("padBoard", board);
    set("padFoot", if app.screen == Screen::Phone { format!("<span class=\"muted\">Room {} at {}</span>", esc(&app.client.code), esc(&site())) } else { String::new() });
}
