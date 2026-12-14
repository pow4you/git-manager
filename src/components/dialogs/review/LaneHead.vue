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
  padding: 0 var(--s2);
}

.lane-name {
  display: flex;
  align-items: center;
  gap: var(--s5);
  font-weight: 600;
}

.lane-name input {
  min-width: 14rem;
  font: inherit;
  font-family: var(--mono);
  font-size: var(--fs);
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--accent);
  border-radius: var(--radius);
  padding: 0.0625rem var(--s5);
}

.lane-kind {
  font-weight: 400;
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.spacer {
  flex: 1;
}

.lane-reason {
  margin: var(--s2) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-muted);
}
</style>
