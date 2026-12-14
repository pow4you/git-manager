<script setup lang="ts">
// Element: where review of a pull or merge request stands: approved, changes requested, or
// waiting for a reviewer. Nothing when nobody was asked.
import { computed } from "vue";
import type { ReviewState } from "@/api";
import { t } from "@/i18n";
import RowBadge from "./RowBadge.vue";

const props = defineProps<{ review: ReviewState }>();

const shown = computed(() => {
  switch (props.review) {
    case "approved":
      return { text: t("forge.review.approved"), title: t("forge.review.approvedTitle"), tone: "local" as const };
    case "changes":
      return { text: t("forge.review.changes"), title: t("forge.review.changesTitle"), tone: "warn" as const };
    case "waiting":
      return { text: t("forge.review.waiting"), title: t("forge.review.waitingTitle"), tone: "muted" as const };
    default:
      return null;
  }
});
</script>

<template>
  <RowBadge v-if="shown" :tone="shown.tone" :title="shown.title">{{ shown.text }}</RowBadge>
</template>
