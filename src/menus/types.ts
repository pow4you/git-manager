export interface MenuItem {
  label: string;
  /** The git command it runs, shown on hover. */
  command?: string;
  run: () => void;
  danger?: boolean;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
  /** One choice of several: shown with a check when true. */
  checked?: boolean;
}
export type MenuEntry = MenuItem | "separator";

/** Drops separators at the ends and doubled ones left by items that were not added. */
export function tidy(items: MenuEntry[]): MenuEntry[] {
  return items.filter(
    (item, i) => item !== "separator" || (i > 0 && i < items.length - 1 && items[i - 1] !== "separator"),
  );
}
