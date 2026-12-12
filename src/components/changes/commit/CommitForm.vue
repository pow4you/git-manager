<script setup lang="ts">
// Box: the message and the ways to commit: Commit (Enter in the summary), Later, Commit here
// instead when the commit would go elsewhere, and Suggest split.
import { useCommitPlanStore } from "@/stores/commitPlan";
import ChildReason from "./ChildReason.vue";
import CommitButton from "./CommitButton.vue";
import CommitHereButton from "./CommitHereButton.vue";
import CommitLaterButton from "./CommitLaterButton.vue";
import DescriptionInput from "./DescriptionInput.vue";
import OrRule from "./OrRule.vue";
import SuggestButton from "./SuggestButton.vue";
import SuggestSplitButton from "./SuggestSplitButton.vue";
import SummaryInput from "./SummaryInput.vue";

const plan = useCommitPlanStore();
</script>

<template>
  <form class="commit" @submit.prevent="plan.commit()">
    <div class="summary-row">
      <SummaryInput class="grow" />
      <SuggestButton />
    </div>
    <DescriptionInput />
    <div class="commit-row">
      <CommitButton class="grow" />
      <CommitLaterButton />
    </div>
    <ChildReason />
    <div v-if="plan.elsewhere" class="split-row">
      <CommitHereButton />
    </div>
    <OrRule />
    <SuggestSplitButton />
  </form>
</template>

<style scoped>
.commit {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.625rem 0.75rem;
  border-top: 0.0625rem solid var(--border);
  background: var(--bg-subtle);
}

.summary-row,
.commit-row,
.split-row {
  display: flex;
  gap: 0.375rem;
}

.split-row {
  align-items: center;
}

.grow {
  flex: 1;
  min-width: 0;
}
</style>
