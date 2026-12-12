<script setup lang="ts">
// Box: a branch's name (to edit when it is new), what kind it is, Move to the checked-out branch,
// and why its commits go there.
import { GitBranchIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import MiniButton from "./MiniButton.vue";
import { HERE, type LaneState, useReview } from "./review";

defineProps<{ lane: LaneState }>();
const r = useReview();
</script>

<template>
  <div class="lane-head">
    <div class="lane-name">
      <GitBranchIcon :size="13" />
      <input
        v-if="lane.kind === 'new'"
        v-model="lane.branch"
        spellcheck="false"
        :disabled="r.busy"
        :aria-label="t('dialogs.review.newBranchName')"
      />
      <span v-else class="mono">{{ lane.branch || t("dialogs.review.detached") }}</span>
      <span class="lane-kind">{{ r.laneLine(lane) }}</span>
      <span class="spacer" />
      <MiniButton
        v-if="lane.id !== HERE"
        :disabled="r.busy"
        :title="t('dialogs.review.foldTitle', { branch: r.branch ?? '' })"
        @click="r.foldLane(lane.id)"
      >
        {{ t("dialogs.review.fold", { branch: r.branch ?? "" }) }}
      </MiniButton>
    </div>
    <p v-if="lane.reason" class="lane-reason">{{ lane.reason }}</p>
  </div>
</template>

<style scoped>
.lane-head {
  max-width: 45rem;
  padding: 0 0.125rem;
}

.lane-name {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  font-weight: 600;
}

.lane-name input {
  min-width: 14rem;
  font: inherit;
  font-family: var(--mono);
  font-size: 0.8125rem;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--accent);
  border-radius: var(--radius);
  padding: 0.0625rem 0.375rem;
}

.lane-kind {
  font-weight: 400;
  font-size: 0.75rem;
  color: var(--text-muted);
}

.spacer {
  flex: 1;
}

.lane-reason {
  margin: 0.125rem 0 0;
  font-size: 0.75rem;
  color: var(--text-muted);
}
</style>
