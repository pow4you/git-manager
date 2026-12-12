<script setup lang="ts">
// Element: stops the operation in progress and puts the branch back.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";

const operations = useOperationsStore();
</script>

<template>
  <button :disabled="operations.busy" :title="t('banners.abortTitle')" @click="operations.abortOp">
    {{ t("banners.abort") }}
  </button>
</template>
