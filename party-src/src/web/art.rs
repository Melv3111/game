//! Canvas drawing: a small painter, the monsters, and the picker's cover art.
use super::document;
use crate::game::COLORS;
use crate::monster::*;
use std::f64::consts::{PI, TAU};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement};

pub const INK: &str = "#17161c";
pub const PAPER: &str = "#fbfaf7";

thread_local! {
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}
pub fn set_dark(on: bool) {
    DARK.with(|d| d.set(on));
}
pub fn dark() -> bool {
    DARK.with(|d| d.get())
}
/// Pick the dark or the light color for the big screen.
pub fn tone(night: &'static str, day: &'static str) -> &'static str {
    if dark() { night } else { day }
}

#[derive(Clone)]
pub struct P {
    pub g: Ctx,
}

pub fn painter(c: &HtmlCanvasElement) -> Option<P> {
    let g = c.get_context("2d").ok().flatten()?.dyn_into::<Ctx>().ok()?;
    Some(P { g })
}

impl P {
    pub fn save(&self) {
        self.g.save();
    }
    pub fn restore(&self) {
        self.g.restore();
    }
    pub fn translate(&self, x: f64, y: f64) {
        let _ = self.g.translate(x, y);
    }
    pub fn rotate(&self, a: f64) {
        let _ = self.g.rotate(a);
    }
    pub fn scale(&self, x: f64, y: f64) {
        let _ = self.g.scale(x, y);
    }
    pub fn alpha(&self, a: f64) {
        self.g.set_global_alpha(a.clamp(0.0, 1.0));
    }
    pub fn fill(&self, color: &str) {
        self.g.set_fill_style_str(color);
    }
    pub fn stroke(&self, color: &str, width: f64) {
        self.g.set_stroke_style_str(color);
        self.g.set_line_width(width);
        self.g.set_line_cap("round");
        self.g.set_line_join("round");
    }
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64, color: &str) {
        self.fill(color);
        self.g.fill_rect(x, y, w, h);
    }
    pub fn circle_path(&self, x: f64, y: f64, r: f64) {
        self.g.begin_path();
        let _ = self.g.arc(x, y, r.max(0.0), 0.0, TAU);
    }
    pub fn circle(&self, x: f64, y: f64, r: f64, color: &str) {
        self.fill(color);
        self.circle_path(x, y, r);
        self.g.fill();
    }
    pub fn ring(&self, x: f64, y: f64, r: f64, color: &str, width: f64) {
        self.stroke(color, width);
        self.circle_path(x, y, r);
        self.g.stroke();
    }
    pub fn ellipse(&self, x: f64, y: f64, rx: f64, ry: f64, color: &str) {
        self.fill(color);
        self.g.begin_path();
        let _ = self.g.ellipse(x, y, rx.max(0.0), ry.max(0.0), 0.0, 0.0, TAU);
        self.g.fill();
    }
    pub fn line(&self, x1: f64, y1: f64, x2: f64, y2: f64, color: &str, width: f64) {
        self.stroke(color, width);
        self.g.begin_path();
        self.g.move_to(x1, y1);
        self.g.line_to(x2, y2);
        self.g.stroke();
    }
    pub fn poly(&self, points: &[(f64, f64)], color: &str) {
        self.fill(color);
        self.g.begin_path();
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 {
                self.g.move_to(x, y);
            } else {
                self.g.line_to(x, y);
            }
        }
        self.g.close_path();
        self.g.fill();
    }
    pub fn round_rect_path(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let g = &self.g;
        g.begin_path();
        g.move_to(x + r, y);
        let _ = g.arc_to(x + w, y, x + w, y + h, r);
        let _ = g.arc_to(x + w, y + h, x, y + h, r);
        let _ = g.arc_to(x, y + h, x, y, r);
        let _ = g.arc_to(x, y, x + w, y, r);
        g.close_path();
    }
    pub fn round_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, color: &str) {
        self.fill(color);
        self.round_rect_path(x, y, w, h, r);
        self.g.fill();
    }
    fn font(&self, size: f64) {
        self.g.set_font(&format!("700 {size}px system-ui, 'Segoe UI', sans-serif"));
        self.g.set_text_baseline("middle");
    }
    pub fn text(&self, t: &str, x: f64, y: f64, size: f64, color: &str) {
        self.text_align(t, x, y, size, color, "center");
    }
    pub fn text_align(&self, t: &str, x: f64, y: f64, size: f64, color: &str, align: &str) {
        self.font(size);
        self.g.set_text_align(align);
        self.fill(color);
        let _ = self.g.fill_text(t, x, y);
    }
    /// Text with a solid edge, readable over anything.
    pub fn label(&self, t: &str, x: f64, y: f64, size: f64, color: &str, edge: &str) {
        self.font(size);
        self.g.set_text_align("center");
        self.stroke(edge, size * 0.22);
        let _ = self.g.stroke_text(t, x, y);
        self.fill(color);
        let _ = self.g.fill_text(t, x, y);
    }
    /// Neon glow around whatever is drawn next. Pass 0 to switch it off.
    pub fn glow(&self, color: &str, blur: f64) {
        self.g.set_shadow_color(color);
        self.g.set_shadow_blur(blur);
    }
    /// Darken the edges, so eyes go to the middle.
    pub fn vignette(&self, w: f64, h: f64, strength: f64) {
        let Ok(grad) = self.g.create_radial_gradient(w / 2.0, h / 2.0, h * 0.45, w / 2.0, h / 2.0, w * 0.66) else { return };
        let _ = grad.add_color_stop(0.0, "rgba(0,0,0,0)");
        let _ = grad.add_color_stop(1.0, &format!("rgba(0,0,0,{strength})"));
        self.g.set_fill_style_canvas_gradient(&grad);
        self.g.fill_rect(0.0, 0.0, w, h);
    }
    pub fn gradient(&self, x: f64, y: f64, w: f64, h: f64, stops: &[(f32, &str)]) {
        let grad = self.g.create_linear_gradient(x, y, x, y + h);
        for &(at, color) in stops {
            let _ = grad.add_color_stop(at, color);
        }
        self.g.set_fill_style_canvas_gradient(&grad);
        self.g.fill_rect(x, y, w, h);
    }
}

