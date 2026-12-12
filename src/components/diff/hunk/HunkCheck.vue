<script setup lang="ts">
// Element: stages a whole hunk, or unstages it in the staged section. Not for a commit's file.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const props = defineProps<{ section: SectionName; index: number }>();
const diff = useDiff();
</script>

<template>
  <button
    v-if="!diff.readonly"
    class="check"
    :class="{ on: props.section === 'staged' }"
    :disabled="diff.busy || !diff.lineStaging"
    :title="props.section === 'staged' ? t('diff.unstageHunk') : t('diff.stageHunk')"
    @click="diff.toggleHunk(props.section, props.index)"
  />
</template>

<style scoped>
.check {
  width: 0.875rem;
  height: 0.875rem;
  padding: 0;
  border: 0.09375rem solid var(--text-muted);
  border-radius: 0.1875rem;
  background: var(--bg);
  flex: none;
}

.check.on {
  background: var(--accent);
  border-color: var(--accent);
  position: relative;
}

.check.on::after {
  content: "";
  position: absolute;
  left: 50%;
  top: 45%;
  width: 0.1875rem;
  height: 0.375rem;
  border: solid var(--accent-contrast);
  border-width: 0 0.09375rem 0.09375rem 0;
  transform: translate(-50%, -50%) rotate(45deg);
}
</style>
