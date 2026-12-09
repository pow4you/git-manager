<script setup lang="ts">
import { LockIcon, PlusIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { Branch, BranchInfo, Checks, GithubStatus, Stash } from "../api";
import { relativeTime } from "../api";
import { checksOf as checksFor, prOf as prFor } from "../menus";
import AvatarImg from "./AvatarImg.vue";
import { startDrag, type DropDetail } from "../drag";
import type { Role, Roles } from "../layout";

const props = defineProps<{
  info: BranchInfo | null;
  staleDays: number;
  view: "changes" | "history" | "queue" | "settings";
  queueCount: number;
  changeCount: number;
  github: GithubStatus | null;
  stashes: Stash[];
  /** The repository's branch layout; without one the local branches are one list. */
  roles: Roles | null;
  /** Branches whose commits fall into several independent groups, with the count. */
  groupCounts: Record<string, number>;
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
  startPeriod: [];
  closePeriod: [branch: string];
  promote: [source: string, target: string];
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

const TITLES: Record<Role, string> = {
  production: "Production",
  testing: "Testing",
  integration: "Integration",
  work: "Work",
  feature: "Features",
};
const ORDER: Role[] = ["production", "testing", "integration", "work", "feature"];

/** Local branches by role under a layout, else one "Local" list. */
const sections = computed(() => {
  const r = props.roles;
  if (!r) return [{ role: null as Role | null, title: "Local", branches: local.value }];
  return ORDER.map((role) => ({ role: role as Role | null, title: TITLES[role], branches: local.value.filter((b) => r.roleOf(b.branch) === role) })).filter(
    (s) => s.branches.length || (s.role === "work" && r.period) || s.role === "feature",
  );
});

const periodLabel = computed(() => {
  const p = props.roles?.period;
  return p === "day" ? "today's branch" : p === "week" ? "this week's branch" : "this sprint's branch";
});

const isProtected = (b: Branch) => !!props.roles?.protected.has(b.branch);
const isEnded = (b: Branch) => !!props.roles?.ended.includes(b.branch);

/** The next branch of the promotion chain: integration to testing, testing to production. */
function promoteTarget(b: Branch): string | null {
  const r = props.roles;
  if (!r) return null;
  if (b.branch === r.integration && r.testing) return r.testing;
  if (b.branch === r.testing && r.production) return r.production;
  return null;
}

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
        Changes<span v-if="changeCount" class="count-pill">{{ changeCount }}</span>
      </button>
      <button :class="{ active: view === 'history' }" @click="emit('view', 'history')">History</button>
      <button :class="{ active: view === 'queue' }" title="Scheduled pushes and commits" @click="emit('view', 'queue')">
        Queue<span v-if="queueCount" class="count-pill">{{ queueCount }}</span>
      </button>
    </nav>
    <div class="scroll">
      <template v-for="sec in sections" :key="sec.title">
      <h3 class="with-action">
        {{ sec.title }}
        <button
          v-if="sec.role === 'work' && roles && !roles.hasCurrentPeriod"
          class="mini start"
          :title="`Create ${roles.currentPeriod} from ${roles.integration ?? 'the default branch'} and switch to it`"
          @click="emit('startPeriod')"
        >
          Start {{ periodLabel }}
        </button>
        <button
          v-if="sec.role === null || sec.role === 'feature'"
          class="add"
          title="New branch..."
          aria-label="New branch"
          @click="emit('newBranch')"
        >
          <PlusIcon :size="13" aria-hidden="true" />
        </button>
      </h3>
      <div
        v-for="b in sec.branches"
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
        <LockIcon
          v-if="isProtected(b)"
          class="lock"
          :size="11"
          aria-label="Protected"
          :title="`Protected: commits here are offered a new branch instead`"
        />
        <button class="more" title="Branch actions" @click.stop="openMenu(b, $event)">...</button>
        <button
          v-if="isEnded(b)"
          class="mini row-action"
          :title="`This period is over. Merge ${b.branch} into ${roles?.integration} with a merge commit, then start ${roles?.currentPeriod}.`"
          @click.stop="emit('closePeriod', b.branch)"
        >
          Close
        </button>
        <button
          v-if="promoteTarget(b)"
          class="mini row-action"
          :title="`Merge ${b.branch} into ${promoteTarget(b)} with a merge commit`"
          @click.stop="emit('promote', b.branch, promoteTarget(b)!)"
        >
          Promote
        </button>
        <button
          v-if="groupCounts[b.branch]"
          class="badge groups"
          :title="`Its commits fall into ${groupCounts[b.branch]} independent changes. Click to put them on separate branches.`"
          @click.stop="emit('resplit', b.branch)"
        >
          {{ groupCounts[b.branch] }} changes
        </button>
        <a
          v-if="prOf(b)"
          class="pr"
          :class="{ draft: prOf(b)!.draft }"
          :title="`#${prOf(b)!.number} ${prOf(b)!.title}${prOf(b)!.draft ? ' (draft)' : ''}, by ${prOf(b)!.author}`"
          @click.stop="emit('openUrl', prOf(b)!.url)"
          ><AvatarImg :login="prOf(b)!.author" :size="0.75" />#{{ prOf(b)!.number }}</a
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
        <span v-else-if="b.merged && !isDefault(b) && !isProtected(b)" class="badge merged">merged</span>
      </div>
      <div v-if="sec.branches.length === 0" class="none muted">
        {{ sec.role === "work" ? "None yet." : sec.role === "feature" ? "No feature branches." : "No local branches." }}
      </div>
      </template>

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
          ><AvatarImg :login="prOf(b)!.author" :size="0.75" />#{{ prOf(b)!.number }}</a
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
  border-right: 0.0625rem solid var(--border);
}

/* Three tabs of a fixed, equal width: nothing in them (bold label, counters) can move them. */
.views {
  position: relative;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.25rem;
  padding: 0.5rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

/* One pill slides between the tabs instead of each tab lighting up on its own. It is one column
   wide: the row minus its side padding (2 x 0.625rem) and the two gaps (2 x 0.25rem), over 3.
   --tab (0, 1 or 2, set in the template) moves it one column plus one gap per tab. */
.views::before {
  content: "";
  position: absolute;
  top: 0.5rem;
  bottom: 0.5rem;
  left: 0.625rem;
  width: calc((100% - 1.75rem) / 3);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
  transform: translateX(calc(var(--tab, 0) * (100% + 0.25rem)));
  transition:
    transform var(--dur) var(--ease-out),
    opacity var(--dur-fast) ease;
}

.views.no-tab::before {
  opacity: 0;
}

.views button {
  position: relative;
  min-width: 0;
  overflow: visible;
  padding-inline: 0.125rem;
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

/* The counter sits on the tab's top-right corner, above the label, so it takes no width. Its
   weight is fixed so it does not change when the tab turns bold. */
.count-pill {
  position: absolute;
  top: -0.4375rem;
  right: -0.25rem;
  display: flex;
  justify-content: center;
  min-width: 1rem;
  padding: 0 0.25rem;
  font-weight: 600;
  border-radius: 0.4375rem;
  font-size: 0.625rem;
  line-height: 0.875rem;
  background: var(--accent);
  color: var(--accent-contrast);
}

.scroll {
  flex: 1;
  overflow: auto;
  padding: 0.5rem 0;
}

h3 {
  margin: 0.625rem 0.875rem 0.25rem;
  font-size: 0.6875rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.branch {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.1875rem 0.875rem 0.1875rem 1.375rem;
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
  width: 0.375rem;
  height: 0.375rem;
  border-radius: 50%;
  background: var(--accent);
  margin-left: -0.75rem;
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
  padding: 0 0.3125rem;
  font-size: 0.6875rem;
  line-height: 1rem;
  border-color: transparent;
  background: transparent;
}

.branch:hover .more {
  display: inline-flex;
  align-items: center;
}

.stash .when {
  flex: none;
  max-width: 40%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.6875rem;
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
  width: 1.25rem;
  height: 1.25rem;
  margin-right: -0.375rem;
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
  gap: 0.1875rem;
  font-size: 0.6875rem;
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
  width: 0.5rem;
  height: 0.5rem;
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
  font-size: 0.6875rem;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.none {
  padding: 0.1875rem 1.375rem;
}

.lock {
  flex: none;
  color: var(--text-muted);
}

.row-action,
.start {
  flex: none;
  padding: 0 0.375rem;
  font-size: 0.6875rem;
  line-height: 1rem;
  text-transform: none;
  letter-spacing: 0;
  font-weight: 500;
}

.badge.groups {
  flex: none;
  cursor: pointer;
  border: 0.0625rem solid var(--border);
  background: var(--bg);
  color: var(--accent);
}

.badge.groups:hover {
  background: var(--bg-hover);
}

.actions {
  padding: 0.625rem 0.875rem;
  border-top: 0.0625rem solid var(--border);
}

.gh-error {
  margin: 0 0 0.5rem;
  font-size: 0.6875rem;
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
