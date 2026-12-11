<script setup lang="ts">
// One file tree for every file list: Changes and the commit detail.
// Folders with a single subfolder and no files are joined ("src/components"), folders show the sum
// of their files' line counts, and collapsed folders are remembered per view and repo.
import { ChevronRightIcon, FolderIcon, FolderOpenIcon, SquareArrowOutUpRightIcon } from "lucide-vue-next";
import { computed, nextTick, ref, watch } from "vue";
import type { LineCount } from "../api";
import { fileIcon } from "../fileIcons";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "../stores/settings";

const { ideName } = storeToRefs(useSettingsStore());

export type Check = "none" | "partial" | "all";

export interface TreeFile {
  path: string;
  /** Status letter: A, M, D, R, C, T, U, ?. */
  status: string;
  statusTitle?: string;
  lines: LineCount | null;
  /** Tooltip, e.g. "old -> new" for renames. */
  title?: string;
  /** Staging state when the tree is checkable. */
  check?: Check;
  /** The file cannot be opened (deleted). */
  noOpen?: boolean;
}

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

interface Folder {
  name: string;
  path: string;
  folders: Map<string, Folder>;
  files: TreeFile[];
}

// `parents` lists the folder keys a row sits in, outermost first: one indent guide each.
type Row =
  | { kind: "folder"; key: string; label: string; parents: string[]; files: TreeFile[] }
  | { kind: "file"; key: string; label: string; parents: string[]; file: TreeFile };

const byName = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base", numeric: true });

const root = computed<Folder>(() => {
  const top: Folder = { name: "", path: "", folders: new Map(), files: [] };
  for (const f of props.files) {
    const parts = f.path.split("/");
    let dir = top;
    for (const name of parts.slice(0, -1)) {
      let next = dir.folders.get(name);
      if (!next) {
        next = { name, path: dir.path ? `${dir.path}/${name}` : name, folders: new Map(), files: [] };
        dir.folders.set(name, next);
      }
      dir = next;
    }
    dir.files.push(f);
  }
  return top;
});

function allFiles(dir: Folder): TreeFile[] {
  return [...dir.files, ...[...dir.folders.values()].flatMap(allFiles)];
}

// ----- collapsed folders, kept per view and repo -----

const collapsed = ref(new Set<string>());
watch(
  () => props.stateKey,
  (key) => {
    try {
      collapsed.value = new Set(JSON.parse(localStorage.getItem(`tree:${key}`) ?? "[]") as string[]);
    } catch {
      collapsed.value = new Set();
    }
  },
  { immediate: true },
);

function toggleFolder(path: string) {
  const next = new Set(collapsed.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  collapsed.value = next;
  localStorage.setItem(`tree:${props.stateKey}`, JSON.stringify([...next]));
}

const rows = computed<Row[]>(() => {
  const out: Row[] = [];
  const walk = (dir: Folder, parents: string[]) => {
    for (const sub of [...dir.folders.values()].sort((a, b) => byName(a.name, b.name))) {
      // Join chains of folders that only hold one folder.
      let node = sub;
      let label = sub.name;
      while (node.files.length === 0 && node.folders.size === 1) {
        node = [...node.folders.values()][0];
        label += `/${node.name}`;
      }
      out.push({ kind: "folder", key: node.path, label, parents, files: allFiles(node) });
      if (!collapsed.value.has(node.path)) walk(node, [...parents, node.path]);
    }
    for (const f of [...dir.files].sort((a, b) => byName(a.path, b.path))) {
      out.push({ kind: "file", key: f.path, label: f.path.split("/").pop() ?? f.path, parents, file: f });
    }
  };
  walk(root.value, []);
  return out;
});

/** The guide of a folder that holds the selected file is drawn darker. */
const holdsSelected = (folder: string) => !!props.selected?.startsWith(`${folder}/`);

// ----- counts and checks -----

function sum(files: TreeFile[]): LineCount | null {
  let any = false;
  const total: LineCount = { added: 0, deleted: 0, binary: false, capped: false };
  for (const f of files) {
    if (!f.lines || f.lines.binary) continue;
    any = true;
    total.added += f.lines.added;
    total.deleted += f.lines.deleted;
    total.capped ||= f.lines.capped;
  }
  if (any) return total;
  return files.length && files.every((f) => f.lines?.binary) ? { ...total, binary: true } : null;
}

function checkOf(files: TreeFile[]): Check {
  if (files.every((f) => f.check === "all")) return "all";
  if (files.every((f) => (f.check ?? "none") === "none")) return "none";
  return "partial";
}

function toggle(files: TreeFile[]) {
  emit("toggle", files, checkOf(files) !== "all");
}

// ----- keyboard: Up and Down move between files -----

const el = ref<HTMLElement | null>(null);
const fileRows = computed(() => rows.value.filter((r): r is Extract<Row, { kind: "file" }> => r.kind === "file"));

function move(step: number) {
  const list = fileRows.value;
  if (!list.length) return;
  const i = list.findIndex((r) => r.key === props.selected);
  const next = list[Math.min(list.length - 1, Math.max(0, i < 0 ? 0 : i + step))];
  emit("select", next.key);
}

function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    move(e.key === "ArrowDown" ? 1 : -1);
  }
}

