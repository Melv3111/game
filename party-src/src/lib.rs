//! Birthday party games. Game rules are plain Rust (tested natively);
//! everything that touches the browser lives in `web`.
pub mod any;
pub mod game;
pub mod lobby;
pub mod marble;
pub mod rocket;
pub mod rps;
pub mod traffic;
pub mod monster;
pub mod rng;
pub mod view;

#[cfg(target_arch = "wasm32")]
mod web;
