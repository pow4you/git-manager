<script setup lang="ts">
// Box: merge a branch into another, with a merge commit: into which target, what it brings
// (checking, already merged, or how many commits, and that the target is not checked out),
// expected conflicts and where to resolve them, the message and the commands (on one line; the
// tooltip has all of it). Conflicts on a branch that is not checked out need a switch first, so
// then the button switches and merges.
import { GitMergeIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import DialogField from "../shared/DialogField.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import HeadSelect from "../shared/HeadSelect.vue";
import KeptNote from "../shared/KeptNote.vue";
import { provideMerge } from "./merge";
import { useAppVM } from "@/viewmodels/app";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"merge"> }>();
const m = provideMerge(props.request);
const settings = useAppVM();

const conflictMessage = computed(() => {
  const p = m.preview;
  if (!p) return "";
  return p.targetCheckedOut
    ? t("dialogs.merge.conflictsHere", { ide: settings.ideName }, p.conflicts.length)
    : t("dialogs.merge.conflictsElsewhere", { target: m.target }, p.conflicts.length);
});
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
    <template #head>
      <i18n-t keypath="dialogs.merge.into" tag="label">
        <template #target>
          <HeadSelect v-model="m.target" :disabled="m.busy">
            <SelectOption v-for="b in m.targets" :key="b" :value="b">{{ b }}</SelectOption>
          </HeadSelect>
        </template>
      </i18n-t>
    </template>
    <Skeleton v-if="m.loading" class="my-8" :label="t('dialogs.merge.checking')" shape="list" :n="4" />
    <template v-else-if="m.preview">
      <p v-if="m.preview.alreadyMerged" class="my-[1em]">{{ t("dialogs.merge.alreadyMerged", { target: m.target, source: m.source }) }}</p>
      <p v-else class="my-[1em]">
        {{ t("dialogs.merge.brings", { source: m.source, target: m.target }, m.preview.commits) }}
        <span v-if="!m.preview.targetCheckedOut" class="text-muted">{{ t("dialogs.merge.notCheckedOut", { target: m.target }) }}</span>
      </p>
    </template>
    <template v-if="!m.loading && m.preview">
      <ConflictFiles v-if="m.preview.conflicts.length" :message="conflictMessage" :files="m.preview.conflicts" />
      <template v-if="!m.preview.alreadyMerged">
        <KeptNote v-if="m.restored" class="mt-8" :busy="m.busy" @reset="m.startOver" />
        <DialogField class="mt-8 mb-0" :label="t('dialogs.merge.message')">
          <DialogTextarea v-model="m.message" rows="3" :placeholder="m.preview.message" :disabled="m.busy" @input="m.touched = true" />
        </DialogField>
        <p class="mt-8 mx-0 mb-0 font-mono text-12 text-muted truncate" :title="m.command">{{ m.command }}</p>
      </template>
    </template>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton :busy="m.busy" @click="m.close" />
      <Button
        v-if="m.needsSwitch"
        variant="primary"
        :disabled="m.busy || m.loading"
        :title="`git switch ${m.target}, then git merge --no-ff ${m.source}`"
        @click="m.merge(true)"
      >
        <GitMergeIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.merge.switchAndMerge", { target: m.target }) }}
      </Button>
      <Button
        v-else
        variant="primary"
        :disabled="m.busy || m.loading || !m.preview || m.preview.alreadyMerged"
        @click="m.merge()"
      >
        <GitMergeIcon :size="14" aria-hidden="true" />
        {{ m.busy ? t("dialogs.merge.merging") : t("dialogs.merge.mergeInto", { target: m.target }) }}
      </Button>
    </template>
  </DialogShell>
</template>
