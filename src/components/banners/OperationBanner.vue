<script setup lang="ts">
// Box: a rebase, merge or other operation in progress: what it needs, Continue (once it is ready)
// and Abort (puts the branch back). Red while files are in conflict.
import { ArrowRightIcon, XIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";
import { useRewriteVM } from "@/viewmodels/rewrite";

const operations = useOperationsStore();
const rewrite = useRewriteVM();
</script>

<template>
  <div
    v-if="operations.message"
    class="flex items-center justify-between gap-13 py-8 px-13 border-b border-border"
    :class="rewrite.op?.conflicted.length ? 'bg-diff-del text-fg' : 'bg-badge-local text-badge-local-text'"
  >
    <span>{{ operations.message }}</span>
    <span class="flex shrink-0 gap-5">
      <Button
        variant="primary"
        :disabled="operations.busy || !operations.canContinue"
        :title="operations.canContinue ? t('banners.continueTitle') : t('banners.notReady')"
        @click="operations.continueOp"
      >
        <ArrowRightIcon :size="14" aria-hidden="true" />
        {{ t("banners.continue") }}
      </Button>
      <Button :disabled="operations.busy" :title="t('banners.abortTitle')" @click="operations.abortOp">
        <XIcon :size="14" aria-hidden="true" />
        {{ t("banners.abort") }}
      </Button>
    </span>
  </div>
</template>
