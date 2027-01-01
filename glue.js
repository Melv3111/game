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

const sounds = {
  pop: () => tone(520, 0, .08, 'sine', .12, 880),
  turn: () => { tone(660, 0, .1); tone(990, .1, .14); },
  tick: () => tone(1200, 0, .04, 'square', .05),
  hit: () => { hiss(0, .07, 1400, .12); tone(150, 0, .08, 'square', .05, 70); },
  fire: () => hiss(0, .35, 700, .16),
  out: () => tone(440, 0, .35, 'sawtooth', .08, 90),
  boom: () => { hiss(0, .8, 500, .45); tone(110, 0, .6, 'sine', .3, 30); },
  whoosh: () => { hiss(0, .25, 2500, .1); tone(300, 0, .25, 'sine', .05, 900); },
  callout: () => [523, 659, 784].forEach((f, i) => tone(f, i * .07, .16, 'square', .06)),
  clash: () => { hiss(0, .3, 4000, .3); tone(200, 0, .3, 'square', .12, 60); },
  drumroll: () => { for (let i = 0; i < 40; i++) hiss(i * .06, .05, 900, .04 + i * .005); },
  fanfare: () => [523, 523, 523, 698, 880, 1047].forEach((f, i) => tone(f, [0, .14, .28, .42, .66, .82][i], i > 4 ? .8 : .2, 'square', .08)),
};
export function sfx(name) {
  const now = performance.now();
  // Thirty monsters hitting at once should not become a roar.
  if (muted || !audio || !sounds[name] || now - (last[name] || 0) < 70) return;
  last[name] = now;
  sounds[name]();
}
