<script setup lang="ts">
// Element: closes the dialog without doing anything. Not while it is busy.
import { t } from "@/i18n";

defineProps<{ busy?: boolean }>();
</script>

<template>
  <button type="button" :disabled="busy">{{ t("common.cancel") }}</button>
</template>
