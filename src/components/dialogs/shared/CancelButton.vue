<script setup lang="ts">
// Element: closes the dialog without doing anything. Not while it is busy.
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";

defineProps<{ busy?: boolean }>();
</script>

<template>
  <Button type="button" :disabled="busy">{{ t("common.cancel") }}</Button>
</template>
