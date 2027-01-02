// The only hand-written JavaScript the games need: PeerJS, sound and full screen.
// Everything else is Rust (party-src/).
let handler = () => {};
export const setHandler = f => { handler = f; };
// Queued, so Rust is never re-entered while it is still working.
const tell = (kind, a = '', data = '') => queueMicrotask(() => handler(kind, String(a), String(data)));

let peer = null, hostConn = null;
const conns = new Map();
const newPeer = id => new Peer(id, window.PEER_OPTIONS || {});

export function net_close() {
  const old = peer;
  peer = null; hostConn = null; conns.clear();
  if (old) old.destroy();
}

export function host_open(id) {
  net_close();
  const me = peer = newPeer(id);
  me.on('open', () => peer === me && tell('host-open'));
  me.on('connection', conn => {
    if (peer !== me) return;
    conn.on('open', () => conns.set(conn.connectionId, conn));
    conn.on('data', m => peer === me && typeof m === 'string' && tell('conn-data', conn.connectionId, m));
    const gone = () => { if (peer === me && conns.delete(conn.connectionId)) tell('conn-close', conn.connectionId); };
    conn.on('close', gone);
    conn.on('error', gone);
  });
  me.on('disconnected', () => peer === me && !me.destroyed && me.reconnect());
  me.on('error', e => peer === me && tell('host-error', e.type));
}

export function join_open(hostId) {
  net_close();
  const me = peer = newPeer(undefined);
  me.on('open', () => {
    if (peer !== me) return;
    const conn = hostConn = me.connect(hostId, { reliable: true });
    conn.on('open', () => hostConn === conn && tell('join-open'));
    conn.on('data', m => hostConn === conn && tell('data', '', m));
    conn.on('close', () => hostConn === conn && tell('closed'));
  });
  me.on('error', e => peer === me && tell('join-error', e.type));
}

// An empty connection id means "the host".
export function net_send(id, data) {
  const conn = id ? conns.get(id) : hostConn;
  if (conn && conn.open) conn.send(data);
}
addEventListener('pagehide', () => peer && peer.destroy());
addEventListener('beforeunload', e => { if (conns.size) e.preventDefault(); });

// The lobby joiner: a second, short connection that seats a bot and hangs up.
export function lobby_bot(hostId, hello) {
  const me = newPeer(undefined);
  let done = false;
  const finish = result => {
    if (done) return;
    done = true;
    clearTimeout(timer);
    tell('bot-result', result);
    setTimeout(() => me.destroy(), 500);
  };
  const timer = setTimeout(() => finish('error'), 10000);
  me.on('error', () => finish('error'));
  me.on('open', () => {
    const conn = me.connect(hostId, { reliable: true });
    conn.on('open', () => conn.send(hello));
    conn.on('data', m => {
      if (m === '"Welcome"') finish('ok');
      if (m === '"Full"') finish('full');
    });
  });
}

// Dark unless this device picked light.
export function dark_saved() {
  try { return localStorage.getItem('theme') !== 'light'; } catch { return true; }
}
export function set_theme(dark) {
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document.querySelector('meta[name=theme-color]')?.setAttribute('content', dark ? '#100e1a' : '#fbfaf7');
  try { localStorage.setItem('theme', dark ? 'dark' : 'light'); } catch {}
}
export function buzz() { navigator.vibrate?.(25); }

export function fullscreen(id) {
  const el = document.getElementById(id);
  if (document.fullscreenElement) document.exitFullscreen();
  else el?.requestFullscreen?.().catch(() => {});
}

// Only works straight from a click, so call it from the Start button's handler.
export function enter_fullscreen(id) {
  if (!document.fullscreenElement) document.getElementById(id)?.requestFullscreen?.().catch(() => {});
}

export function leave_fullscreen() {
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
}

// Sounds are synthesised, so there are no files to download.
let audio = null, muted = false, noise = null;
const last = {};
export function toggle_mute() { muted = !muted; return muted; }
addEventListener('pointerdown', () => {
  audio ||= new (window.AudioContext || window.webkitAudioContext)();
  audio.resume();
}, { passive: true });

