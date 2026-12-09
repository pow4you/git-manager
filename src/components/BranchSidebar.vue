<script setup lang="ts">
import { PlusIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { Branch, BranchInfo, Checks, GithubStatus, Stash } from "../api";
import { relativeTime } from "../api";
import { checksOf as checksFor, prOf as prFor } from "../menus";
import AvatarImg from "./AvatarImg.vue";
import { startDrag, type DropDetail } from "../drag";

const props = defineProps<{
  info: BranchInfo | null;
  staleDays: number;
  view: "changes" | "history" | "queue" | "settings";
  queueCount: number;
  changeCount: number;
  github: GithubStatus | null;
  stashes: Stash[];
}>();
const emit = defineEmits<{
  select: [branch: Branch];
  cleanup: [];
  view: [view: "changes" | "history" | "queue" | "settings"];
  menu: [branch: Branch, x: number, y: number];
  newBranch: [];
  stashMenu: [stash: Stash, x: number, y: number];
  newStash: [];
  /** A branch or commit was dropped onto a local branch. */
  drop: [detail: DropDetail, branch: string];
  openUrl: [url: string];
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

const prOf = (b: Branch) => prFor(b, props.info, props.github);
const checksOf = (b: Branch) => checksFor(b, props.info, props.github);
function checksTitle(c: Checks): string {
  const parts = [];
  if (c.failed) parts.push(`${c.failed} failed`);
  if (c.pending) parts.push(`${c.pending} running`);
  if (c.passed) parts.push(`${c.passed} passed`);
  return `Checks: ${parts.join(", ")}${c.url ? ". Click to open." : ""}`;
}

function openMenu(b: Branch, e: MouseEvent) {
  emit("menu", b, e.clientX, e.clientY);
}
</script>

<template>
  <aside class="sidebar">
    <nav
      class="views"
      :class="{ 'no-tab': view === 'settings' }"
      :style="{ '--tab': view === 'queue' ? 2 : view === 'history' ? 1 : 0 }"
    >
      <button :class="{ active: view === 'changes' }" @click="emit('view', 'changes')">
        Changes <span v-if="changeCount" class="count-pill">{{ changeCount }}</span>
      </button>
      <button :class="{ active: view === 'history' }" @click="emit('view', 'history')">History</button>
      <button :class="{ active: view === 'queue' }" title="Scheduled pushes and commits" @click="emit('view', 'queue')">
        Queue <span v-if="queueCount" class="count-pill">{{ queueCount }}</span>
      </button>
    </nav>
    <div class="scroll">
      <h3 class="with-action">
        Local
        <button class="add" title="New branch..." aria-label="New branch" @click="emit('newBranch')">
          <PlusIcon :size="13" aria-hidden="true" />
        </button>
      </h3>
      <div
        v-for="b in local"
        :key="b.fullRef"
        class="branch"
        :class="{ head: b.isHead }"
        :title="`${b.name}\nLast commit ${relativeTime(b.lastCommit)}${b.upstream ? `\nTracks ${b.upstream}` : ''}`"
        data-accept="branch commit"
        :data-drop-id="b.branch"
        :data-hint-branch="`Merge into ${b.branch}...`"
        :data-hint-commit="`Move or copy to ${b.branch}...`"
        @click="emit('select', b)"
        @contextmenu.prevent.stop="openMenu(b, $event)"
        @pointerdown="startDrag($event, { tags: ['branch'], id: b.branch, label: b.branch })"
        @gm-drop="emit('drop', ($event as CustomEvent<DropDetail>).detail, b.branch)"
      >
        <span class="name">{{ b.branch }}</span>
        <button class="more" title="Branch actions" @click.stop="openMenu(b, $event)">...</button>
        <a
          v-if="prOf(b)"
          class="pr"
          :class="{ draft: prOf(b)!.draft }"
          :title="`#${prOf(b)!.number} ${prOf(b)!.title}${prOf(b)!.draft ? ' (draft)' : ''}, by ${prOf(b)!.author}`"
          @click.stop="emit('openUrl', prOf(b)!.url)"
          ><AvatarImg :login="prOf(b)!.author" :size="12" />#{{ prOf(b)!.number }}</a
        >
        <span
          v-if="checksOf(b)"
          class="ci"
          :class="checksOf(b)!.state"
          :title="checksTitle(checksOf(b)!)"
          @click.stop="checksOf(b)!.url && emit('openUrl', checksOf(b)!.url!)"
        />
        <span v-if="b.ahead" class="count" title="Commits not yet pushed">&uarr;{{ b.ahead }}</span>
        <span v-if="b.behind" class="count" title="Commits not yet pulled">&darr;{{ b.behind }}</span>
        <span v-if="b.upstreamGone" class="badge stale" title="Its upstream branch was deleted">gone</span>
        <span v-else-if="b.merged && !isDefault(b)" class="badge merged">merged</span>
      </div>
      <div v-if="local.length === 0" class="none muted">No local branches.</div>

      <h3 class="with-action">
        Stashes
        <button
          class="add"
          :disabled="!changeCount"
          :title="changeCount ? 'Stash changes...' : 'No uncommitted changes to stash'"
          aria-label="Stash changes"
          @click="emit('newStash')"
        >
          <PlusIcon :size="13" aria-hidden="true" />
        </button>
      </h3>
      <div
        v-for="s in stashes"
        :key="s.hash"
        class="branch stash"
        :title="`${s.message}
${s.name}${s.branch ? ` on ${s.branch}` : ''}, ${relativeTime(s.time)}`"
        @click="emit('stashMenu', s, $event.clientX, $event.clientY)"
        @contextmenu.prevent.stop="emit('stashMenu', s, $event.clientX, $event.clientY)"
      >
        <span class="name">{{ s.message }}</span>
        <span class="when muted">{{ s.branch ?? "" }}</span>
      </div>
      <div v-if="stashes.length === 0" class="none muted">No stashes.</div>

      <template v-for="[remote, list] in remotes" :key="remote">
        <h3>{{ remote }}</h3>
        <div
          v-for="b in list"
          :key="b.fullRef"
          class="branch"
          :title="`${b.name}\nLast commit ${relativeTime(b.lastCommit)}`"
          @pointerdown="startDrag($event, { tags: ['branch'], id: b.name, label: b.name })"
          @click="emit('select', b)"
          @contextmenu.prevent.stop="openMenu(b, $event)"
        >
          <span class="name">{{ b.branch }}</span>
          <button class="more" title="Branch actions" @click.stop="openMenu(b, $event)">...</button>
          <a
          v-if="prOf(b)"
          class="pr"
          :class="{ draft: prOf(b)!.draft }"
          :title="`#${prOf(b)!.number} ${prOf(b)!.title}${prOf(b)!.draft ? ' (draft)' : ''}, by ${prOf(b)!.author}`"
          @click.stop="emit('openUrl', prOf(b)!.url)"
          ><AvatarImg :login="prOf(b)!.author" :size="12" />#{{ prOf(b)!.number }}</a
        >
        <span
          v-if="checksOf(b)"
          class="ci"
          :class="checksOf(b)!.state"
          :title="checksTitle(checksOf(b)!)"
          @click.stop="checksOf(b)!.url && emit('openUrl', checksOf(b)!.url!)"
        />
          <span v-if="b.merged && !isDefault(b)" class="badge merged">merged</span>
          <span v-else-if="isStale(b)" class="badge stale">stale</span>
        </div>
      </template>
    </div>
    <div class="actions">
      <p v-if="github?.error" class="gh-error" :title="github.error">{{ github.error }}</p>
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
}

.views {
  position: relative;
  display: flex;
  gap: 4px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--border);
}

