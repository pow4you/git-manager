<script setup lang="ts">
// Element: starts the clone.
import { t } from "@/i18n";
import { useClone } from "./clone";

const c = useClone();
</script>

<template>
  <button class="primary" type="submit" form="clone-form" :disabled="c.busy || !c.source || !c.folder.trim()">
    {{ c.busy ? t("dialogs.clone.cloning") : t("dialogs.clone.clone") }}
  </button>
</template>