function tone(freq, at, length, type = 'triangle', volume = .12, slideTo = freq) {
  const t = audio.currentTime + at, osc = audio.createOscillator(), gain = audio.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, t);
  osc.frequency.exponentialRampToValueAtTime(Math.max(20, slideTo), t + length);
  gain.gain.setValueAtTime(volume, t);
  gain.gain.exponentialRampToValueAtTime(.001, t + length);
  osc.connect(gain).connect(audio.destination);
  osc.start(t); osc.stop(t + length);
}
function hiss(at, length, cutoff, volume) {
  if (!noise) {
    noise = audio.createBuffer(1, audio.sampleRate, audio.sampleRate);
    noise.getChannelData(0).forEach((_, i, d) => d[i] = Math.random() * 2 - 1);
  }
  const t = audio.currentTime + at, src = audio.createBufferSource(), filter = audio.createBiquadFilter(), gain = audio.createGain();
  src.buffer = noise; filter.type = 'lowpass'; filter.frequency.value = cutoff;
  gain.gain.setValueAtTime(volume, t);
  gain.gain.exponentialRampToValueAtTime(.001, t + length);
  src.connect(filter).connect(gain).connect(audio.destination);
  src.start(t); src.stop(t + length);
}

const arp = (notes, gap, length, type = 'square', volume = .06) => notes.forEach((f, i) => tone(f, i * gap, length, type, volume));
const sounds = {
  pop: () => tone(520, 0, .08, 'sine', .12, 880),
  turn: () => { tone(660, 0, .1); tone(990, .1, .14); },
  tick: () => tone(1200, 0, .04, 'square', .05),
  hit: () => { hiss(0, .07, 1400, .12); tone(150, 0, .08, 'square', .05, 70); },
  fire: () => hiss(0, .35, 700, .16),
  out: () => tone(440, 0, .35, 'sawtooth', .08, 90),
  boom: () => { hiss(0, .8, 500, .45); tone(110, 0, .6, 'sine', .3, 30); },
  whoosh: () => { hiss(0, .25, 2500, .1); tone(300, 0, .25, 'sine', .05, 900); },
  swing: () => { hiss(0, .12, 5000, .05); tone(700, 0, .12, 'sine', .03, 250); },
  callout: () => arp([523, 659, 784], .07, .16),
  clash: () => { hiss(0, .3, 4000, .3); tone(200, 0, .3, 'square', .12, 60); },
  drumroll: () => { for (let i = 0; i < 40; i++) hiss(i * .06, .05, 900, .04 + i * .005); },
  fanfare: () => [523, 523, 523, 698, 880, 1047].forEach((f, i) => tone(f, [0, .14, .28, .42, .66, .82][i], i > 4 ? .8 : .2, 'square', .08)),
  join: () => arp([392, 523, 784], .06, .12, 'triangle', .12),
  ready: () => arp([659, 988], .08, .18, 'triangle', .14),
  start: () => { arp([262, 330, 392, 523], .09, .2); hiss(.3, .5, 3000, .1); },
  go: () => { arp([392, 523, 659, 784], .05, .15); },
  round: () => { arp([784, 659, 523, 659, 784, 1047], .1, .22); hiss(0, .6, 6000, .06); },
  count: () => { tone(880, 0, .12, 'square', .09); tone(440, 0, .12, 'sine', .1); },
  launch: () => { hiss(0, 1.2, 600, .3); tone(80, 0, 1.2, 'sawtooth', .1, 400); },
  coin: () => arp([988, 1319], .07, .2, 'square', .06),
  honk: () => [0, .22].forEach(t => { tone(370, t, .16, 'sawtooth', .08); tone(466, t, .16, 'square', .05); }),
  engine: () => { tone(60, 0, .9, 'sawtooth', .12, 220); hiss(0, .6, 900, .08); },
  barrier: () => { tone(180, 0, .25, 'square', .12, 90); hiss(.05, .2, 1200, .18); },
  star: () => arp([1047, 1319, 1568, 2093], .045, .12, 'sine', .09),
  jackpot: () => arp([523, 659, 784, 1047, 784, 1047, 1319], .07, .18),
  finish: () => arp([587, 880], .08, .16, 'triangle', .12),
  sad: () => [311, 294, 277].forEach((f, i) => tone(f, i * .18, .22, 'sawtooth', .06, f * .94)),
  spring: () => tone(200, 0, .18, 'sine', .14, 900),
  launcher: () => { tone(150, 0, .3, 'square', .07, 1200); hiss(0, .2, 3000, .08); },
  warp: () => { tone(900, 0, .4, 'sine', .1, 60); tone(905, .05, .4, 'sine', .06, 66); },
  zap: () => { tone(1600, 0, .18, 'sawtooth', .08, 100); hiss(0, .15, 6000, .14); },
  shield: () => { tone(1400, 0, .25, 'sine', .1, 1380); tone(2100, 0, .2, 'sine', .05); },
  thud: () => { tone(120, 0, .16, 'sine', .3, 40); hiss(0, .1, 600, .2); },
  rustle: () => { hiss(0, .18, 3500, .14); hiss(.06, .14, 6000, .1); },
  snip: () => { tone(2400, 0, .05, 'square', .06, 1200); tone(2000, .07, .06, 'square', .06, 900); hiss(0, .1, 7000, .08); },
  bomb: () => { hiss(0, .5, 900, .4); tone(90, 0, .5, 'square', .15, 30); },
  crown: () => arp([659, 784, 1047, 1319], .09, .3, 'triangle', .11),
  switch: () => { tone(500, 0, .08, 'square', .07, 1000); tone(1000, .08, .1, 'square', .07, 500); },
  slam: () => { hiss(0, .6, 300, .5); tone(70, 0, .5, 'sine', .35, 30); },
  needles: () => { for (let i = 0; i < 8; i++) tone(1800 - i * 90, i * .025, .06, 'square', .04, 600); },
  smash: () => { hiss(0, .25, 1600, .35); tone(140, 0, .3, 'square', .14, 40); },
  block: () => { tone(320, 0, .2, 'triangle', .2, 300); tone(640, 0, .12, 'square', .06); },
  grab: () => { tone(260, 0, .25, 'sawtooth', .1, 130); hiss(.1, .15, 2000, .12); },
  super: () => { arp([440, 554, 659, 880], .05, .2, 'sawtooth', .08); hiss(.2, .6, 800, .3); },
};
export function sfx(name) {
  const now = performance.now();
  // Thirty monsters hitting at once should not become a roar.
  if (muted || !audio || !sounds[name] || now - (last[name] || 0) < 70) return;
  last[name] = now;
  sounds[name]();
}

