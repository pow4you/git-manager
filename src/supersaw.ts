// A sound kept for later, not used now: a streak that counts up, a supersaw over a quiet drum. To try
// it on the progress bar, call `playStreakHit` in `ringUp` (src/chime.ts) in place of the keys.

/** Tuned by ear (2026-12-25). Times in seconds, detune in cents, volumes 0 to 1. */
const EDGE = { attack: 0.035, decay: 0.33, ending: 0.5, detune: 2, open: 0.47, drums: 0.16, level: 0.5 };
/** D3, and the half tones the bar counts up from there: D minor. */
const D3 = 146.83;
const SCALE = [0, 2, 3, 5, 7, 8, 10, 12, 14, 15, 17, 19];

/** One layer of a hit. */
export interface Saws {
  pitch: number;
  volume: number;
}

/**
 * The hit for section `index` of `count`: a step higher than the one before, and with more layers
 * the closer it is to the end. The last one has them all.
 */
export function streakHit(index: number, count: number): { layers: Saws[]; power: number; last: boolean } {
  const last = index >= count - 1;
  const power = last ? 4 : (4 * index) / (count - 1);
  const pitch = D3 * 2 ** (SCALE[Math.min(index, SCALE.length - 1)] / 12);
  const layers = [{ pitch, volume: 0.42 }];
  if (power > 0) layers.push({ pitch: pitch * 2, volume: 0.2 + 0.03 * power });
  if (power > 2) layers.push({ pitch: pitch * 3, volume: 0.12 });
  if (last) layers.push({ pitch: pitch * 4, volume: 0.1 });
  return { layers, power, last };
}

/** Where the hits go: `out` keeps loud ones in check, `hall` adds a little room. */
let desk: { out: AudioNode; hall: AudioNode } | null = null;
function mixer(audio: AudioContext) {
  if (desk) return desk;
  const out = audio.createDynamicsCompressor();
  out.threshold.value = -12;
  const level = audio.createGain();
  level.gain.value = EDGE.level;
  out.connect(level).connect(audio.destination);
  // Noise that dies away is what a room answers with.
  const echo = audio.createBuffer(2, Math.ceil(audio.sampleRate * 1.1), audio.sampleRate);
  for (let side = 0; side < 2; side++) {
    const samples = echo.getChannelData(side);
    let soft = 0;
    for (let i = 0; i < samples.length; i++) {
      soft += (Math.random() * 2 - 1 - soft) * 0.4;
      samples[i] = soft * (1 - i / samples.length) ** 4;
    }
  }
  const hall = audio.createConvolver();
  hall.buffer = echo;
  hall.connect(out);
  return (desk = { out, hall });
}

/** Seven saws a little apart in pitch, spread from left to right, behind a filter that opens and shuts. */
function supersaw(audio: AudioContext, start: number, { pitch, volume }: Saws, power: number, last: boolean) {
  const { out, hall } = mixer(audio);
  const peak = start + EDGE.attack;
  const end = peak + (last ? EDGE.ending : EDGE.decay * (1 + 0.08 * power));
  const filter = audio.createBiquadFilter();
  filter.type = "lowpass";
  filter.Q.value = 1.5;
  filter.frequency.setValueAtTime(350, start);
  filter.frequency.exponentialRampToValueAtTime(500 + EDGE.open * (7000 + 2200 * power), peak);
  filter.frequency.exponentialRampToValueAtTime(320, end);
  const loud = audio.createGain();
  loud.gain.setValueAtTime(0, start);
  loud.gain.linearRampToValueAtTime(volume, peak);
  loud.gain.exponentialRampToValueAtTime(0.0001, end);
  const room = audio.createGain();
  room.gain.value = 0.22 + 0.06 * power;
  for (let i = -3; i <= 3; i++) {
    const saw = audio.createOscillator();
    saw.type = "sawtooth";
    saw.frequency.value = pitch;
    saw.detune.value = (i / 3) * EDGE.detune + (Math.random() - 0.5) * 2;
    const share = audio.createGain();
    share.gain.value = i ? 0.13 : 0.2;
    const side = audio.createStereoPanner();
    side.pan.value = (i / 3) * 0.8;
    saw.connect(share).connect(side).connect(filter);
    saw.start(start);
    saw.stop(end);
  }
  filter.connect(loud).connect(out);
  loud.connect(room).connect(hall);
}

/** The hit itself: a short low thump with a click on top. */
function drum(audio: AudioContext, start: number, power: number, last: boolean) {
  const { out } = mixer(audio);
  const rings = last ? 0.4 : 0.15;
  const skin = audio.createOscillator();
  skin.frequency.setValueAtTime(180, start);
  skin.frequency.exponentialRampToValueAtTime(last ? 48 : 58, start + 0.05);
  const loud = audio.createGain();
  loud.gain.setValueAtTime(0, start);
  loud.gain.linearRampToValueAtTime(EDGE.drums * (0.6 + 0.05 * power), start + 0.002);
  loud.gain.exponentialRampToValueAtTime(0.0001, start + rings);
  skin.connect(loud).connect(out);
  skin.start(start);
  skin.stop(start + rings);

  const click = audio.createBuffer(1, Math.ceil(audio.sampleRate * 0.025), audio.sampleRate);
  const samples = click.getChannelData(0);
  for (let i = 0; i < samples.length; i++) samples[i] = (Math.random() * 2 - 1) * (1 - i / samples.length) ** 3;
  const stick = audio.createBufferSource();
  stick.buffer = click;
  const filter = audio.createBiquadFilter();
  filter.type = "bandpass";
  filter.frequency.value = 2400;
  const quiet = audio.createGain();
  quiet.gain.value = EDGE.drums * 0.4;
  stick.connect(filter).connect(quiet).connect(out);
  stick.start(start);
}

export function playStreakHit(audio: AudioContext, start: number, index: number, count: number) {
  const { layers, power, last } = streakHit(index, count);
  drum(audio, start, power, last);
  for (const layer of layers) supersaw(audio, start, layer, power, last);
}