/* One pill slides between the tabs instead of each tab lighting up on its own. */
.views::before {
  content: "";
  position: absolute;
  top: 8px;
  bottom: 8px;
  left: 10px;
  width: calc((100% - 28px) / 3);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
  transform: translateX(calc(var(--tab, 0) * (100% + 4px)));
  transition:
    transform var(--dur) var(--ease-out),
    opacity var(--dur-fast) ease;
}

.views.no-tab::before {
  opacity: 0;
}

.views button {
  position: relative;
  flex: 1 1 0;
  min-width: 0;
  padding-inline: 2px;
  white-space: nowrap;
  border-color: transparent;
  background: transparent;
}

.views button:hover:not(:disabled) {
  background: transparent;
  color: var(--accent);
}

.views button.active {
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
  color: var(--accent-contrast);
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

.stash .when {
  flex: none;
  max-width: 40%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
}

.with-action {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  margin-right: -6px;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.add:hover:not(:disabled) {
  color: var(--accent);
  background: var(--bg-hover);
}

.pr {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11px;
  color: var(--accent);
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}

.pr.draft {
  color: var(--text-muted);
}

.pr:hover {
  text-decoration: underline;
}

.ci {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  cursor: pointer;
}

.ci.success {
  background: var(--ok);
}

.ci.failure {
  background: var(--danger);
}

.ci.pending {
  background: var(--warn);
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

.gh-error {
  margin: 0 0 8px;
  font-size: 11px;
  color: var(--text-muted);
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.actions button {
  width: 100%;
}
</style>
