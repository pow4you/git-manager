<script setup lang="ts">
// Box: a button (slot "button", which opens and closes it) and, while open, a panel below it
// (default slot: one element, which takes the panel's look; it is on the page's colours again even
// in the toolbar). Behaviour is Reka UI's Popover: it stays on screen, the focus moves into the panel
// and back to the button when it closes, and a click outside closes it, except in a context menu
// opened from inside. Escape goes through our layer stack (src/layers.ts). Whatever is inside
// reaches toggle and close through useDropdown(); `v-model:open` lets a store open it.
import { PopoverContent, PopoverRoot, PopoverTrigger } from "reka-ui";
import { provide } from "vue";
import { useEscapeLayer } from "@/layers";
import { DROPDOWN } from "./dropdown";

defineOptions({ inheritAttrs: false });
const open = defineModel<boolean>("open", { default: false });

const close = () => (open.value = false);
provide(DROPDOWN, { open, toggle: () => (open.value = !open.value), close });
useEscapeLayer(close, () => open.value);

/** A click or the focus in a context menu opened from inside (the picker's › or gear) is not outside. */
function onOutside(e: Event) {
  if ((e.target as Element | null)?.closest?.(".context-menu")) e.preventDefault();
}
</script>

<template>
  <PopoverRoot v-model:open="open">
    <div class="relative" v-bind="$attrs">
      <PopoverTrigger as-child><slot name="button" /></PopoverTrigger>
      <PopoverContent
        as-child
        side="bottom"
        align="start"
        :side-offset="4"
        :collision-padding="4"
        data-surface="page"
        @interact-outside="onOutside"
        @escape-key-down="(e: KeyboardEvent) => e.preventDefault()"
      >
        <slot />
      </PopoverContent>
    </div>
  </PopoverRoot>
</template>
