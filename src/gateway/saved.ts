// Gateway: the versions of what the window shows of a repository (types only; the commands are in
// their group's file). See `src-tauri/src/core/saved.rs` and `services/sync/look.rs`.

/** The parts of an open repository that are saved between runs of the app. */
export type StateDomain = "branches" | "graph" | "status" | "operation" | "stashes";

/** An answer to a read that is saved between runs of the app. */
export interface Answer<T> {
  /** Goes up when the answer changes; 0 when it could not be saved. */
  version: number;
  /** An earlier answer that git has not been asked about. */
  stale: boolean;
  value: T;
}

/**
 * Which saved answer will do: nothing for the true one, 0 for any (when a repository opens), or
 * the version that a look told about.
 */
export type Since = number | undefined;

/** The version of the true answer, by part; 0 when git could not say (asking for it tells why). */
export type Versions = Partial<Record<StateDomain, number>>;

/** Git was asked again about a repository. */
export interface Looked {
  /** Counts the looks at this repository: the same look can arrive as an event and as an answer. */
  look: number;
  /** The parts git was asked about, also those that are as before. */
  versions: Versions;
}

/** The `state-changed` event: a look at the open repository, because the app or something else changed it. */
export interface StateChange extends Looked {
  repo: string;
}
