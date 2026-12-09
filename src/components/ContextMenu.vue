<script setup lang="ts">
// One context menu for branches and commits. Each item shows the git command it runs on hover;
// a disabled item says why in its tooltip.
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import type { MenuEntry } from "../menus";
import { useEscapeLayer } from "../layers";

const props = defineProps<{ x: number; y: number; title?: string; items: MenuEntry[] }>();
const emit = defineEmits<{ close: [] }>();

const el = ref<HTMLElement | null>(null);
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
  el.value?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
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

function pick(run: () => void) {
  close();
  run();
}

// Up and Down move between the enabled items.
function onKey(e: KeyboardEvent) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  e.preventDefault();
  const buttons = [...(el.value?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
  const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
  const next = buttons[(i + (e.key === "ArrowDown" ? 1 : buttons.length - 1)) % buttons.length];
  next?.focus();
}
</script>

<template>
  <ul
    ref="el"
    class="menu context-menu"
    role="menu"
    :style="{ left: `${pos.left}px`, top: `${pos.top}px` }"
    @keydown="onKey"
    @contextmenu.prevent
  >
    <li v-if="title" class="menu-title muted">{{ title }}</li>
    <template v-for="(item, i) in items" :key="i">
      <li v-if="item === 'separator'" class="separator" role="separator" />
      <li v-else>
        <button
          role="menuitem"
          :class="{ destructive: item.danger }"
          :disabled="!!item.disabled"
          :title="typeof item.disabled === 'string' ? item.disabled : item.command"
          @click="pick(item.run)"
        >
          {{ item.label }}
        </button>
      </li>
    </template>
    <li v-if="!items.length" class="muted empty">Nothing to do here.</li>
  </ul>
</template>

<style scoped>
.context-menu {
  position: fixed;
  z-index: 40;
  min-width: 220px;
  max-width: 360px;
  margin: 0;
  padding: 4px;
  list-style: none;
  background: var(--bg);
  color: var(--text);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
}

button {
  display: block;
  width: 100%;
  text-align: left;
  border-color: transparent;
  background: transparent;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

button:hover:not(:disabled),
button:focus-visible {
  background: var(--bg-hover);
  outline: none;
}

button.destructive:not(:disabled) {
  color: var(--danger);
}

.separator {
  height: 1px;
  margin: 4px 6px;
  background: var(--border);
}

.menu-title {
  padding: 4px 8px;
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.empty {
  padding: 4px 8px;
}
</style>
