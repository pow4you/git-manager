<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { Branch, BranchInfo, Checks, GithubStatus, PullRequest } from "../api";
import { relativeTime } from "../api";
import { useEscapeLayer } from "../layers";

const props = defineProps<{
  info: BranchInfo | null;
  staleDays: number;
  view: "changes" | "history" | "settings";
  changeCount: number;
  github: GithubStatus | null;
}>();
const emit = defineEmits<{
  select: [branch: Branch];
  cleanup: [];
  view: [view: "changes" | "history" | "settings"];
  switchTo: [branch: string];
  merge: [source: string, target: string];
  resplit: [branch: string];
  push: [branch: string];
  createPr: [branch: string];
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

// PRs and checks are keyed by the branch name on the GitHub remote.
const ghRemote = computed(() => props.github?.repo?.remote ?? null);
function remoteName(b: Branch): string | null {
  if (b.kind === "remote") return b.remote === ghRemote.value ? b.branch : null;
  if (!ghRemote.value) return null;
  if (b.upstream) return b.upstream.startsWith(`${ghRemote.value}/`) ? b.upstream.slice(ghRemote.value.length + 1) : null;
  // No upstream set: a remote branch with the same name is taken to be its counterpart.
  const same = `${ghRemote.value}/${b.branch}`;
  return props.info?.branches.some((x) => x.kind === "remote" && x.name === same) ? b.branch : null;
}
function prOf(b: Branch): PullRequest | undefined {
  const name = remoteName(b);
  return name ? props.github?.prs.find((p) => p.head === name) : undefined;
}
function checksOf(b: Branch): Checks | undefined {
  const name = remoteName(b);
  const c = name ? props.github?.checks.find((x) => x.branch === name)?.checks : undefined;
  return c && c.state !== "none" ? c : undefined;
}
function checksTitle(c: Checks): string {
  const parts = [];
  if (c.failed) parts.push(`${c.failed} failed`);
  if (c.pending) parts.push(`${c.pending} running`);
  if (c.passed) parts.push(`${c.passed} passed`);
  return `Checks: ${parts.join(", ")}${c.url ? ". Click to open." : ""}`;
}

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
    if (props.github?.repo && (!b.upstream || b.ahead > 0))
      items.push({
        label: `Push to ${props.github.repo.remote}`,
        command: `git push --set-upstream ${props.github.repo.remote} ${b.branch}`,
        run: () => emit("push", b.branch),
      });
    const pr = prOf(b);
    if (pr)
      items.push({ label: `Open pull request #${pr.number}`, command: pr.url, run: () => emit("openUrl", pr.url) });
    else if (props.github?.repo && b.branch !== def)
      items.push({
        label: "Create pull request...",
        command: `POST /repos/${props.github.repo.owner}/${props.github.repo.name}/pulls`,
        run: () => emit("createPr", b.branch),
      });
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
    const pr = prOf(b);
    if (pr)
      items.push({ label: `Open pull request #${pr.number}`, command: pr.url, run: () => emit("openUrl", pr.url) });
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
useEscapeLayer(closeMenu, () => menu.value !== null);
onMounted(() => {
  window.addEventListener("click", closeMenu);
  window.addEventListener("blur", closeMenu);
});
onBeforeUnmount(() => {
  window.removeEventListener("click", closeMenu);
  window.removeEventListener("blur", closeMenu);
});
</script>

<template>
  <aside class="sidebar">
    <nav
      class="views"
      :class="{ 'no-tab': view === 'settings' }"
      :style="{ '--tab': view === 'history' ? 1 : 0 }"
    >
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
        <a
          v-if="prOf(b)"
          class="pr"
          :class="{ draft: prOf(b)!.draft }"
          :title="`#${prOf(b)!.number} ${prOf(b)!.title}${prOf(b)!.draft ? ' (draft)' : ''}`"
          @click.stop="emit('openUrl', prOf(b)!.url)"
          >#{{ prOf(b)!.number }}</a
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
          <a
          v-if="prOf(b)"
          class="pr"
          :class="{ draft: prOf(b)!.draft }"
          :title="`#${prOf(b)!.number} ${prOf(b)!.title}${prOf(b)!.draft ? ' (draft)' : ''}`"
          @click.stop="emit('openUrl', prOf(b)!.url)"
          >#{{ prOf(b)!.number }}</a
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
  width: calc((100% - 24px) / 2);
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
  flex: 1;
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
  box-shadow: var(--shadow-pop);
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

.pr {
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
