<script setup lang="ts">
// Element: commits what is staged as one commit to the checked-out branch. Submits the form.
import { GitCommitHorizontalIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";
import Button from "@/components/ui/Button.vue";

const changes = useChangesStore();
const plan = useCommitPlanStore();

const text = computed(() => {
  const n = changes.stagedCount;
  const branch = plan.branch;
  if (plan.splitting) return branch ? t("changes.commit.partTo", { branch }, n) : t("changes.commit.part", n);
  return branch ? t("changes.commit.filesTo", { branch }, n) : t("changes.commit.files", n);
});
</script>

<template>
  <Button
    variant="primary"
    class="overflow-hidden text-ellipsis whitespace-nowrap"
    type="submit"
    :disabled="!plan.canCommit"
    :title="changes.stagedCount ? t('changes.commit.title') : t('changes.commit.nothingStaged')"
  >
    <GitCommitHorizontalIcon :size="14" aria-hidden="true" />
    {{ text }}
  </Button>
</template>
