<script setup lang="ts">
// Element: cuts the changes into commits on their branches and opens the review sheet. Says what
// it would do; the tooltip says why commits go where they do and what would be left out. With no
// plan it says the sheet lets you split them yourself.
import { SplitIcon } from "lucide-vue-next";
import { computed } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";

const changes = useChangesStore();
const plan = useCommitPlanStore();

const text = computed(() => {
  const p = plan.splitPreview;
  if (!p || !p.commits.length) return t("changes.split.suggest");
  const lanes = new Set(p.commits.map((c) => c.lane));
  if (p.commits.length === 1 && !lanes.has(0)) {
    const l = p.lanes[p.commits[0].lane];
    return l.kind === "new" ? t("changes.split.toNewBranch", { branch: l.branch }) : t("changes.split.to", { branch: l.branch });
  }
  if (lanes.size === 1) return t("changes.split.as", p.commits.length);
  return t("changes.split.asOn", { lanes: lanes.size }, p.commits.length);
});

const title = computed(() => {
  const what = changes.stagedCount ? t("changes.split.whatStaged") : t("changes.split.whatAll");
  const p = plan.splitPreview;
  if (!p || !p.commits.length) return t("changes.split.noPlan");
  const used = new Set(p.commits.map((c) => c.lane));
  const reasons = [...new Set(p.lanes.filter((_, i) => used.has(i) && i > 0).map((l) => `${l.branch}: ${l.reason}`))];
  const placed = new Set(p.commits.flatMap((c) => c.units));
  const left = p.units.filter((u) => !placed.has(u.id)).length;
  if (left) reasons.push(t("changes.split.left", left));
  return [what, ...reasons].join("\n");
});
</script>

<template>
  <button type="button" class="split" :disabled="!plan.canSplit" :title="title" @click="plan.suggestSplit">
    <SplitIcon :size="14" /> {{ text }}
  </button>
</template>

<style scoped>
/* A plain button, as wide as the form; the name of a new branch may wrap. */
.split {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--s5);
  overflow-wrap: anywhere;
  line-height: 1.3;
}
</style>
