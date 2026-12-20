<script setup lang="ts">
// Element: opens the file in the IDE at its first change. Not for a deleted file.
import { SquareArrowOutUpRightIcon } from "@lucide/vue";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useAppVM } from "@/viewmodels/app";

const diff = useDiff();
const settings = useAppVM();
</script>

<template>
  <Button :disabled="diff.deleted" :title="t('diff.openTitle')" @click="diff.open(diff.firstLine)">
    <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
    {{ t("diff.open", { ide: settings.ideName }) }}
  </Button>
</template>
