<script setup lang="ts">
// Element: deletes the chosen branches.
import { t } from "@/i18n";
import { useCleanup } from "./cleanup";

const c = useCleanup();
</script>

<template>
  <button class="danger" :disabled="c.busy || c.chosen.length === 0" @click="c.run">
    {{ c.busy ? t("dialogs.cleanup.deleting") : t("dialogs.cleanup.delete", c.chosen.length) }}
  </button>
</template>
