<script setup lang="ts">
// Box: the branch picker (Ctrl+B): a search field and the gear, then the picker store's rows:
// group headers (Recent, Local, a remote, Tags), actions (Fetch, Pull, Push, Commit, New branch),
// folders, branches and tags. Up and Down move, Enter picks, → opens the branch menu (or a
// folder), ← folds a folder.
import { SettingsIcon, TagIcon } from "@lucide/vue";
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import Button from "@/components/ui/Button.vue";
import FilterInput from "@/components/ui/FilterInput.vue";
import ItemCount from "@/components/ui/ItemCount.vue";
import MatchText from "@/components/ui/MatchText.vue";
import FolderLabel from "@/components/ui/tree/FolderLabel.vue";
import TreeItem from "@/components/ui/tree/TreeItem.vue";
import PickerBranchRow from "./rows/PickerBranchRow.vue";
import PickerRow from "./rows/PickerRow.vue";
import { useBranchesVM } from "@/viewmodels/branches";
import { relativeTime } from "@/format";

const picker = useBranchesVM().picker;
const menu = useMenuStore();
const root = ref<HTMLElement | null>(null);
const list = ref<HTMLElement | null>(null);

const highlighted = () => list.value?.querySelector("[aria-selected=true]");

// A menu opened from here (› or the gear) takes the keyboard; when it closes, typing goes on.
watch(
  () => menu.current,
  (m) => m || void nextTick(() => root.value?.querySelector("input")?.focus()),
);

// Keep the highlighted row in view.
watch(
  () => picker.active?.key,
  () => void nextTick(() => highlighted()?.scrollIntoView({ block: "nearest" })),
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
    const box = highlighted()?.getBoundingClientRect();
    if (box) picker.openBranchMenu(row.b, box.right + 4, box.top);
  } else return;
  e.preventDefault();
}

/** The gear: Group by folder, Show recent, Show tags. */
function openOptions(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  picker.openOptionsMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <div
    ref="root"
    class="menu animate-drop origin-(--reka-popover-content-transform-origin) z-20 flex flex-col w-[min(28rem,96vw)] max-h-[70vh] p-5 bg-bg border border-border rounded-8 shadow-pop"
  >
    <div class="flex gap-5 mt-2 mx-2 mb-5">
      <FilterInput
        autofocus
        :model-value="picker.query"
        class="flex-auto min-w-0"
        :placeholder="t('toolbar.branch.filter')"
        @update:model-value="picker.setQuery"
        @keydown="onKey"
      />
      <Button
        variant="quiet"
        icon
        class="gear w-[1.75rem] text-muted hover:text-fg"
        :title="t('toolbar.branch.options.title')"
        :aria-label="t('toolbar.branch.options.title')"
        @click="openOptions"
      >
        <SettingsIcon :size="14" aria-hidden="true" />
      </Button>
    </div>
    <div ref="list" class="min-h-0 overflow-auto" role="listbox">
      <template v-for="row in picker.rows" :key="row.key">
        <!-- A group header sits one level above its branches, so their guide line hangs from its chevron. -->
        <TreeItem
          v-if="row.kind === 'group'"
          class="mt-5 pl-8 pr-5 rounded-[0.25rem] text-10 font-semibold uppercase tracking-[0.04em] text-muted hover:text-fg"
          :open="row.open"
          role="button"
          :aria-expanded="row.open"
          @click="picker.toggleFold(row.key)"
        >
          <span>{{ row.label }}</span>
          <ItemCount :count="row.count" />
        </TreeItem>
        <!-- An action: its name and shortcut; the git command, or why it is unavailable, as the tooltip. -->
        <PickerRow
          v-else-if="row.kind === 'action'"
          :active="row === picker.active"
          :class="row.action.disabled && 'text-muted'"
          :title="typeof row.action.disabled === 'string' ? row.action.disabled : row.action.command"
          @click="picker.pick(row)"
        >
          <component :is="row.action.icon" class="flex-none text-muted" :size="14" aria-hidden="true" />
          <MatchText :text="row.action.label" :positions="row.positions" />
          <kbd v-if="row.action.shortcut" class="ml-auto font-[family-name:inherit] text-10 text-muted">{{ row.action.shortcut }}</kbd>
        </PickerRow>
        <!-- A folder of branches (`feat` for `feat/search`): a click folds it. -->
        <PickerRow
          v-else-if="row.kind === 'folder'"
          :depth="row.depth + 1"
          :open="row.open"
          :active="row === picker.active"
          :title="row.path"
          :aria-expanded="row.open"
          @click="picker.pick(row)"
        >
          <FolderLabel :open="row.open">{{ row.label }}</FolderLabel>
          <ItemCount :count="row.count" />
        </PickerRow>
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
        <!-- A tag: its name and age. Picking it checks it out without a branch. -->
        <PickerRow
          v-else
          :depth="1"
          :active="row === picker.active"
          :title="`git switch --detach ${row.tag.name}`"
          @click="picker.pick(row)"
          @contextmenu.prevent.stop="picker.openTagMenu(row.tag.name, $event.clientX, $event.clientY)"
        >
          <TagIcon class="flex-none w-fold text-muted" :size="13" aria-hidden="true" />
          <MatchText :text="row.tag.name" :positions="row.positions" />
          <span class="ml-auto pl-13 text-10 text-muted whitespace-nowrap">{{ relativeTime(row.tag.date) }}</span>
        </PickerRow>
      </template>
      <div v-if="!picker.rows.length" class="py-5 px-8 text-muted">{{ t("toolbar.branch.noMatch") }}</div>
    </div>
  </div>
</template>
