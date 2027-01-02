//! The big screen, 1920 by 1080, with particles, callouts and shake.
use super::art::{self, P, INK, PAPER};
use super::{document, join_url, site, Host, Screen};
use crate::any::Any;
use crate::game::{info, Fx, COLORS};
use crate::marble::{self, Marbles};
use crate::monster::{self, Royale, MOVES};
use crate::rocket::{self, Rocket};
use crate::rps::{self, Rps, HANDS};
use crate::traffic::{self, Traffic, ROADS, TEAM_NAMES, TRACK};
use std::f64::consts::{PI, TAU};
use wasm_bindgen::JsCast;

const W: f64 = 1920.0;
const H: f64 = 1080.0;

struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    gravity: f64,
    size: f64,
    life: f64,
    max: f64,
    color: String,
    /// An emoji instead of a square.
    glyph: Option<&'static str>,
}

struct Floater {
    x: f64,
    y: f64,
    text: String,
    age: f64,
}

struct Projectile {
    banana: bool,
    to: (f64, f64),
    by: String,
    age: f64,
}

pub struct Scene {
    painter: Option<P>,
    t: f64,
    particles: Vec<Particle>,
    floaters: Vec<Floater>,
    throws: Vec<Projectile>,
    chutes: Vec<(f64, f64, String, f64)>,
    fires: Vec<((f64, f64), (f64, f64), f64)>,
    callout: Option<(String, f64)>,
    shake: f64,
    /// Marble camera height.
    cam: f64,
    qr: (String, Vec<bool>, usize),
    seed: u64,
    /// Seconds left on the title card.
    intro: f64,
    /// Recent positions, for motion trails.
    trails: std::collections::HashMap<u32, Vec<(f64, f64)>>,
    dashes: Vec<((f64, f64), (f64, f64), f64)>,
    waves: Vec<(f64, f64, f64)>,
    /// Where each player's own thing was drawn this frame: id, x, y, radius.
    marks: Vec<(u32, f64, f64, f64)>,
    /// A white flash, fading.
    flash: f64,
    /// How many were in the lobby last frame.
    crowd: usize,
    /// Players who tapped "Find me": id, seconds so far, name, color.
    spots: Vec<(u32, f64, String, String)>,
}

impl Scene {
    pub fn new() -> Self {
        Scene {
            painter: None,
            t: 0.0,
            particles: vec![],
            floaters: vec![],
            throws: vec![],
            chutes: vec![],
            fires: vec![],
            callout: None,
            shake: 0.0,
            cam: 0.0,
            qr: (String::new(), vec![], 0),
            seed: 77,
            intro: 0.0,
            trails: Default::default(),
            dashes: vec![],
            waves: vec![],
            marks: vec![],
            spots: vec![],
            flash: 0.0,
            crowd: 0,
        }
    }

    pub fn reset(&mut self) {
        self.particles.clear();
        self.floaters.clear();
        self.throws.clear();
        self.chutes.clear();
        self.fires.clear();
        self.callout = None;
        self.shake = 0.0;
        self.cam = 0.0;
        self.intro = 0.0;
        self.trails.clear();
        self.dashes.clear();
        self.waves.clear();
        self.spots.clear();
        self.flash = 0.0;
    }

    /// Point this player out for a few seconds. Tapping again right away does nothing.
    pub fn spot(&mut self, id: u32, name: &str, color: &str) -> bool {
        if self.spots.iter().any(|s| s.0 == id && s.1 < 2.0) {
            return false;
        }
        self.spots.retain(|s| s.0 != id);
        self.spots.push((id, 0.0, name.to_string(), color.to_string()));
        true
    }

    /// Fireworks for the end of a round.
    pub fn celebrate(&mut self) {
        for _ in 0..5 {
            let (x, y) = (200.0 + self.rand() * (W - 400.0), 120.0 + self.rand() * 420.0);
            let c = COLORS[(self.rand() * 8.0) as usize % 8];
            self.burst(x, y, 60, 520.0, 10.0, &[c, "#ffffff", "#ffd23f"]);
            self.waves.push((x, y, 0.0));
        }
    }

    pub fn open_title(&mut self) {
        self.intro = 2.2;
    }

    /// Remember where something is and draw a fading tail behind it.
    fn trail(&mut self, p: &P, key: u32, x: f64, y: f64, r: f64, color: &str) {
        let t = self.trails.entry(key).or_default();
        t.push((x, y));
        if t.len() > 12 {
            t.remove(0);
        }
        for (i, &(tx, ty)) in t.iter().enumerate() {
            p.alpha(i as f64 / 30.0);
            p.circle(tx, ty, r * (0.3 + i as f64 / 18.0), color);
        }
        p.alpha(1.0);
    }

    fn rand(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }

    fn burst(&mut self, x: f64, y: f64, n: usize, speed: f64, size: f64, colors: &[&str]) {
        for i in 0..n {
            let a = self.rand() * TAU;
            let s = speed * (0.3 + self.rand());
            let life = 0.4 + self.rand() * 0.7;
            let size = size * (0.5 + self.rand());
            self.particles.push(Particle {
                x, y, vx: a.cos() * s, vy: a.sin() * s - speed * 0.3, gravity: 600.0,
                size, life, max: life, color: colors[i % colors.len()].into(), glyph: None,
            });
        }
        if self.particles.len() > 900 {
            self.particles.drain(..self.particles.len() - 900);
        }
    }

    fn confetti(&mut self) {
        for i in 0..260 {
            let (x, y) = (self.rand() * W, -self.rand() * H);
            let life = 4.0 + self.rand() * 3.0;
            let (vx, vy) = (self.rand() * 120.0 - 60.0, 150.0 + self.rand() * 220.0);
            let size = 7.0 + self.rand() * 7.0;
            self.particles.push(Particle { x, y, vx, vy, gravity: 10.0, size, life, max: life, color: COLORS[i % 8].into(), glyph: None });
        }
    }

    /// Where a point in the game's own space lands on the screen.
    fn place(&self, game: &Any, x: f32, y: f32) -> (f64, f64) {
        match game {
            Any::Marble(_) => {
                let s = marble_scale();
                (x as f64 * s, (y as f64 - self.cam) * s)
            }
            _ => (x as f64, y as f64),
        }
    }

    pub fn fx(&mut self, fx: &Fx, game: &Any) {
        match fx {
            Fx::Hit { x, y } => {
                let (x, y) = self.place(game, *x, *y);
                self.burst(x, y, 6, 220.0, 6.0, &["#ffffff", "#ffd23f"]);
            }
            Fx::Dodge { x, y } => {
                let (x, y) = self.place(game, *x, *y);
                self.floaters.push(Floater { x, y: y - 50.0, text: "miss".into(), age: 0.6 });
            }
            Fx::Fire { from, to } => self.fires.push((self.place(game, from.0, from.1), self.place(game, to.0, to.1), 0.0)),
            Fx::Boom { x, y } => {
                let (x, y) = self.place(game, *x, *y);
                let big = matches!(game, Any::Rocket(_));
                let n = if big { 160 } else { 40 };
                self.burst(x, y, n, if big { 800.0 } else { 420.0 }, if big { 22.0 } else { 11.0 }, &["#ff5a36", "#ff9f1c", "#ffe45e", "#6b6670"]);
                self.shake = if big { 30.0 } else { 10.0 };
                self.flash = self.flash.max(if big { 0.8 } else { 0.18 });
            }
            Fx::Out { x, y, name } => {
                let (x, y) = self.place(game, *x, *y);
                self.burst(x, y, 24, 320.0, 9.0, &["#ffffff", "#c8372d"]);
                self.floaters.push(Floater { x, y: y - 20.0, text: format!("{name} is out"), age: 0.0 });
                self.shake = self.shake.max(8.0);
            }
            Fx::Throw { banana, to, by } => {
                let to = self.place(game, to.0, to.1);
                self.throws.push(Projectile { banana: *banana, to, by: by.clone(), age: 0.0 });
            }
            Fx::Callout(s) => self.callout = Some((s.clone(), 0.0)),
            Fx::Chute { x, y, name } => {
                let drift = self.rand() * 700.0 - 350.0;
                let top = *y as f64 - 150.0 + self.rand() * 120.0;
                self.chutes.push((*x as f64 + drift, top, name.clone(), 0.0));
            }
            Fx::Clash => {
                self.shake = 18.0;
                self.flash = 0.45;
                self.burst(W / 2.0, 600.0, 70, 700.0, 14.0, &["#ffffff", "#ffd23f", "#ff5a4f"]);
                self.waves.push((W / 2.0, 600.0, 0.0));
            }
            Fx::Fanfare => self.confetti(),
            Fx::Dash { from, to } => {
                self.dashes.push((self.place(game, from.0, from.1), self.place(game, to.0, to.1), 0.0));
                self.shake = 14.0;
            }
            Fx::Burst { x, y } => {
                let (x, y) = self.place(game, *x, *y);
                self.waves.push((x, y, 0.0));
                self.burst(x, y, 26, 420.0, 9.0, &["#ffffff", "#ffd23f", "#8fe3ff"]);
                self.shake = self.shake.max(8.0);
            }
            Fx::Pop { x, y, text } => {
                let (x, y) = self.place(game, *x, *y);
                self.floaters.push(Floater { x, y: y - 30.0, text: (*text).into(), age: 0.0 });
            }
            Fx::Shards { x, y, glyph } => {
                let (x, y) = self.place(game, *x, *y);
                for i in 0..7 {
                    let a = i as f64 * TAU / 7.0 + self.rand();
                    let v = 200.0 + self.rand() * 260.0;
                    let size = 26.0 + self.rand() * 20.0;
                    self.particles.push(Particle { x, y, vx: a.cos() * v, vy: a.sin() * v - 180.0, gravity: 700.0, size, life: 1.1, max: 1.1, color: "#ffffff".into(), glyph: Some(glyph) });
                }
            }
            Fx::Tick | Fx::Drumroll | Fx::Sfx(_) => {}
        }
    }

