// Gateway: how a read says whether its answer is the true one (types only; the commands are in
// their group's file). See `src-tauri/src/core/saved.rs`.

/** The parts of an open repository that are saved between runs of the app. */
export type StateDomain = "branches" | "graph" | "status" | "operation" | "stashes";

/** An answer to a read that is saved between runs of the app. */
export interface Answer<T> {
  /** Goes up when the answer changes; 0 when it could not be saved. */
  version: number;
  /** An earlier answer: git is being asked, and `state-changed` follows. */
  stale: boolean;
  value: T;
}

/**
 * Which saved answer will do: nothing for the true one (after every action), 0 for any (when a
 * repository opens), or the version `state-changed` told about.
 */
export type Since = number | undefined;

/** The `state-changed` event: git was asked after a stale answer was given. */
export interface StateChange {
  repo: string;
  domain: StateDomain;
  /** The version of the true answer: the one given before when nothing changed, 0 when asking for it says what went wrong. */
  version: number;
}
