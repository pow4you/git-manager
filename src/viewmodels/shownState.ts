// Part of the sync view-model: which version of each part of the repository is on screen. The
// backend says which versions are the true ones (`look_again`, `settled`, `state-changed`); this
// loads the parts that are another version, and shows them together.
import type { Answer, Since, StateDomain, Versions } from "@/gateway/saved";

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

export function shownState(parts: Record<StateDomain, Part>) {
  /** The version on screen, by part. */
  const shown = new Map<StateDomain, number>();
  /** The parts to load, each with the saved answer that will do. `again`: also when that is on screen. */
  const due = new Map<StateDomain, { since: Since; again: boolean }>();
  /** Counts the repositories opened: what still loads for an earlier one is dropped. */
  let opened = 0;
  let last: Promise<void> = Promise.resolve();

  /**
   * Loads what is due and shows it all at once; true when a part was only a saved answer. One
   * load at a time: what gets due meanwhile is loaded by the next one, so nothing shows an older
   * version than what is already there. `then` runs in the same step as what it shows, so what
   * follows both reacts once.
   */
  function load(path: string, then: () => void = () => {}): Promise<boolean> {
    const mine = opened;
    const step = last.then(async () => {
      if (mine !== opened) return false;
      // The load before this one may have brought it.
      const now = [...due].filter(([domain, { since, again }]) => again || since !== shown.get(domain));
      due.clear();
      const loaded = await Promise.all(now.map(async ([domain, { since }]) => ({ domain, ...(await parts[domain].load(path, since)) })));
      if (mine !== opened) return false;
      for (const l of loaded) {
        l.show();
        shown.set(l.domain, l.version);
      }
      then();
      return loaded.some((l) => l.stale);
    });
    last = step.then(
      () => {},
      () => {},
    );
    return step;
  }

  /** Loads the parts that are another version on screen. Version 0: git could not say, so asking for the true answer tells why. */
  function follow(path: string, versions: Versions, then?: () => void): Promise<boolean> {
    for (const [domain, version] of Object.entries(versions) as [StateDomain, number][]) {
      if (!version) due.set(domain, { since: undefined, again: true });
      else if (!due.get(domain)?.again) due.set(domain, { since: version, again: false });
    }
    return load(path, then);
  }

  /** Loads what the last run of the app saw; true when git has not been asked about all of it. */
  function openSaved(path: string, then?: () => void): Promise<boolean> {
    for (const domain of Object.keys(parts) as StateDomain[]) due.set(domain, { since: 0, again: true });
    return load(path, then);
  }

  /** Loads one part again: the version on screen in another form (the graph's folds), or the true answer with `ask`. */
  async function reload(path: string, domain: StateDomain, opts: { ask?: boolean } = {}): Promise<void> {
    const told = due.get(domain)?.since;
    due.set(domain, { since: opts.ask ? undefined : told || shown.get(domain) || undefined, again: true });
    await load(path);
  }

  /** A part on screen was changed without loading it: the next look loads it, whatever its version. */
  function outdated(domain: StateDomain) {
    shown.delete(domain);
  }

  /** Another repository opens. */
  function reset() {
    opened++;
    shown.clear();
    due.clear();
    last = Promise.resolve();
  }

  return { follow, openSaved, reload, outdated, reset };
}