    pub fn draw(&mut self, screen: Screen, host: Option<&Host>, dt: f32) {
        let dt = dt.min(0.1) as f64;
        self.t += dt;
        if screen != Screen::Host {
            return;
        }
        let Some(host) = host else { return };
        if self.painter.is_none() {
            self.painter = document()
                .get_element_by_id("screen")
                .and_then(|e| e.dyn_into().ok())
                .and_then(|c| art::painter(&c));
        }
        let Some(p) = self.painter.clone() else { return };
        p.save();
        p.rect(0.0, 0.0, W, H, INK);
        if self.shake > 0.5 {
            let (a, b) = (self.rand() - 0.5, self.rand() - 0.5);
            p.translate(a * self.shake, b * self.shake);
            self.shake *= 0.9_f64.powf(dt * 60.0);
        }
        self.marks.clear();
        match &host.game {
            None => self.lobby(&p, host),
            Some(Any::Rocket(g)) => self.rocket(&p, g),
            Some(Any::Traffic(g)) => self.traffic(&p, g),
            Some(Any::Rps(g)) => self.rps(&p, g),
            Some(Any::Marble(g)) => self.marbles(&p, g, dt),
            Some(Any::Monster(g)) => self.monsters(&p, g),
        }
        if let Some(g) = &host.game {
            self.ambient(&p, g);
        }
        if host.game.is_some() {
            p.vignette(W, H, if art::dark() { 0.45 } else { 0.18 });
        }
        if let (Some(g), None) = (&host.game, host.hold) {
            let secs = host.lobby.players.first().map_or(0, |pl| g.game().view(pl.id).secs);
            if (1..=3).contains(&secs) && !g.game().over() {
                let pulse = (self.t * 2.0 * PI).sin().abs();
                p.alpha(0.35);
                p.label(&secs.to_string(), W / 2.0, H / 2.0, 260.0 + pulse * 60.0, "#ffd23f", INK);
                p.ring(W / 2.0, H / 2.0, 190.0 + pulse * 50.0, "#ffd23f", 14.0);
                p.alpha(1.0);
            }
        }
        // Winners get fireworks for as long as the podium is up.
        if host.game.as_ref().is_some_and(|g| g.game().over()) && self.rand() < 0.025 {
            self.celebrate();
        }
        let crowd = host.lobby.players.len();
        if host.game.is_none() && crowd > self.crowd {
            let x = 200.0 + self.rand() * (W - 400.0);
            self.burst(x, 940.0, 40, 520.0, 10.0, &["#ffd23f", "#ffffff", "#3ed6ff", "#e93d82"]);
        }
        self.crowd = crowd;
        self.effects(&p, dt);
        if self.flash > 0.01 {
            p.alpha(self.flash);
            p.rect(0.0, 0.0, W, H, "#ffffff");
            p.alpha(1.0);
            self.flash *= 0.86_f64.powf(dt * 60.0);
        }
        self.spotlights(&p, dt);
        if let (Some(done), Some(g)) = (host.hold, &host.game) {
            self.round_break(&p, host, g, done);
            self.effects(&p, 0.0);
        }
        if self.intro > 0.0 {
            self.intro -= dt;
            self.title_card(&p, host);
        }
        p.restore();
        let dark = art::dark() || matches!(host.game, Some(Any::Rocket(_) | Any::Marble(_) | Any::Monster(_)));
        p.text_align("made by Mel", W - 24.0, 30.0, 26.0, if dark { "#ffffffb0" } else { "#17161c99" }, "right");
    }

    /// Something always drifting: embers, dust, sparks, depending on the game.
    fn ambient(&self, p: &P, g: &Any) {
        let (colors, speed, size): (&[&str], f64, f64) = match g {
            Any::Rocket(_) => (&["#ffffff", "#8fe3ff"], -20.0, 2.5),
            Any::Traffic(_) => (&["#ffd23f", "#ffffff"], -14.0, 3.0),
            Any::Rps(_) => (&["#c59bff", "#3ed6ff", "#ff7ab8"], -34.0, 4.0),
            Any::Marble(_) => (&["#9fd8d3", "#ffffff"], -55.0, 5.0),
            Any::Monster(_) => (&["#ff9f1c", "#ff5a36", "#ffe45e"], -80.0, 5.0),
        };
        for i in 0..46 {
            let y = (((i * 397) % 1180) as f64 + self.t * speed * (1.0 + (i % 3) as f64 * 0.4)).rem_euclid(1180.0) - 50.0;
            let x = ((i * 631) % 1920) as f64 + (self.t * 0.8 + i as f64).sin() * 24.0;
            p.alpha(0.16 + 0.18 * (self.t * 2.0 + i as f64).sin().abs());
            p.circle(x, y, size * (0.6 + (i % 3) as f64 * 0.35), colors[i % colors.len()]);
        }
        p.alpha(1.0);
    }

    fn round_break(&mut self, p: &P, host: &Host, g: &Any, done: u32) {
        p.alpha(0.97);
        p.rect(0.0, 0.0, W, H, "#0b0914");
        p.alpha(1.0);
        let traffic = matches!(g, Any::Traffic(_));
        let what = if traffic { "Turn" } else { "Round" };
        p.label(&format!("{what} {done} done"), W / 2.0, 150.0, 110.0, "#ffd23f", INK);
        if let Any::Traffic(t) = g {
            let n = t.teams.len();
            let wide = (W - 120.0) / n as f64;
            for (i, team) in t.teams.iter().enumerate() {
                let x = 60.0 + i as f64 * wide;
                let color = traffic::team_color(i);
                p.round_rect(x + 8.0, 250.0, wide - 16.0, 660.0, 24.0, "#1b1829");
                p.round_rect(x + 8.0, 250.0, wide - 16.0, 110.0, 24.0, color);
                p.label(TEAM_NAMES[i], x + wide / 2.0, 292.0, 40.0, "#ffffff", INK);
                p.text(&format!("{:.1} / {TRACK:.0}", team.pos), x + wide / 2.0, 336.0, 28.0, INK);
                for (k, d) in t.drivers.iter().filter(|d| d.team == i).enumerate() {
                    p.text(&d.name, x + wide / 2.0, 410.0 + k as f64 * 54.0, 32.0, "#ffffff");
                }
            }
        } else if let Some(first) = host.lobby.players.first() {
            let board = g.game().view(first.id).board;
            for (i, (name, what)) in board.iter().take(16).enumerate() {
                let (col, row) = (i / 8, i % 8);
                let x = if board.len() > 8 { 260.0 + col as f64 * 760.0 } else { 640.0 };
                let y = 300.0 + row as f64 * 80.0 + (1.0 - (self.t * 2.0 + i as f64).sin().abs()) * 3.0;
                let medal = ["#ffd23f", "#cfd3dc", "#e59a6a"].get(i).copied().unwrap_or("#322c4c");
                p.round_rect(x, y - 32.0, 640.0, 66.0, 20.0, "#1b1829");
                p.circle(x + 40.0, y, 26.0, medal);
                p.text(&(i + 1).to_string(), x + 40.0, y + 1.0, 30.0, INK);
                p.text_align(name, x + 90.0, y, 38.0, "#ffffff", "left");
                p.text_align(what, x + 610.0, y, 34.0, "#a5a0ba", "right");
            }
        }
        let pulse = 1.0 + (self.t * 4.0).sin() * 0.04;
        p.label("Press Next round", W / 2.0, 990.0, 56.0 * pulse, "#ffffff", INK);
        if self.rand() < 0.03 {
            self.celebrate();
        }
    }

    fn spotlights(&mut self, p: &P, dt: f64) {
        for s in &mut self.spots {
            s.1 += dt;
        }
        self.spots.retain(|s| s.1 < 4.0);
        let count = self.spots.len();
        for (n, (id, age, name, color)) in self.spots.iter().enumerate() {
            let bounce = (self.t * 9.0).sin().abs() * 26.0;
            for &(_, x, y, r) in self.marks.iter().filter(|m| m.0 == *id) {
                // Off the top or bottom of the camera: point that way from the edge.
                if !(0.0..=H).contains(&y) {
                    let (edge, dir) = if y < 0.0 { (60.0 + bounce, -1.0) } else { (H - 60.0 - bounce, 1.0) };
                    p.poly(&[(x, edge + 34.0 * dir), (x - 40.0, edge - 26.0 * dir), (x + 40.0, edge - 26.0 * dir)], color);
                    p.label(name, x, edge - 58.0 * dir, 44.0, "#ffffff", INK);
                    continue;
                }
                let wave = 1.0 - (age * 1.4).fract();
                let ring = r * 1.5 + 14.0;
                p.glow(color, 40.0);
                p.ring(x, y, ring + wave * 110.0, color, 8.0);
                p.ring(x, y, ring, "#ffffff", 14.0);
                p.ring(x, y, ring + 11.0, color, 10.0);
                p.glow("#000000", 0.0);
                // The arrow hangs above, or sits below when there is no room.
                let dir = if y - ring < 170.0 { -1.0 } else { 1.0 };
                let tip = y - (ring + 22.0 + bounce) * dir;
                p.poly(&[(x, tip), (x - 34.0, tip - 52.0 * dir), (x + 34.0, tip - 52.0 * dir)], "#ffffff");
                p.poly(&[(x, tip - 12.0 * dir), (x - 22.0, tip - 46.0 * dir), (x + 22.0, tip - 46.0 * dir)], color);
                p.label(name, x, tip - 86.0 * dir, 48.0, "#ffffff", INK);
            }
            // A name tag along the bottom, even when nothing of theirs is on screen.
            let x = W / 2.0 + (n as f64 - (count as f64 - 1.0) / 2.0) * (W / count.max(5) as f64).min(270.0);
            let wide = (W / count.max(5) as f64).min(270.0) - 14.0;
            p.round_rect(x - wide / 2.0, H - 44.0, wide, 40.0, 20.0, color);
            p.label(name, x, H - 24.0, (wide / 8.0).min(26.0), "#ffffff", INK);
        }
    }

