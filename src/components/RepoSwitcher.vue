<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import type { RepoEntry } from "../api";

defineProps<{ repos: RepoEntry[]; current: RepoEntry | null }>();
const emit = defineEmits<{ select: [repo: RepoEntry]; add: []; remove: [repo: RepoEntry] }>();

const open = ref(false);
const root = ref<HTMLElement | null>(null);

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) open.value = false;
}
onMounted(() => document.addEventListener("mousedown", onDocClick));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocClick));

function pick(repo: RepoEntry) {
  open.value = false;
  emit("select", repo);
}

function add() {
  open.value = false;
  emit("add");
}
</script>

<template>
  <div ref="root" class="switcher">
    <button class="current" @click="open = !open">
      <span class="label muted">Repository</span>
      <span class="name">{{ current?.name ?? "None" }}</span>
      <span class="caret muted">&#9662;</span>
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
        <button @click="add">Add repository...</button>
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
  gap: 8px;
  min-width: 220px;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: 11px;
}

.name {
  font-weight: 600;
}

.caret {
  margin-left: auto;
  font-size: 10px;
}

.menu {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  z-index: 20;
  width: 380px;
  max-height: 60vh;
  overflow: auto;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.15);
  padding: 4px;
}

.item {
  display: grid;
  grid-template-columns: 1fr auto;
  padding: 6px 8px;
  border-radius: 4px;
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
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.remove {
  grid-column: 2;
  grid-row: 1 / span 2;
  align-self: center;
  font-size: 12px;
  visibility: hidden;
}

.item:hover .remove {
  visibility: visible;
}

.footer {
  border-top: 1px solid var(--border);
  margin-top: 4px;
  padding: 6px 4px 2px;
}
</style>
