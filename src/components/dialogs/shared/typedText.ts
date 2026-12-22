import { ref, watch } from "vue";
import { readStored, writeStored } from "@/persisted";

/** What was typed in dialogs that were closed without using it, the last one written at the end. */
type Kept = Record<string, unknown>;

const STORED = "dialog-text";
/** The most dialogs remembered; the ones not written longest are dropped first. */
export const MAX_KEPT = 30;

/** `all` with the text of one dialog; null forgets it. */
export function remember(all: Kept, key: string, value: unknown): Kept {
  const others = Object.entries(all).filter(([k]) => k !== key);
  return Object.fromEntries(value === null ? others : [...others.slice(1 - MAX_KEPT), [key, value]]);
}

/**
 * Keeps what is typed in a dialog until it is used, also when the dialog or the app is closed.
 * `parts` say which text it is: the dialog, the repository and what it was opened for.
 *
 * The dialog fills its fields from `saved`, says so (`restored`, for KeptNote), hands over what is
 * typed with `follow` and calls `used` once the action worked.
 */
export function typedText<T>(...parts: (string | null)[]) {
  const key = JSON.stringify(parts);
  const write = (value: T | null) => writeStored(STORED, remember(readStored<Kept>(STORED, {}), key, value));

  const saved = (readStored<Kept>(STORED, {})[key] as T | undefined) ?? null;
  /** The fields hold the text of last time. */
  const restored = ref(saved !== null);
  let done = false;

  /** Stores every change of `typed`: what the user wrote, null while that is nothing. */
  function follow(typed: () => T | null) {
    watch(typed, (value) => !done && write(value), { deep: true });
  }

  function used() {
    done = true;
    write(null);
  }

  return { saved, restored, follow, used };
}
