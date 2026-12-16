<script setup lang="ts">
// Element: continues the operation in progress once it is ready.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";

const operations = useOperationsStore();
</script>

<template>
  <Button
    variant="primary"
    :disabled="operations.busy || !operations.canContinue"
    :title="operations.canContinue ? t('banners.continueTitle') : t('banners.notReady')"
    @click="operations.continueOp"
  >
    {{ t("banners.continue") }}
  </Button>
</template>
