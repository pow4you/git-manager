<script setup lang="ts">
// Element: Confirm anyway (while some blocks will not build), and Confirm.
import { t } from "@/i18n";
import { useReview } from "./review";

const r = useReview();
</script>

<template>
  <button v-if="r.warnings" :disabled="!r.canWrite" :title="t('dialogs.review.confirmAnywayTitle')" @click="r.confirm">
    {{ t("dialogs.review.confirmAnyway") }}
  </button>
  <button class="primary" :disabled="!r.canWrite || r.warnings > 0" :title="r.confirmTitle" @click="r.confirm">
    {{ r.busy ? t("dialogs.review.committing") : r.confirmLabel }}
  </button>
</template>
