<script setup lang="ts">
// Box: the branch picker (Ctrl+B): a search field and the gear, then the picker store's rows.
// Up and Down move, Enter picks, → opens the branch menu (or a folder), ← folds a folder.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { usePickerStore } from "@/stores/picker";
import FilterInput from "@/components/ui/FilterInput.vue";
import PickerOptionsButton from "./PickerOptionsButton.vue";
import PickerActionRow from "./rows/PickerActionRow.vue";
import PickerBranchRow from "./rows/PickerBranchRow.vue";
import PickerFolderRow from "./rows/PickerFolderRow.vue";
import PickerGroupRow from "./rows/PickerGroupRow.vue";
import PickerTagRow from "./rows/PickerTagRow.vue";

const picker = usePickerStore();
const menu = useMenuStore();
const root = ref<HTMLElement | null>(null);
const list = ref<HTMLElement | null>(null);

// A menu opened from here (› or the gear) takes the keyboard; when it closes, typing goes on.
watch(
  () => menu.current,
  (m) => m || void nextTick(() => root.value?.querySelector("input")?.focus()),
);

// Keep the highlighted row in view.
watch(
  () => picker.active?.key,
  () => void nextTick(() => list.value?.querySelector(".row.highlighted")?.scrollIntoView({ block: "nearest" })),
);

function onKey(e: KeyboardEvent) {
  const input = e.target as HTMLInputElement;
  const row = picker.active;
  const atEnd = input.selectionStart === input.value.length;
  if (e.key === "ArrowDown") picker.move(1);
  else if (e.key === "ArrowUp") picker.move(-1);
  else if (e.key === "Enter" && row) picker.pick(row);
  else if (e.key === "ArrowRight" && atEnd && row?.kind === "folder" && !row.open) picker.toggleFold(row.key);
  else if (e.key === "ArrowLeft" && input.selectionStart === 0 && row?.kind === "folder" && row.open) picker.toggleFold(row.key);
  else if (e.key === "ArrowRight" && atEnd && row?.kind === "branch") {
    const box = list.value?.querySelector(".row.highlighted")?.getBoundingClientRect();
    if (box) picker.openBranchMenu(row.b, box.right + 4, box.top);
  } else return;
  e.preventDefault();
}
</script>

<template>
  <div ref="root" class="menu">
    <div class="picker-head">
      <FilterInput
        :model-value="picker.query"
        class="filter"
        :placeholder="t('toolbar.branch.filter')"
        @update:model-value="picker.setQuery"
        @keydown="onKey"
      />
      <PickerOptionsButton />
    </div>
    <div ref="list" class="list" role="listbox">
      <template v-for="row in picker.rows" :key="row.key">
        <PickerGroupRow
          v-if="row.kind === 'group'"
          :label="row.label"
          :count="row.count"
          :open="row.open"
          @click="picker.toggleFold(row.key)" />
        <PickerActionRow
          v-else-if="row.kind === 'action'"
          :action="row.action"
          :positions="row.positions"
          :active="row === picker.active"
          @click="picker.pick(row)"
        />
        <PickerFolderRow
          v-else-if="row.kind === 'folder'"
          :label="row.label"
          :path="row.path"
          :count="row.count"
          :depth="row.depth + 1"
          :open="row.open"
          :active="row === picker.active"
          @click="picker.pick(row)"
        />
        <PickerBranchRow
          v-else-if="row.kind === 'branch'"
          :b="row.b"
          :text="row.text"
          :dim="row.dim"
          :depth="row.depth + 1"
          :positions="row.positions"
          :active="row === picker.active"
          @click="picker.pick(row)"
        />
        <PickerTagRow
          v-else
          :tag="row.tag"
          :depth="1"
          :positions="row.positions"
          :active="row === picker.active"
          @click="picker.pick(row)"
        />
      </template>
      <div v-if="!picker.rows.length" class="none">{{ t("toolbar.branch.noMatch") }}</div>
    </div>
  </div>
</template>

<style scoped>
.menu {
  position: absolute;
  top: calc(100% + 0.25rem);
  left: 0.5rem;
  z-index: 20;
  display: flex;
  flex-direction: column;
  width: min(28rem, 96vw);
  max-height: 70vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
  padding: var(--s5);
}

.picker-head {
  display: flex;
  gap: var(--s5);
  margin: var(--s2) var(--s2) var(--s5);
}

.filter {
  flex: 1 1 auto;
  min-width: 0;
}

.list {
  min-height: 0;
  overflow: auto;
}

.none {
  padding: var(--s5) var(--s8);
  color: var(--text-muted);
}
</style>
