import type { InjectionKey, Ref } from "vue";
import { inject } from "vue";

export interface DropdownControl {
  open: Ref<boolean>;
  toggle: () => void;
  close: () => void;
}

export const DROPDOWN: InjectionKey<DropdownControl> = Symbol("dropdown");

/** The dropdown this component is inside, if any: its button toggles it, its items close it. */
export function useDropdown(): DropdownControl | null {
  return inject(DROPDOWN, null);
}
