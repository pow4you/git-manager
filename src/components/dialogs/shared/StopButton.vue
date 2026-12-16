<script setup lang="ts">
// Element: stops what a dialog is running (a clone, a fetch); takes Cancel's place while busy.
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
</script>

<template>
  <Button type="button">{{ t("common.stop") }}</Button>
</template>
