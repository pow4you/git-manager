<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { Branch, BranchInfo } from "../api";
import { relativeTime } from "../api";

const props = defineProps<{
  info: BranchInfo | null;
  staleDays: number;
  view: "changes" | "history";
  changeCount: number;
}>();
const emit = defineEmits<{
  select: [branch: Branch];
  cleanup: [];
  view: [view: "changes" | "history"];
  switchTo: [branch: string];
  merge: [source: string, target: string];
  resplit: [branch: string];
}>();

const local = computed(() => props.info?.branches.filter((b) => b.kind === "local") ?? []);
const remotes = computed(() => {
  const groups = new Map<string, Branch[]>();
  for (const b of props.info?.branches ?? []) {
    if (b.kind !== "remote" || !b.remote) continue;
    if (!groups.has(b.remote)) groups.set(b.remote, []);
    groups.get(b.remote)!.push(b);
  }
  return [...groups.entries()];
});

const isDefault = (b: Branch) =>
  b.kind === "local" ? b.branch === props.info?.defaultBranch : b.name === props.info?.defaultRemoteBranch;
const isStale = (b: Branch) => !b.merged && Date.now() / 1000 - b.lastCommit > props.staleDays * 86400;

interface MenuItem {
  label: string;
  /** The git command it runs, shown on hover. */
  command: string;
  run: () => void;
}

const menu = ref<{ x: number; y: number; branch: Branch } | null>(null);

function itemsFor(b: Branch): MenuItem[] {
  const info = props.info;
  if (!info) return [];
  const head = info.head;
  const def = info.defaultBranch;
  const items: MenuItem[] = [];
  const mergeInto = (source: string, target: string | null) => {
    if (!target || target === source) return;
    if (items.some((i) => i.label === `Merge into ${target}...`)) return;
    items.push({
      label: `Merge into ${target}...`,
      command: `git merge --no-ff ${source} (on ${target})`,
      run: () => emit("merge", source, target),
    });
  };
  if (b.kind === "local") {
    if (!b.isHead)
      items.push({ label: `Switch to ${b.branch}`, command: `git switch ${b.branch}`, run: () => emit("switchTo", b.branch) });
    mergeInto(b.branch, def);
    mergeInto(b.branch, head);
    if (b.branch !== def)
      items.push({
        label: "Resplit into new branches...",
        command: "git merge-tree + git commit-tree per commit, then git update-ref",
        run: () => emit("resplit", b.branch),
      });
  } else {
    if (!local.value.some((l) => l.branch === b.branch))
      items.push({
        label: `Check out as local ${b.branch}`,
        command: `git switch ${b.branch}`,
        run: () => emit("switchTo", b.branch),
      });
    mergeInto(b.name, head);
    mergeInto(b.name, def);
  }
  return items;
}

function openMenu(b: Branch, e: MouseEvent) {
  const x = Math.min(e.clientX, window.innerWidth - 260);
  const y = Math.min(e.clientY, window.innerHeight - 160);
  menu.value = { x, y, branch: b };
}

function pick(item: MenuItem) {
  menu.value = null;
  item.run();
}

function closeMenu() {
  menu.value = null;
}
function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") closeMenu();
}
onMounted(() => {
  window.addEventListener("click", closeMenu);
  window.addEventListener("keydown", onKey);
  window.addEventListener("blur", closeMenu);
});
onBeforeUnmount(() => {
  window.removeEventListener("click", closeMenu);
  window.removeEventListener("keydown", onKey);
  window.removeEventListener("blur", closeMenu);
});
</script>

