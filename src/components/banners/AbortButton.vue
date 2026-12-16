<script setup lang="ts">
// Element: stops the operation in progress and puts the branch back.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";

const operations = useOperationsStore();
</script>

<template>
  <Button :disabled="operations.busy" :title="t('banners.abortTitle')" @click="operations.abortOp">
    {{ t("banners.abort") }}
  </Button>
</template>
