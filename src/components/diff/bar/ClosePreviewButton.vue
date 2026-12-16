<script setup lang="ts">
// Element: closes the file previewed below the graph.
import { XIcon } from "lucide-vue-next";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import { useHistoryStore } from "@/stores/history";

const diff = useDiff();
const history = useHistoryStore();

function close() {
  if (diff.source.file) history.workTreePreview = null;
  else history.preview = null;
}
</script>

<template>
  <button v-if="diff.source.closable" class="close" :title="t('diff.close')" :aria-label="t('diff.closeLabel')" @click="close">
    <XIcon :size="14" aria-hidden="true" />
  </button>
</template>

<style scoped>
.close {
  display: inline-flex;
  align-items: center;
  padding: var(--s5) var(--s5);
}
</style>
