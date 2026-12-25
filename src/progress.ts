// How far along something is that the user waits for, in sections: parts with a name (a push gets
// ready, sends, waits for the other side) or steps (one per commit). A section is as wide as it
// usually takes long, softened, so a short one still counts. Nothing shows before `NOTICED`, and a
// section only fills as far as git or the app really knows.
import { reactive } from "vue";
import { ringDown, ringUp } from "./chime";
import { readStored, writeStored } from "./persisted";

/** The parts of each kind of work, with how long they take in ms until this computer has shown it. */
const PARTS = {
  sync: { connect: 900, receive: 1500, resolve: 300, look: 500 },
  pull: { connect: 900, receive: 1500, resolve: 300, files: 500 },
  push: { prepare: 300, send: 1500, remote: 900 },
  publish: { create: 1500, prepare: 300, send: 3000, remote: 900 },
  clone: { connect: 1500, receive: 12000, resolve: 2500, checkout: 2000 },
  folders: { receive: 4000, checkout: 2000 },
  complete: { connect: 1500, receive: 8000, resolve: 1500 },
  stackLook: { connect: 900, receive: 1500, resolve: 300, check: 800 },
  stackSync: { move: 500, prepare: 300, send: 1500, remote: 900, requests: 1200 },
  open: { read: 1000 },
  // Told in steps, once those are known.
  update: { work: 1000 },
  reshape: { work: 1000 },
  resplit: { work: 1000 },
  commit: { work: 1000 },
  upload: { work: 1000 },
  tests: { work: 1000 },
  clean: { work: 1000 },
} satisfies Record<string, Record<string, number>>;

export type WorkKind = keyof typeof PARTS;
type Names<T> = T extends unknown ? keyof T : never;
export type PartName = Exclude<Names<(typeof PARTS)[WorkKind]>, "work" | "read">;

/** Work nobody clicked for: a bar, but no sound. */
const QUIET: WorkKind[] = ["open"];

/** Quicker than this, no bar shows. */
export const NOTICED = 400;
/** More steps than this are put together, or the sections would be too thin to see. */
const MOST = 12;

export type SectionState = "waiting" | "now" | "done" | "skipped" | "failed";

export interface Section {
  /** A part's key; empty for a step. */
  part: string;
  /** What a step makes: a commit's summary, a branch, a file. */
  name: string;
  /** For steps: the first and the last of them in here, counted from 1. */
  from: number;
  to: number;
  state: SectionState;
  /** 0 to 100; null while nobody knows. */
  percent: number | null;
  /** Compared with the others. */
  width: number;
}

export interface Step {
  name: string;
  size: number;
}

/**
 * Widths for sections that take this long, adding up to 1. Between how long they take and all the
 * same, by feel: thirty times longer looks four times as wide, and none gets lost.
 */
export function widths(times: number[]): number[] {
  const least = Math.min(0.09, 0.6 / times.length);
  const share = (list: number[]) => {
    const all = list.reduce((a, b) => a + b, 0);
    return list.map((n) => n / all);
  };
  return share(share(times.map((t) => Math.max(t, 1) ** 0.4)).map((n) => Math.max(n, least)));
}

const TIMES = "progress-times";
type Times = Record<string, number>;

function partsOf(kind: WorkKind): Section[] {
  const learned = readStored<Times>(TIMES, {});
  const parts = Object.entries(PARTS[kind]);
  const wide = widths(parts.map(([part, usual]) => learned[`${kind}.${part}`] ?? usual));
  return parts.map(([part], i) => ({ part, name: "", from: 0, to: 0, state: "waiting", percent: null, width: wide[i] }));
}

function stepsOf(steps: Step[]): Section[] {
  const each = Math.max(1, Math.ceil(steps.length / (steps.length > MOST ? 8 : MOST)));
  const groups: Section[] = [];
  const sizes: number[] = [];
  for (let i = 0; i < steps.length; i += each) {
    const group = steps.slice(i, i + each);
    sizes.push(group.reduce((n, s) => n + Math.max(s.size, 1), 0));
    groups.push({ part: "", name: group.length === 1 ? group[0].name : "", from: i + 1, to: i + group.length, state: "waiting", percent: null, width: 0 });
  }
  widths(sizes).forEach((w, i) => (groups[i].width = w));
  return groups;
}