    /// The game's name slams in when it starts.
    fn title_card(&self, p: &P, host: &Host) {
        let g = info(host.setup.kind);
        let gone = (2.2 - self.intro).max(0.0);
        let fade = (self.intro / 0.4).min(1.0);
        let slam = 1.0 + (1.0 - (gone / 0.25).min(1.0)) * 1.6;
        p.alpha(0.86 * fade);
        p.rect(0.0, 0.0, W, H, "#0b0914");
        p.alpha(fade);
        let sweep = (gone / 0.6).min(1.0);
        p.rect(0.0, 650.0, W * sweep, 8.0, "#ffd23f");
        p.rect(W * (1.0 - sweep), 420.0, W * sweep, 8.0, "#ffd23f");
        p.save();
        p.translate(W / 2.0, 535.0);
        p.scale(slam, slam);
        p.glow("#ffd23f", 40.0);
        p.text(g.name, 0.0, 0.0, 150.0, "#ffffff");
        p.glow("#000000", 0.0);
        p.restore();
        let trial = if host.setup.trial { "Trial round" } else { g.tagline };
        p.text(trial, W / 2.0, 720.0, 46.0, "#ffd23f");
        p.text(&format!("Prize {}", g.prize), W / 2.0, 800.0, 36.0, "#ffffffaa");
        p.alpha(1.0);
    }

    fn effects(&mut self, p: &P, dt: f64) {
        for (from, to, age) in &mut self.dashes {
            *age += dt;
            p.alpha(1.0 - *age / 0.45);
            p.glow("#8fe3ff", 30.0);
            p.line(from.0, from.1, to.0, to.1, "#8fe3ff", 26.0);
            p.line(from.0, from.1, to.0, to.1, "#ffffff", 8.0);
            p.glow("#000000", 0.0);
        }
        p.alpha(1.0);
        self.dashes.retain(|d| d.2 < 0.45);
        for w in &mut self.waves {
            w.2 += dt;
            p.alpha(1.0 - w.2 / 0.5);
            p.ring(w.0, w.1, 20.0 + w.2 * 560.0, "#ffffff", 12.0 * (1.0 - w.2 / 0.5) + 2.0);
        }
        p.alpha(1.0);
        self.waves.retain(|w| w.2 < 0.5);

        for (from, to, age) in &mut self.fires {
            *age += dt;
            let k = (*age / 0.35).min(1.0);
            for i in 0..12 {
                let f = (i as f64 / 12.0) * k;
                let wob = (self.t * 40.0 + i as f64).sin() * 10.0 * f;
                let (x, y) = (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f + wob);
                p.alpha(1.0 - *age / 0.45);
                p.circle(x, y, 8.0 + 18.0 * f, ["#ff5a36", "#ff9f1c", "#ffe45e"][i % 3]);
            }
        }
        p.alpha(1.0);
        self.fires.retain(|f| f.2 < 0.45);

        for s in &mut self.throws {
            s.age += dt;
            let k = (s.age / 0.7).min(1.0);
            let x = W / 2.0 + (s.to.0 - W / 2.0) * k;
            let y = H + 40.0 + (s.to.1 - H - 40.0) * k - (k * PI).sin() * 260.0;
            p.save();
            p.translate(x, y);
            p.rotate(s.age * 9.0);
            p.text(if s.banana { "🍌" } else { "🍪" }, 0.0, 0.0, 60.0, INK);
            p.restore();
            p.label(&s.by, x, y - 46.0, 24.0, "#ffffff", INK);
        }
        self.throws.retain(|s| s.age < 0.9);

        for c in &mut self.chutes {
            c.3 += dt;
            let sway = (c.3 * 2.2).sin() * 26.0;
            let (x, y) = (c.0 + sway, c.1 + c.3 * 105.0);
            let color = COLORS[c.2.bytes().map(|b| b as usize).sum::<usize>() % 8];
            art::chute(p, x, y, 0.85, color);
            p.label(&c.2, x, y + 90.0, 30.0, "#ffffff", INK);
        }
        self.chutes.retain(|c| c.1 + c.3 * 105.0 < H + 100.0);

        for q in &mut self.particles {
            q.life -= dt;
            q.vy += q.gravity * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            p.alpha((q.life / q.max * 2.0).min(1.0));
            if let Some(glyph) = q.glyph {
                p.text(glyph, q.x, q.y, q.size, INK);
            } else {
                p.rect(q.x - q.size / 2.0, q.y - q.size / 2.0, q.size, q.size * 0.7, &q.color);
            }
        }
        p.alpha(1.0);
        self.particles.retain(|q| q.life > 0.0);

        for f in &mut self.floaters {
            f.age += dt;
            p.alpha(1.6 - f.age);
            p.label(&f.text, f.x, f.y - f.age * 70.0, 30.0, "#ffffff", INK);
        }
        p.alpha(1.0);
        self.floaters.retain(|f| f.age < 1.6);

        if let Some((text, age)) = &mut self.callout {
            *age += dt;
            let grow = (*age * 6.0).min(1.0);
            p.alpha((2.2 - *age) * 2.0);
            p.label(text, W / 2.0, H * 0.18, 40.0 + 30.0 * grow, "#ffd23f", INK);
            p.alpha(1.0);
            if *age > 2.2 {
                self.callout = None;
            }
        }
    }

    fn qr(&mut self, p: &P, text: &str, x: f64, y: f64, size: f64) {
        if self.qr.0 != text {
            if let Ok(code) = qrcode::QrCode::new(text.as_bytes()) {
                let n = code.width();
                let dark = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
                self.qr = (text.to_string(), dark, n);
            }
        }
        let n = self.qr.2;
        if n == 0 {
            return;
        }
        p.round_rect(x - 24.0, y - 24.0, size + 48.0, size + 48.0, 24.0, "#ffffff");
        let cell = size / n as f64;
        for (i, &dark) in self.qr.1.iter().enumerate() {
            if dark {
                p.rect(x + (i % n) as f64 * cell, y + (i / n) as f64 * cell, cell + 0.5, cell + 0.5, INK);
            }
        }
    }

    fn lobby(&mut self, p: &P, host: &Host) {
        let night = art::dark();
        let (ink, soft) = (art::tone("#f4f2ff", INK), art::tone("#a9a4c2", "#5d5a66"));
        if night {
            p.gradient(0.0, 0.0, W, H, &[(0.0, "#0d0b18"), (1.0, "#1d1636")]);
            for i in 0..140 {
                let twinkle = 0.35 + 0.35 * (self.t * 1.5 + i as f64).sin();
                p.alpha(twinkle);
                p.circle(((i * 733) % 1920) as f64, ((i * 389) % 1080) as f64, 1.5 + (i % 3) as f64 * 0.6, "#ffffff");
            }
            p.alpha(1.0);
        } else {
            p.rect(0.0, 0.0, W, H, PAPER);
        }
        for i in 0..16 {
            let icon = ["🚀", "🚗", "✊", "✋", "✌️", "🔮", "👾", "⭐"][i % 8];
            let y = H + 60.0 - (self.t * (26.0 + (i % 5) as f64 * 9.0) + (i * 271) as f64) % (H + 120.0);
            p.save();
            p.translate(((i * 523) % 1900) as f64 + (self.t + i as f64).sin() * 30.0, y);
            p.rotate((self.t * 0.6 + i as f64).sin() * 0.4);
            p.alpha(0.18);
            p.text(icon, 0.0, 0.0, 54.0, ink);
            p.restore();
        }
        p.alpha(1.0);
        let g = info(host.setup.kind);
        p.text_align("m's games", 80.0, 90.0, 76.0, ink, "left");
        p.text_align(&format!("{}  ·  prize {}", g.name, g.prize), 80.0, 170.0, 34.0, soft, "left");

        p.text_align("1. Scan the square, or go to", 80.0, 280.0, 38.0, soft, "left");
        let address = site();
        p.text_align(&address, 80.0, 345.0, if address.len() > 34 { 48.0 } else { 60.0 }, ink, "left");
        p.text_align("2. Type your name and this code", 80.0, 440.0, 38.0, soft, "left");
        if host.open {
            for (i, d) in host.code.chars().enumerate() {
                let x = 80.0 + i as f64 * 200.0;
                p.round_rect(x, 488.0, 176.0, 220.0, 24.0, art::tone("#262040", INK));
                p.text(&d.to_string(), x + 88.0, 604.0, 160.0, "#ffd23f");
            }
            self.qr(p, &join_url(&host.code), 1390.0, 150.0, 420.0);
        } else {
            p.text_align("Creating the room…", 80.0, 590.0, 60.0, ink, "left");
        }

        let players = &host.lobby.players;
        let waiting = super::waiting_on(host);
        let status = if waiting == 0 { format!("{} in, all ready", players.len()) } else { format!("{} in · {waiting} still to press Ready", players.len()) };
        p.text_align(&status, 80.0, 782.0, 44.0, ink, "left");
        let teamed = host.setup.kind == crate::game::Kind::Traffic && players.len() >= 2;
        let count = traffic::team_count(players.iter().filter(|p| p.online).count());
        let cols = if teamed { count } else { 10 };
        let mut filled = vec![0usize; cols];
        for (i, pl) in players.iter().enumerate().take(40) {
            // A big team spreads over two columns so the names stay readable.
            let lines = players.len().div_ceil(count.max(1)) + 1;
            let sub = if lines > 5 { 2 } else { 1 };
            let (col, x, row, rows) = if teamed {
                let t = host.teams.get(&pl.id).copied().unwrap_or(0).min(cols - 1);
                filled[t] += 1;
                let k = filled[t] - 1;
                let column = (W - 160.0) / cols as f64;
                (t, 80.0 + t as f64 * column + (k % sub) as f64 * column / sub as f64, k / sub, lines.div_ceil(sub))
            } else {
                (i % cols, 80.0 + (i % cols) as f64 * 178.0, i / cols, players.len().div_ceil(cols))
            };
            let width = if teamed { (W - 160.0) / cols as f64 / sub as f64 } else { 178.0 };
            let gap = if teamed { (210.0 / rows.max(1) as f64).min(52.0) } else if rows > 3 { 62.0 } else { 80.0 };
            let y = if teamed { 860.0 } else { 822.0 } + row as f64 * gap;
            let color = if teamed { traffic::team_color(col) } else { COLORS[pl.id as usize % 8] };
            let ready = pl.bot || pl.ready || Some(pl.id) == host.seat;
            p.alpha(if !pl.online { 0.25 } else if ready { 1.0 } else { 0.55 });
            let pop = if ready { 0.0 } else { (self.t * 3.0 + i as f64).sin() * 2.0 };
            p.round_rect(x, y + pop, width - 12.0, gap - 8.0, 14.0, color);
            p.label(&pl.name, x + (width - 12.0) / 2.0, y + pop + (gap - 8.0) / 2.0, 27.0_f64.min(gap * 0.55), "#ffffff", &art::shade(color, -0.55));
            if ready && pl.online {
                p.circle(x + width - 16.0, y + 2.0, 12.0, "#46a758");
                p.text("✓", x + width - 16.0, y + 3.0, 18.0, "#ffffff");
            }
        }
        if teamed {
            for t in 0..count {
                p.text_align(TEAM_NAMES[t], 80.0 + t as f64 * (W - 160.0) / count as f64, 836.0, 30.0, traffic::team_color(t), "left");
            }
        }
        p.alpha(1.0);
    }

