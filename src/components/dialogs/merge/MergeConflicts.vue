<script setup lang="ts">
// Element: the files expected to conflict, and where they can be resolved.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useMerge } from "./merge";

const m = useMerge();
const settings = useSettingsStore();
</script>

<template>
  <div v-if="m.preview" class="conflicts">
    <p v-if="m.preview.targetCheckedOut">
      {{ t("dialogs.merge.conflictsHere", { ide: settings.ideName }, m.preview.conflicts.length) }}
    </p>
    <p v-else>{{ t("dialogs.merge.conflictsElsewhere", { target: m.target }, m.preview.conflicts.length) }}</p>
    <ul>
      <li v-for="f in m.preview.conflicts" :key="f" class="mono">{{ f }}</li>
    </ul>
  </div>
</template>

<style scoped>
.conflicts {
  margin: 0.5rem 0;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius);
  background: var(--diff-del);
}

.conflicts p {
  margin: 0 0 0.25rem;
}

ul {
  margin: 0;
  padding-left: 1.125rem;
}
</style>
