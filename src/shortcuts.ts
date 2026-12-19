// The app's keyboard shortcuts, in one place (M20 brought the first three, M23 the rest). Keys
// follow WebStorm where it has the same action (Ctrl+K commit, Ctrl+Shift+K push, Ctrl+T pull).
// Every shortcut uses Ctrl (Cmd on a Mac), so it types nothing and works in text fields too.
// There is no rebinding: Settings lists them as they are.
import { onBeforeUnmount, onMounted } from "vue";

interface Key {
  /** `KeyboardEvent.key`, lower case. */
  key: string;
  /** Other keys that do the same: "+" for "=", which needs Shift on some layouts. */
  also?: readonly string[];
  /** Shift held; "any" ignores it. */
  shift?: boolean | "any";
  /** `KeyboardEvent.code`, for a key whose `key` changes with Shift (Shift+0 types ")" or "="). */
  code?: string;
}

const KEYMAP = {
  branchPicker: { key: "b" },
  search: { key: "p" },
  graphSearch: { key: "f" },
  sync: { key: "f", shift: true },
  pull: { key: "t" },
  push: { key: "k", shift: true },
  commit: { key: "k" },
  stash: { key: "s", shift: true },
  newBranch: { key: "b", shift: true },
  selectHead: { key: "0" },
  showChanges: { key: "1" },
  showHistory: { key: "2" },
  showQueue: { key: "3" },
  gitLog: { key: "l" },
  openInIde: { key: "o", shift: true },
  toggleDetail: { key: "j" },
  zoomIn: { key: "=", also: ["+"], shift: "any" },
  zoomOut: { key: "-", also: ["_"], shift: "any" },
  zoomReset: { key: "0", code: "Digit0", shift: true },
} as const satisfies Record<string, Key>;

export type ShortcutId = keyof typeof KEYMAP;

/** Every shortcut, in the order Settings lists them. */
export const SHORTCUT_IDS = Object.keys(KEYMAP) as ShortcutId[];

const mac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** As shown next to an action: "Ctrl+Shift+K", or "⇧⌘K" on a Mac. */
export function shortcutLabel(id: ShortcutId): string {
  const k: Key = KEYMAP[id];
  const key = k.key.toUpperCase();
  const shift = k.shift === true;
  if (mac) return `${shift ? "⇧" : ""}⌘${key}`;
  return `Ctrl+${shift ? "Shift+" : ""}${key}`;
}

/** The shortcut an event presses, if any. */
export function shortcutFor(
  e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey"> & { code?: string },
): ShortcutId | null {
  const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  if (!mod || e.altKey) return null;
  const key = e.key.toLowerCase();
  for (const id of SHORTCUT_IDS) {
    const k: Key = KEYMAP[id];
    const pressed = k.code ? e.code === k.code : k.key === key || !!k.also?.includes(key);
    if (pressed && (k.shift === "any" || !!k.shift === e.shiftKey)) return id;
  }
  return null;
}

/** Runs the handlers while the calling component is mounted. */
export function useShortcuts(handlers: Partial<Record<ShortcutId, () => void>>) {
  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing) return;
    const id = shortcutFor(e);
    const run = id && handlers[id];
    if (!run) return;
    e.preventDefault();
    run();
  }
  onMounted(() => window.addEventListener("keydown", onKey));
  onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
}