    fn header(&self, p: &P, title: &str, right: &str, color: &str) {
        p.text_align(title, 40.0, 60.0, 46.0, color, "left");
        p.text_align(right, W - 40.0, 78.0, 34.0, color, "right");
    }

    fn podium(&self, p: &P, title: &str, names: &[(String, String)], color: &str) {
        let rise = (self.t * 2.0).sin() * 5.0;
        p.label(title, W / 2.0, 170.0, 96.0, "#ffd23f", INK);
        let spots = [(960.0, 330.0, "1"), (590.0, 420.0, "2"), (1330.0, 480.0, "3")];
        for (i, (name, score)) in names.iter().take(3).enumerate() {
            let (x, y, medal) = spots[i];
            p.round_rect(x - 160.0, y + 90.0, 320.0, 720.0 - y, 20.0, ["#ffd23f", "#cfd3dc", "#e59a6a"][i]);
            p.text(medal, x, y + 180.0, 120.0, INK);
            p.label(name, x, y + 10.0 + rise, 60.0, "#ffffff", INK);
            p.text(score, x, y + 300.0, 46.0, INK);
        }
        for (i, (name, score)) in names.iter().enumerate().skip(3).take(12) {
            let x = 250.0 + ((i - 3) % 4) as f64 * 470.0;
            let y = 900.0 + ((i - 3) / 4) as f64 * 52.0;
            p.text(&format!("{}. {name}  {score}", i + 1), x, y, 32.0, color);
        }
    }

    fn rocket(&mut self, p: &P, g: &Rocket) {
        use rocket::Phase;
        let flying = g.phase == Phase::Fly;
        let height = (g.mult as f64 - 1.0).min(19.0) / 19.0;
        let sky = if g.mult > 6.0 { "#05061a" } else { "#101441" };
        let low = if g.mult > 6.0 { "#1b1445" } else { "#4a3272" };
        p.gradient(0.0, 0.0, W, H, &[(0.0, sky), (1.0, low)]);
        let speed = if flying { 60.0 + g.mult as f64 * 90.0 } else { 8.0 };
        for i in 0..170 {
            let depth = 1.0 + (i % 3) as f64;
            let x = ((i * 733) % 1920) as f64;
            let y = (((i * 389) % 1080) as f64 + self.t * speed * depth / 3.0) % H;
            let stretch = if flying { speed * depth / 220.0 } else { 0.0 };
            p.line(x, y, x, y + stretch + 0.1, "#ffffffaa", depth * 1.4);
        }
        // Planets slide past the higher you climb.
        for (i, (x, start, r, color)) in [(320.0, -200.0, 90.0, "#c76b4a"), (1560.0, -760.0, 140.0, "#5b7fd1"), (700.0, -1500.0, 60.0, "#d9c26a")].into_iter().enumerate() {
            let y = start + height * 2600.0 + 40.0;
            if y > -200.0 && y < H + 200.0 {
                p.circle(x, y, r, color);
                p.circle(x - r * 0.3, y - r * 0.25, r * 0.22, "#ffffff2a");
                if i == 1 {
                    p.stroke("#e9e0c899", 10.0);
                    p.g.begin_path();
                    let _ = p.g.ellipse(x, y, r * 1.7, r * 0.4, -0.3, 0.0, TAU);
                    p.g.stroke();
                }
            }
        }
        let ground = 960.0 + height * 2000.0;
        if ground < H {
            p.rect(0.0, ground, W, H - ground, "#1e3d33");
            p.rect(760.0, ground - 40.0, 400.0, 40.0, "#6b6670");
        }
        let (rx, ry) = (960.0, if flying { 560.0 } else { 760.0 });
        if g.phase != Phase::Boom && g.phase != Phase::Over {
            let jitter = if flying { (self.t * 47.0).sin() * (2.0 + height * 10.0) } else { 0.0 };
            art::rocket(p, rx + jitter, ry, 2.2, 0.0, if flying { 0.5 + 0.5 * (self.t * 30.0).sin().abs() } else { 0.0 });
            if flying && self.rand() < 0.8 {
                let dx = self.rand() * 60.0 - 30.0;
                self.particles.push(Particle { x: rx + dx, y: ry + 260.0, vx: dx * 2.0, vy: 320.0, gravity: 0.0, size: 26.0, life: 0.8, max: 0.8, color: "#c9c4d455".into(), glyph: None });
            }
        }
        self.header(p, "Rocket Escape", "", "#ffffff");
        p.text_align(&format!("Round {} of {}", g.round, g.rounds), 40.0, 115.0, 32.0, "#ffffffaa", "left");
        match g.phase {
            Phase::Bet => {
                p.label("Place your bets", W / 2.0, 150.0, 80.0, "#ffffff", INK);
                p.label(&format!("{}", g.left.max(0.0).ceil()), W / 2.0, 310.0, 180.0, "#ffd23f", INK);
            }
            Phase::Fly => {
                let color = if g.mult < 2.0 { "#ffffff" } else if g.mult < 5.0 { "#ffd23f" } else { "#ff7a45" };
                p.label(&format!("{:.2}x", g.mult), W / 2.0, 200.0, 190.0 + height * 60.0, color, INK);
            }
            Phase::Boom => {
                p.label("Boom", W / 2.0, 200.0, 220.0, "#ff5a36", INK);
                p.label(&format!("blew at {:.2}x", g.mult), W / 2.0, 360.0, 60.0, "#ffffff", INK);
            }
            Phase::Over => {
                let list: Vec<(String, String)> = g.standings().iter().map(|r| (r.name.clone(), r.points.to_string())).collect();
                self.chutes.clear();
                self.podium(p, &format!("{} wins", list.first().map_or("", |l| &l.0)), &list, "#ffffff");
                return;
            }
        }
        // Still on board, on the left. Richest, on the right.
        let aboard: Vec<&rocket::Rider> = g.riders.iter().filter(|r| r.bailed.is_none()).collect();
        let heading = match g.phase {
            Phase::Bet => "Bets in",
            Phase::Fly => "Still on board",
            _ => "Went down",
        };
        p.text_align(heading, 50.0, 190.0, 34.0, "#ffd23f", "left");
        for (i, r) in aboard.iter().filter(|r| r.bet > 0).enumerate().take(36) {
            let (x, y) = (50.0 + (i / 18) as f64 * 260.0, 240.0 + (i % 18) as f64 * 42.0);
            p.text_align(&format!("{}  {}", r.name, r.bet), x, y, 28.0, if g.phase == Phase::Boom { "#ff8b73" } else { "#ffffff" }, "left");
        }
        p.text_align("Points", W - 50.0, 190.0, 34.0, "#ffd23f", "right");
        for (i, r) in g.standings().iter().enumerate().take(10) {
            let y = 240.0 + i as f64 * 46.0;
            let left = r.bailed.map_or_else(String::new, |m| format!("{m:.2}x  "));
            p.text_align(&format!("{left}{}  {}", r.name, r.points), W - 50.0, y, 30.0, "#ffffff", "right");
        }
    }

