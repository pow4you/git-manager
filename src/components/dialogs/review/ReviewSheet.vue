<script setup lang="ts">
// Box: the review sheet: what it shows and how to use it; the board (the changes left uncommitted,
// pinned at the left, then a lane per branch); merging the new branches back and what happens to
// your files; the window the commit dates are spread over and the dates that gives; and Confirm
// (Confirm anyway while some blocks will not build) or Later, which queues the board for a set
// time. The note says which blocks will not build,
// how many changes stay uncommitted, and what comes afterwards.
import { ArrowUpDownIcon, ClockIcon, GitCommitHorizontalIcon, LayersIcon, TriangleAlertIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import ColumnHint from "../shared/ColumnHint.vue";
import ColumnTitle from "../shared/ColumnTitle.vue";
import KeptNote from "../shared/KeptNote.vue";
import SpreadFields from "../shared/SpreadFields.vue";
import BlockCard from "./BlockCard.vue";
import OptionsRow from "./OptionsRow.vue";
import PlanColumn from "./PlanColumn.vue";
import ReviewCheck from "./ReviewCheck.vue";
import ReviewLane from "./ReviewLane.vue";
import { OUT, provideReview } from "./review";
import { useChangesVM } from "@/viewmodels/changes";

const props = defineProps<{ request: DialogRequest<"review"> }>();
const r = provideReview(props.request);
const support = useChangesVM().support;

const intro = computed(() =>
  [
    t("dialogs.review.intro", { what: r.plan.staged ? t("dialogs.review.whatStaged") : t("dialogs.review.whatAll") }),
    r.splitting ? t("dialogs.review.confirmOnce") : t("dialogs.review.confirmUndo"),
  ].join(" "),
);
const note = computed(() => {
  const parts: string[] = [];
  if (r.warnings) parts.push(t("dialogs.review.warnings", { n: r.warnings }, r.warnings));
  if (r.outCards.length) parts.push(t("dialogs.review.leftCount", { n: r.outCards.length }));
  parts.push(r.splitting ? t("dialogs.review.continueAfter") : t("common.undoNote"));
  return parts.join(" ");
});
</script>

<template>
  <DialogFrame :label="t('dialogs.review.title')" :busy="r.busy" :error="r.error" :width="87.5" :height="51.25" :vw="97" :vh="94" @close="r.close">
    <DialogHeader class="pb-8" :title="t('dialogs.review.title')"><p class="text-muted">{{ intro }}</p></DialogHeader>
    <div
      class="flex-1 min-h-0 flex gap-8 items-stretch overflow-x-auto pt-8 px-21 pb-13"
      @scroll="r.scrolled = ($event.target as HTMLElement).scrollLeft > 0"
    >
      <PlanColumn :target="OUT" :hint="t('dialogs.review.leaveUncommitted')">
        <ColumnTitle>{{ t("dialogs.review.leftUncommitted") }}</ColumnTitle>
        <ColumnHint v-if="!r.outCards.length">{{ t("dialogs.review.outHint") }}</ColumnHint>
        <BlockCard v-for="card in r.sorted(r.outCards)" :key="card.key" :card="card" :col="OUT" />
      </PlanColumn>
      <ReviewLane v-for="lane in r.shownLanes" :key="lane.id" :lane="lane" />
    </div>
    <!-- Not above the board: the first button gets the focus, and Enter must not drop the text. -->
    <OptionsRow v-if="r.restored"><KeptNote :busy="r.busy" @reset="r.startOver" /></OptionsRow>
    <OptionsRow v-if="r.otherLanes.length">
      <ReviewCheck v-if="r.newLanes.length" v-model="r.mergeBack" :disabled="r.busy">
        {{
          r.newLanes.length === 1
            ? t("dialogs.review.mergeBackOne", { name: r.newLanes[0].branch, branch: r.branch ?? "" })
            : t("dialogs.review.mergeBackMany", { branch: r.branch ?? "" })
        }}
      </ReviewCheck>
      <span class="text-12 text-muted">{{ r.leaveNote }}</span>
    </OptionsRow>
    <OptionsRow v-if="r.stagger" :problem="r.staggerError">
      <SpreadFields v-model="r.win" :disabled="r.busy" />
      <span class="text-12" :class="r.staggerError ? 'text-danger' : 'text-muted'">{{ r.staggerError ?? r.staggerSummary }}</span>
    </OptionsRow>
    <OptionsRow v-if="support.can">
      <ReviewCheck v-model="support.adding" :disabled="r.busy">{{ t("changes.support.add") }}</ReviewCheck>
      <span class="text-12 text-muted">{{ support.line }}</span>
    </OptionsRow>
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #start>
        <Button v-if="r.otherLanes.length" :disabled="r.busy" :title="t('dialogs.review.everythingTitle')" @click="r.allHere">
          <LayersIcon :size="14" aria-hidden="true" />
          {{ t("dialogs.review.everything", { branch: r.branch ?? "" }) }}
        </Button>
        <ReviewCheck v-model="r.stagger" :title="t('dialogs.review.staggerTitle')" :disabled="r.busy">
          {{ t("dialogs.review.stagger") }}
        </ReviewCheck>
      </template>
      <template #note>{{ note }}</template>
      <Button v-if="r.misordered" :disabled="r.busy" :title="t('dialogs.review.reorderTitle')" @click="r.reorder">
        <ArrowUpDownIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.review.reorder") }}
      </Button>
      <CancelButton :busy="r.busy" @click="r.close" />
      <Button
        v-if="r.branch && !r.splitting"
        :disabled="!r.canWrite || r.warnings > 0"
        :title="r.warnings ? r.confirmTitle : t('dialogs.review.queueTitle')"
        @click="r.later"
      >
        <ClockIcon :size="14" aria-hidden="true" />
        {{ t("changes.commit.later") }}
      </Button>
      <Button v-if="r.warnings" :disabled="!r.canWrite" :title="t('dialogs.review.confirmAnywayTitle')" @click="r.confirm">
        <TriangleAlertIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.review.confirmAnyway") }}
      </Button>
      <Button variant="primary" :disabled="!r.canWrite || r.warnings > 0" :title="r.confirmTitle" @click="r.confirm">
        <GitCommitHorizontalIcon :size="14" aria-hidden="true" />
        {{ r.busy ? t("dialogs.review.committing") : r.confirmLabel }}
      </Button>
    </DialogFooter>
  </DialogFrame>
</template>
