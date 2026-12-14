<script setup lang="ts">
// Element: what the detail pane says while no commit is shown.
import { useHistoryStore } from "@/stores/history";
import { t } from "@/i18n";

const history = useHistoryStore();
</script>

<template>
  <div class="empty muted">{{ history.loading ? t("history.detail.loading") : t("history.detail.empty") }}</div>
</template>

<style scoped>
.empty {
  padding: var(--s21) var(--s13);
}
</style>
