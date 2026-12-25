<script setup lang="ts">
// Box: one branch: its head (its name, to edit when it is new, and what is wrong with it; what kind it is; Move to the
// checked-out branch; why its commits go there), then its commits from left to right, and Add
// commit.
import { GitBranchIcon, PlusIcon } from "@lucide/vue";
import { ref } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import CommitColumn from "./CommitColumn.vue";
import MiniButton from "./MiniButton.vue";
import { HERE, type LaneState, useReview } from "./review";
import { useFieldShake } from "../shared/formCheck";

const props = defineProps<{ lane: LaneState }>();
const r = useReview();
const head = ref<HTMLElement | null>(null);
useFieldShake(head, () => r.nameProblem(props.lane));
</script>

<template>
  <div
    class="lane flex-none flex flex-col gap-5 min-h-0 p-5 border border-border border-t-[0.1875rem] rounded-8"
    :class="lane.kind === 'new' || lane.kind === 'existing' ? 'border-t-accent' : 'border-t-muted'"
  >
    <div ref="head" class="lane-head max-w-[45rem] py-0 px-2">
      <div class="flex items-center gap-5 font-semibold">
        <GitBranchIcon :size="13" />
        <input
          v-if="lane.kind === 'new'"
          v-model="lane.branch"
          class="min-w-[14rem] py-px px-5 font-mono text-13 [font-weight:inherit] leading-[inherit] text-inherit bg-bg border rounded-8"
          :class="r.nameProblem(lane) ? 'border-danger' : 'border-accent'"
          spellcheck="false"
          @input="lane.typed = true"
          :disabled="r.busy"
          :aria-label="t('dialogs.review.newBranchName')"
          :aria-invalid="!!r.nameProblem(lane) || undefined"
        />
        <span v-else class="font-mono text-12">{{ lane.branch || t("dialogs.review.detached") }}</span>
        <span class="font-normal text-12 text-muted">{{ r.laneLine(lane) }}</span>
        <span class="flex-1" />
        <MiniButton
          v-if="lane.id !== HERE"
          :disabled="r.busy"
          :title="t('dialogs.review.foldTitle', { branch: r.branch ?? '' })"
          @click="r.foldLane(lane.id)"
        >
          {{ t("dialogs.review.fold", { branch: r.branch ?? "" }) }}
        </MiniButton>
      </div>
      <p v-if="r.nameProblem(lane)" class="mt-2 mx-0 mb-0 text-12 text-danger">{{ r.nameProblem(lane) }}</p>
      <p v-if="lane.reason" class="mt-2 mx-0 mb-0 text-12 text-muted">{{ lane.reason }}</p>
    </div>
    <div class="flex-1 min-h-0 flex gap-8 items-stretch">
      <CommitColumn v-for="g in r.groupsOf(lane.id)" :key="g.id" :group="g" />
      <Button class="flex-none self-start" :disabled="r.busy" @click="r.newGroup(lane.id)"><PlusIcon :size="14" aria-hidden="true" />{{ t("dialogs.review.addCommit") }}</Button>
    </div>
  </div>
</template>
