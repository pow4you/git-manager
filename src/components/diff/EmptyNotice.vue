<script setup lang="ts">
// Element: why no lines are shown: loading, too large, binary, not text, or no content change.
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const diff = useDiff();
</script>

<template>
  <p v-if="diff.emptyMessage" class="notice muted">
    {{ diff.emptyMessage }}
    <button v-if="diff.notDownloaded" class="link" :title="t('diff.empty.downloadTitle')" @click="diff.downloadContents()">
      {{ t("diff.empty.download") }}
    </button>
  </p>
</template>

<style scoped>
.notice {
  margin: var(--s13) var(--s13);
}
</style>
