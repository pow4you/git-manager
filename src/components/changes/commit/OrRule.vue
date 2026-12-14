<script setup lang="ts">
// Element: "or" between two choices, with a rule on each side.
import { t } from "@/i18n";
</script>

<template>
  <div class="or" aria-hidden="true">{{ t("changes.or") }}</div>
</template>

<style scoped>
.or {
  display: flex;
  align-items: center;
  gap: var(--s8);
  margin: var(--s2) 0;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.or::before,
.or::after {
  content: "";
  flex: 1;
  border-top: 0.0625rem solid color-mix(in srgb, var(--text-muted) 55%, transparent);
}
</style>
