<script setup lang="ts">
// One context menu for branches and commits. Each item shows the git command it runs on hover;
// a disabled item says why in its tooltip.
import { CheckIcon } from "lucide-vue-next";
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import type { MenuEntry } from "@/menus/types";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";

const props = defineProps<{ x: number; y: number; title?: string; items: MenuEntry[] }>();
const emit = defineEmits<{ close: [] }>();

const el = ref<HTMLElement | null>(null);
/** Some item is a choice, so every item keeps room for the check. */
const choices = computed(() => props.items.some((i) => i !== "separator" && i.checked !== undefined));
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
      <li v-else class="item">
        <button
          :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
          :aria-checked="item.checked"
          :class="{ destructive: item.danger }"
          :disabled="!!item.disabled"
          :title="typeof item.disabled === 'string' ? item.disabled : item.command"
          @click="pick(item.run)"
        >
          <span v-if="choices" class="check"><CheckIcon v-if="item.checked" :size="13" aria-hidden="true" /></span>
          {{ item.label }}
        </button>
      </li>
    </template>
    <li v-if="!items.length" class="muted empty">{{ t("menus.empty") }}</li>
  </ul>
</template>

<style scoped>
.context-menu {
  position: fixed;
  z-index: 40;
  display: flex;
  flex-direction: column;
  min-width: 13.75rem;
  max-width: min(22.5rem, 96vw);
  margin: 0;
  padding: 0.25rem;
  list-style: none;
  background: var(--bg);
  color: var(--text);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
}

.item {
  display: flex;
}

button {
  flex: 1 1 auto;
  min-width: 0;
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

.check {
  display: inline-flex;
  width: 1rem;
  vertical-align: -0.125rem;
  color: var(--accent);
}

.separator {
  height: 0.0625rem;
  margin: 0.25rem 0.375rem;
  background: var(--border);
}

.menu-title {
  padding: 0.25rem 0.5rem;
  font-size: 0.6875rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.empty {
  padding: 0.25rem 0.5rem;
}
</style>
