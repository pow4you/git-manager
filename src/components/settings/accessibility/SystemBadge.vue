<script setup lang="ts">
// Element: beside a setting that is as the system has it.
import { t } from "@/i18n";
</script>

<template>
  <span class="px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill font-normal whitespace-nowrap bg-badge-local text-badge-local-text">{{ t("settings.accessibility.fromSystem") }}</span>
</template>
