<script setup lang="ts">
// Box: the review sheet: how it works, the board of branches and commits, the options for the
// whole plan, and Confirm.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConfirmButtons from "./ConfirmButtons.vue";
import MergeBackOption from "./MergeBackOption.vue";
import ReviewBoard from "./ReviewBoard.vue";
import ReviewCheck from "./ReviewCheck.vue";
import ReviewIntro from "./ReviewIntro.vue";
import ReviewNote from "./ReviewNote.vue";
import { provideReview } from "./review";
import StaggerOption from "./StaggerOption.vue";

const props = defineProps<{ request: DialogRequest<"review"> }>();
const r = provideReview(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.review.title')" :busy="r.busy" :width="87.5" :height="51.25" :vw="97" :vh="94" @close="r.close">
    <DialogHeader class="head" :title="t('dialogs.review.title')"><ReviewIntro /></DialogHeader>
    <ReviewBoard />
    <MergeBackOption v-if="r.otherLanes.length" />
    <StaggerOption v-if="r.stagger" />
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #start>
        <button v-if="r.otherLanes.length" :disabled="r.busy" :title="t('dialogs.review.everythingTitle')" @click="r.allHere">
          {{ t("dialogs.review.everything", { branch: r.branch ?? "" }) }}
        </button>
        <ReviewCheck v-model="r.stagger" :title="t('dialogs.review.staggerTitle')" :disabled="r.busy">
          {{ t("dialogs.review.stagger") }}
        </ReviewCheck>
      </template>
      <template #note><ReviewNote /></template>
      <button v-if="r.misordered" :disabled="r.busy" :title="t('dialogs.review.reorderTitle')" @click="r.reorder">
        {{ t("dialogs.review.reorder") }}
      </button>
      <CancelButton :busy="r.busy" @click="r.close" />
      <ConfirmButtons />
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
</style>
