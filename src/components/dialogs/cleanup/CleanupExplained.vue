<script setup lang="ts">
// Element: which branches are offered (merged into the base, or stale after so many days), with
// a link to change the days in Settings.
import { t } from "@/i18n";
import { useCleanup } from "./cleanup";

const c = useCleanup();
</script>

<template>
  <i18n-t keypath="dialogs.cleanup.explained" tag="p" class="muted">
    <template #base><strong>{{ c.mergedInto ?? t("dialogs.cleanup.defaultBranch") }}</strong></template>
    <template #days>{{ c.staleDays }}</template>
    <template #settings>
      <button class="link" :disabled="c.busy" @click="c.openSettings">{{ t("dialogs.cleanup.changeInSettings") }}</button>
    </template>
  </i18n-t>
</template>
