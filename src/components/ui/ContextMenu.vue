<script setup lang="ts">
// Box: the one context menu for every right-click (commits, the uncommitted-changes row, stashes,
// branches). Each item has a line icon, and may have variant chips or a submenu; its tooltip says
// in plain words what it does and the git command it runs, or why it is disabled. Floating UI keeps
// it on screen: it opens at the pointer, upwards near the bottom edge and leftwards near the right
// one. Closes on Escape, a click outside, or when the window loses focus.
import { computePosition, flip, shift } from "@floating-ui/dom";
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import type { MenuEntry } from "@/menus/types";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import MenuList from "./menu/MenuList.vue";

const props = defineProps<{ x: number; y: number; title?: string; items: MenuEntry[] }>();
const emit = defineEmits<{ close: [] }>();

const el = ref<HTMLElement | null>(null);
const list = ref<InstanceType<typeof MenuList> | null>(null);
const pos = ref({ left: props.x, top: props.y, up: false });

/** The pointer, as the point the menu opens from. */
const pointer = {
  getBoundingClientRect: () => ({ x: props.x, y: props.y, left: props.x, right: props.x, top: props.y, bottom: props.y, width: 0, height: 0 }),
};

onMounted(async () => {
  await nextTick();
  if (el.value) {
    const { x, y, placement } = await computePosition(pointer, el.value, {
      strategy: "fixed",
      placement: "bottom-start",
      middleware: [flip({ padding: 4 }), shift({ padding: 4, crossAxis: true })],
    });
    pos.value = { left: x, top: y, up: placement.startsWith("top") };
  }
  list.value?.focusFirst();
  window.addEventListener("mousedown", onOutside, true);
  window.addEventListener("blur", close);
  window.addEventListener("resize", close);
});
onBeforeUnmount(() => {
  window.removeEventListener("mousedown", onOutside, true);
  window.removeEventListener("blur", close);
  window.removeEventListener("resize", close);
});

function close() {
  emit("close");
}
function onOutside(e: MouseEvent) {
  if (!el.value?.contains(e.target as Node)) close();
}
useEscapeLayer(close);
</script>

<template>
  <div
    ref="el"
    class="context-menu fixed z-40 flex flex-col min-w-[15rem] max-w-[min(26rem,96vw)] p-5 bg-bg text-fg border border-border rounded-8 shadow-pop animate-drop"
    :class="pos.up ? 'origin-bottom-left' : 'origin-top-left'"
    :style="{ left: `${pos.left}px`, top: `${pos.top}px` }"
    @contextmenu.prevent
  >
    <div v-if="title" class="py-5 px-8 text-10 text-muted truncate">{{ title }}</div>
    <MenuList v-if="items.length" ref="list" :items="items" />
    <div v-else class="py-5 px-8 text-muted">{{ t("menus.empty") }}</div>
  </div>
</template>
