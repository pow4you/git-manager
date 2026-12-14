<script setup lang="ts">
// Element: the chevron on a merge row: folds away the commits that came in only through its
// other parents, and shows how many it hides while folded.
import type { Row } from "@/api";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";

const props = defineProps<{ row: Row }>();
const repo = useRepoStore();

function toggle() {
  repo.setFolded([props.row.hash], props.row.folded === null);
}
</script>

<template>
  <button
    class="merge-fold"
    :class="{ folded: row.folded !== null }"
    :title="row.folded !== null ? t('history.graph.unfold', { n: row.folded }) : t('history.graph.fold')"
    @click.stop="toggle"
    @pointerdown.stop
    @dblclick.stop
  >
    <FoldChevron :open="row.folded === null" />
    <span v-if="row.folded !== null" class="count">+{{ row.folded }}</span>
  </button>
</template>

<style scoped>
.merge-fold {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 0.0625rem;
  height: 1rem;
  padding: 0 var(--s2);
  border: none;
  border-radius: 0.25rem;
  background: transparent;
  color: var(--text-muted);
  font-size: var(--fs-xs);
}

.merge-fold:hover {
  background: var(--bg-hover);
  color: var(--text);
}

.merge-fold:hover :deep(.fold) {
  color: inherit;
}

.merge-fold.folded {
  background: var(--bg-subtle);
}
</style>
