<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { ChevronDownIcon } from "lucide-vue-next";
import type { RepoEntry } from "../api";
import { useEscapeLayer } from "../layers";

defineProps<{ repos: RepoEntry[]; current: RepoEntry | null }>();
const emit = defineEmits<{ select: [repo: RepoEntry]; add: []; create: []; clone: []; remove: [repo: RepoEntry] }>();

const open = ref(false);
const root = ref<HTMLElement | null>(null);
useEscapeLayer(
  () => (open.value = false),
  () => open.value,
);

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) open.value = false;
}
onMounted(() => document.addEventListener("mousedown", onDocClick));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocClick));

function pick(repo: RepoEntry) {
  open.value = false;
  emit("select", repo);
}

function act(what: "add" | "create" | "clone") {
  open.value = false;
  if (what === "add") emit("add");
  else if (what === "create") emit("create");
  else emit("clone");
}
</script>

<template>
  <div ref="root" class="switcher">
    <button class="current" @click="open = !open">
      <span class="label muted">Repository</span>
      <span class="name">{{ current?.name ?? "None" }}</span>
      <ChevronDownIcon class="caret muted" :size="14" :stroke-width="2" aria-hidden="true" />
    </button>
    <div v-if="open" class="menu">
      <div
        v-for="r in repos"
        :key="r.path"
        class="item"
        :class="{ active: r.path === current?.path }"
        :title="r.path"
        @click="pick(r)"
      >
        <span class="item-name">{{ r.name }}</span>
        <span class="item-path muted">{{ r.path }}</span>
        <button class="remove link" title="Remove from list (does not touch the folder)" @click.stop="emit('remove', r)">
          Remove
        </button>
      </div>
      <div v-if="repos.length === 0" class="item muted">No repositories added.</div>
      <div class="footer">
        <button title="Add a folder that already holds a git repository" @click="act('add')">Add existing...</button>
        <button title="git init a new repository" @click="act('create')">New...</button>
        <button title="Clone from GitHub or a URL" @click="act('clone')">Clone...</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.switcher {
  position: relative;
}

.current {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  /* Toolbar padding (0.625rem) + gap (0.5rem) + this = the sidebar edge, where the next separator sits. */
  width: calc(var(--sidebar-width) - 1.1875rem);
  min-width: 0;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: 0.6875rem;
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
  margin-left: auto;
  align-self: center;
}

.menu {
  position: absolute;
  top: calc(100% + 0.25rem);
  left: 0;
  z-index: 20;
  width: min(23.75rem, 96vw);
  max-height: 60vh;
  overflow: auto;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
  padding: 0.25rem;
}

.item {
  display: grid;
  grid-template-columns: 1fr auto;
  padding: 0.375rem 0.5rem;
  border-radius: 0.25rem;
  cursor: default;
}

.item:hover {
  background: var(--bg-hover);
}

.item.active .item-name {
  font-weight: 600;
}

.item-path {
  grid-column: 1;
  font-size: 0.6875rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.remove {
  grid-column: 2;
  grid-row: 1 / span 2;
  align-self: center;
  font-size: 0.75rem;
  visibility: hidden;
}

.item:hover .remove {
  visibility: visible;
}

.footer {
  display: flex;
  gap: 0.375rem;
  border-top: 0.0625rem solid var(--border);
  margin-top: 0.25rem;
  padding: 0.375rem 0.25rem 0.125rem;
}
</style>
