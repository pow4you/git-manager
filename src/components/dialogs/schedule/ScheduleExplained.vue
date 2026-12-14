<script setup lang="ts">
// Element: what will be queued; for a commit, its message too.
import { t } from "@/i18n";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <p v-if="s.mode === 'push'" class="muted">{{ t("dialogs.schedule.pushExplained", { branch: s.branch }) }}</p>
  <i18n-t v-else-if="s.mode === 'drip'" keypath="dialogs.schedule.dripExplained" tag="p" class="muted">
    <template #command><span class="mono">git push &lt;remote&gt; &lt;commit&gt;:{{ s.branch }}</span></template>
    <template #branch>{{ s.branch }}</template>
  </i18n-t>
  <template v-else>
    <p class="muted">{{ t("dialogs.schedule.commitExplained", { branch: s.branch }) }}</p>
    <blockquote class="message">{{ s.message }}</blockquote>
  </template>
</template>

<style scoped>
.message {
  margin: 0;
  padding: var(--s5) var(--s8);
  white-space: pre-wrap;
  border-left: 0.1875rem solid var(--border);
  background: var(--bg-subtle);
  max-height: 7.5rem;
  overflow: auto;
}
</style>
