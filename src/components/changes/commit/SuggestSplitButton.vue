<script setup lang="ts">
// Element: cuts the changes into commits on their branches and opens the review sheet. Says what
// it would do; the tooltip says why commits go where they do and what would be left out. With no
// plan it says the sheet lets you split them yourself; with nothing staged nothing is worked out
// until it is clicked.
import { SplitIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";


import Button from "@/components/ui/Button.vue";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();
const plan = useChangesVM().plan;

const text = computed(() => {
  if (!changes.stagedCount) return t("changes.split.all");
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
  if (!changes.stagedCount) return t("changes.split.whatAll");
  const p = plan.splitPreview;
  if (!p || !p.commits.length) return t("changes.split.noPlan");
  const used = new Set(p.commits.map((c) => c.lane));
  const reasons = [...new Set(p.lanes.filter((_, i) => used.has(i) && i > 0).map((l) => `${l.branch}: ${l.reason}`))];
  const placed = new Set(p.commits.flatMap((c) => c.units));
  const left = p.units.filter((u) => !placed.has(u.id)).length;
  if (left) reasons.push(t("changes.split.left", left));
  return [t("changes.split.whatStaged"), ...reasons].join("\n");
});
</script>

<template>
  <Button type="button" class="split flex [overflow-wrap:anywhere] leading-[1.3]" :disabled="!plan.canSplit" :title="title" @click="plan.suggestSplit">
    <SplitIcon :size="14" /> {{ text }}
  </Button>
</template>