watch(
  () => props.selected,
  async (path) => {
    await nextTick();
    if (path) el.value?.querySelector(`[data-path="${CSS.escape(path)}"]`)?.scrollIntoView({ block: "nearest" });
  },
);

defineExpose({ focus: () => el.value?.focus() });
</script>

<template>
  <ul ref="el" class="tree" tabindex="0" role="tree" @keydown="onKey">
    <template v-for="row in rows" :key="row.kind + row.key">
      <li
        v-if="row.kind === 'folder'"
        class="row folder"
        role="treeitem"
        :aria-expanded="!collapsed.has(row.key)"
        :title="row.key"
        @click="toggleFolder(row.key)"
      >
        <span class="guides" aria-hidden="true"
          ><span v-for="g in row.parents" :key="g" class="guide" :class="{ lit: holdsSelected(g) }"
        /></span>
        <ChevronRightIcon class="chevron" :class="{ expanded: !collapsed.has(row.key) }" :size="14" aria-hidden="true" />
        <input
          v-if="checkable"
          type="checkbox"
          :checked="checkOf(row.files) === 'all'"
          :indeterminate="checkOf(row.files) === 'partial'"
          :disabled="busy"
          :title="checkOf(row.files) === 'all' ? 'Unstage everything in this folder' : 'Stage everything in this folder'"
          @click.stop
          @change="toggle(row.files)"
        />
        <component
          :is="collapsed.has(row.key) ? FolderIcon : FolderOpenIcon"
          class="folder-icon"
          :size="14"
          aria-hidden="true"
        />
        <span class="name">{{ row.label }}</span>
        <span class="count">
          <template v-if="sum(row.files)?.binary"><span class="muted">binary</span></template>
          <template v-else-if="sum(row.files)">
            <span class="add">+{{ sum(row.files)!.added }}{{ sum(row.files)!.capped ? "+" : "" }}</span>
            <span class="del">-{{ sum(row.files)!.deleted }}</span>
          </template>
        </span>
        <span class="status" />
        <span v-if="openable" class="open-space" />
      </li>
      <li
        v-else
        class="row file"
        role="treeitem"
        :data-path="row.key"
        :aria-selected="row.key === selected"
        :class="{ active: row.key === selected }"
        :title="row.file.title ?? row.file.path"
        @click="emit('select', row.key)"
      >
        <span class="guides" aria-hidden="true"
          ><span v-for="g in row.parents" :key="g" class="guide" :class="{ lit: holdsSelected(g) }"
        /></span>
        <span class="chevron-space" />
        <input
          v-if="checkable"
          type="checkbox"
          :checked="row.file.check === 'all'"
          :indeterminate="row.file.check === 'partial'"
          :disabled="busy"
          @click.stop
          @change="toggle([row.file])"
        />
        <img v-if="fileIcon(row.key)" class="file-icon" :src="fileIcon(row.key)!" alt="" width="16" height="16" />
        <span v-else class="file-icon" />
        <span class="name">{{ row.label }}</span>
        <span class="count">
          <template v-if="row.file.lines?.binary"><span class="muted">binary</span></template>
          <template v-else-if="row.file.lines">
            <span class="add">+{{ row.file.lines.added }}{{ row.file.lines.capped ? "+" : "" }}</span>
            <span class="del">-{{ row.file.lines.deleted }}</span>
          </template>
        </span>
        <span class="status" :class="'s-' + row.file.status" :title="row.file.statusTitle ?? row.file.status">{{
          row.file.status
        }}</span>
        <button
          v-if="openable"
          class="open-btn"
          :disabled="row.file.noOpen"
          :title="row.file.noOpen ? 'The file was deleted' : `Open the current version in ${ideName}`"
          :aria-label="`Open ${row.file.path} in ${ideName}`"
          @click.stop="emit('open', row.key)"
        >
          <SquareArrowOutUpRightIcon :size="13" aria-hidden="true" />
        </button>
      </li>
    </template>
  </ul>
