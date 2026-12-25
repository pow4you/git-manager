// Where two sounds differ, for the marks under their waves.

/** A stretch of a sound, in seconds. */
export interface Stretch {
  from: number;
  to: number;
}

/** Stretches are this long, in seconds, before those next to each other are joined. */
const STEP = 0.05;
/** The mean difference of a stretch's samples that can be heard; rounding by an encoder is less. */
const HEARD = 0.004;

/** The stretches in which `b` differs from `a`, two channels at the same `rate`. What only the longer one has differs too. */
export function soundDiff(a: Float32Array, b: Float32Array, rate: number): Stretch[] {
  const size = Math.max(1, Math.round(rate * STEP));
  const length = Math.max(a.length, b.length);
  const out: Stretch[] = [];
  for (let at = 0; at < length; at += size) {
    const end = Math.min(at + size, length);
    let sum = 0;
    for (let i = at; i < end; i++) sum += Math.abs((a[i] ?? 0) - (b[i] ?? 0));
    const onlyOne = at >= Math.min(a.length, b.length);
    if (!onlyOne && sum / (end - at) < HEARD) continue;
    const last = out[out.length - 1];
    if (last && last.to === at / rate) last.to = end / rate;
    else out.push({ from: at / rate, to: end / rate });
  }
  return out;
}
