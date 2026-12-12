<script setup lang="ts">
// Element: blocks that will not build, changes left uncommitted, and what comes afterwards.
import { computed } from "vue";
import { t } from "@/i18n";
import { useReview } from "./review";

const r = useReview();
const text = computed(() => {
  const parts: string[] = [];
  if (r.warnings) parts.push(t("dialogs.review.warnings", { n: r.warnings }, r.warnings));
  if (r.outCards.length) parts.push(t("dialogs.review.leftCount", { n: r.outCards.length }));
  parts.push(r.splitting ? t("dialogs.review.continueAfter") : t("common.undoNote"));
  return parts.join(" ");
});
</script>

<template>{{ text }}</template>
