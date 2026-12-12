<script setup lang="ts">
// Element: gives the commits from the start on their new dates.
import { t } from "@/i18n";
import { useRedate } from "./redate";

const r = useRedate();
</script>

<template>
  <button class="primary" :disabled="!r.canApply" @click="r.apply">
    {{ r.busy ? t("dialogs.redate.rewriting") : t("dialogs.redate.apply", r.range.length) }}
  </button>
</template>
