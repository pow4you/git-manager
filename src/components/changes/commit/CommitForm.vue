<script setup lang="ts">
// Box: the message (summary and description) and the two ways to commit: Commit to the checked-out
// branch (Enter in the summary, Ctrl+Enter in either field) or Later, which queues it for a set
// time (not while splitting); and, after an "or", Split into commits on their branches, with a small
// button beside it to Absorb what is staged into the earlier commits it belongs to. The file list above and this form
// split the column φ : 1; the form grows past that only to fit.
import { ClockIcon, MagnetIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import CommitButton from "./CommitButton.vue";
import SuggestButton from "./SuggestButton.vue";
import SuggestSplitButton from "./SuggestSplitButton.vue";
import SummaryInput from "./SummaryInput.vue";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";

const changes = useChangesVM();
const dialogs = useDialogsStore();
const plan = useChangesVM().plan;
const branches = useBranchesVM();

/** The dialog shows the message it queues, so a missing summary is written first. */
async function later() {
  const queued = await plan.planToQueue();
  if (queued) dialogs.open("schedule", { mode: "commit", branch: branches.branchInfo?.head ?? "", plan: queued });
}

const absorbTitle = computed(() => {
  const what = `${t("changes.absorb")}\n${t("changes.absorbTitle")}`;
  return changes.stagedCount ? what : `${what}\n${t("menus.app.absorbNothing")}`;
});

/** The rule on each side of "or". */
const RULE = "flex-1 border-t border-[color-mix(in_srgb,var(--text-muted)_55%,transparent)]";
</script>

<template>
  <form
    class="flex flex-col gap-5 py-8 px-13 border-t border-border bg-bg-subtle min-h-[38.2%]"
    @submit.prevent="plan.commit(true)"
    @keydown.enter.ctrl.prevent="plan.commit(true)"
  >
    <div class="flex gap-5">
      <SummaryInput class="flex-1 min-w-0" />
      <SuggestButton />
    </div>
    <textarea
      v-model="changes.description"
      class="flex-1 field-sizing-content min-h-[5lh] max-h-[9lh] overflow-y-auto py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8 resize-y select-text"
      :placeholder="t('changes.description')"
      rows="4"
      :disabled="changes.busy"
    />
    <div class="commit-row flex gap-5">
      <CommitButton class="flex-1 min-w-0" />
      <Button
        v-if="!plan.splitting"
        type="button"
        :disabled="!plan.canCommit || !plan.branch"
        :title="t('changes.commit.laterTitle')"
        @click="later"
      >
        <ClockIcon :size="14" aria-hidden="true" />
        {{ t("changes.commit.later") }}
      </Button>
    </div>
    <div class="flex items-center gap-8 my-2 text-10 text-muted" aria-hidden="true">
      <span :class="RULE" />{{ t("changes.or") }}<span :class="RULE" />
    </div>
    <!-- Absorb is its icon only: Split's text needs the room. It stays when it cannot run, so nothing moves. -->
    <div class="flex gap-5">
      <SuggestSplitButton class="flex-1 min-w-0" />
      <Button
        type="button"
        icon
        class="aspect-auto w-34"
        :disabled="changes.busy || !changes.absorb.can"
        :title="absorbTitle"
        :aria-label="t('changes.absorb')"
        @click="changes.absorb.open"
      >
        <MagnetIcon :size="14" aria-hidden="true" />
      </Button>
    </div>
  </form>
</template>