    fn traffic(&mut self, p: &P, g: &Traffic) {
        use traffic::Phase;
        p.rect(0.0, 0.0, W, H, art::tone("#141a2e", "#bfe3a4"));
        if art::dark() {
            // City blocks with a few lit windows.
            for i in 0..22 {
                let x = i as f64 * 90.0;
                let tall = 40.0 + ((i * 47) % 70) as f64;
                p.rect(x, 140.0 - tall, 76.0, tall, "#232b47");
                for k in 0..6 {
                    if (i * 7 + k * 3) % 4 != 0 {
                        p.rect(x + 10.0 + (k % 3) as f64 * 22.0, 148.0 - tall + (k / 3) as f64 * 18.0, 10.0, 9.0, "#ffd23f88");
                    }
                }
            }
        }
        // Scenery.
        for i in 0..if art::dark() { 0 } else { 26 } {
            let x = ((i * 197) % 1900) as f64 + 10.0;
            let y = if i % 2 == 0 { 118.0 } else { 1058.0 };
            p.circle(x, y, 20.0, "#5a9e4b");
            p.circle(x - 6.0, y - 6.0, 10.0, "#72b662");
        }
        self.header(p, "Traffic Jam", "", art::tone("#ffffff", INK));
        if g.phase == Phase::Over {
            let mut order: Vec<usize> = (0..g.teams.len()).collect();
            order.sort_by(|&a, &b| g.teams[b].pos.total_cmp(&g.teams[a].pos));
            let list: Vec<(String, String)> = order.iter().map(|&t| (format!("{} team", TEAM_NAMES[t]), format!("{:.1}", g.teams[t].pos))).collect();
            let title = match g.winner {
                Some(w) => format!("{} team wins", TEAM_NAMES[w]),
                None => "Trial over".into(),
            };
            self.podium(p, &title, &list, art::tone("#ffffff", INK));
            if let Some(m) = g.mvp() {
                p.label(&format!("MVP: {}", m.name), W / 2.0, 260.0, 52.0, "#ffffff", INK);
            }
            return;
        }
        let n = g.teams.len();
        let lane = 600.0 / n as f64;
        let ease = (g.age as f64 / 2.5).min(1.0);
        let ease = ease * ease * (3.0 - 2.0 * ease);
        let (start, end) = (430.0, 1770.0);
        for (t, team) in g.teams.iter().enumerate() {
            let y = 150.0 + t as f64 * lane;
            let color = traffic::team_color(t);
            p.round_rect(30.0, y + 5.0, W - 60.0, lane - 10.0, 14.0, "#4a4a55");
            p.g.set_line_dash(&js_sys::Array::of2(&30.into(), &26.into())).ok();
            p.line(start, y + lane / 2.0, end, y + lane / 2.0, "#ffffff55", 4.0);
            p.g.set_line_dash(&js_sys::Array::new()).ok();
            p.round_rect(45.0, y + 10.0, 340.0, lane - 20.0, 12.0, color);
            p.label(TEAM_NAMES[t], 215.0, y + lane * 0.3, (lane * 0.28).min(38.0), "#ffffff", INK);
            let names: Vec<&str> = g.drivers.iter().filter(|d| d.team == t).map(|d| d.name.as_str()).collect();
            for (row, chunk) in names.chunks(names.len().div_ceil(2).max(1)).enumerate() {
                let line = chunk.join(", ");
                let size = (lane * 0.17).min(22.0).min(600.0 / line.chars().count().max(1) as f64);
                p.text(&line, 215.0, y + lane * (0.56 + 0.22 * row as f64), size, INK);
            }
            let pos = if g.phase == Phase::Reveal { team.before as f64 + (team.pos - team.before) as f64 * ease } else { team.pos as f64 };
            let x = start + 60.0 + (end - start - 60.0) * (pos / TRACK as f64).min(1.0);
            let bounce = if g.phase == Phase::Reveal && ease < 1.0 { (self.t * 30.0).sin() * 3.0 } else { 0.0 };
            let cy = y + lane / 2.0 + bounce;
            if art::dark() {
                let k = (lane / 70.0).min(1.7);
                p.poly(&[(x + 36.0 * k, cy - 12.0 * k), (x + 190.0 * k, cy - 34.0 * k), (x + 190.0 * k, cy + 34.0 * k), (x + 36.0 * k, cy + 12.0 * k)], "#fff3b01c");
                p.glow(color, 26.0);
            }
            if g.phase == Phase::Reveal && ease < 1.0 {
                for i in 1..6 {
                    p.alpha(0.3 - i as f64 * 0.05);
                    p.circle(x - 40.0 - i as f64 * 24.0, cy, 8.0 + i as f64 * 2.0, "#cccccc");
                }
                p.alpha(1.0);
            }
            art::car(p, x, cy, (lane / 70.0).min(1.7), color);
            p.glow("#000000", 0.0);
            // Still holding their roadblock.
            if team.roadblock {
                p.text("🚧", 408.0, y + lane / 2.0, 30.0, INK);
            }
        }
        for i in 0..12 {
            let y = 150.0 + i as f64 * 50.0;
            p.rect(end + 30.0 + (i % 2) as f64 * 20.0, y, 20.0, 50.0, INK);
            p.rect(end + 30.0 + ((i + 1) % 2) as f64 * 20.0, y, 20.0, 50.0, "#ffffff");
        }
        // The three roads.
        for (r, road) in ROADS.iter().enumerate() {
            let x = 60.0 + r as f64 * 610.0;
            let jam = g.phase == Phase::Reveal && g.jammed[r];
            let shake = if jam { (self.t * 40.0).sin() * 6.0 } else { 0.0 };
            p.round_rect(x + shake, 780.0, 580.0, 240.0, 26.0, if jam { "#c8372d" } else { "#ffffff" });
            let ink = if jam { "#ffffff" } else { INK };
            p.text(&road.0.to_string(), x + 290.0 + shake, 822.0, 44.0, ink);
            if g.phase == Phase::Pick {
                let rule = ["moves 5, jams over 40%", "moves 3, jams over 55%", "moves 2, never jams"][r];
                p.text(rule, x + 290.0, 900.0, 34.0, "#5d5a66");
                p.text("?", x + 290.0, 965.0, 60.0, INK);
            } else {
                let count = g.counts[r];
                let shown = ((g.age / 0.15) as usize).min(count);
                for i in 0..shown {
                    let (cx, cy) = (x + 70.0 + (i % 8) as f64 * 65.0, 880.0 + (i / 8) as f64 * 34.0);
                    art::car(p, cx + shake, cy, 0.62, COLORS[(i + r * 3) % 8]);
                }
                let what = if jam { format!("{count} cars. Jam") } else { format!("{count} cars") };
                p.text(&what, x + 290.0 + shake, 1000.0, 30.0, ink);
            }
        }
        for (i, &(road, team)) in g.blocked.iter().enumerate() {
            if g.phase == Phase::Reveal {
                p.label(&format!("{} shut for {}", ROADS[road as usize].0, TEAM_NAMES[team]), W / 2.0, 120.0 + i as f64 * 60.0, 48.0, "#ffd23f", INK);
            }
        }
        if g.phase == Phase::Pick {
            p.label(&format!("Turn {}: plan out loud, pick in secret  {}", g.turn, g.left.max(0.0).ceil()), W / 2.0, 70.0, 46.0, "#ffffff", INK);
        } else {
            p.label(&format!("Turn {}", g.turn), W / 2.0, 70.0, 46.0, "#ffffff", INK);
        }
    }

