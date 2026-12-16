<script setup lang="ts">
// Box: the items of a context menu or of one of its submenus. ↑ and ↓ move between items, ← and
// → between an item's chips; → opens a submenu and ← goes back out of it. A submenu also opens
// when the mouse rests on its item.
import { computed, nextTick, ref } from "vue";
import type { MenuEntry, MenuItem } from "@/menus/types";
import { useMenuStore } from "@/stores/menu";
import MenuRow from "./MenuRow.vue";

const props = defineProps<{ items: MenuEntry[]; sub?: boolean }>();
const emit = defineEmits<{ back: [] }>();
const menu = useMenuStore();

const el = ref<HTMLElement | null>(null);
const openSub = ref<number | null>(null);
/** The items without separators, in the order of the rows. */
const entries = computed(() => props.items.filter((x): x is MenuItem => x !== "separator"));
/** Some item has an icon or is a choice, so every item keeps room for one. */
const lead = computed(() => entries.value.some((i) => i.icon !== undefined || i.checked !== undefined));

function rows() {
  return [...(el.value?.querySelectorAll<HTMLElement>(":scope > li.row") ?? [])];
}
function firstButton(row: Element) {
  return row.querySelector<HTMLButtonElement>(":scope > .main:not(:disabled), :scope > .chips > .chip:not(:disabled)");
}

async function openAt(i: number, focus: boolean) {
  openSub.value = i;
  if (!focus) return;
  await nextTick();
  rows()[i]?.querySelector<HTMLButtonElement>(".side button:not(:disabled)")?.focus();
}

function activate(i: number) {
  const item = entries.value[i];
  if (item.submenu) return void openAt(i, true);
  const v = item.variants ? menu.defaultVariant(item) : undefined;
  if (v) return menu.runVariant(item, v);
  menu.close();
  item.run?.();
}

function focusFirst() {
  for (const r of rows()) {
    const b = firstButton(r);
    if (b) return b.focus();
  }
}

function onKey(e: KeyboardEvent) {
  const active = document.activeElement as HTMLElement | null;
  const row = active?.closest("li.row");
  if (!row || row.parentElement !== el.value) return;
  const all = rows();
  const index = all.indexOf(row as HTMLElement);
  const buttons = [...row.querySelectorAll<HTMLButtonElement>(":scope > .main, :scope > .chips > .chip")].filter(
    (b) => !b.disabled,
  );
  const at = buttons.indexOf(active as HTMLButtonElement);
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const step = e.key === "ArrowDown" ? 1 : all.length - 1;
    for (let n = 1; n <= all.length; n++) {
      const b = firstButton(all[(index + step * n) % all.length]);
      if (b) {
        b.focus();
        break;
      }
    }
  } else if (e.key === "ArrowRight") {
    if (entries.value[index]?.submenu) void openAt(index, true);
    else buttons[Math.min(at + 1, buttons.length - 1)]?.focus();
  } else if (e.key === "ArrowLeft") {
    if (at > 0) buttons[at - 1].focus();
    else if (props.sub) emit("back");
    else return;
  } else return;
  e.preventDefault();
  e.stopPropagation();
}

async function back(i: number) {
  openSub.value = null;
  await nextTick();
  const r = rows()[i];
  if (r) firstButton(r)?.focus();
}

defineExpose({ focusFirst });
</script>

<template>
  <ul ref="el" class="menu-list" role="menu" @keydown="onKey">
    <template v-for="(item, i) in items" :key="i">
      <li v-if="item === 'separator'" class="separator" role="separator" />
      <MenuRow
        v-else
        :item="item"
        :lead="lead"
        :open="openSub === entries.indexOf(item)"
        @activate="activate(entries.indexOf(item))"
        @hover="openSub = item.submenu ? entries.indexOf(item) : null"
      >
        <MenuList v-if="item.submenu" :items="item.submenu" sub @back="back(entries.indexOf(item))" />
      </MenuRow>
    </template>
  </ul>
</template>

<style scoped>
.menu-list {
  display: flex;
  flex-direction: column;
  margin: 0;
  padding: 0;
  list-style: none;
}

.separator {
  height: 0.0625rem;
  margin: var(--s5) var(--s5);
  background: var(--border);
}
</style>
