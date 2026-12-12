<script setup lang="ts">
// Element: commits what is staged as one commit; says where it goes. Submits the form.
import { computed } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";

const changes = useChangesStore();
const plan = useCommitPlanStore();

const text = computed(() => {
  const l = plan.elsewhere;
  if (l) return l.kind === "new" ? t("changes.commit.toNewBranch", { branch: l.branch }) : t("changes.commit.to", { branch: l.branch });
  const n = changes.stagedCount;
  const branch = plan.branch;
  if (plan.splitting) return branch ? t("changes.commit.partTo", { branch }, n) : t("changes.commit.part", n);
  return branch ? t("changes.commit.filesTo", { branch }, n) : t("changes.commit.files", n);
});
</script>

<template>
  <button
    class="primary"
    :class="{ 'new-branch': plan.elsewhere }"
    type="submit"
    :disabled="!plan.canCommit"
    :title="changes.stagedCount ? t('changes.commit.title') : t('changes.commit.nothingStaged')"
  >
    {{ text }}
  </button>
</template>

<style scoped>
.primary {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* The new branch's name matters more than one line: let it wrap. */
.primary.new-branch {
  white-space: normal;
  overflow-wrap: anywhere;
  line-height: 1.3;
}
</style>
