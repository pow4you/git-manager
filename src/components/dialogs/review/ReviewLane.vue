<script setup lang="ts">
// Box: one branch: its head, then its commits from left to right, and Add commit.
import { t } from "@/i18n";
import CommitColumn from "./CommitColumn.vue";
import LaneHead from "./LaneHead.vue";
import { type LaneState, useReview } from "./review";

defineProps<{ lane: LaneState }>();
const r = useReview();
</script>

<template>
  <div class="lane" :class="lane.kind">
    <LaneHead :lane="lane" />
    <div class="lane-cols">
      <CommitColumn v-for="g in r.groupsOf(lane.id)" :key="g.id" :group="g" />
      <button class="add-col" :disabled="r.busy" @click="r.newGroup(lane.id)">{{ t("dialogs.review.addCommit") }}</button>
    </div>
  </div>
</template>

<style scoped>
/* One branch: its name, where it starts, why the commits go there, then its commits. */
.lane {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  min-height: 0;
  padding: var(--s5);
  border: 0.0625rem solid var(--border);
  border-top: 0.1875rem solid var(--text-muted);
  border-radius: var(--radius);
}

.lane.new,
.lane.existing {
  border-top-color: var(--accent);
}

.lane-cols {
  flex: 1;
  min-height: 0;
  display: flex;

  gap: var(--s8);
  align-items: stretch;
}

.add-col {
  flex: 0 0 auto;
  align-self: flex-start;
}
</style>
