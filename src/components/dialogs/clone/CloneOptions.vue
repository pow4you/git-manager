<script setup lang="ts">
// Box: the folded Options part: a one-line summary ("Everything", as plain `git clone`) and, open,
// one row per option. The full size, when the forge says, sits on the right.
import { t } from "@/i18n";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import BranchesOption from "./BranchesOption.vue";
import { useClone } from "./clone";
import FilesOption from "./FilesOption.vue";
import FoldersOption from "./FoldersOption.vue";
import HistoryOption from "./HistoryOption.vue";
import SubmodulesOption from "./SubmodulesOption.vue";

const c = useClone();
</script>

<template>
  <section class="clone-options">
    <button type="button" class="quiet head" :aria-expanded="c.optionsOpen" @click="c.optionsOpen = !c.optionsOpen">
      <FoldChevron :open="c.optionsOpen" />
      <span class="title">{{ t("dialogs.clone.options.title") }}</span>
      <span class="summary muted" :title="c.summary">{{ c.summary }}</span>
      <span v-if="c.fullSize" class="size muted">{{ t("dialogs.clone.fullSize", { size: c.fullSize }) }}</span>
    </button>
    <div v-if="c.optionsOpen" class="rows">
      <HistoryOption />
      <FilesOption />
      <BranchesOption />
      <FoldersOption />
      <SubmodulesOption />
    </div>
  </section>
</template>

<style scoped>
.clone-options {
  margin-bottom: var(--s8);
}

.head {
  display: flex;
  align-items: center;
  gap: var(--s5);
  width: 100%;
  padding-left: 0;
  text-align: left;
}

.title {
  flex: none;
}

.summary {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.size {
  flex: none;
  font-size: var(--fs-sm);
}

.rows {
  display: flex;
  flex-direction: column;
  gap: var(--s8);
  padding: var(--s5) 0 var(--s5) var(--fold);
}
</style>
