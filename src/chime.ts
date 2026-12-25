// The sound of a sign-in that worked: two soft rising notes, made here, so there is no file to load.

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
    // No sound here; the check mark says it too.
  }
}

/** Each note: when it starts and how long it rings, in seconds, and its pitch in Hz (E5, B5). */
const NOTES = [
  { at: 0, rings: 0.35, pitch: 659.25 },
  { at: 0.12, rings: 0.6, pitch: 987.77 },
];

export function chime() {
  if (!on || audio?.state !== "running") return;
  for (const note of NOTES) {
    const start = audio.currentTime + note.at;
    const tone = audio.createOscillator();
    const volume = audio.createGain();
    tone.type = "sine";
    tone.frequency.value = note.pitch;
    volume.gain.setValueAtTime(0, start);
    volume.gain.linearRampToValueAtTime(0.12, start + 0.015);
    volume.gain.exponentialRampToValueAtTime(0.0001, start + note.rings);
    tone.connect(volume).connect(audio.destination);
    tone.start(start);
    tone.stop(start + note.rings);
  }
}
