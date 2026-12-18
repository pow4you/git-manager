<script setup lang="ts">
// Element: the git command an action runs, shown small under it, below "Runs:".
import { t } from "@/i18n";
</script>

<template>
  <p class="mt-8 mx-0 mb-0 text-12 text-muted [overflow-wrap:anywhere]">
    <span class="block select-none">{{ t("common.runs") }}</span>
    <span class="font-mono"><slot /></span>
  </p>
</template>
