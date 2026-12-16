/** Reka keeps "" for "nothing chosen", so an option with the value "" goes by this key. */
export const NONE = "\u0000none";
export const toKey = (v: string) => (v === "" ? NONE : v);
export const fromKey = (k: unknown) => (k === NONE ? "" : String(k));
