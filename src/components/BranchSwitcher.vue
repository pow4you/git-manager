<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { CheckIcon, ChevronDownIcon } from "lucide-vue-next";
import type { Branch, BranchInfo } from "../api";
import { relativeTime } from "../api";
import { useEscapeLayer } from "../layers";

const props = defineProps<{
  info: BranchInfo | null;
  /** What the button shows: the branch, "detached at ...", "x (rebasing)". */
  label: string;
}>();
const emit = defineEmits<{ switch: [branch: string]; newBranch: [] }>();

const open = ref(false);
const filter = ref("");
const active = ref(0);
const root = ref<HTMLElement | null>(null);
const input = ref<HTMLInputElement | null>(null);
useEscapeLayer(
  () => (open.value = false),
  () => open.value,
);

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) open.value = false;
}
onMounted(() => document.addEventListener("mousedown", onDocClick));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocClick));

async function toggle() {
  open.value = !open.value;
  if (!open.value) return;
  filter.value = "";
  active.value = 0;
  await nextTick();
  input.value?.focus();
}

const matches = (name: string) => name.toLowerCase().includes(filter.value.trim().toLowerCase());

/** Local branches, most recently committed to first, the checked-out one at the top. */
const local = computed(() =>
  (props.info?.branches ?? [])
    .filter((b) => b.kind === "local" && matches(b.branch))
    .sort((a, b) => Number(b.isHead) - Number(a.isHead) || b.lastCommit - a.lastCommit),
);
/** Remote branches without a local branch of the same name: switching creates one that tracks it. */
const remote = computed(() => {
  const all = props.info?.branches ?? [];
  const locals = new Set(all.filter((b) => b.kind === "local").map((b) => b.branch));
  return all
    .filter((b) => b.kind === "remote" && b.branch !== "HEAD" && !locals.has(b.branch) && matches(b.name))
    .sort((a, b) => b.lastCommit - a.lastCommit);
});
const items = computed<Branch[]>(() => [...local.value, ...remote.value]);

function pick(b: Branch) {
  open.value = false;
  if (!b.isHead) emit("switch", b.branch);
}

function onKey(e: KeyboardEvent) {
  const n = items.value.length;
  if (e.key === "ArrowDown" && n) active.value = (active.value + 1) % n;
  else if (e.key === "ArrowUp" && n) active.value = (active.value - 1 + n) % n;
  else if (e.key === "Enter" && items.value[active.value]) pick(items.value[active.value]);
  else return;
  e.preventDefault();
  void nextTick(() => root.value?.querySelector(".item.focus")?.scrollIntoView({ block: "nearest" }));
}

function newBranch() {
  open.value = false;
  emit("newBranch");
}
</script>

<template>
  <div ref="root" class="switcher">
    <button class="current" :title="`Current branch: ${label}. Click to switch.`" @click="toggle">
      <span class="label muted">Current branch</span>
      <span class="name">{{ label }}</span>
      <ChevronDownIcon class="caret muted" :size="14" :stroke-width="2" aria-hidden="true" />
    </button>
    <div v-if="open" class="menu">
      <input
        ref="input"
        v-model="filter"
        class="filter"
        placeholder="Switch to branch..."
        spellcheck="false"
        @input="active = 0"
        @keydown="onKey"
      />
      <div class="list">
        <h4 v-if="local.length">Local</h4>
        <div
          v-for="(b, i) in local"
          :key="b.fullRef"
          class="item"
          :class="{ current: b.isHead, focus: i === active }"
          :title="b.isHead ? `${b.branch} is checked out` : `git switch ${b.branch}`"
          @click="pick(b)"
          @mousemove="active = i"
        >
          <CheckIcon v-if="b.isHead" class="mark" :size="13" aria-hidden="true" />
          <span v-else class="mark" />
          <span class="item-name">{{ b.branch }}</span>
          <span class="when muted">{{ relativeTime(b.lastCommit) }}</span>
        </div>
        <h4 v-if="remote.length">Remote</h4>
        <div
          v-for="(b, i) in remote"
          :key="b.fullRef"
          class="item"
          :class="{ focus: local.length + i === active }"
          :title="`git switch ${b.branch}: a new local branch that tracks ${b.name}`"
          @click="pick(b)"
          @mousemove="active = local.length + i"
        >
          <span class="mark" />
          <span class="item-name">{{ b.name }}</span>
          <span class="when muted">{{ relativeTime(b.lastCommit) }}</span>
        </div>
        <div v-if="!items.length" class="none muted">No branch matches.</div>
      </div>
      <div class="footer">
        <button title="Create a branch and switch to it" @click="newBranch">New branch...</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.switcher {
  position: relative;
  padding-left: 0.5rem;
  border-left: 0.0625rem solid var(--border);
}

.current {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  max-width: 22rem;
  min-width: 0;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: 0.6875rem;
  white-space: nowrap;
}

.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.caret {
  flex: none;
  align-self: center;
}

.menu {
  position: absolute;
  top: calc(100% + 0.25rem);
  left: 0.5rem;
  z-index: 20;
  display: flex;
  flex-direction: column;
  width: min(22rem, 96vw);
  max-height: 60vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
  padding: 0.25rem;
}

.filter {
  margin: 0.125rem 0.125rem 0.25rem;
}

.list {
  min-height: 0;
  overflow: auto;
}

h4 {
  margin: 0.375rem 0.5rem 0.125rem;
  font-size: 0.6875rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.item {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.3125rem 0.5rem;
  border-radius: 0.25rem;
  cursor: default;
}

.item.focus {
  background: var(--bg-hover);
}

.item.current .item-name {
  font-weight: 600;
}

.mark {
  flex: none;
  width: 0.8125rem;
  color: var(--accent);
}

.item-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  margin-left: auto;
  padding-left: 0.75rem;
  font-size: 0.6875rem;
  white-space: nowrap;
}

.none {
  padding: 0.375rem 0.5rem;
}

.footer {
  display: flex;
  gap: 0.375rem;
  border-top: 0.0625rem solid var(--border);
  margin-top: 0.25rem;
  padding: 0.375rem 0.25rem 0.125rem;
}
</style>