// Music is a step sequencer, so there is a different loop for every game and no files.
// Notes are semitones above the root; drums are one letter per sixteenth.
const tracks = {
  lobby:   { bpm: 96,  root: 48, chords: [[0, 4, 7], [9, 12, 16], [5, 9, 12], [7, 11, 14]], bass: 'x.....x.x.......', kick: 'x.......x.......', snare: '....x.......x...', hat: '..x...x...x...x.', lead: [[12, -1, -1, 16, -1, 19, -1, -1, 16, -1, -1, 14, -1, 12, -1, -1], [19, -1, 16, -1, 12, -1, -1, 14, 16, -1, -1, -1, 14, -1, -1, -1]], wave: 'triangle' },
  rocket:  { bpm: 112, root: 45, chords: [[0, 3, 7], [0, 3, 7], [8, 12, 15], [10, 14, 17]], bass: 'x.x.x.x.x.x.x.x.', kick: 'x...x...x...x...', snare: '............x...', hat: 'xxxxxxxxxxxxxxxx', lead: [[12, -1, 15, -1, 19, -1, 24, -1, 19, -1, 15, -1, 19, -1, -1, -1], [24, -1, -1, 22, -1, -1, 19, -1, 20, -1, -1, 19, -1, 15, -1, -1]], wave: 'sine' },
  traffic: { bpm: 108, root: 43, chords: [[0, 4, 7, 10], [0, 4, 7, 10], [5, 9, 12, 15], [0, 4, 7, 10]], bass: 'x..x..x.x.x..x..', kick: 'x.....x.x.......', snare: '....x.......x..x', hat: 'x.x.x.x.x.x.x.xx', lead: [[-1, -1, 12, 15, -1, 16, -1, 19, -1, -1, 22, -1, 19, -1, 16, -1], [24, -1, 22, -1, 19, 19, -1, -1, 16, -1, 15, 16, -1, 12, -1, -1]], wave: 'square' },
  rps:     { bpm: 142, root: 45, chords: [[0, 3, 7], [8, 12, 15], [3, 7, 10], [10, 14, 17]], bass: 'x.xxx.xxx.xxx.xx', kick: 'x...x...x...x.x.', snare: '....x.......x...', hat: '..x...x...x...x.', lead: [[12, 12, -1, 15, -1, 12, 19, -1, 17, -1, 15, -1, 14, 15, -1, -1], [24, -1, 19, 22, -1, 19, -1, 15, 17, -1, 19, -1, 22, -1, 24, -1]], wave: 'sawtooth' },
  marble:  { bpm: 122, root: 50, chords: [[0, 4, 7], [7, 11, 14], [9, 12, 16], [5, 9, 12]], bass: 'x...x.x.x...x.x.', kick: 'x.......x.x.....', snare: '....x.......x...', hat: 'x.x.x.x.x.x.x.x.', lead: [[12, 14, 16, 19, -1, 21, -1, 19, 24, -1, 21, -1, 19, -1, 16, -1], [24, 21, 19, 16, 14, -1, 16, -1, 19, -1, -1, 21, 19, -1, -1, -1]], wave: 'triangle' },
  monster: { bpm: 150, root: 40, chords: [[0, 7, 12], [1, 8, 13], [0, 7, 12], [6, 10, 13]], bass: 'xx.xxx.xxx.xxx.x', kick: 'x.x...x.x.x...x.', snare: '....x.......x.xx', hat: 'x.x.x.x.x.x.x.x.', lead: [[12, -1, 12, 13, -1, 12, -1, -1, 18, -1, 17, -1, 13, -1, 12, -1], [24, -1, -1, 23, -1, -1, 19, -1, 18, 19, -1, 18, -1, 13, -1, -1]], wave: 'sawtooth' },
  break:   { bpm: 84,  root: 53, chords: [[0, 4, 7, 11], [9, 12, 16, 19]], bass: 'x.......x.......', kick: '................', snare: '................', hat: '....x.......x...', lead: [[16, -1, -1, -1, 19, -1, -1, -1, 23, -1, -1, -1, 19, -1, -1, -1]], wave: 'sine' },
  victory: { bpm: 128, root: 48, chords: [[0, 4, 7], [5, 9, 12], [7, 11, 14], [0, 4, 7]], bass: 'x.x.x.x.x.x.x.x.', kick: 'x...x...x...x...', snare: '....x..x....x.xx', hat: 'xxxxxxxxxxxxxxxx', lead: [[12, -1, 16, -1, 19, 19, -1, 24, -1, -1, 19, -1, 24, -1, -1, -1], [28, -1, 26, -1, 24, -1, 19, -1, 21, -1, 23, -1, 24, -1, -1, -1]], wave: 'square' },
};
let tune = '', hurry = 1, step = 0, next = 0, quiet = false;
export function toggle_music() { quiet = !quiet; return quiet; }
export function music(track, speed) {
  hurry = speed;
  if (track !== tune) { tune = track; step = 0; next = 0; }
}
const pitch = n => 440 * 2 ** ((n - 69) / 12);
function beat() {
  const t = tracks[tune];
  if (!audio || !t) return;
  if (next < audio.currentTime) next = audio.currentTime + .05;
  // A hidden tab runs timers slowly, so look far enough ahead.
  while (next < audio.currentTime + (document.hidden ? 1.2 : .18)) {
    const length = 60 / (t.bpm * hurry) / 4, i = step % 16, bar = Math.floor(step / 16);
    // Four-bar sections: groove, melody, arpeggio, second melody.
    const section = Math.floor(bar / 4) % 4, chord = t.chords[bar % t.chords.length];
    if (!quiet && !muted) {
      const at = next - audio.currentTime;
      if (t.bass[i] === 'x') tone(pitch(t.root + chord[0] - 12), at, length * 1.6, 'triangle', .09);
      if (t.kick[i] === 'x') tone(140, at, .14, 'sine', .16, 40);
      if (t.snare[i] === 'x') hiss(at, .12, 2600, .07);
      if (t.hat[i] === 'x') hiss(at, .03, 9000, .03);
      if (i === 0) chord.forEach(n => tone(pitch(t.root + n), at, length * 14, 'sine', .018));
      const line = t.lead[section === 3 ? t.lead.length - 1 : 0];
      if ((section === 1 || section === 3) && line[i] >= 0) tone(pitch(t.root + line[i]), at, length * 1.8, t.wave, t.wave === 'sine' || t.wave === 'triangle' ? .06 : .028);
      if (section === 2 && i % 2 === 0) tone(pitch(t.root + 12 + chord[(i / 2) % chord.length]), at, length * 1.2, t.wave, .022);
      // A fill into the next section.
      if (bar % 4 === 3 && i > 11 && tune !== 'break') hiss(at, .08, 1500 + i * 200, .05);
    }
    next += length;
    step++;
  }
}
setInterval(beat, 40);