/// A color mixed toward white (positive) or black (negative).
pub fn shade(hex: &str, by: f64) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let to = if by > 0.0 { 255.0 } else { 0.0 };
    let mix = |c: u32| (c as f64 + (to - c as f64) * by.abs()).round() as u32;
    format!("#{:02x}{:02x}{:02x}", mix(v >> 16 & 255), mix(v >> 8 & 255), mix(v & 255))
}

pub struct Look<'a> {
    pub color: u8,
    pub body: u8,
    pub upgrades: &'a [u8],
    /// Which way it is looking, -1 or 1.
    pub face: f64,
    /// Seconds, for idle wobble.
    pub t: f64,
    /// 0 to 1 while lunging.
    pub lunge: f64,
    pub hurt: bool,
    pub stunned: bool,
    pub out: bool,
}

/// Draw a monster centred on (x, y) with body radius r.
pub fn monster(p: &P, x: f64, y: f64, r: f64, m: &Look) {
    let base = COLORS[m.color as usize % COLORS.len()];
    let color = if m.hurt { "#ffffff".to_string() } else { base.to_string() };
    let dark = shade(base, -0.45);
    let light = shade(base, 0.45);
    let has = |u: u8| m.upgrades.contains(&u);
    let count = |u: u8| m.upgrades.iter().filter(|&&v| v == u).count() as f64;
    let bob = (m.t * 5.0).sin() * r * 0.06;
    let f = m.face;

    p.save();
    p.ellipse(x, y + r * 1.02, r * 0.95, r * 0.26, "rgba(0,0,0,.22)");
    p.translate(x + f * m.lunge * r * 0.35, y + bob);
    if m.out {
        p.alpha(0.55);
        p.rotate(0.5);
    }
    let squash = 1.0 + (m.t * 5.0).sin() * 0.025;
    p.scale(1.0 / squash, squash);

    // Wings sit behind the body.
    if has(WINGS) {
        let flap = (m.t * 14.0).sin() * 0.25;
        for s in [-1.0, 1.0] {
            p.save();
            p.translate(s * r * 0.75, -r * 0.2);
            p.scale(s, 1.0);
            p.rotate(-0.3 + flap);
            p.poly(&[(0.0, 0.0), (r * 1.15, -r * 0.75), (r * 1.0, -r * 0.15), (r * 0.8, -r * 0.3), (r * 0.66, r * 0.1), (r * 0.42, -r * 0.02), (r * 0.2, r * 0.3)], &dark);
            p.line(0.0, 0.0, r * 1.12, -r * 0.72, &light, r * 0.06);
            p.restore();
        }
    }
    // Feet.
    let step = (m.t * 10.0).sin() * r * 0.08;
    for (s, lift) in [(-1.0, step), (1.0, -step)] {
        p.ellipse(s * r * 0.45, r * 0.88 + lift.min(0.0), r * 0.27, r * 0.17, &dark);
    }

    // Body shape.
    match m.body {
        0 => {
            for s in [-1.0, 1.0] {
                p.poly(&[(s * r * 0.35, -r * 0.8), (s * r * 0.95, -r * 1.25), (s * r * 0.82, -r * 0.55)], "#f3e6c8");
            }
            p.round_rect(-r * 1.05, -r * 0.9, r * 2.1, r * 1.8, r * 0.75, &dark);
            p.round_rect(-r * 0.97, -r * 0.83, r * 1.94, r * 1.64, r * 0.7, &color);
        }
        1 => {
            // A lean teardrop with swept-back ears.
            for s in [-1.0, 1.0] {
                p.poly(&[(s * r * 0.2, -r * 0.75), (s * r * 0.55 - f * r * 0.55, -r * 1.55), (s * r * 0.7, -r * 0.45)], &dark);
            }
            p.ellipse(0.0, 0.0, r * 0.86, r * 0.98, &dark);
            p.ellipse(0.0, 0.0, r * 0.79, r * 0.91, &color);
            for i in 0..3 {
                let yy = -r * 0.2 + i as f64 * r * 0.28;
                p.line(-f * r * 1.0, yy, -f * r * 1.5, yy, "rgba(120,120,130,.45)", r * 0.07);
            }
        }
        _ => {
            let n = 14;
            let pts: Vec<(f64, f64)> = (0..n * 2)
                .map(|i| {
                    let a = i as f64 * PI / n as f64 + (m.t * 0.6).sin() * 0.08;
                    let d = if i % 2 == 0 { r * 1.25 } else { r * 0.86 };
                    (a.cos() * d, a.sin() * d)
                })
                .collect();
            p.poly(&pts, &dark);
            p.circle(0.0, 0.0, r * 0.88, &color);
        }
    }
    // Shine and belly.
    p.ellipse(-r * 0.35, -r * 0.45, r * 0.22, r * 0.14, "rgba(255,255,255,.5)");
    p.ellipse(f * r * 0.06, r * 0.34, r * 0.5, r * 0.36, &light);

    if has(BOOM) {
        let pulse = 0.5 + 0.5 * (m.t * 6.0).sin();
        p.circle(f * r * 0.06, r * 0.38, r * (0.24 + 0.05 * pulse), "#ff5a36");
        p.circle(f * r * 0.06, r * 0.38, r * 0.12, "#ffd23f");
    }
    if has(IRON) {
        p.round_rect(-r * 0.86, r * 0.08, r * 1.72, r * 0.26, r * 0.1, "#8d96a6");
        for i in -3..=3 {
            p.circle(i as f64 * r * 0.24, r * 0.21, r * 0.045, "#e8ecf3");
        }
    }
    if has(SPIKES) {
        for i in 0..5 {
            let a = PI * 1.15 + i as f64 * PI * 0.175;
            let (c, s) = (a.cos(), a.sin());
            p.poly(&[(c * r * 0.88 - s * r * 0.13, s * r * 0.88 + c * r * 0.13), (c * r * 1.4, s * r * 1.4), (c * r * 0.88 + s * r * 0.13, s * r * 0.88 - c * r * 0.13)], "#d7dbe4");
        }
    }
    if has(HEART) {
        let beat = 1.0 + 0.12 * (m.t * 7.0).sin().max(0.0);
        p.text("❤", -f * r * 0.5, r * 0.4, r * 0.45 * beat, "#ff3b5c");
    }

    // Face.
    let ex = f * r * 0.14;
    for s in [-1.0, 1.0] {
        let cx = ex + s * r * 0.32;
        if m.out {
            p.line(cx - r * 0.13, -r * 0.35, cx + r * 0.13, -r * 0.09, INK, r * 0.08);
            p.line(cx + r * 0.13, -r * 0.35, cx - r * 0.13, -r * 0.09, INK, r * 0.08);
            continue;
        }
        p.circle(cx, -r * 0.22, r * 0.23, "#ffffff");
        if m.stunned {
            p.ring(cx, -r * 0.22, r * 0.1, INK, r * 0.05);
        } else {
            p.circle(cx + f * r * 0.07, -r * 0.2, r * 0.11, INK);
            p.circle(cx + f * r * 0.04, -r * 0.25, r * 0.04, "#ffffff");
        }
        // Angry brows.
        p.line(cx - s * r * 0.2, -r * 0.4, cx + s * r * 0.16, -r * 0.55, INK, r * 0.09);
    }
    let open = if m.lunge > 0.2 || has(FIRE) { 0.2 } else { 0.11 };
    p.ellipse(ex, r * 0.14, r * 0.3, r * open, INK);
    let fang = if has(FANGS) { 0.25 } else { 0.1 };
    for s in [-1.0, 1.0] {
        let tx = ex + s * r * 0.15;
        p.poly(&[(tx - r * 0.07, r * 0.14 - r * open * 0.8), (tx + r * 0.07, r * 0.14 - r * open * 0.8), (tx, r * 0.14 - r * open * 0.8 + r * fang)], "#ffffff");
    }
    if has(FIRE) {
        for i in 0..3 {
            let wob = (m.t * 18.0 + i as f64 * 2.0).sin() * r * 0.07;
            let (c, s) = [("#ff5a36", 0.17), ("#ff9f1c", 0.12), ("#ffe45e", 0.07)][i];
            p.ellipse(ex + f * r * (0.34 + 0.1 * i as f64), r * 0.14 + wob, r * s * 1.5, r * s, c);
        }
    }

    // Arms: claws or giant fists.
    for s in [-1.0, 1.0] {
        let punch = if s == f { m.lunge * r * 0.6 } else { 0.0 };
        let (ax, ay) = (s * (r * 1.02 + punch), r * 0.22 - punch * 0.2);
        let fist = r * (0.17 + 0.2 * count(FISTS).min(2.0));
        p.line(s * r * 0.75, r * 0.1, ax, ay, &dark, r * 0.17);
        p.circle(ax, ay, fist, &dark);
        p.circle(ax, ay, fist * 0.8, &color);
        if has(FISTS) {
            for k in -1..=1 {
                p.circle(ax + s * fist * 0.55, ay + k as f64 * fist * 0.35, fist * 0.16, &light);
            }
        }
        if has(CLAWS) {
            for k in -1..=1 {
                let yy = ay + k as f64 * fist * 0.5;
                p.line(ax + s * fist * 0.7, yy, ax + s * (fist + r * 0.24), yy + r * 0.08, "#f4f1ea", r * 0.07);
            }
        }
    }
    if has(PHOENIX) {
        p.g.begin_path();
        let _ = p.g.ellipse(0.0, -r * 1.3, r * 0.5, r * 0.15, 0.0, 0.0, TAU);
        p.stroke("#ffc53d", r * 0.1);
        p.g.stroke();
    }
    if m.stunned {
        for i in 0..3 {
            let a = m.t * 5.0 + i as f64 * TAU / 3.0;
            p.text("★", a.cos() * r * 0.75, -r * 1.25 + a.sin() * r * 0.2, r * 0.35, "#ffc53d");
        }
    }
    p.restore();
}