    fn rps(&mut self, p: &P, g: &Rps) {
        use rps::Phase;
        let night = art::dark();
        let ink = art::tone("#f4f2ff", INK);
        let card = art::tone("#221d38", "#ffffff");
        p.rect(0.0, 0.0, W, H, art::tone("#100e1c", PAPER));
        for x in (0..=1920).step_by(48) {
            p.line(x as f64, 0.0, x as f64, H, art::tone("#8f7bff1c", "#17161c10"), 2.0);
        }
        for y in (0..=1080).step_by(48) {
            p.line(0.0, y as f64, W, y as f64, art::tone("#8f7bff1c", "#17161c10"), 2.0);
        }
        match g.phase {
            Phase::Pick => {
                p.text("Pick your hands, spots and a power", W / 2.0, 130.0, 54.0, ink);
                if g.event > 0 {
                    let (name, what) = rps::EVENTS[g.event as usize];
                    p.label(&format!("This round: {name}"), W / 2.0, 850.0, 60.0, "#ffd23f", INK);
                    p.text(what, W / 2.0, 910.0, 30.0, ink);
                }
                p.text(&format!("{}", g.left.max(0.0).ceil()), W / 2.0, 975.0, 100.0, ink);
                let alive: Vec<&rps::Fighter> = g.fighters.iter().filter(|f| f.lives > 0).collect();
                for (i, f) in alive.iter().enumerate().take(40) {
                    let (x, y) = (260.0 + (i % 5) as f64 * 350.0, 260.0 + (i / 5) as f64 * 96.0);
                    let ready = (0..f.lives as usize).all(|k| f.picks[k].is_some());
                    p.round_rect(x - 150.0, y - 36.0, 300.0, 72.0, 18.0, if ready { "#46a758" } else { card });
                    if g.teams {
                        p.round_rect(x - 150.0, y - 36.0, 18.0, 72.0, 8.0, traffic::team_color(f.team));
                    }
                    p.text(&format!("{} {}", f.name, "●".repeat(f.lives as usize)), x, y, 32.0, if ready { "#ffffff" } else { ink });
                    self.marks.push((f.id, x, y, 60.0));
                }
            }
            Phase::Bounce | Phase::Pause => {
                let zone = g.zone as f64;
                if zone > 0.0 {
                    let (l, t) = (W * zone, H * zone);
                    p.rect(0.0, 0.0, W, t, "#c8372d1f");
                    p.rect(0.0, H - t, W, t, "#c8372d1f");
                    p.rect(0.0, t, l, H - 2.0 * t, "#c8372d1f");
                    p.rect(W - l, t, l, H - 2.0 * t, "#c8372d1f");
                    if night {
                        p.glow("#ff4b3e", 24.0);
                    }
                    p.stroke("#ff4b3e", 5.0);
                    p.g.stroke_rect(l, t, W - 2.0 * l, H - 2.0 * t);
                    p.glow("#000000", 0.0);
                }
                if g.event == 4 {
                    for &(x, y, pr) in &rps::PILLARS {
                        let (x, y, pr) = (x as f64, y as f64, pr as f64);
                        p.circle(x, y + 12.0, pr, "#00000055");
                        p.circle(x, y, pr, art::tone("#3a3357", "#b9b4c9"));
                        p.ring(x, y, pr * 0.7, art::tone("#8f7bff88", "#ffffff"), 8.0);
                    }
                }
                let crowned = g.crowned();
                for (n, q) in g.pieces.iter().filter(|q| !q.dead).enumerate() {
                    let (x, y) = (q.x as f64, q.y as f64);
                    let team = g.fighters.iter().find(|f| f.id == q.owner).map_or(0, |f| f.team);
                    let color = if g.teams { traffic::team_color(team) } else { COLORS[q.owner as usize % 8] };
                    let r = g.piece_radius(q) as f64;
                    self.trail(p, q.owner * 100 + n as u32 % 2, x, y, r * if q.turbo { 1.1 } else { 0.8 }, if q.turbo { "#ffb02e" } else { color });
                    let ghostly = q.ghost && g.phase == Phase::Bounce && g.age < 8.0;
                    p.alpha(if ghostly { 0.4 } else { 1.0 });
                    p.circle(x, y + 4.0, r * 1.15, "rgba(0,0,0,.14)");
                    if night {
                        p.glow(color, 22.0);
                    }
                    p.circle(x, y, r * 1.15, "#ffffff");
                    p.glow("#000000", 0.0);
                    p.ring(x, y, r * 1.15, color, if g.teams { 9.0 } else { 5.0 });
                    p.text(HANDS[q.hand as usize], x, y + 2.0, r * 1.35, INK);
                    if q.shield {
                        p.ring(x, y, r * 1.5 + (self.t * 5.0).sin() * 2.0, "#3ed6ff", 5.0);
                    }
                    if q.joker {
                        for (k, c) in ["#ff5a4f", "#ffd23f", "#6ee06e", "#3ed6ff", "#c59bff"].iter().enumerate() {
                            let a = self.t * 3.0 + k as f64 * TAU / 5.0;
                            p.circle(x + a.cos() * r * 1.45, y + a.sin() * r * 1.45, 5.0, c);
                        }
                    }
                    if q.bomb {
                        p.circle(x + r, y - r, 11.0, "#1b1b1f");
                        p.circle(x + r + 7.0, y - r - 9.0, 4.0 + (self.t * 20.0).sin().abs() * 3.0, "#ffb02e");
                    }
                    if crowned == Some(q.owner) {
                        let top = y - r * 1.25;
                        p.poly(&[(x - 20.0, top), (x - 22.0, top - 24.0), (x - 9.0, top - 12.0), (x, top - 30.0), (x + 9.0, top - 12.0), (x + 22.0, top - 24.0), (x + 20.0, top)], "#ffd23f");
                    }
                    p.label(g.name(q.owner), x, y + r + 20.0, 22.0, ink, art::tone("#100e1c", "#ffffff"));
                    self.marks.push((q.owner, x, y, r));
                    p.alpha(1.0);
                }
                if g.event > 0 {
                    p.label(rps::EVENTS[g.event as usize].0, W / 2.0, 46.0, 44.0, "#ffd23f", INK);
                }
                p.text_align(&format!("Round {} · {} left", g.round, g.alive()), 30.0, 46.0, 38.0, ink, "left");
                if g.phase == Phase::Bounce {
                    p.text_align(&format!("{}", g.left.max(0.0).ceil()), W - 40.0, 90.0, 44.0, ink, "right");
                }
            }
            Phase::Duel | Phase::Keep | Phase::Reveal => {
                let pair: Vec<&rps::Fighter> = g.face.iter().filter_map(|&id| g.fighters.iter().find(|f| f.id == id)).collect();
                if pair.len() < 2 {
                    return;
                }
                let shaking = g.phase == Phase::Reveal && g.age < 1.8;
                let shown = g.phase == Phase::Reveal && !shaking;
                let bob = if shaking { -(g.age as f64 * PI / 0.6).sin().abs() * 90.0 } else { 0.0 };
                let clash = if shown { ((g.age as f64 - 1.8) * 4.0).min(1.0) * 140.0 } else { 0.0 };
                p.label("Final duel", W / 2.0, 110.0, 100.0, "#c8372d", "#ffffff");
                for (side, f) in pair.iter().enumerate().take(2) {
                    let dir = if side == 0 { 1.0 } else { -1.0 };
                    let x = if side == 0 { 470.0 } else { 1450.0 };
                    let color = COLORS[f.id as usize % 8];
                    p.round_rect(x - 330.0, 230.0, 660.0, 620.0, 40.0, card);
                    p.round_rect(x - 330.0, 230.0, 660.0, 130.0, 40.0, color);
                    p.label(&f.name, x, 296.0, 70.0, "#ffffff", INK);
                    let hand = match g.phase {
                        Phase::Keep => f.picks.iter().flatten().map(|&h| HANDS[h as usize]).collect::<Vec<_>>().join(" "),
                        _ if shown => f.pick.map_or("✊", |h| HANDS[h as usize]).to_string(),
                        Phase::Duel if f.picks[0].is_some() => "✅".into(),
                        _ => "✊".into(),
                    };
                    let size = if g.phase == Phase::Keep { 200.0 } else { 300.0 };
                    p.text(&hand, x + clash * dir, 600.0 + bob, size, INK);
                    self.marks.push((f.id, x, 600.0, 180.0));
                }
                let secs = g.left.max(0.0).ceil();
                let word = match g.phase {
                    Phase::Duel => format!("{}  {secs}", if g.two_hands { "Throw two" } else { "Choose" }),
                    Phase::Keep => format!("Keep one  {secs}"),
                    _ if shaking => ["Rock…", "Paper…", "Scissors…"][((g.age / 0.6) as usize).min(2)].into(),
                    _ if pair[0].pick == pair[1].pick => "Tie, go again".into(),
                    _ => "💥".into(),
                };
                p.label(&word, W / 2.0, 950.0, 90.0, ink, art::tone("#100e1c", "#ffffff"));
            }
            Phase::Over => {
                let list: Vec<(String, String)> = g.standings().iter().map(|f| (f.name.clone(), String::new())).collect();
                let team = g.face.first().and_then(|&id| g.fighters.iter().find(|f| f.id == id)).map(|f| f.team);
                let title = if let (Some(t), true) = (team, g.teams && g.one_team() && g.rounds > 1) { format!("{} team wins", TEAM_NAMES[t]) } else if g.face.len() == 1 { format!("{} wins", g.name(g.face[0])) } else { "Trial over".into() };
                self.podium(p, &title, &list, ink);
            }
        }
    }