/** What the backend says when the user stopped something. */
export const STOPPED = "Stopped.";

/** Work under way. The bar reads `sections`, `shown`, `over`; whoever does the work calls the rest. */
export function startProgress(kind: WorkKind) {
  const quiet = QUIET.includes(kind);
  let since = performance.now();
  let of = 0;

  const p = reactive({
    kind,
    quiet,
    sections: partsOf(kind),
    /** It takes long enough for a bar. */
    shown: false,
    over: null as null | "done" | "failed" | "stopped",
    /** More about where it is, such as how much of a file is sent. */
    detail: "",
    current,
    part,
    steps,
    step,
    finish,
    fail,
    stop,
    within,
  });
  p.sections[0].state = "now";
  const timer = setTimeout(() => (p.shown = true), NOTICED);

  function current(): Section | undefined {
    return p.sections.find((s) => s.state === "now" || s.state === "failed");
  }

  /** Remembers how long a part took: half of what is known, half of this time. */
  function learn(s: Section) {
    const took = performance.now() - since;
    since = performance.now();
    if (!s.part || s.part === "work") return;
    const times = readStored<Times>(TIMES, {});
    const key = `${kind}.${s.part}`;
    writeStored(TIMES, { ...times, [key]: Math.round(((times[key] ?? took) + took) / 2) });
  }

  /** The sections before `index` are over: the one under way is done, those never begun were not needed. */
  function reach(index: number, last = false) {
    let done = -1;
    p.sections.slice(0, index).forEach((s, i) => {
      if (s.state === "now") {
        learn(s);
        s.state = "done";
        s.percent = 100;
        done = i;
      } else if (s.state === "waiting") s.state = "skipped";
    });
    const next = p.sections[index];
    if (next?.state === "waiting") next.state = "now";
    if (done >= 0 && p.shown && !quiet) ringUp(last ? p.sections.length - 1 : done, p.sections.length);
  }

  /** It is at this part. What comes late about an earlier one is ignored. */
  function part(key: string, percent: number | null = null) {
    const index = p.sections.findIndex((s) => s.part === key);
    if (p.over || index < 0) return;
    const s = p.sections[index];
    if (s.state === "waiting") reach(index);
    // Several remotes one after the other each count from 0; the bar does not go back.
    if (s.state === "now" && percent !== null) s.percent = Math.max(s.percent ?? 0, percent);
  }

  function steps(list: Step[]) {
    if (p.over || !list.length) return;
    of = list.length;
    p.sections = stepsOf(list);
    p.sections[0].state = "now";
    since = performance.now();
  }

  /** `done` of `total` steps are over. Within a part with a name they are how much of it is. */
  function step(done: number, total: number) {
    if (p.over || !total) return;
    const named = current();
    if (named?.part && named.part !== "work") return part(named.part, Math.round((100 * done) / total));
    if (of !== total) steps(Array.from({ length: total }, () => ({ name: "", size: 1 })));
    const index = p.sections.findIndex((s) => s.to > done);
    // The last one is over when the work is: `finish` rings for it.
    if (index < 0) return;
    if (p.sections[index].state === "waiting") reach(index);
    const s = p.sections[index];
    const many = s.to - s.from + 1;
    if (many > 1) s.percent = Math.round((100 * (done - s.from + 1)) / many);
  }

  /** How much of the step under way is done, when a step alone can be measured (a file sent). */
  function within(percent: number | null) {
    const s = current();
    if (!p.over && s && s.from === s.to) s.percent = percent;
  }

  function finish() {
    if (p.over) return;
    clearTimeout(timer);
    reach(p.sections.length, true);
    p.over = "done";
  }

  function fail() {
    if (p.over) return;
    clearTimeout(timer);
    const s = current();
    if (s) s.state = "failed";
    p.over = "failed";
    if (p.shown && !quiet) ringDown();
  }

  /** The user stopped it: it ends where it is, and nothing went wrong. */
  function stop() {
    if (p.over) return;
    clearTimeout(timer);
    p.over = "stopped";
  }

  return p;
}

export type Progress = ReturnType<typeof startProgress>;
