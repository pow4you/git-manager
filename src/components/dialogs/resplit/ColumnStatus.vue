<script setup lang="ts">
// Element: whether a new branch applies: its problem, a commit missing what it builds on, or
// cleanly.
import { computed } from "vue";
import { t } from "@/i18n";
import { type Column, useResplit } from "./resplit";

const props = defineProps<{ column: Column }>();
const r = useResplit();
const preview = computed(() => r.previews.get(props.column.id));
</script>

<template>
  <p v-if="preview?.problem" class="status bad">{{ preview.problem }}</p>
  <p v-else-if="preview?.conflict" class="status bad">
    {{ t("dialogs.resplit.conflict", { subject: preview.conflict.subject, files: preview.conflict.files.join(", ") }) }}
  </p>
  <p v-else-if="column.commits.length && preview && !r.checking" class="status muted">{{ t("dialogs.resplit.clean") }}</p>
</template>

<style scoped>
.status {
  margin: var(--s2);
  font-size: var(--fs-sm);
}

.bad {
  color: var(--danger);
}
</style>