</template>

<style scoped>
.tree {
  list-style: none;
  margin: 0;
  padding: 0.125rem 0;
  overflow: auto;
  outline: none;
}

.row {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0 0.625rem 0 0.375rem;
  min-height: 1.5rem;
  cursor: default;
}

.row:hover {
  background: var(--bg-hover);
}

.row.active {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.tree:focus-visible .row.active {
  outline: 0.0625rem solid var(--accent);
  outline-offset: -0.0625rem;
}

/* One column per enclosing folder, with a line under that folder's chevron. */
.guides {
  flex: none;
  display: flex;
  align-self: stretch;
  margin-right: -0.375rem;
}

.guide {
  position: relative;
  width: 1.25rem;
}

.guide::before {
  content: "";
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0.40625rem;
  width: 0.0625rem;
  background: var(--border);
}

.guide.lit::before {
  background: var(--text-muted);
}

.folder-icon {
  flex: none;
  color: var(--text-muted);
}

.file-icon {
  flex: none;
  width: 1rem;
  height: 1rem;
  margin: 0 -0.0625rem;
}

/* Deleted files: the icon fades with the row's meaning. */
.row.file:has(.s-D) .file-icon {
  opacity: 0.5;
}

.chevron {
  flex: none;
  color: var(--text-muted);
  transition: transform var(--dur-fast) var(--ease-out);
}

.chevron.expanded {
  transform: rotate(90deg);
}

.chevron-space {
  flex: none;
  width: 0.875rem;
}

.row input[type="checkbox"] {
  flex: none;
  margin: 0;
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.folder .name {
  color: var(--text-muted);
}

.count {
  flex: none;
  display: flex;
  gap: 0.3125rem;
  font-family: var(--mono);
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}

.status {
  flex: none;
  width: 0.875rem;
  font-family: var(--mono);
  font-size: 0.6875rem;
  font-weight: 600;
  text-align: center;
}

.s-A,
.s-\? {
  color: var(--ok);
}

.s-D,
.s-U {
  color: var(--danger);
}

.s-M,
.s-T {
  color: var(--lane-6);
}

.s-R,
.s-C {
  color: var(--lane-1);
}

.open-btn,
.open-space {
  flex: none;
  width: 1.5rem;
}

.open-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 1.25rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
  opacity: 0;
}

.row:hover .open-btn,
.row.active .open-btn,
.open-btn:focus-visible {
  opacity: 1;
}

.open-btn:hover:not(:disabled) {
  color: var(--accent);
  border-color: var(--border);
}
</style>
