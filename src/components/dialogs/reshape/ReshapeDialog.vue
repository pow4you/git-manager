<script setup lang="ts">
// Box: reshape a branch: what it builds on, its commits as steps, what stands in the way, where
// it would stop on a conflict, a summary of the changes, and Apply.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import PlanBase from "./PlanBase.vue";
import ReshapeProblems from "./ReshapeProblems.vue";
import ReshapeStop from "./ReshapeStop.vue";
import { provideReshape } from "./reshape";
import StepList from "./StepList.vue";

const props = defineProps<{ request: DialogRequest<"reshape"> }>();
const r = provideReshape(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.reshape.aria')" :busy="r.busy" :width="47.5" @close="r.close">
    <DialogHeader class="head" :title="r.plan ? t('dialogs.reshape.title', { branch: r.plan.branch }) : t('dialogs.reshape.aria')">
      <PlanBase />
    </DialogHeader>
    <div class="body">
      <div v-if="r.loading" class="muted">{{ t("dialogs.reshape.loading") }}</div>
      <StepList v-else />
      <ReshapeProblems />
      <ReshapeStop />
    </div>
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #note>{{ (r.plan ? r.summary + " " : "") + t("common.undoNote") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <button class="primary" :disabled="!r.canApply" @click="r.apply">
        {{ r.busy ? t("dialogs.reshape.applying") : t("dialogs.reshape.apply") }}
      </button>
    </DialogFooter>
  </DialogFrame>
</template>

<style scoped>
.head {
  padding-bottom: var(--s8);
}

.head :deep(h2) {
  margin-bottom: var(--s5);
}

.body {
  flex: 1;
  overflow: auto;
  padding: var(--s5) var(--s21) var(--s13);
}
</style>
