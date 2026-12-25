<script setup lang="ts">
// Element: Reset, for what was picked by hand: back to what the system says.
import { RotateCcwIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
</script>

<template>
  <Button :title="t('settings.accessibility.resetTitle')"><RotateCcwIcon :size="14" aria-hidden="true" />{{ t("settings.accessibility.reset") }}</Button>
</template>
