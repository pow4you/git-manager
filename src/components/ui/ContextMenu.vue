<script lang="ts">
/** Whether the last input was a key rather than the pointer: a menu opened from the keyboard gets
 *  the focus on its first item, wherever the focus was (the search palette may be gone by then). */
let keyboard = false;
document.addEventListener("keydown", () => (keyboard = true), true);
document.addEventListener("pointerdown", () => (keyboard = false), true);
</script>

<script setup lang="ts">
// Box: the one context menu for every right-click (commits, the uncommitted-changes row, stashes,
// branches) and every "..." button. Each item has a line icon, and may have variant chips or a
// submenu; its tooltip says in plain words what it does and the git command it runs, or why it is
// disabled. Behaviour is Reka UI's menu: it opens at the pointer and stays on screen, ↑ ↓ and typing
// move between items, submenus open on hover and stay open on the way to them. Escape goes through
// our layer stack (src/layers.ts) and puts the focus back where it was; a click outside, or the
// window losing focus, closes it too.
import { DropdownMenuContent, DropdownMenuRoot } from "reka-ui";
import { onBeforeUnmount, onMounted } from "vue";
import type { MenuEntry } from "@/menus/types";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import MenuList from "./menu/MenuList.vue";

const props = defineProps<{ x: number; y: number; title?: string; items: MenuEntry[]; narrow?: boolean }>();
const emit = defineEmits<{ close: [] }>();

/** The pointer, as the point the menu opens from. */
const pointer = {
  getBoundingClientRect: () => DOMRect.fromRect({ x: props.x, y: props.y, width: 0, height: 0 }),
};
/** What had the focus: Escape goes back to it. */
const opener = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
const fromKeyboard = keyboard;

function close() {
  emit("close");
}
useEscapeLayer(() => {
  close();
  if (opener?.isConnected) opener.focus({ preventScroll: true });
});

function onOpen(e: Event) {
  if (!fromKeyboard) return;
  e.preventDefault();
  const content = e.target as HTMLElement;
  content.focus({ preventScroll: true });
  // A frame later, so a dialog that opened the menu (the search palette) has let go of the focus.
  requestAnimationFrame(() => content.querySelector<HTMLElement>("[role^=menuitem]:not([data-disabled])")?.focus());
}

onMounted(() => {
  window.addEventListener("blur", close);
  window.addEventListener("resize", close);
});
onBeforeUnmount(() => {
  window.removeEventListener("blur", close);
  window.removeEventListener("resize", close);
});
</script>

<template>
  <DropdownMenuRoot :open="true" :modal="false" @update:open="(open) => !open && close()">
    <DropdownMenuContent
      class="context-menu z-40 flex flex-col max-w-[min(26rem,96vw)] p-5 bg-bg text-fg border border-border rounded-8 shadow-pop outline-none animate-drop origin-(--reka-dropdown-menu-content-transform-origin)"
      :class="narrow ? 'min-w-[9rem]' : 'min-w-[15rem]'"
      :reference="pointer"
      side="bottom"
      align="start"
      :collision-padding="4"
      sticky="always"
      prioritize-position
      :aria-label="title"
      @open-auto-focus="onOpen"
      @close-auto-focus="(e: Event) => e.preventDefault()"
      @escape-key-down="(e: KeyboardEvent) => e.preventDefault()"
      @contextmenu.prevent
    >
      <div v-if="title" class="py-5 px-8 text-10 text-muted truncate">{{ title }}</div>
      <MenuList v-if="items.length" :items="items" />
      <div v-else class="py-5 px-8 text-muted">{{ t("menus.empty") }}</div>
    </DropdownMenuContent>
  </DropdownMenuRoot>
</template>
