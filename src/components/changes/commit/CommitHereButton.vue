<script setup lang="ts">
// Element: commits to the checked-out branch after all, when the commit would go elsewhere.
import { t } from "@/i18n";
import { useCommitPlanStore } from "@/stores/commitPlan";

const plan = useCommitPlanStore();
</script>

<template>
  <button
    type="button"
    class="anyway"
    :disabled="!plan.canCommit"
    :title="t('changes.commit.hereTitle', { branch: plan.branch ?? '' })"
    @click="plan.commit(true)"
  >
    {{ t("changes.commit.here", { branch: plan.branch ?? "" }) }}
  </button>
</template>

<style scoped>
.anyway {
  padding: 0.125rem 0.5rem;
  font-size: 0.75rem;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.anyway:hover:not(:disabled) {
  color: var(--accent);
  background: var(--bg-hover);
}
</style>