fn canvases(selector: &str) -> Vec<HtmlCanvasElement> {
    let Ok(list) = document().query_selector_all(selector) else { return vec![] };
    (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into::<HtmlCanvasElement>().ok())
        .collect()
}

/// Paint every `data-monster="color,body,u.u.u"` canvas on the page.
pub fn portraits() {
    for c in canvases("canvas[data-monster]") {
        let spec = c.get_attribute("data-monster").unwrap_or_default();
        let mut parts = spec.split(',');
        let color = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let body = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let upgrades: Vec<u8> = parts.next().unwrap_or("").split('.').filter_map(|v| v.parse().ok()).collect();
        let Some(p) = painter(&c) else { continue };
        let (w, h) = (c.width() as f64, c.height() as f64);
        p.g.clear_rect(0.0, 0.0, w, h);
        let look = Look { color, body, upgrades: &upgrades, face: 1.0, t: 0.3, lunge: 0.0, hurt: false, stunned: false, out: false };
        monster(&p, w / 2.0, h * 0.55, w * 0.26, &look);
    }
}

/// The picker's cover pictures, one per game.
pub fn covers() {
    for c in canvases("canvas[data-art]") {
        let Some(p) = painter(&c) else { continue };
        match c.get_attribute("data-art").unwrap_or_default().as_str() {
            "rocket" => {
                p.gradient(0.0, 0.0, 640.0, 320.0, &[(0.0, "#0d1033"), (1.0, "#46306e")]);
                for i in 0..60 {
                    p.circle((i * 97 % 640) as f64, (i * 53 % 300) as f64, 1.0 + (i % 3) as f64 * 0.6, "#ffffffb0");
                }
                p.circle(540.0, 70.0, 38.0, "#f4e9c1");
                p.circle(528.0, 60.0, 8.0, "#e0d3a4");
                rocket(&p, 330.0, 150.0, 1.35, 0.65, 0.4);
                chute(&p, 150.0, 130.0, 0.8, "#e5484d");
                chute(&p, 95.0, 220.0, 0.6, "#46a758");
            }
            "traffic" => {
                p.rect(0.0, 0.0, 640.0, 320.0, "#8fcf6e");
                for (i, y) in [55.0, 140.0, 225.0].into_iter().enumerate() {
                    p.rect(0.0, y, 640.0, 60.0, "#4a4a55");
                    p.g.set_line_dash(&js_sys::Array::of2(&26.into(), &22.into())).ok();
                    p.line(0.0, y + 30.0, 640.0, y + 30.0, "#ffffffaa", 4.0);
                    p.g.set_line_dash(&js_sys::Array::new()).ok();
                    for k in 0..[5, 2, 1][i] {
                        car(&p, 520.0 - k as f64 * 88.0 - i as f64 * 70.0, y + 30.0, 1.0, COLORS[(i * 3 + k) % 8]);
                    }
                }
                p.label("JAM!", 320.0, 50.0, 52.0, "#ffd23f", INK);
            }
            "rps" => {
                p.rect(0.0, 0.0, 640.0, 320.0, tone("#14121f", PAPER));
                for x in (0..640).step_by(32) {
                    p.line(x as f64, 0.0, x as f64, 320.0, tone("#ffffff12", "#17161c14"), 2.0);
                }
                for y in (0..320).step_by(32) {
                    p.line(0.0, y as f64, 640.0, y as f64, tone("#ffffff12", "#17161c14"), 2.0);
                }
                p.g.set_line_dash(&js_sys::Array::of2(&14.into(), &10.into())).ok();
                p.stroke("#c8372d", 5.0);
                p.g.stroke_rect(40.0, 30.0, 560.0, 260.0);
                p.g.set_line_dash(&js_sys::Array::new()).ok();
                for (e, x, y, s) in [("🪨", 200.0, 120.0, 100.0), ("📄", 430.0, 180.0, 110.0), ("✂️", 320.0, 220.0, 76.0), ("✂️", 110.0, 240.0, 54.0), ("🪨", 530.0, 80.0, 54.0)] {
                    p.text(e, x, y, s, INK);
                }
                p.text("💥", 318.0, 140.0, 80.0, INK);
            }
            "marble" => {
                p.gradient(0.0, 0.0, 640.0, 320.0, &[(0.0, "#0f3b46"), (1.0, "#071c22")]);
                for row in 0..5 {
                    for col in 0..11 {
                        p.circle(col as f64 * 64.0 + (row % 2) as f64 * 32.0, row as f64 * 66.0 + 30.0, 6.0, "#9fd8d3");
                    }
                }
                p.line(220.0, 190.0, 320.0, 140.0, "#ffd23f", 14.0);
                p.circle(470.0, 210.0, 36.0, "#f76b15");
                p.ring(470.0, 210.0, 46.0, "#f76b1566", 8.0);
                for (x, y, c) in [(150.0, 90.0, 0), (330.0, 90.0, 5), (420.0, 130.0, 2), (250.0, 250.0, 7), (560.0, 70.0, 3)] {
                    marble(&p, x, y, 26.0, COLORS[c]);
                }
            }
            _ => {
                p.gradient(0.0, 0.0, 640.0, 320.0, &[(0.0, "#ffd9a0"), (0.62, "#ffb077"), (0.63, "#d98b55"), (1.0, "#c4733f")]);
                let a = Look { color: 6, body: 0, upgrades: &[FISTS, HEART], face: 1.0, t: 0.2, lunge: 0.6, hurt: false, stunned: false, out: false };
                let b = Look { color: 3, body: 2, upgrades: &[WINGS, FIRE], face: -1.0, t: 1.1, lunge: 0.0, hurt: false, stunned: false, out: false };
                monster(&p, 190.0, 180.0, 80.0, &a);
                monster(&p, 460.0, 170.0, 74.0, &b);
                p.label("VS", 325.0, 80.0, 60.0, "#ffffff", INK);
            }
        }
    }
}