<template>
  <aside class="sidebar">
    <nav class="views">
      <button :class="{ active: view === 'changes' }" @click="emit('view', 'changes')">
        Changes <span v-if="changeCount" class="count-pill">{{ changeCount }}</span>
      </button>
      <button :class="{ active: view === 'history' }" @click="emit('view', 'history')">History</button>
    </nav>
    <div class="scroll">
      <h3>Local</h3>
      <div
        v-for="b in local"
        :key="b.fullRef"
        class="branch"
        :class="{ head: b.isHead }"
        :title="`${b.name}\nLast commit ${relativeTime(b.lastCommit)}${b.upstream ? `\nTracks ${b.upstream}` : ''}`"
        @click="emit('select', b)"
        @contextmenu.prevent.stop="openMenu(b, $event)"
      >
        <span class="name">{{ b.branch }}</span>
        <button class="more" title="Branch actions" @click.stop="openMenu(b, $event)">...</button>
        <span v-if="b.ahead" class="count" title="Commits not yet pushed">&uarr;{{ b.ahead }}</span>
        <span v-if="b.behind" class="count" title="Commits not yet pulled">&darr;{{ b.behind }}</span>
        <span v-if="b.upstreamGone" class="badge stale" title="Its upstream branch was deleted">gone</span>
        <span v-else-if="b.merged && !isDefault(b)" class="badge merged">merged</span>
      </div>
      <div v-if="local.length === 0" class="none muted">No local branches.</div>

      <template v-for="[remote, list] in remotes" :key="remote">
        <h3>{{ remote }}</h3>
        <div
          v-for="b in list"
          :key="b.fullRef"
          class="branch"
          :title="`${b.name}\nLast commit ${relativeTime(b.lastCommit)}`"
          @click="emit('select', b)"
          @contextmenu.prevent.stop="openMenu(b, $event)"
        >
          <span class="name">{{ b.branch }}</span>
          <button class="more" title="Branch actions" @click.stop="openMenu(b, $event)">...</button>
          <span v-if="b.merged && !isDefault(b)" class="badge merged">merged</span>
          <span v-else-if="isStale(b)" class="badge stale">stale</span>
        </div>
      </template>
    </div>
    <div class="actions">
      <button :disabled="!info" @click="emit('cleanup')">Clean up branches...</button>
    </div>
    <ul
      v-if="menu"
      class="menu"
      role="menu"
      :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
      @click.stop
    >
      <li class="menu-title muted">{{ menu.branch.name }}</li>
      <li v-for="item in itemsFor(menu.branch)" :key="item.label">
        <button role="menuitem" :title="item.command" @click="pick(item)">{{ item.label }}</button>
      </li>
      <li v-if="itemsFor(menu.branch).length === 0" class="muted empty">Nothing to do here.</li>
    </ul>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 1px solid var(--border);
  background: var(--bg-subtle);
}

.views {
  display: flex;
  gap: 4px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--border);
}

.views button {
  flex: 1;
  border-color: transparent;
  background: transparent;
}

.views button.active {
  background: var(--bg);
  border-color: var(--border);
  font-weight: 600;
}

.count-pill {
  display: inline-block;
  min-width: 18px;
  padding: 0 5px;
  margin-left: 4px;
  border-radius: 9px;
  font-size: 11px;
  line-height: 16px;
  background: var(--accent);
  color: #fff;
}

.scroll {
  flex: 1;
  overflow: auto;
  padding: 8px 0;
}

h3 {
  margin: 10px 14px 4px;
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.branch {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 14px 3px 22px;
  cursor: default;
}

.branch:hover {
  background: var(--bg-hover);
}

.branch.head .name {
  font-weight: 600;
}

.branch.head::before {
  content: "";
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  margin-left: -12px;
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.more {
  display: none;
  padding: 0 5px;
  font-size: 11px;
  line-height: 16px;
  border-color: transparent;
  background: transparent;
}

.branch:hover .more {
  display: inline-block;
}

.menu {
  position: fixed;
  z-index: 40;
  min-width: 220px;
  margin: 0;
  padding: 4px;
  list-style: none;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.18);
}

.menu button {
  display: block;
  width: 100%;
  text-align: left;
  border-color: transparent;
  background: transparent;
}

.menu button:hover {
  background: var(--bg-hover);
}

.menu-title {
  padding: 4px 8px;
  font-size: 11px;
}

.empty {
  padding: 4px 8px;
}

.count {
  font-size: 11px;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.none {
  padding: 3px 22px;
}

.actions {
  padding: 10px 14px;
  border-top: 1px solid var(--border);
}

.actions button {
  width: 100%;
}
</style>
