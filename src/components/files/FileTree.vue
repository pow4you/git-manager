<script setup lang="ts">
// Box: one file tree for every file list: Changes, the commit detail and the work tree detail.
// Collapsed folders are remembered per `stateKey`. Up and Down move between files.
import { computed, nextTick, provide, reactive, ref, watch } from "vue";
import type { TreeFile } from "@/fileTree";
import { checkOf, treeRows } from "@/fileTree";
import { useFileTreeStore } from "@/stores/fileTree";
import FileRow from "./row/FileRow.vue";
import FolderRow from "./row/FolderRow.vue";
import { TREE } from "./treeContext";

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

const store = useFileTreeStore();
watch(() => props.stateKey, store.load, { immediate: true });

const rows = computed(() => treeRows(props.files, store.of(props.stateKey)));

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

watch(
  () => props.selected,
  async (path) => {
    await nextTick();
    if (path) el.value?.querySelector(`[data-path="${CSS.escape(path)}"]`)?.scrollIntoView({ block: "nearest" });
  },
);
</script>

<template>
  <ul ref="el" class="tree" tabindex="0" role="tree" @keydown="onKey">
    <template v-for="row in rows" :key="row.kind + row.key">
      <FolderRow v-if="row.kind === 'folder'" :row="row" />
      <FileRow v-else :row="row" />
    </template>
  </ul>
</template>

<style scoped>
.tree {
  list-style: none;
  margin: 0;
  padding: var(--s2) 0;
  overflow: auto;
  outline: none;
}

.tree:focus-visible :deep(.tree-item.active) {
  outline: 0.0625rem solid var(--accent);
  outline-offset: -0.0625rem;
}
</style>
