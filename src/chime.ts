// The app's sounds, made here, so there is no file to load: two soft rising notes for a sign-in that
// worked, and for a progress bar soft electric piano keys that build up one chord, and a
// low knock for what shakes.

let audio: AudioContext | null = null;
let on = true;

/** Settings › Accessibility: sounds on or off. */
export function setSounds(want: boolean) {
  on = want;
  // Turned on later: the start had nothing to warm up.
  if (audio) warmUp();
}

/** Call this in a click: a page may only make sound after one. */
export function readyChime() {
  try {
    audio ??= new AudioContext();
    if (audio.state === "suspended") void audio.resume().catch(() => {});
  } catch {
    // No sound here; what is on screen says it too.
  }
}

let warm = false;
/** The first sound opens the speakers, and would come late or without its start: a key too quiet to
 * hear goes first. Right at the app's start, or with the first click where a page has to wait for one. */
export function warmUp() {
  if (!on || warm) return;
  readyChime();
  audio?.addEventListener("statechange", hush);
  hush();
}
function hush() {
  if (!on || warm || audio?.state !== "running") return;
  warm = true;
  audio.removeEventListener("statechange", hush);
  press(audio, audio.currentTime, { pitch: A3, volume: 0.0001, rings: 0.3, bright: 0.45 }, withEcho(audio));
}

interface Note {
  /** When it starts and how long it rings, in seconds. */
  at: number;
  rings: number;
  /** In Hz. */
  pitch: number;
  volume: number;
}

function play(notes: Note[]) {
  if (!on || audio?.state !== "running") return;
  for (const note of notes) {
    const start = audio.currentTime + note.at;
    const tone = audio.createOscillator();
    const volume = audio.createGain();
    tone.type = "sine";
    tone.frequency.value = note.pitch;
    volume.gain.setValueAtTime(0, start);
    volume.gain.linearRampToValueAtTime(note.volume, start + 0.015);
    volume.gain.exponentialRampToValueAtTime(0.0001, start + note.rings);
    tone.connect(volume).connect(audio.destination);
    tone.start(start);
    tone.stop(start + note.rings);
  }
}

const E5 = 659.25;
const B5 = 987.77;

export function chime() {
  play([
    { at: 0, rings: 0.35, pitch: E5, volume: 0.12 },
    { at: 0.12, rings: 0.6, pitch: B5, volume: 0.12 },
  ]);
}

// ---- the progress bar -----------------------------------------------------------------------------

/** The line hits the barrier a moment after a section is done (src/breakthrough.ts). */
const HIT = 0.11;
/**
 * The chord the bar opens up, as multiples of A3: A E A C# E, or more of it when there are more
 * sections. One chord, so it never turns into a tune, and pure ratios instead of a piano's tuning:
 * the keys ring into each other, and overtones that nearly meet would beat and sound out of tune.
 */
const A3 = 220;
const CHORD = [1, 3 / 2, 2, 5 / 2, 3];
const LONG_CHORD = [1, 5 / 4, 3 / 2, 2, 5 / 2, 3, 4];

export interface Key {
  pitch: number;
  volume: number;
  /** In seconds. */
  rings: number;
  /** How much the hammer is heard: 0 is a plain tone. */
  bright: number;
}

/** What is played for section `index` of `count`: a key further up; the last rings longer. */
export function keyOf(index: number, count: number): Key {
  const chord = count > CHORD.length ? LONG_CHORD : CHORD;
  const way = count > 1 ? index / (count - 1) : 1;
  const pitch = A3 * chord[Math.round(way * (chord.length - 1))];
  if (index < count - 1) return { pitch, volume: 0.11, rings: 0.4, bright: 0.45 + 0.4 * way };
  return { pitch, volume: 0.11, rings: 1.1, bright: 0.7 };
}

/** An electric piano key: one tone shakes the pitch of another, a lot at first and then less. */
function press(audio: AudioContext, start: number, key: Key, out: AudioNode) {
  const end = start + key.rings;
  const tone = audio.createOscillator();
  const hammer = audio.createOscillator();
  tone.frequency.value = hammer.frequency.value = key.pitch;
  const shake = audio.createGain();
  shake.gain.setValueAtTime(key.pitch * key.bright, start);
  shake.gain.exponentialRampToValueAtTime(key.pitch * 0.02, start + key.rings / 2);
  hammer.connect(shake).connect(tone.frequency);
  const volume = audio.createGain();
  volume.gain.setValueAtTime(0, start);
  volume.gain.linearRampToValueAtTime(key.volume, start + 0.006);
  volume.gain.exponentialRampToValueAtTime(0.0001, end);
  tone.connect(volume).connect(out);
  for (const t of [tone, hammer]) {
    t.start(start);
    t.stop(end);
  }
}

/** A soft echo: each repeat is quieter and duller. What goes in is heard as it is, too. */
const ECHO = { time: 0.15, repeats: 0.25, volume: 0.22, dull: 1200 };
let echo: AudioNode | null = null;
function withEcho(audio: AudioContext): AudioNode {
  if (echo) return echo;
  const into = audio.createGain();
  const loop = audio.createDelay(1);
  loop.delayTime.value = ECHO.time;
  const dull = audio.createBiquadFilter();
  dull.type = "lowpass";
  dull.frequency.value = ECHO.dull;
  const again = audio.createGain();
  again.gain.value = ECHO.repeats;
  const heard = audio.createGain();
  heard.gain.value = ECHO.volume;
  into.connect(audio.destination);
  into.connect(loop).connect(dull);
  dull.connect(again).connect(loop);
  dull.connect(heard).connect(audio.destination);
  return (echo = into);
}

/** Keys are at least this far apart, so the last is heard on its own after a quick section. */
const APART = 0.14;
let nextFree = 0;
/** Until when a "no" is still heard; another one meanwhile would only be a mess. */
let noUntil = 0;
/** It failed: two dull keys, the second lower. Not harsh, the red and the shake say it too. */
export function ringDown() {
  if (!on || audio?.state !== "running") return;
  const start = Math.max(audio.currentTime, nextFree);
  noUntil = start + 0.6;
  press(audio, start, { pitch: A3, volume: 0.12, rings: 0.25, bright: 0.9 }, audio.destination);
  press(audio, start + 0.13, { pitch: (A3 * 3) / 4, volume: 0.14, rings: 0.45, bright: 0.9 }, audio.destination);
}

/**
 * What goes with a shake (src/dialogMotion.ts): a knock on a locked door, the same low key twice, the
 * second softer, as the spring swings. Several fields that shake together knock once, and a failed bar
 * has its own sound already.
 */
export function knock() {
  if (!on || audio?.state !== "running" || audio.currentTime < noUntil) return;
  const start = audio.currentTime;
  noUntil = start + 0.3;
  for (const [at, volume] of [[0, 0.14], [0.1, 0.09]])
    press(audio, start + at, { pitch: (A3 * 3) / 4, volume, rings: 0.14, bright: 0.9 }, audio.destination);
}

/** Section `index` of `count` is done. */
export function ringUp(index: number, count: number) {
  if (!on || audio?.state !== "running") return;
  const at = Math.max(HIT, nextFree - audio.currentTime);
  // Sections that finish together ring once; the end always does.
  if (at > HIT && index < count - 1) return;
  nextFree = audio.currentTime + at + APART;
  press(audio, audio.currentTime + at, keyOf(index, count), withEcho(audio));
}
