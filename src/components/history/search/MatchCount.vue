<script setup lang="ts">
// Element: where graph search stands: "Searching...", "No matches", or "3 of 12" (and a note when
// git found more than it lists).
import { computed } from "vue";
import { t } from "@/i18n";
import { useGraphSearchStore } from "@/stores/graphSearch";

const search = useGraphSearchStore();

const text = computed(() => {
  if (!search.query.trim()) return "";
  if (search.loading) return t("history.search.searching");
  if (!search.matches.length) return search.older ? "" : t("history.search.none");
  return t("history.search.count", { i: search.current + 1, n: search.matches.length });
});
</script>

<template>
  <span class="count" :title="search.truncated ? t('history.search.many', { n: search.matches.length + search.older }) : undefined">
    {{ text }}{{ search.truncated ? "+" : "" }}
  </span>
</template>

<style scoped>
.count {
  min-width: 4.5rem;
  font-size: var(--fs-sm);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
}
</style>