    fn marbles(&mut self, p: &P, g: &Marbles, dt: f64) {
        use marble::Phase;
        let s = marble_scale();
        let view = H / s;
        let target = match g.phase {
            Phase::Drop => {
                let lead = g.marbles.iter().filter(|m| m.place.is_none()).map(|m| m.y as f64).fold(0.0, f64::max);
                (lead - view * 0.6).clamp(0.0, marble::H as f64 - view)
            }
            // Pan over the board while everyone is sabotaging.
            Phase::Bumper => (0.5 - 0.5 * (self.t * 0.45).cos()) * (marble::H as f64 - view),
            Phase::Reveal => (g.bumpers.last().map_or(0.0, |b| b.1 as f64) - view / 2.0).clamp(0.0, marble::H as f64 - view),
            Phase::Results => marble::H as f64 - view,
            _ => 0.0,
        };
        self.cam += (target - self.cam) * (dt * 5.0).min(1.0);
        p.gradient(0.0, 0.0, W, H, &[(0.0, "#0f3b46"), (1.0, "#06171d")]);
        p.save();
        p.scale(s, s);
        p.translate(0.0, -self.cam);
        for i in 0..90 {
            p.circle(((i * 523) % 1600) as f64, ((i * 811) % 2200) as f64, 3.0, "#ffffff18");
        }
        p.rect(0.0, 240.0, marble::W as f64, 4.0, "#9fd8d355");
        for &(x, y) in &g.pegs {
            p.circle(x as f64 + 3.0, y as f64 + 5.0, marble::PEG_R as f64, "#00000055");
            p.circle(x as f64, y as f64, marble::PEG_R as f64, "#9fd8d3");
            p.circle(x as f64 - 3.0, y as f64 - 3.0, 4.0, "#ffffff");
        }
        for &(x1, y1, x2, y2) in &g.ledges {
            p.line(x1 as f64, y1 as f64 + 6.0, x2 as f64, y2 as f64 + 6.0, "#00000055", 16.0);
            p.line(x1 as f64, y1 as f64, x2 as f64, y2 as f64, "#8fb8c4", 14.0);
            p.line(x1 as f64, y1 as f64 - 3.0, x2 as f64, y2 as f64 - 3.0, "#e4f6f8", 3.0);
        }
        for sp in &g.spinners {
            let (sin, cos) = (g.clock * sp.speed).sin_cos();
            let (dx, dy) = (cos as f64 * sp.len as f64, sin as f64 * sp.len as f64);
            let (x, y) = (sp.x as f64, sp.y as f64);
            p.line(x - dx, y - dy, x + dx, y + dy, "#ffd23f", 18.0);
            p.line(x - dx, y - dy, x + dx, y + dy, "#fff3b0", 5.0);
            p.circle(x, y, 16.0, "#c98a00");
        }
        for (i, &(x, y, owner, kind)) in g.bumpers.iter().enumerate() {
            let fresh = g.phase == Phase::Reveal && i + 1 == g.bumpers.len();
            let pulse = 1.0 + 0.05 * (self.t * 5.0 + i as f64).sin() + if fresh { 0.35 } else { 0.0 };
            let (x, y) = (x as f64, y as f64);
            let r = marble::BUMPER_R as f64 * pulse;
            let color = g.marbles.get(owner).map_or("#f76b15", |m| COLORS[m.color as usize]);
            match kind {
                0 => {
                    p.glow(color, 24.0);
                    p.circle(x, y, r, color);
                    p.glow("#000000", 0.0);
                    p.ring(x, y, r * 0.62, "#ffffffcc", 6.0);
                }
                1 => {
                    p.circle(x, y, r, "#1e5f34");
                    p.ring(x, y, r, color, 6.0);
                    let lift = (self.t * 8.0).sin() * 5.0;
                    p.poly(&[(x, y - r * 0.8 + lift), (x + r * 0.6, y + r * 0.1 + lift), (x - r * 0.6, y + r * 0.1 + lift)], "#8dffb0");
                }
                _ => {
                    let reach = marble::HOLE_REACH as f64;
                    for k in 0..3 {
                        let q = 1.0 - (self.t * 0.8 + k as f64 / 3.0) % 1.0;
                        p.alpha(0.5 * (1.0 - q));
                        p.ring(x, y, reach * q, "#c59bff", 4.0);
                    }
                    p.alpha(1.0);
                    p.circle(x, y, r * 0.9, "#05020c");
                    p.ring(x, y, r * 0.9, color, 6.0);
                }
            }
            if let Some(m) = g.marbles.get(owner) {
                p.label(&m.name, x, y + r + 14.0, 22.0, "#ffffff", INK);
            }
        }
        for (i, &(x, y)) in g.stars.iter().enumerate() {
            p.glow("#ffd23f", 30.0);
            p.text("★", x as f64, y as f64, 62.0 + (self.t * 4.0 + i as f64).sin() * 6.0, "#ffd23f");
            p.glow("#000000", 0.0);
        }
        // Finish gates: which one you fall through matters.
        for (k, gate) in g.gates.iter().enumerate() {
            let w = marble::W as f64 / 5.0;
            let x = k as f64 * w;
            let color = if *gate < 0 { "#e5484d" } else if *gate >= 10 { "#ffd23f" } else if *gate > 0 { "#46a758" } else { "#6b7f86" };
            p.round_rect(x + 8.0, marble::FINISH as f64 - 52.0, w - 16.0, 46.0, 12.0, color);
            p.label(&format!("{gate:+}"), x + w / 2.0, marble::FINISH as f64 - 28.0, 38.0, "#ffffff", INK);
        }
        // Starts are public once traps go down.
        if matches!(g.phase, Phase::Bumper | Phase::Reveal) {
            for m in &g.marbles {
                if let Some(x) = m.start {
                    art::marble(p, x as f64, 200.0, marble::MARBLE_R as f64, COLORS[m.color as usize]);
                    self.marks.push((m.id, x as f64 * s, (200.0 - self.cam) * s, marble::MARBLE_R as f64 * s));
                    p.label(&m.name, x as f64, 166.0, 20.0, "#ffffff", INK);
                }
            }
        }
        for i in 0..32 {
            let x = i as f64 * 50.0;
            p.rect(x, marble::FINISH as f64 + (i % 2) as f64 * 14.0, 50.0, 14.0, "#ffffff");
        }
        if !matches!(g.phase, Phase::Color | Phase::Aim | Phase::Bumper | Phase::Reveal) {
            let order = g.race_order();
            for (rank, m) in order.iter().enumerate().rev() {
                if m.place.is_some() {
                    continue;
                }
                let (x, y) = (m.x as f64, m.y as f64);
                self.trail(p, m.id, x, y, marble::MARBLE_R as f64, COLORS[m.color as usize]);
                art::marble(p, x, y, marble::MARBLE_R as f64, COLORS[m.color as usize]);
                self.marks.push((m.id, x * s, (y - self.cam) * s, marble::MARBLE_R as f64 * s));
                let size = if rank < 3 { 30.0 } else { 21.0 };
                p.label(&m.name, x, y - 34.0, size, "#ffffff", INK);
            }
        }
        p.restore();

        // The side panel.
        let x0 = marble::W as f64 * s;
        p.rect(x0, 0.0, W - x0, H, "#08222a");
        p.text("Marble Drop", x0 + (W - x0) / 2.0, 80.0, 40.0, "#ffffff");
        let round = if g.phase == Phase::Color { "Pick your color".into() } else { format!("Round {} of {}{}", g.round, g.rounds, if g.double() { " · x2" } else { "" }) };
        p.text(&round, x0 + (W - x0) / 2.0, 135.0, 28.0, "#ffd23f");
        let live = matches!(g.phase, Phase::Drop | Phase::Results);
        let list = if live { g.race_order() } else { g.standings() };
        let row = (880.0 / list.len().max(1) as f64).min(44.0);
        for (i, m) in list.iter().enumerate() {
            let y = 190.0 + i as f64 * row;
            if self.spots.iter().any(|sp| sp.0 == m.id) {
                p.round_rect(x0 + 10.0, y - row / 2.0, W - x0 - 20.0, row, 12.0, COLORS[m.color as usize]);
                p.ring(x0 + 34.0, y, row * 0.36, "#ffffff", 4.0);
            }
            p.circle(x0 + 34.0, y, row * 0.3, COLORS[m.color as usize]);
            let done = match g.phase {
                Phase::Color if m.colored => " ✓",
                Phase::Aim if m.start.is_some() => " ✓",
                Phase::Bumper if m.bumper.is_some() => " ✓",
                _ => "",
            };
            p.text_align(&format!("{}{done}", m.name), x0 + 62.0, y, row * 0.62, "#ffffff", "left");
            p.text_align(&m.score.to_string(), W - 30.0, y, row * 0.62, "#9fd8d3", "right");
        }
        let center = x0 / 2.0;
        let secs = g.left.max(0.0).ceil();
        match g.phase {
            Phase::Color => p.label(&format!("Choose your marble  {secs}"), center, 400.0, 64.0, "#ffffff", INK),
            Phase::Aim => p.label(&format!("Secretly pick your start  {secs}"), center, 90.0, 56.0, "#ffffff", INK),
            Phase::Bumper => p.label(&format!("Set your trap  {secs}"), center, 90.0, 56.0, "#ffffff", INK),
            Phase::Reveal => p.label("Here come the traps", center, 90.0, 56.0, "#ffd23f", INK),
            Phase::Drop if g.slow < 1.0 => p.label("Slow motion", center, 90.0, 56.0, "#ffd23f", INK),
            Phase::Results => {
                p.round_rect(center - 360.0, 160.0, 720.0, 120.0, 30.0, "#000000cc");
                let first = g.race_order().first().map_or(String::new(), |m| m.name.clone());
                p.text(&format!("{first} got there first"), center, 220.0, 50.0, "#ffffff");
            }
            Phase::Over => {
                p.rect(0.0, 0.0, W, H, "#06171dee");
                let list: Vec<(String, String)> = g.standings().iter().map(|m| (m.name.clone(), m.score.to_string())).collect();
                let title = if g.rounds == 1 { "Trial over".into() } else { format!("{} wins", list.first().map_or("", |l| &l.0)) };
                self.podium(p, &title, &list, "#ffffff");
            }
            _ => {}
        }
    }

    fn arena(&self, p: &P) {
        if art::dark() {
            p.gradient(0.0, 0.0, W, H, &[(0.0, "#0a0814"), (0.13, "#261a3d"), (0.14, "#3a2748"), (1.0, "#1c1329")]);
            // Floodlights.
            for x in [260.0, 960.0, 1660.0] {
                let sway = (self.t * 0.5 + x).sin() * 120.0;
                p.poly(&[(x - 20.0, 0.0), (x + 20.0, 0.0), (x + sway + 260.0, H), (x + sway - 260.0, H)], "#fff2c20d");
            }
        } else {
            p.gradient(0.0, 0.0, W, H, &[(0.0, "#2a2140"), (0.13, "#5b3f63"), (0.14, "#e0a06a"), (1.0, "#c9804b")]);
        }
        // A crowd that bounces.
        for i in 0..96 {
            let x = i as f64 * 20.5;
            let y = 118.0 + (i % 3) as f64 * 9.0 + (self.t * 4.0 + i as f64 * 1.7).sin() * 4.0;
            p.circle(x, y, 13.0, ["#1c1530", "#2f2347", "#46335e"][i % 3]);
            p.rect(x - 13.0, y + 8.0, 26.0, 26.0, ["#1c1530", "#2f2347", "#46335e"][i % 3]);
        }
        p.rect(0.0, 146.0, W, 12.0, "#6d4630");
        p.stroke("#ffffff30", 8.0);
        p.g.begin_path();
        let _ = p.g.ellipse(W / 2.0, 600.0, 860.0, 400.0, 0.0, 0.0, TAU);
        p.g.stroke();
        for i in 0..120 {
            p.ellipse(((i * 719) % 1920) as f64, 180.0 + ((i * 373) % 890) as f64, 6.0, 3.0, "#00000016");
        }
    }

    fn fighter(&self, p: &P, m: &monster::Monster, x: f64, y: f64, r: f64, face: f64, out: bool) {
        let look = art::Look {
            color: m.color,
            body: m.body,
            upgrades: &m.upgrades,
            face,
            t: self.t + m.id as f64,
            lunge: if m.lunge < 0.22 { (m.lunge as f64 / 0.22 * PI).sin() } else { 0.0 },
            hurt: m.flash < 0.07,
            stunned: m.stun > 0.0,
            out,
        };
        art::monster(p, x, y, r, &look);
    }

