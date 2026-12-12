<script setup lang="ts">
// Element: continues the operation in progress once it is ready.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";

const operations = useOperationsStore();
</script>

<template>
  <button
    class="primary"
    :disabled="operations.busy || !operations.canContinue"
    :title="operations.canContinue ? t('banners.continueTitle') : t('banners.notReady')"
    @click="operations.continueOp"
  >
    {{ t("banners.continue") }}
  </button>
</template>
