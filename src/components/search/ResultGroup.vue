<script setup lang="ts">
// Box: one kind of search result: a header, its results, and "N more" when some are hidden.
// Clicking "N more" leaves the cursor in the search field.
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import type { Result, ResultGroup, ResultKind } from "@/stores/search";
import ResultRow from "./ResultRow.vue";

defineProps<{ group: ResultGroup; active: string | null }>();
const emit = defineEmits<{ pick: [result: Result, el: HTMLElement]; hover: [key: string]; more: [] }>();

const TITLES: Record<ResultKind, MessageKey> = {
  recent: "search.groups.recent",
  action: "search.groups.action",
  branch: "search.groups.branch",
  tag: "search.groups.tag",
  stash: "search.groups.stash",
  commit: "search.groups.commit",
  file: "search.groups.file",
  repo: "search.groups.repo",
  setting: "search.groups.setting",
};
</script>

<template>
  <section class="group">
    <h4>{{ t(TITLES[group.kind]) }}</h4>
    <ResultRow
      v-for="r in group.results"
      :key="r.result.key"
      :result="r.result"
      :positions="r.positions"
      :active="active === `${group.kind}|${r.result.key}`"
      @click="emit('pick', r.result, $event.currentTarget as HTMLElement)"
      @mousemove="emit('hover', `${group.kind}|${r.result.key}`)"
    />
    <button v-if="group.more" class="more" @mousedown.prevent @click="emit('more')">{{ t("search.more", group.more) }}</button>
  </section>
</template>

<style scoped>
.group + .group {
  margin-top: var(--s5);
}

h4 {
  margin: var(--s5) var(--s8) var(--s2);
  font-size: var(--fs-xs);
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.more {
  margin: 0 0 var(--s2) var(--s34);
  padding: var(--s2) var(--s5);
  font-size: var(--fs-sm);
  border-color: transparent;
  background: transparent;
  color: var(--accent);
}

.more:hover {
  text-decoration: underline;
}
</style>
