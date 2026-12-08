<script setup lang="ts">
import { computed } from "vue";
import type { Branch, BranchInfo } from "../api";
import { relativeTime } from "../api";

const props = defineProps<{
  info: BranchInfo | null;
  staleDays: number;
  view: "changes" | "history";
  changeCount: number;
}>();
const emit = defineEmits<{ select: [branch: Branch]; cleanup: []; view: [view: "changes" | "history"] }>();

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
      >
        <span class="name">{{ b.branch }}</span>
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
        >
          <span class="name">{{ b.branch }}</span>
          <span v-if="b.merged && !isDefault(b)" class="badge merged">merged</span>
          <span v-else-if="isStale(b)" class="badge stale">stale</span>
        </div>
      </template>
    </div>
    <div class="actions">
      <button :disabled="!info" @click="emit('cleanup')">Clean up branches...</button>
    </div>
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
