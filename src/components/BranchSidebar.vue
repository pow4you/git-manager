<script setup lang="ts">
import { ChevronRightIcon, FolderIcon, FolderOpenIcon, LockIcon, PlusIcon } from "lucide-vue-next";
import { computed, ref } from "vue";
import type { Branch, BranchInfo, Checks, GithubStatus, Stash } from "../api";
import { relativeTime } from "../api";
import { checksOf as checksFor, prOf as prFor } from "../menus";
import AvatarImg from "@/components/ui/AvatarImg.vue";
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
  return [...groups.entries()].map(([remote, list]) => {
    const rows = treeOf(list, `remote:${remote}`, false);
    return { remote, rows, nested: hasFolds(rows) };
  });
});

const TITLES: Record<Role, string> = {
  production: "Production",
  testing: "Testing",
  integration: "Integration",
  work: "Work",
  feature: "Features",
};
const ORDER: Role[] = ["production", "testing", "integration", "work", "feature"];

// Branches nest under their parent branch, to any depth, like folders; a folded parent hides
// what is under it.
const FOLDED = "folded-branches";
const folded = ref(new Set<string>(JSON.parse(localStorage.getItem(FOLDED) ?? "[]") as string[]));
function toggleFold(name: string) {
  const next = new Set(folded.value);
  if (!next.delete(name)) next.add(name);
  folded.value = next;
  localStorage.setItem(FOLDED, JSON.stringify([...next]));
}
interface BranchRow {
  kind: "branch";
  key: string;
  b: Branch;
  depth: number;
  /** How many branches are under it (parent branches), at any depth. */
  under: number;
  /** The name inside its folder: `search` for `feat/search`. */
  label: string;
}
interface FolderRow {
  kind: "folder";
  key: string;
  /** `feat` for `feat/search`. */
  label: string;
  /** The full folder path, for the tooltip. */
  path: string;
  depth: number;
  /** Branches inside, at any depth. */
  count: number;
  open: boolean;
}
type Row = BranchRow | FolderRow;

/** A level of folders: the part of branch names before a `/` makes a folder, as in WebStorm. */
interface Dir {
  dirs: Map<string, Dir>;
  leaves: { b: Branch; label: string }[];
}

/** The branches of one section as a tree. Children follow their parent branch, indented (local
 * branches only; a parent in another section does not count). Among the branches of one level,
 * names with slashes go into folders: `feat/search` shows as `search` in the folder `feat`. */
function treeOf(list: Branch[], scope: string, nest: boolean): Row[] {
  const parents = nest ? (props.info?.parents ?? {}) : {};
  const names = new Set(list.map((b) => b.branch));
  const kids = new Map<string, Branch[]>();
  const roots: Branch[] = [];
  for (const b of list) {
    const p = parents[b.branch];
    if (p && names.has(p)) kids.set(p, [...(kids.get(p) ?? []), b]);
    else roots.push(b);
  }
  const count = (name: string, seen: Set<string>): number =>
    (kids.get(name) ?? []).reduce((n, k) => (seen.has(k.branch) ? n : (seen.add(k.branch), n + 1 + count(k.branch, seen))), 0);
  const out: Row[] = [];
  const seen = new Set<string>();

  const level = (siblings: Branch[], depth: number, under: string) => {
    const root: Dir = { dirs: new Map(), leaves: [] };
    for (const b of siblings) {
      if (seen.has(b.branch)) continue;
      const parts = b.branch.split("/");
      let d = root;
      for (const part of parts.slice(0, -1)) {
        if (!d.dirs.has(part)) d.dirs.set(part, { dirs: new Map(), leaves: [] });
        d = d.dirs.get(part)!;
      }
      d.leaves.push({ b, label: parts[parts.length - 1] });
    }
    const inside = (d: Dir): number =>
      [...d.dirs.values()].reduce((n, x) => n + inside(x), 0) +
      d.leaves.reduce((n, l) => n + 1 + count(l.b.branch, new Set([l.b.branch])), 0);
    const show = (d: Dir, depth: number, path: string) => {
      for (const [name, sub] of [...d.dirs.entries()].sort(([a], [b]) => a.localeCompare(b))) {
        const full = `${path}${name}`;
        const key = `dir:${scope}:${under}:${full}`;
        const open = !folded.value.has(key);
        out.push({ kind: "folder", key, label: name, path: full, depth, count: inside(sub), open });
        if (open) show(sub, depth + 1, `${full}/`);
        else markSeen(sub);
      }
      for (const { b, label } of d.leaves) branch(b, label, depth);
    };
    const markSeen = (d: Dir) => {
      d.dirs.forEach(markSeen);
      for (const l of d.leaves) hideTree(l.b.branch, true);
    };
    show(root, depth, "");
  };
  const hideTree = (name: string, self: boolean) => {
    if (self) seen.add(name);
    for (const k of kids.get(name) ?? []) if (!seen.has(k.branch)) hideTree(k.branch, true);
  };
  const branch = (b: Branch, label: string, depth: number) => {
    if (seen.has(b.branch)) return;
    seen.add(b.branch);
    out.push({ kind: "branch", key: b.fullRef, b, depth, under: count(b.branch, new Set([b.branch])), label });
    if (folded.value.has(b.branch)) hideTree(b.branch, false);
    else level(kids.get(b.branch) ?? [], depth + 1, b.branch);
  };
  level(roots, 0, "");
  // A loop in the stored parents: what is left shows at the top.
  level(list.filter((b) => !seen.has(b.branch)), 0, "");
  return out;
}

