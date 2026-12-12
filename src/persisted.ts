import { ref, watch } from "vue";
import type { Ref } from "vue";

// One way to keep UI state in localStorage. Values written before M19 keep their format: plain
// text for strings and numbers, JSON for the rest.

/** How a value is stored. `write` returning null removes the key. */
export interface Codec<T> {
  read: (raw: string) => T | undefined;
  write: (value: T) => string | null;
}

export function json<T>(): Codec<T> {
  return {
    read: (raw) => {
      try {
        return JSON.parse(raw) as T;
      } catch {
        return undefined;
      }
    },
    write: (value) => JSON.stringify(value),
  };
}

/** A plain string; null removes the key. */
export const text: Codec<string | null> = { read: (raw) => raw, write: (value) => value };

/** A number stored as text; anything that does not parse falls back to the default. */
export const number: Codec<number> = {
  read: (raw) => (raw.trim() && Number.isFinite(Number(raw)) ? Number(raw) : undefined),
  write: (value) => String(value),
};

/** One of a fixed set of strings; anything else falls back to the default. */
export function oneOf<T extends string>(values: readonly T[]): Codec<T> {
  return { read: (raw) => (values.includes(raw as T) ? (raw as T) : undefined), write: (value) => value };
}

/** Reads a stored value; missing or unreadable gives the fallback. */
export function readStored<T>(key: string, fallback: T, codec: Codec<T> = json<T>()): T {
  const raw = localStorage.getItem(key);
  return raw === null ? fallback : codec.read(raw) ?? fallback;
}

/** Stores a value; a codec that writes null removes the key. */
export function writeStored<T>(key: string, value: T, codec: Codec<T> = json<T>()) {
  const out = codec.write(value);
  if (out === null) localStorage.removeItem(key);
  else localStorage.setItem(key, out);
}

/** Reads `key` once, then writes every change back. Call it in a store's setup. */
export function usePersisted<T>(key: string, fallback: T, codec: Codec<T> = json<T>()): Ref<T> {
  const value = ref(readStored(key, fallback, codec)) as Ref<T>;
  watch(value, (v) => writeStored(key, v, codec), { deep: true });
  return value;
}