/// A rocket pointing up, tilted by `tilt` radians. `flame` is 0 to 1.
pub fn rocket(p: &P, x: f64, y: f64, s: f64, tilt: f64, flame: f64) {
    p.save();
    p.translate(x, y);
    p.rotate(tilt);
    p.scale(s, s);
    if flame > 0.0 {
        let len = 70.0 + 70.0 * flame;
        p.poly(&[(-26.0, 62.0), (0.0, 62.0 + len), (26.0, 62.0)], "#ff5a36");
        p.poly(&[(-17.0, 62.0), (0.0, 62.0 + len * 0.68), (17.0, 62.0)], "#ff9f1c");
        p.poly(&[(-9.0, 62.0), (0.0, 62.0 + len * 0.4), (9.0, 62.0)], "#fff3b0");
    }
    for side in [-1.0, 1.0] {
        p.poly(&[(side * 30.0, 10.0), (side * 62.0, 66.0), (side * 24.0, 58.0)], "#e5484d");
    }
    p.g.begin_path();
    p.g.move_to(0.0, -92.0);
    p.g.bezier_curve_to(48.0, -56.0, 42.0, 30.0, 28.0, 62.0);
    p.g.line_to(-28.0, 62.0);
    p.g.bezier_curve_to(-42.0, 30.0, -48.0, -56.0, 0.0, -92.0);
    p.fill("#f4f1ea");
    p.g.fill();
    p.stroke(INK, 4.0);
    p.g.stroke();
    p.poly(&[(-25.0, -62.0), (0.0, -92.0), (25.0, -62.0)], "#e5484d");
    p.circle(0.0, -24.0, 19.0, "#3e63dd");
    p.ring(0.0, -24.0, 19.0, INK, 5.0);
    p.circle(-6.0, -30.0, 5.0, "#bcd0ff");
    p.rect(-29.0, 34.0, 58.0, 9.0, "#e5484d");
    p.restore();
}

