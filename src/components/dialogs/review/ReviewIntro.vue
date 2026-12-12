<script setup lang="ts">
// Element: what the sheet shows and how to use it.
import { computed } from "vue";
import { t } from "@/i18n";
import { useReview } from "./review";

const r = useReview();
const text = computed(() =>
  [
    t("dialogs.review.intro", { what: r.plan.staged ? t("dialogs.review.whatStaged") : t("dialogs.review.whatAll") }),
    r.splitting ? t("dialogs.review.confirmOnce") : t("dialogs.review.confirmUndo"),
  ].join(" "),
);
</script>

<template>
  <p class="muted">{{ text }}</p>
</template>
