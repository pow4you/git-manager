<script setup lang="ts">
// Box: reshape a branch: the commit it builds on, its commits as steps (oldest first, in their
// new order), why they cannot be applied as they are, the step the conflict check expects to stop
// on and its files, what is rewritten and what keeps the old commits, a summary of the changes,
// and Apply.
import { ShuffleIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import KeptNote from "../shared/KeptNote.vue";
import RebaseReceipt from "../shared/RebaseReceipt.vue";
import { provideReshape } from "./reshape";
import StepItem from "./StepItem.vue";
import { useAppVM } from "@/viewmodels/app";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"reshape"> }>();
const r = provideReshape(props.request);
const settings = useAppVM();
</script>

<template>
  <DialogFrame :label="t('dialogs.reshape.aria')" :busy="r.busy" :error="r.error" :width="47.5" @close="r.close">
    <DialogHeader class="pb-8" :title="r.plan ? t('dialogs.reshape.title', { branch: r.plan.branch }) : t('dialogs.reshape.aria')">
      <i18n-t v-if="r.plan" keypath="dialogs.reshape.onTop" tag="p" class="text-muted">
        <template #base><span class="font-mono text-12">{{ shortSha(r.plan.base) }}</span></template>
        <template #subject>{{ r.plan.baseSubject }}</template>
      </i18n-t>
    </DialogHeader>
    <div class="flex-1 overflow-auto pt-5 px-21 pb-13">
      <Skeleton v-if="r.loading" :label="t('dialogs.reshape.loading')" shape="list" :n="5" />
      <KeptNote v-if="!r.loading && r.restored" class="mb-8" :busy="r.busy" @reset="r.startOver" />
      <ol v-if="!r.loading" class="list-none m-0 p-0 border border-border rounded-8">
        <StepItem v-for="(row, i) in r.rows" :key="row.hash" :row="row" :index="i" />
      </ol>
      <ul v-if="r.problems.length" class="mt-8 mx-0 mb-0 pl-21 text-danger">
        <li v-for="p in r.problems" :key="p">{{ p }}</li>
      </ul>
      <ConflictFiles
        v-if="r.stop"
        :message="t('dialogs.reshape.stops', { subject: r.stop.subject, ide: settings.ideName }, r.stop.files.length)"
        :files="r.stop.files"
      />
      <RebaseReceipt v-if="r.receipt" class="mt-8" :receipt="r.receipt" />
    </div>
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #note>{{ (r.plan ? r.summary + " " : "") + t("common.undoNote") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <Button variant="primary" :disabled="!r.canApply" @click="r.apply">
        <ShuffleIcon :size="14" aria-hidden="true" />
        {{ r.busy ? t("dialogs.reshape.applying") : t("dialogs.reshape.apply") }}
      </Button>
    </DialogFooter>
  </DialogFrame>
</template>
