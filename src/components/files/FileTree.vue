<script setup lang="ts">
// Box: one file tree for every file list: Changes, the commit detail and the work tree detail.
// Collapsed folders are remembered per `stateKey`. Up and Down move between files.
// A long list shows a page of rows at a time; the next loads when its end scrolls into view.
import { computed, nextTick, onMounted, provide, reactive, ref, watch } from "vue";
import type { TreeFile } from "@/fileTree";
import { checkOf, treeRows } from "@/fileTree";
import FileRow from "./row/FileRow.vue";
import FolderRow from "./row/FolderRow.vue";
import MoreRows from "./row/MoreRows.vue";
import { TREE } from "./treeContext";
import { useChangesVM } from "@/viewmodels/changes";

const props = defineProps<{
  files: TreeFile[];
  selected: string | null;
  /** Remembers collapsed folders, e.g. `changes:<repo>`. */
  stateKey: string;
  checkable?: boolean;
  openable?: boolean;
  busy?: boolean;
}>();
const emit = defineEmits<{
  select: [path: string];
  toggle: [files: TreeFile[], stage: boolean];
  open: [path: string];
}>();

const store = useChangesVM().tree;
watch(() => props.stateKey, store.load, { immediate: true });

const rows = computed(() => treeRows(props.files, store.of(props.stateKey)));

/** Rows on a page: enough to fill any window, few enough to draw at once. */
const PAGE = 200;
const limit = ref(PAGE);
const shown = computed(() => (rows.value.length > limit.value ? rows.value.slice(0, limit.value) : rows.value));
watch(() => props.stateKey, () => (limit.value = PAGE));

provide(
  TREE,
  reactive({
    selected: computed(() => props.selected),
    checkable: computed(() => props.checkable),
    openable: computed(() => props.openable),
    busy: computed(() => props.busy),
    collapsed: computed(() => store.of(props.stateKey)),
    select: (path: string) => emit("select", path),
    toggle: (files: TreeFile[]) => emit("toggle", files, checkOf(files) !== "all"),
    open: (path: string) => emit("open", path),
    toggleFolder: (path: string) => store.toggle(props.stateKey, path),
  }),
);

// ----- keyboard: Up and Down move between files -----

const el = ref<HTMLElement | null>(null);
const fileKeys = computed(() => rows.value.filter((r) => r.kind === "file").map((r) => r.key));

function onKey(e: KeyboardEvent) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  e.preventDefault();
  const list = fileKeys.value;
  if (!list.length) return;
  const i = list.indexOf(props.selected ?? "");
  const step = e.key === "ArrowDown" ? 1 : -1;
  emit("select", list[Math.min(list.length - 1, Math.max(0, i < 0 ? 0 : i + step))]);
}

async function reveal(path: string | null) {
  if (!path) return;
  // The file may be further down than what is shown.
  const at = rows.value.findIndex((r) => r.kind === "file" && r.key === path);
  if (at >= limit.value) limit.value = at + PAGE;
  await nextTick();
  el.value?.querySelector(`[data-path="${CSS.escape(path)}"]`)?.scrollIntoView({ block: "nearest" });
}
watch(() => props.selected, reveal);
onMounted(() => reveal(props.selected));
</script>

<template>
  <ul ref="el" class="tree group/tree list-none m-0 py-2 px-0 overflow-auto outline-none" tabindex="0" role="tree" @keydown="onKey">
    <template v-for="row in shown" :key="row.kind + row.key">
      <FolderRow v-if="row.kind === 'folder'" :row="row" />
      <FileRow v-else :row="row" />
    </template>
    <MoreRows v-if="rows.length > shown.length" :left="rows.length - shown.length" @more="limit += PAGE" />
  </ul>
</template>

