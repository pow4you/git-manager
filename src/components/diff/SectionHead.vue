<script setup lang="ts">
// Element: a section's title, with how to stage or unstage its lines. Stays on top while
// scrolling. A commit's file has a title only when it is a merge.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const props = defineProps<{ name: SectionName }>();
const diff = useDiff();
</script>

<template>
  <h3 v-if="diff.section(props.name)?.title || !diff.readonly">
    {{ diff.section(props.name)?.title }}
    <span class="muted hint">{{
      diff.lineStaging ? (props.name === "staged" ? t("diff.hintUnstage") : t("diff.hintStage")) : ""
    }}</span>
  </h3>
</template>

<style scoped>
h3 {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  align-items: baseline;
  gap: var(--s8);
  margin: 0;
  padding: var(--s5) var(--s13);
  font-size: var(--fs-sm);
  font-weight: 600;
  background: var(--bg-subtle);
  border-bottom: 0.0625rem solid var(--border);
}

.hint {
  font-weight: normal;
}
</style>
