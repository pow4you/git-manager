<script setup lang="ts">
// Element: queues what is staged to be committed at a later time. Not while splitting a commit.
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";

const changes = useChangesStore();
const dialogs = useDialogsStore();
const plan = useCommitPlanStore();
const repo = useRepoStore();

function later() {
  dialogs.open("schedule", { mode: "commit", branch: repo.branchInfo?.head ?? "", message: changes.fullMessage() });
}
</script>

<template>
  <button
    v-if="!plan.splitting"
    type="button"
    :disabled="!plan.canCommit || !plan.branch || !changes.summary.trim()"
    :title="t('changes.commit.laterTitle')"
    @click="later"
  >
    {{ t("changes.commit.later") }}
  </button>
</template>
