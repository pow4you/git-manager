<script setup lang="ts">
// Box: a rebase, merge or other operation in progress: what it needs, Continue (once it is ready)
// and Abort (puts the branch back); below, each file that was resolved from a recording, with the
// date it was recorded and Undo. Red while files are in conflict.
import { ArrowRightIcon, XIcon } from "@lucide/vue";
import { formatDate, formatWhen } from "@/format";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useRewriteVM } from "@/viewmodels/rewrite";

const rewrite = useRewriteVM();
</script>

<template>
  <div
    v-if="rewrite.message"
    class="grid gap-5 py-8 px-13 border-b border-border"
    :class="rewrite.op?.conflicted.length ? 'bg-diff-del text-fg' : 'bg-badge-local text-badge-local-text'"
  >
    <div class="flex items-center justify-between gap-13">
      <span>{{ rewrite.message }}</span>
      <span class="flex shrink-0 gap-5">
        <Button
          variant="primary"
          :disabled="rewrite.busy || !rewrite.canContinue"
          :title="rewrite.canContinue ? t('banners.continueTitle') : t('banners.notReady')"
          @click="rewrite.continueOp"
        >
          <ArrowRightIcon :size="14" aria-hidden="true" />
          {{ t("banners.continue") }}
        </Button>
        <Button :disabled="rewrite.busy" :title="t('banners.abortTitle')" @click="rewrite.abortOp">
          <XIcon :size="14" aria-hidden="true" />
          {{ t("banners.abort") }}
        </Button>
      </span>
    </div>
    <ul v-if="rewrite.recordings.used.length" class="recorded grid gap-3 list-none m-0 p-0 max-h-[9rem] overflow-y-auto">
      <li v-for="(f, i) in rewrite.recordings.used" :key="f.path" class="flex items-center gap-8 min-w-0 text-12">
        <span class="min-w-0 truncate font-mono" :title="f.path">{{ f.path }}</span>
        <span class="flex-none px-5 rounded-8 bg-bg-subtle border border-border text-muted" :title="formatDate(f.recorded)">{{ t("banners.recordedOn", { date: formatWhen(f.recorded) }) }}</span>
        <Button class="flex-none py-px px-5 text-12" :disabled="rewrite.busy" :title="t('banners.undoRecordedTitle', { file: f.path })" @click="rewrite.recordings.undo(f)">{{ t("banners.undoRecorded") }}</Button>
        <Button v-if="i === 0" variant="quiet" class="flex-none ml-auto py-px px-5 text-12" @click="rewrite.recordings.open">{{ t("banners.recordings") }}</Button>
      </li>
    </ul>
  </div>
</template>
