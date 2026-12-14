<script setup lang="ts">
// Element: the folders step's buttons: check out every folder, or the picked ones.
import { t } from "@/i18n";
import { useClone } from "./clone";

const c = useClone();
</script>

<template>
  <button type="button" :disabled="c.busy || !c.folders" @click="c.checkOut(null)">{{ t("dialogs.clone.folders.every") }}</button>
  <button type="button" class="primary" :disabled="c.busy || !c.folders" @click="c.checkOut(c.picked)">
    {{ c.picked.length ? t("dialogs.clone.folders.checkOut", c.picked.length) : t("dialogs.clone.folders.topOnly") }}
  </button>
</template>
