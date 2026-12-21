// Part of the sync view-model: when a repository opens, what the last run of the app saw shows at
// once and git checks it in the background. This waits for the checks (`state-changed`, one per
// part) and reloads the parts whose version is another one.
import type { Answer, Since, StateChange, StateDomain } from "@/gateway/saved";

/** A part of the repository that is loaded and shown on its own. */
export interface Part {
  load: (path: string, since: Since) => Promise<Loaded>;
}

/** What a part's load brought; `show` puts it on screen. */
export interface Loaded {
  version: number;
  stale: boolean;
  show: () => void;
}

export function part<T>(ask: (path: string, since: Since) => Promise<Answer<T>>, apply: (value: T) => void): Part {
  return {
    load: async (path, since) => {
      const { version, stale, value } = await ask(path, since);
      return { version, stale, show: () => apply(value) };
    },
  };
}

export type SavedCheck = ReturnType<typeof savedCheck>;

/** One check: `heard` takes the events from the moment the saved answers are asked for, `wait` starts when they show. */
export function savedCheck() {
  /** Heard before the answers were there: the check can be faster than the last of them. */
  const early: StateChange[] = [];
  /** The version on show of each part that git still checks. */
  const open = new Map<StateDomain, number>();
  let reload: ((change: StateChange) => Promise<void>) | null = null;
  let finish = () => {};

  async function heard(change: StateChange) {
    if (!reload) {
      early.push(change);
      return;
    }
    const shown = open.get(change.domain);
    if (shown === undefined) return;
    if (change.version !== shown) await reload(change);
    open.delete(change.domain);
    if (!open.size) finish();
  }

  /** Waits for the stale ones of these; `done` runs once git has checked them all, at once when none is stale. */
  function wait(shown: { domain: StateDomain; version: number; stale: boolean }[], load: (change: StateChange) => Promise<void>, done: () => void) {
    for (const s of shown) if (s.stale) open.set(s.domain, s.version);
    if (!open.size) {
      done();
      return;
    }
    reload = load;
    finish = done;
    for (const change of early) void heard(change);
  }

  return { heard, wait };
}
