// The app's sounds, made here, so there is no file to load: two soft rising notes for a sign-in that
// worked, and for a progress bar a beep that climbs and gets brighter with every section.

let audio: AudioContext | null = null;
let on = true;

/** Settings › Accessibility: sounds on or off. */
export function setSounds(want: boolean) {
  on = want;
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

interface Note {
  /** When it starts and how long it rings, in seconds. */
  at: number;
  rings: number;
  /** In Hz. */
  pitch: number;
  volume: number;
  /** Seconds until it is at its loudest. */
  attack?: number;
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
    volume.gain.linearRampToValueAtTime(note.volume, start + (note.attack ?? 0.015));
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
/** Pitch of the first and the last beep, in Hz: two octaves, however many sections there are. */
const LOW = 220;
const HIGH = 880;
/** The tones above the beep's own, at full brightness: what makes it bright. */
const OVERTONES = [0.5, 0.32, 0.2, 0.12, 0.08];

/**
 * The beep for section `index` of `count`: one soft tone. From one to the next its pitch is
 * multiplied by the same amount (exponential) and its overtones grow by the same amount (linear).
 */
export function beep(index: number, count: number, at = 0): Note[] {
  const way = count > 1 ? index / (count - 1) : 1;
  const pitch = LOW * (HIGH / LOW) ** way;
  const rings = index >= count - 1 ? 0.8 : 0.35;
  const volume = 0.12;
  return [
    { at, rings, pitch, volume, attack: 0.02 },
    ...OVERTONES.map((share, i) => ({ at, rings: rings / (1 + 0.4 * (i + 1)), pitch: pitch * (i + 2), volume: volume * share * way, attack: 0.02 })),
  ].filter((note) => note.volume > 0);
}

/** Beeps are at least this far apart, so the last is heard on its own after a quick section. */
const APART = 0.14;
let nextFree = 0;
/** Section `index` of `count` is done. */
export function ringUp(index: number, count: number) {
  if (!audio) return;
  const at = Math.max(HIT, nextFree - audio.currentTime);
  // Sections that finish together ring once; the end always does.
  if (at > HIT && index < count - 1) return;
  nextFree = audio.currentTime + at + APART;
  play(beep(index, count, at));
}
