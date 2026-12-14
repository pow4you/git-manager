<script setup lang="ts">
// Box: merge a branch into another, with a merge commit: what it brings, expected conflicts, the
// message and the command. Conflicts on a branch that is not checked out need a switch first.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogField from "../shared/DialogField.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import { provideMerge } from "./merge";
import MergeCommand from "./MergeCommand.vue";
import MergeConflicts from "./MergeConflicts.vue";
import MergeSubmit from "./MergeSubmit.vue";
import MergeSummary from "./MergeSummary.vue";
import MergeTargetLine from "./MergeTargetLine.vue";

const props = defineProps<{ request: DialogRequest<"merge"> }>();
const m = provideMerge(props.request);
</script>

<template>
  <DialogShell
    :title="t('dialogs.merge.title', { source: m.source })"
    :label="t('dialogs.merge.aria')"
    :busy="m.busy"
    :error="m.error"
    :width="35"
    @close="m.close"
  >
    <template #head><MergeTargetLine /></template>
    <MergeSummary />
    <template v-if="!m.loading && m.preview">
      <MergeConflicts v-if="m.preview.conflicts.length" />
      <template v-if="!m.preview.alreadyMerged">
        <DialogField class="message" :label="t('dialogs.merge.message')">
          <DialogTextarea v-model="m.message" rows="3" :disabled="m.busy" @input="m.touched = true" />
        </DialogField>
        <MergeCommand />
      </template>
    </template>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton :busy="m.busy" @click="m.close" />
      <MergeSubmit />
    </template>
  </DialogShell>
</template>

<style scoped>
.message {
  margin: var(--s8) 0 0;
}
</style>
