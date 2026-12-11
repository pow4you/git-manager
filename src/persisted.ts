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

/** Reads `key` once, then writes every change back. Call it in a store's setup. */
export function usePersisted<T>(key: string, fallback: T, codec: Codec<T> = json<T>()): Ref<T> {
  const raw = localStorage.getItem(key);
  const value = ref(raw === null ? fallback : codec.read(raw) ?? fallback) as Ref<T>;
  watch(
    value,
    (v) => {
      const out = codec.write(v);
      if (out === null) localStorage.removeItem(key);
      else localStorage.setItem(key, out);
    },
    { deep: true },
  );
  return value;
}
