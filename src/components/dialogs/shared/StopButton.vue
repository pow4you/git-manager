<script setup lang="ts">
// Element: stops what a dialog is running (a clone, a fetch); takes Cancel's place while busy.
import { t } from "@/i18n";
</script>

<template>
  <button type="button">{{ t("common.stop") }}</button>
</template>
