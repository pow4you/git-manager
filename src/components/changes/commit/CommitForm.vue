<script setup lang="ts">
// Box: the message and the two ways to commit: Commit to the checked-out branch (Enter in the
// summary, Ctrl+Enter in either field) or Later, and Split into commits on their branches.
import { useCommitPlanStore } from "@/stores/commitPlan";
import CommitButton from "./CommitButton.vue";
import CommitLaterButton from "./CommitLaterButton.vue";
import DescriptionInput from "./DescriptionInput.vue";
import OrRule from "./OrRule.vue";
import SuggestButton from "./SuggestButton.vue";
import SuggestSplitButton from "./SuggestSplitButton.vue";
import SummaryInput from "./SummaryInput.vue";

const plan = useCommitPlanStore();
</script>

<template>
  <form class="commit" @submit.prevent="plan.commit(true)" @keydown.enter.ctrl.prevent="plan.commit(true)">
    <div class="summary-row">
      <SummaryInput class="grow" />
      <SuggestButton />
    </div>
    <DescriptionInput />
    <div class="commit-row">
      <CommitButton class="grow" />
      <CommitLaterButton />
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
.commit-row {
  display: flex;
  gap: 0.375rem;
}

.grow {
  flex: 1;
  min-width: 0;
}
</style>
