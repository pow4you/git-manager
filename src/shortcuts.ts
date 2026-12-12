// The app's keyboard shortcuts, in one place. M20 has the branch picker, search everything and
// graph search; M23 adds the rest. A shortcut with Ctrl (Cmd on a Mac) works in text
// fields too, since it types nothing there.
import { onBeforeUnmount, onMounted } from "vue";

const KEYMAP = {
  branchPicker: "b",
  search: "p",
  graphSearch: "f",
} as const;

export type ShortcutId = keyof typeof KEYMAP;

const mac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** As shown next to an action: "Ctrl+B", or "⌘B" on a Mac. */
export function shortcutLabel(id: ShortcutId): string {
  const key = KEYMAP[id].toUpperCase();
  return mac ? `⌘${key}` : `Ctrl+${key}`;
}

function matches(e: KeyboardEvent, id: ShortcutId): boolean {
  const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  return mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === KEYMAP[id];
}

/** Runs the handlers while the calling component is mounted. */
export function useShortcuts(handlers: Partial<Record<ShortcutId, () => void>>) {
  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing) return;
    for (const [id, run] of Object.entries(handlers) as [ShortcutId, () => void][]) {
      if (!matches(e, id)) continue;
      e.preventDefault();
      run();
      return;
    }
  }
  onMounted(() => window.addEventListener("keydown", onKey));
  onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
}
