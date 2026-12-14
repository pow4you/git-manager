<script setup lang="ts">
// Element: what stands in the way: a merge in the range, a window too small, or an error.
import { t } from "@/i18n";
import { useRedate } from "./redate";

const r = useRedate();
</script>

<template>
  <p v-if="r.hasMerge" class="error">{{ t("dialogs.redate.hasMerge") }}</p>
  <p v-else-if="r.planError" class="error">{{ r.planError }}</p>
  <p v-if="r.error" class="error">{{ r.error }}</p>
</template>

<style scoped>
.error {
  color: var(--danger);
  margin: var(--s8) var(--s21) 0;
}
</style>