    fn monsters(&mut self, p: &P, g: &Royale) {
        use monster::Phase;
        self.arena(p);
        let title = if g.trial { "Monster Royale · Trial".to_string() } else { "Monster Royale".into() };
        p.text_align(&title, 30.0, 45.0, 38.0, "#ffffff", "left");
        let secs = g.left.max(0.0).ceil();
        match g.phase {
            Phase::Build | Phase::Upgrade | Phase::Results => {
                let heading = match g.phase {
                    Phase::Build => format!("Make your monster  {secs}"),
                    Phase::Upgrade => format!("Round {}: pick an upgrade  {secs}", g.round),
                    _ => format!("{} left standing", g.alive()),
                };
                p.label(&heading, W / 2.0, 225.0, 66.0, "#ffffff", INK);
                let list: Vec<&monster::Monster> = g.monsters.iter().filter(|m| m.alive).collect();
                let cols = (list.len() as f64 * 1.9).sqrt().ceil().max(1.0) as usize;
                let rows = list.len().div_ceil(cols).max(1);
                let (cw, ch) = (1760.0 / cols as f64, 760.0 / rows as f64);
                let r = (cw.min(ch) * 0.25).min(90.0);
                for (i, m) in list.iter().enumerate() {
                    let x = 80.0 + cw * ((i % cols) as f64 + 0.5);
                    let y = 290.0 + ch * ((i / cols) as f64 + 0.45);
                    self.fighter(p, m, x, y, r, if i % 2 == 0 { 1.0 } else { -1.0 }, false);
                    p.label(&m.name, x, y + r * 1.55, (r * 0.45).max(20.0), "#ffffff", INK);
                    self.marks.push((m.id, x, y, r));
                    let done = match g.phase {
                        Phase::Build => m.ready,
                        Phase::Upgrade => m.upgrades.len() as u32 >= g.round,
                        _ => false,
                    };
                    if done {
                        p.circle(x + r, y - r, r * 0.32, "#46a758");
                        p.text("✓", x + r, y - r, r * 0.42, "#ffffff");
                    }
                }
                if g.phase == Phase::Results && !g.out_this_round.is_empty() {
                    let names: Vec<&str> = g.out_this_round.iter().filter_map(|&id| g.monster(id)).map(|m| m.name.as_str()).collect();
                    p.text(&format!("Knocked out: {}", names.join(", ")), W / 2.0, 1045.0, 30.0, art::tone("#ffffff", INK));
                }
            }
            Phase::Fight => {
                let (rx, ry) = g.ring();
                let (cx, cy) = monster::center();
                let (cx, cy, rx, ry) = (cx as f64, cy as f64, rx as f64, ry as f64);
                if rx < 1100.0 {
                    p.g.begin_path();
                    p.g.rect(0.0, 158.0, W, H - 158.0);
                    let _ = p.g.ellipse_with_anticlockwise(cx, cy, rx, ry, 0.0, 0.0, TAU, true);
                    p.fill("#7a140055");
                    p.g.fill();
                    for i in 0..90 {
                        let a = i as f64 * TAU / 90.0;
                        let (x, y) = (cx + a.cos() * rx, cy + a.sin() * ry);
                        if y > 165.0 && y < H + 20.0 && x > -20.0 && x < W + 20.0 {
                            let flick = (self.t * 9.0 + i as f64 * 1.9).sin();
                            p.circle(x, y, 13.0 + flick * 5.0, "#ff5a36cc");
                            p.circle(x, y - 10.0 - flick * 6.0, 8.0, "#ffb02ecc");
                        }
                    }
                }
                // Fallen ones lie where they fell.
                for m in g.monsters.iter().filter(|m| !m.alive && g.out_this_round.contains(&m.id)) {
                    p.alpha(0.6);
                    p.text("💫", m.x as f64, m.y as f64, 44.0, INK);
                    p.alpha(1.0);
                }
                let mut live: Vec<&monster::Monster> = g.monsters.iter().filter(|m| m.alive).collect();
                live.sort_by(|a, b| a.y.total_cmp(&b.y));
                let shrink = if live.len() > 24 { 0.85 } else { 1.0 };
                for m in &live {
                    let (x, y, r) = (m.x as f64, m.y as f64, m.radius() as f64 * shrink);
                    let face = live
                        .iter()
                        .filter(|o| o.id != m.id)
                        .min_by(|a, b| {
                            let d = |o: &monster::Monster| (o.x - m.x).powi(2) + (o.y - m.y).powi(2);
                            d(a).total_cmp(&d(b))
                        })
                        .map_or(1.0, |o| if o.x >= m.x { 1.0 } else { -1.0 });
                    if (0..monster::COMBOS.len()).any(|n| m.combo(n)) {
                        p.glow("#ffd23f", 30.0);
                        p.ring(x, y + r * 0.9, r * 0.9, "#ffd23faa", 5.0);
                        p.glow("#000000", 0.0);
                    }
                    self.fighter(p, m, x, y, r, face, false);
                    if m.charged {
                        p.circle(x + r * 1.15, y - r * 1.65, 8.0 + (self.t * 6.0).sin(), "#8fe3ff");
                    }
                    let hp = (m.hp / m.max_hp()).clamp(0.0, 1.0) as f64;
                    p.round_rect(x - r, y - r * 1.75, r * 2.0, 10.0, 5.0, "#00000088");
                    p.round_rect(x - r, y - r * 1.75, (r * 2.0 * hp).max(6.0), 10.0, 5.0, if hp > 0.5 { "#6ee06e" } else if hp > 0.25 { "#ffd23f" } else { "#ff5a4f" });
                    let plan = if m.stance > 0 { format!(" · {}", monster::STANCES[m.stance as usize].0) } else { String::new() };
                    p.label(&format!("{}{plan}", m.name), x, y + r * 1.4, 22.0, "#ffffff", INK);
                    self.marks.push((m.id, x, y, r));
                }
                p.label(&format!("Round {} · {} left", g.round, g.alive()), W / 2.0, 60.0, 48.0, "#ffffff", INK);
                if g.age < 1.5 {
                    p.label("Fight", W / 2.0, H / 2.0, 120.0 + g.age as f64 * 90.0, "#ffd23f", INK);
                } else if g.left <= 0.0 {
                    p.label("Sudden death", W / 2.0, 200.0, 60.0, "#ff5a4f", INK);
                }
            }
            Phase::Move | Phase::Drum | Phase::Reveal => {
                self.showdown(p, g);
                for (side, &id) in g.showdown.pair.iter().enumerate() {
                    self.marks.push((id, if side == 0 { 440.0 } else { 1480.0 }, 680.0, 190.0));
                }
            }
            Phase::Over => {
                let champ = g.winner.and_then(|w| g.monster(w));
                if let Some(m) = champ {
                    for i in 0..14 {
                        let a = i as f64 * TAU / 14.0 + self.t * 0.3;
                        p.poly(&[(W / 2.0, 560.0), (W / 2.0 + a.cos() * 1300.0, 560.0 + a.sin() * 1300.0), (W / 2.0 + (a + 0.2).cos() * 1300.0, 560.0 + (a + 0.2).sin() * 1300.0)], "#ffd23f22");
                    }
                    self.fighter(p, m, W / 2.0, 570.0, 210.0, 1.0, false);
                    p.text("👑", W / 2.0, 260.0 + (self.t * 3.0).sin() * 12.0, 130.0, INK);
                    p.label(&format!("{} wins", m.name), W / 2.0, 900.0, 110.0, "#ffd23f", INK);
                    if m.name != m.owner {
                        p.label(&format!("played by {}", m.owner), W / 2.0, 1000.0, 44.0, "#ffffff", INK);
                    }
                } else {
                    p.label("Trial over", W / 2.0, H / 2.0, 120.0, "#ffffff", INK);
                }
            }
        }
    }

    fn showdown(&self, p: &P, g: &Royale) {
        use monster::Phase;
        let s = &g.showdown;
        p.label("Final showdown", W / 2.0, 220.0, 80.0, "#ffd23f", INK);
        let revealed = g.phase == Phase::Reveal;
        for side in 0..2 {
            let Some(m) = g.monster(s.pair[side]) else { continue };
            let dir = if side == 0 { 1.0 } else { -1.0 };
            let lunge = if revealed && s.last == Some(side) { ((g.age * 2.5).min(1.0) as f64 * PI).sin() * 420.0 } else { 0.0 };
            let hit = revealed && s.last == Some(1 - side) && g.age > 0.2 && g.age < 1.0;
            let shake = if hit { (self.t * 60.0).sin() * 24.0 } else { 0.0 };
            let x = W / 2.0 - dir * 520.0 + dir * lunge + shake;
            self.fighter(p, m, x, 680.0, 190.0, dir, false);
            let cx = W / 2.0 - dir * 520.0;
            p.label(&m.name, cx, 360.0, 60.0, "#ffffff", INK);
            p.label(&m.owner, cx, 420.0, 30.0, "#ffffff", INK);
            for i in 0..monster::HITS_TO_WIN {
                let x = cx - 120.0 + i as f64 * 80.0;
                p.circle(x, 960.0, 28.0, if i < s.score[side] { "#ffd23f" } else { "#ffffff44" });
                p.ring(x, 960.0, 28.0, INK, 5.0);
            }
            if !s.used_super[side] {
                p.label("Super ready", cx, 900.0, 30.0, "#ffd23f", INK);
            }
            if let Some(mv) = s.moves[side] {
                let icon = if revealed { MOVES[mv as usize].1 } else { "❓" };
                p.circle(cx + dir * 260.0, 500.0, 80.0, "#ffffff");
                p.text(icon, cx + dir * 260.0, 505.0, 86.0, INK);
            }
        }
        match g.phase {
            Phase::Move => p.label(&format!("Pick your move  {}", g.left.max(0.0).ceil()), W / 2.0, 1040.0, 48.0, "#ffffff", INK),
            Phase::Drum => {
                let shake = (self.t * 50.0).sin() * 8.0 * g.age as f64;
                p.text("🥁", W / 2.0 + shake, 650.0, 180.0, INK);
                p.label(&"•".repeat(1 + (g.age * 3.0) as usize % 3), W / 2.0, 820.0, 90.0, "#ffffff", INK);
            }
            _ => {
                let word = match s.last {
                    Some(side) => g.monster(s.pair[side]).map_or(String::new(), |m| format!("{} lands it", m.name)),
                    None => "Clash".into(),
                };
                p.label(&word, W / 2.0, 1040.0, 60.0, "#ffd23f", INK);
            }
        }
    }
}

fn marble_scale() -> f64 {
    (W - 400.0) / marble::W as f64
}

