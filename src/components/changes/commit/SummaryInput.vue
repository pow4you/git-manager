<script setup lang="ts">
// Element: the first line of the commit message. The Commit action (branch picker, search) puts
// the cursor here.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useUiStore } from "@/stores/ui";

const changes = useChangesStore();
const ui = useUiStore();
const input = ref<HTMLInputElement | null>(null);

watch(
  () => ui.commitFocus,
  () => void nextTick(() => input.value?.focus()),
);
</script>

<template>
  <input
    ref="input"
    v-model="changes.summary"
    class="summary"
    :placeholder="t('changes.summary')"
    :disabled="changes.busy"
  />
</template>

<style scoped>
.summary {
  font: inherit;
  font-weight: 600;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  user-select: text;
}
</style>
