<script setup lang="ts">
// Element: stages a whole hunk, or unstages it in the staged section. Not for a commit's file.
import { CheckIcon } from "lucide-vue-next";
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
  >
    <CheckIcon v-if="props.section === 'staged'" :size="11" :stroke-width="3.5" />
  </button>
</template>

<style scoped>
.check {
  display: flex;
  align-items: center;
  justify-content: center;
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
  color: var(--accent-contrast);
}
</style>
