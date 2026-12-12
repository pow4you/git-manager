<script setup lang="ts">
// Box: System, Light or Dark, as one switch.
import { t } from "@/i18n";
import ThemeOption from "./ThemeOption.vue";
</script>

<template>
  <span class="segmented" role="radiogroup" :aria-label="t('settings.general.theme')">
    <ThemeOption theme="system" />
    <ThemeOption theme="light" />
    <ThemeOption theme="dark" />
  </span>
</template>

<style scoped>
.segmented {
  display: inline-flex;
  justify-self: start;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.125rem;
  gap: 0.125rem;
  background: var(--bg-subtle);
}
</style>
