<script setup lang="ts">
// Element: stops what a dialog is running (a clone, a fetch); takes Cancel's place while busy.
import { CircleStopIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
</script>

<template>
  <Button type="button"><CircleStopIcon :size="14" aria-hidden="true" />{{ t("common.stop") }}</Button>
</template>