const hasFolds = (rows: Row[]) => rows.some((r) => r.kind === "folder" || r.under > 0);

/** Local branches by role under a layout, else one "Local" list. */
const sections = computed(() => {
  const r = props.roles;
  const withRows = (s: { role: Role | null; title: string; branches: Branch[] }) => {
    const rows = treeOf(s.branches, `local:${s.role ?? ""}`, true);
    return { ...s, rows, nested: hasFolds(rows) };
  };
  if (!r) return [withRows({ role: null, title: "Local", branches: local.value })];
  return ORDER.map((role) => ({ role: role as Role | null, title: TITLES[role], branches: local.value.filter((b) => r.roleOf(b.branch) === role) }))
    .filter((s) => s.branches.length || (s.role === "work" && r.period) || s.role === "feature")
    .map(withRows);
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
      <template v-for="row in sec.rows" :key="row.key">
      <div
        v-if="row.kind === 'folder'"
        class="branch folder"
        :style="{ '--depth': row.depth }"
        :title="`${row.path}/: ${row.count} ${row.count === 1 ? 'branch' : 'branches'}`"
        @click="toggleFold(row.key)"
      >
        <span class="fold" :class="{ open: row.open }" aria-hidden="true"><ChevronRightIcon :size="12" /></span>
        <component :is="row.open ? FolderOpenIcon : FolderIcon" class="folder-icon" :size="13" aria-hidden="true" />
        <span class="name">{{ row.label }}</span>
        <span v-if="!row.open" class="under muted">{{ row.count }}</span>
      </div>
      <div
        v-else
        class="branch"
        :class="{ head: row.b.isHead }"
        :style="{ '--depth': row.depth }"
        :title="`${row.b.name}${info?.parents[row.b.branch] ? `\nUnder ${info.parents[row.b.branch]}` : ''}\nLast commit ${relativeTime(row.b.lastCommit)}${row.b.upstream ? `\nTracks ${row.b.upstream}` : ''}`"
        data-accept="branch commit"
        :data-drop-id="row.b.branch"
        :data-hint-branch="`Merge into ${row.b.branch}...`"
        :data-hint-commit="`Move or copy to ${row.b.branch}...`"
        @click="emit('select', row.b)"
        @contextmenu.prevent.stop="openMenu(row.b, $event)"
        @pointerdown="startDrag($event, { tags: ['branch'], id: row.b.branch, label: row.b.branch })"
        @gm-drop="emit('drop', ($event as CustomEvent<DropDetail>).detail, row.b.branch)"
      >
        <button
          v-if="row.under"
          class="fold"
          :class="{ open: !folded.has(row.b.branch) }"
          :aria-expanded="!folded.has(row.b.branch)"
          :title="folded.has(row.b.branch) ? `Show the ${row.under} ${row.under === 1 ? 'branch' : 'branches'} under ${row.b.branch}` : `Hide the branches under ${row.b.branch}`"
          @click.stop="toggleFold(row.b.branch)"
          @pointerdown.stop
        >
          <ChevronRightIcon :size="12" aria-hidden="true" />
        </button>
        <span v-else-if="sec.nested" class="fold-space" />
        <span class="name">{{ row.label }}</span>
        <span v-if="row.under && folded.has(row.b.branch)" class="under muted">{{ row.under }}</span>
        <LockIcon
          v-if="isProtected(row.b)"
          class="lock"
          :size="11"
          aria-label="Protected"
          :title="`Protected: commits here are offered a new branch instead`"
        />
        <button class="more" title="Branch actions" @click.stop="openMenu(row.b, $event)">...</button>
        <button
          v-if="isEnded(row.b)"
          class="mini row-action"
          :title="`This period is over. Merge ${row.b.branch} into ${roles?.integration} with a merge commit, then start ${roles?.currentPeriod}.`"
          @click.stop="emit('closePeriod', row.b.branch)"
        >
          Close
        </button>
        <button
          v-if="promoteTarget(row.b)"
          class="mini row-action"
          :title="`Merge ${row.b.branch} into ${promoteTarget(row.b)} with a merge commit`"
          @click.stop="emit('promote', row.b.branch, promoteTarget(row.b)!)"
        >
          Promote
        </button>
        <button
          v-if="groupCounts[row.b.branch]"
          class="badge groups"
          :title="`Its commits fall into ${groupCounts[row.b.branch]} independent changes. Click to put them on separate branches.`"
          @click.stop="emit('resplit', row.b.branch)"
        >
          {{ groupCounts[row.b.branch] }} changes
        </button>
        <a
          v-if="prOf(row.b)"
          class="pr"
          :class="{ draft: prOf(row.b)!.draft }"
          :title="`#${prOf(row.b)!.number} ${prOf(row.b)!.title}${prOf(row.b)!.draft ? ' (draft)' : ''}, by ${prOf(row.b)!.author}`"
          @click.stop="emit('openUrl', prOf(row.b)!.url)"
          ><AvatarImg :login="prOf(row.b)!.author" :size="0.75" />#{{ prOf(row.b)!.number }}</a
        >
        <span
          v-if="checksOf(row.b)"
          class="ci"
          :class="checksOf(row.b)!.state"
          :title="checksTitle(checksOf(row.b)!)"
          @click.stop="checksOf(row.b)!.url && emit('openUrl', checksOf(row.b)!.url!)"
        />
        <span v-if="row.b.ahead" class="count" title="Commits not yet pushed">&uarr;{{ row.b.ahead }}</span>
        <span v-if="row.b.behind" class="count" title="Commits not yet pulled">&darr;{{ row.b.behind }}</span>
        <span v-if="row.b.upstreamGone" class="badge stale" title="Its upstream branch was deleted">gone</span>
        <span v-else-if="row.b.merged && !isDefault(row.b) && !isProtected(row.b)" class="badge merged">merged</span>
      </div>
      </template>
      <div v-if="sec.branches.length === 0" class="none muted">
        {{ sec.role === "work" ? "None yet." : sec.role === "feature" ? "No feature branches." : "No local branches." }}
      </div>
      </template>

      <template v-for="{ remote, rows, nested } in remotes" :key="remote">
        <h3>{{ remote }}</h3>
        <template v-for="row in rows" :key="row.key">
        <div
          v-if="row.kind === 'folder'"
          class="branch folder"
          :style="{ '--depth': row.depth }"
          :title="`${remote}/${row.path}/: ${row.count} ${row.count === 1 ? 'branch' : 'branches'}`"
          @click="toggleFold(row.key)"
        >
          <span class="fold" :class="{ open: row.open }" aria-hidden="true"><ChevronRightIcon :size="12" /></span>
          <component :is="row.open ? FolderOpenIcon : FolderIcon" class="folder-icon" :size="13" aria-hidden="true" />
          <span class="name">{{ row.label }}</span>
          <span v-if="!row.open" class="under muted">{{ row.count }}</span>
        </div>
        <div
          v-else
          class="branch"
          :style="{ '--depth': row.depth }"
          :title="`${row.b.name}\nLast commit ${relativeTime(row.b.lastCommit)}`"
          @pointerdown="startDrag($event, { tags: ['branch'], id: row.b.name, label: row.b.name })"
          @click="emit('select', row.b)"
          @contextmenu.prevent.stop="openMenu(row.b, $event)"
        >
          <span v-if="nested" class="fold-space" />
          <span class="name">{{ row.label }}</span>
          <button class="more" title="Branch actions" @click.stop="openMenu(row.b, $event)">...</button>
          <a
          v-if="prOf(row.b)"
          class="pr"
          :class="{ draft: prOf(row.b)!.draft }"
          :title="`#${prOf(row.b)!.number} ${prOf(row.b)!.title}${prOf(row.b)!.draft ? ' (draft)' : ''}, by ${prOf(row.b)!.author}`"
          @click.stop="emit('openUrl', prOf(row.b)!.url)"
          ><AvatarImg :login="prOf(row.b)!.author" :size="0.75" />#{{ prOf(row.b)!.number }}</a
        >
        <span
          v-if="checksOf(row.b)"
          class="ci"
          :class="checksOf(row.b)!.state"
          :title="checksTitle(checksOf(row.b)!)"
          @click.stop="checksOf(row.b)!.url && emit('openUrl', checksOf(row.b)!.url!)"
        />
          <span v-if="row.b.merged && !isDefault(row.b)" class="badge merged">merged</span>
          <span v-else-if="isStale(row.b)" class="badge stale">stale</span>
        </div>
        </template>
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
  padding: 0.1875rem 0.875rem 0.1875rem calc(1.375rem + var(--depth, 0) * 0.875rem);
  cursor: default;
}

.fold,
.fold-space {
  flex: none;
  width: 0.875rem;
  margin-right: -0.125rem;
}

.fold {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 0.875rem;
  padding: 0;
  border: none;
  background: none;
  color: var(--text-muted);
}

.fold svg {
  transition: transform 0.12s ease;
}

.fold.open svg {
  transform: rotate(90deg);
}

/* A folder of branches (the part of their names before a slash): click anywhere to open it. */
.branch.folder {
  cursor: pointer;
}

.branch.folder .name {
  color: var(--text-muted);
}

.folder-icon {
  flex: none;
  margin-right: -0.125rem;
  color: var(--text-muted);
}

.fold:hover {
  color: var(--text);
}

.under {
  flex: none;
  font-size: 0.75rem;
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
