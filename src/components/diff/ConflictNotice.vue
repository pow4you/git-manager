<script setup lang="ts">
// Element: the file has merge conflicts: how to resolve them.
import { t } from "@/i18n";
import { useDiff } from "@/composables/useDiff";
import { useSettingsStore } from "@/stores/settings";

const diff = useDiff();
const settings = useSettingsStore();
</script>

<template>
  <p v-if="diff.conflicted" class="notice">{{ t("diff.conflictNotice", { ide: settings.ideName }) }}</p>
</template>

<style scoped>
.notice {
  margin: var(--s13) var(--s13);
}
</style>
