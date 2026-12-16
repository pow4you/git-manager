<script setup lang="ts">
// Box: the one context menu for every right-click (commits, the uncommitted-changes row, stashes,
// branches). Each item has a line icon, and may have variant chips or a submenu; its tooltip says
// in plain words what it does and the git command it runs, or why it is disabled. Stays on
// screen, and closes on Escape, a click outside, or when the window loses focus.
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import type { MenuEntry } from "@/menus/types";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import MenuList from "./menu/MenuList.vue";

const props = defineProps<{ x: number; y: number; title?: string; items: MenuEntry[] }>();
const emit = defineEmits<{ close: [] }>();

const el = ref<HTMLElement | null>(null);
const list = ref<InstanceType<typeof MenuList> | null>(null);
const pos = ref({ left: props.x, top: props.y });

onMounted(async () => {
  await nextTick();
  const box = el.value?.getBoundingClientRect();
  if (box) {
    // Keep the whole menu on screen; open upwards near the bottom edge.
    const left = Math.max(4, Math.min(props.x, window.innerWidth - box.width - 4));
    const top = props.y + box.height > window.innerHeight - 4 ? Math.max(4, props.y - box.height) : props.y;
    pos.value = { left, top };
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
    class="menu context-menu"
    :class="{ flip: pos.left > 0 && pos.left + 560 > (el?.ownerDocument.defaultView?.innerWidth ?? 9999) }"
    :style="{ left: `${pos.left}px`, top: `${pos.top}px` }"
    @contextmenu.prevent
  >
    <div v-if="title" class="menu-title muted">{{ title }}</div>
    <MenuList v-if="items.length" ref="list" :items="items" />
    <div v-else class="muted empty">{{ t("menus.empty") }}</div>
  </div>
</template>

<style scoped>
.context-menu {
  position: fixed;
  z-index: 40;
  display: flex;
  flex-direction: column;
  min-width: 15rem;
  max-width: min(26rem, 96vw);
  padding: var(--s5);
  background: var(--bg);
  color: var(--text);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
}

/* Near the right edge, submenus open to the left. */
.context-menu.flip :deep(.side) {
  left: auto;
  right: 100%;
}

.menu-title {
  padding: var(--s5) var(--s8);
  font-size: var(--fs-xs);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.empty {
  padding: var(--s5) var(--s8);
}
</style>
