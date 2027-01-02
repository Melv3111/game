m's games

Five party games for one big screen and everyone's phones: Rocket Escape, Traffic Jam,
RPS Royale 2.0, Marble Drop and Monster Royale. One person hosts on the big screen,
everyone else scans the code or types the 4 digits, and stays joined for every game.

The games are written in Rust (party-src/) and compiled to WebAssembly.
The first RPS Royale is still in classic/.

Publishing
Push to main. GitHub Actions tests, builds and publishes to GitHub Pages.

On your PC
Install Rust and wasm-bindgen-cli 0.2.132, run `rustup target add wasm32-unknown-unknown`,
then `./build.sh` and `node server.js`, and open http://localhost:3000.

Tests
`cargo test --manifest-path party-src/Cargo.toml` plays every game with bots.
To test alone, press F8 on the host page to add bots, or type `bots(10)` in the browser console. Press F8 on any other page to send one bot into a room by its code.

Settings that are easy to change
Bodies, upgrades, round lengths, road speeds, jam limits and starting points are
constants at the top of each game's file in party-src/src/.

Keep the host's tab on screen. The internet is needed (the free PeerJS server introduces players).
