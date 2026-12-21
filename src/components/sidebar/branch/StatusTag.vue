<script setup lang="ts">
// Element: "gone", "merged" or "stale" on a branch, or nothing.
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import RowBadge from "../rows/RowBadge.vue";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";

const props = defineProps<{ branch: Branch }>();
const branches = useBranchesVM();
const settings = useAppVM();

const tag = computed<{ kind: "stale" | "merged"; text: string; title?: string } | null>(() => {
  const b = props.branch;
  const info = branches.branchInfo;
  if (b.kind === "local") {
    if (b.upstreamGone) return { kind: "stale", text: t("sidebar.gone"), title: t("sidebar.goneTitle") };
    const shown = b.branch !== info?.defaultBranch && !branches.roles?.protected.has(b.branch);
    return b.merged && shown ? { kind: "merged", text: t("sidebar.merged") } : null;
  }
  if (b.merged && b.name !== info?.defaultRemoteBranch) return { kind: "merged", text: t("sidebar.merged") };
  const stale = !b.merged && Date.now() / 1000 - b.lastCommit > settings.staleDays * 86400;
  return stale ? { kind: "stale", text: t("sidebar.stale") } : null;
});
</script>

<template>
  <RowBadge v-if="tag" :title="tag.title">{{ tag.text }}</RowBadge>
</template>
