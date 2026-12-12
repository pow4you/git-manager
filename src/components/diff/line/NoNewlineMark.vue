<script setup lang="ts">
// Element: the file ends on this line without a newline.
import { t } from "@/i18n";
</script>

<template>
  <span class="eof muted" :title="t('diff.noNewlineTitle')">{{ " " + t("diff.noNewline") }}</span>
</template>

<style scoped>
.eof {
  font-style: italic;
}
</style>
