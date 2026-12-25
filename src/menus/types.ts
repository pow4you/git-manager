import type { Component } from "vue";

/** One way to run a menu item, as a chip on its right (Reset: Soft, Mixed, Hard). */
export interface MenuVariant {
  label: string;
  /** The git command it runs, in the tooltip. */
  command?: string;
  /** What it does in plain words, in the tooltip. */
  hint?: string;
  /** Does not apply here, with the reason as tooltip. */
  disabled?: string | false;
  icon?: Component;
  /** The default until another variant is used. */
  preferred?: boolean;
  run: () => void;
}

export interface MenuItem {
  label: string;
  /** A Lucide line icon; one icon per action, the same wherever the action appears. */
  icon?: Component;
  /** The git command it runs, in the tooltip. */
  command?: string;
  /** What it does in plain words, in the tooltip. */
  hint?: string;
  /** Needed unless the item has variants or a submenu. */
  run?: () => void;
  danger?: boolean;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
  /** One choice of several: shown with a check when true. */
  checked?: boolean;
  /** Chips on the right; the label runs the default one: the last used, else the first. */
  variants?: MenuVariant[];
  /** Names the item for remembering its last variant, per repository. */
  id?: string;
  /** A list that opens to the side (Check out ›). */
  submenu?: MenuEntry[];
  /** Its submenu only gathers items that say enough alone, so search leaves its name out. */
  gathers?: boolean;
}
export type MenuEntry = MenuItem | "separator";

/** Drops separators at the ends and doubled ones left by items that were not added. */
export function tidy(items: MenuEntry[]): MenuEntry[] {
  return items.filter(
    (item, i) => item !== "separator" || (i > 0 && i < items.length - 1 && items[i - 1] !== "separator"),
  );
}

/** A submenu, tidied: nothing without items, a lone item that says enough by itself instead of a list
 * of one, and greyed out when none of them applies. */
export function sub(icon: Component, label: string, items: MenuEntry[], more: Partial<MenuItem> = {}): MenuEntry[] {
  const submenu = tidy(items);
  const real = submenu.filter((i): i is MenuItem => i !== "separator");
  if (real.length < 2 && (more.gathers || !real.length)) return real;
  const disabled = real.every((i) => i.disabled) && real[0].disabled;
  return [{ icon, label, submenu, disabled, ...more }];
}

/** Items that first do something else, such as closing the picker they were opened from. */
export const after = (first: (() => void) | undefined, items: MenuEntry[]): MenuEntry[] =>
  first ? wrapRuns(items, (run) => () => (first(), run())) : items;

/** The chips of an item as items of their own, for a menu that is only about it. */
export const asItems = (item: MenuItem): MenuItem[] =>
  (item.variants ?? []).map((v) => ({
    icon: v.icon ?? item.icon,
    label: v.label,
    command: v.command,
    hint: v.hint,
    disabled: item.disabled || v.disabled,
    run: v.run,
  }));

/** The tooltip of an item or chip: why it is disabled, else what it does and its command. */
export function tooltip(x: { hint?: string; command?: string; disabled?: string | false }): string | undefined {
  if (typeof x.disabled === "string") return x.disabled;
  return [x.hint, x.command].filter(Boolean).join("\n") || undefined;
}

/** The same menu with every action wrapped, for example to close a picker first. */
export function wrapRuns(items: MenuEntry[], wrap: (run: () => void) => () => void): MenuEntry[] {
  return items.map((i) =>
    i === "separator"
      ? i
      : {
          ...i,
          run: i.run && wrap(i.run),
          variants: i.variants?.map((v) => ({ ...v, run: wrap(v.run) })),
          submenu: i.submenu && wrapRuns(i.submenu, wrap),
        },
  );
}

/** One runnable entry of a menu, for search: each variant and submenu item is its own. */
export interface FlatAction {
  label: string;
  command?: string;
  hint?: string;
  icon?: Component;
  run: () => void;
}

/** Every action of a menu that applies, "Reset main to this commit: Hard" for a variant. */
export function flatten(items: MenuEntry[], prefix = ""): FlatAction[] {
  const out: FlatAction[] = [];
  for (const i of items) {
    if (i === "separator" || i.disabled) continue;
    const label = prefix ? `${prefix}: ${i.label}` : i.label;
    if (i.submenu) out.push(...flatten(i.submenu, i.gathers ? prefix : label));
    else if (i.variants)
      for (const v of i.variants) {
        if (!v.disabled) out.push({ label: `${label}: ${v.label}`, command: v.command, hint: v.hint, icon: i.icon, run: v.run });
      }
    else if (i.run) out.push({ label, command: i.command, hint: i.hint, icon: i.icon, run: i.run });
  }
  return out;
}