pub fn chute(p: &P, x: f64, y: f64, s: f64, color: &str) {
    p.save();
    p.translate(x, y);
    p.scale(s, s);
    for dx in [-48.0, -16.0, 16.0, 48.0] {
        p.line(dx, -20.0, 0.0, 40.0, "#d9d6cf", 2.5);
    }
    p.g.begin_path();
    let _ = p.g.arc(0.0, -20.0, 52.0, PI, TAU);
    p.fill(color);
    p.g.fill();
    for dx in [-35.0, 0.0, 35.0] {
        p.circle(dx, -20.0, 17.0, color);
    }
    p.circle(0.0, 46.0, 11.0, "#ffd9b3");
    p.round_rect(-9.0, 56.0, 18.0, 24.0, 6.0, &shade(color, -0.3));
    p.restore();
}

/// A car seen from above, heading right.
pub fn car(p: &P, x: f64, y: f64, s: f64, color: &str) {
    p.save();
    p.translate(x, y);
    p.scale(s, s);
    p.round_rect(-36.0, -17.0, 78.0, 40.0, 13.0, "rgba(0,0,0,.25)");
    for (wx, wy) in [(-27.0, -23.0), (15.0, -23.0), (-27.0, 15.0), (15.0, 15.0)] {
        p.round_rect(wx, wy, 16.0, 8.0, 3.0, INK);
    }
    p.round_rect(-40.0, -20.0, 80.0, 40.0, 14.0, color);
    p.round_rect(-18.0, -15.0, 36.0, 30.0, 8.0, &shade(color, -0.25));
    p.round_rect(8.0, -13.0, 12.0, 26.0, 4.0, "#cfe6ff");
    p.round_rect(-23.0, -12.0, 8.0, 24.0, 3.0, "#cfe6ff");
    for yy in [-13.0, 13.0] {
        p.circle(38.0, yy, 3.5, "#fff3b0");
        p.circle(-39.0, yy, 3.0, "#ff4b4b");
    }
    p.restore();
}

pub fn marble(p: &P, x: f64, y: f64, r: f64, color: &str) {
    p.circle(x + r * 0.18, y + r * 0.25, r, "rgba(0,0,0,.3)");
    p.circle(x, y, r, &shade(color, -0.35));
    p.circle(x - r * 0.08, y - r * 0.1, r * 0.86, color);
    p.circle(x - r * 0.2, y - r * 0.24, r * 0.5, &shade(color, 0.28));
    p.circle(x - r * 0.34, y - r * 0.4, r * 0.18, "#ffffff");
}
