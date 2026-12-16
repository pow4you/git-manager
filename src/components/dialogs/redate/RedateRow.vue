<script setup lang="ts">
// Element: one commit: start here, its hash and subject (and whether it is a merge), its date now
// and its new date; muted when it keeps its date.
import { computed } from "vue";
import type { RedateCommit } from "@/api";
import { t } from "@/i18n";
import { formatWhen } from "@/when";
import { useRedate } from "./redate";

const props = defineProps<{ commit: RedateCommit; index: number }>();
const r = useRedate();
const kept = computed(() => props.index < r.startIndex);
const newTime = computed(() => r.times[props.index - r.startIndex]);
</script>

<template>
  <tr :class="{ kept }">
    <td>
      <input
        v-model="r.startIndex"
        type="radio"
        :value="index"
        :disabled="r.busy"
        :aria-label="t('dialogs.redate.startAt', { subject: commit.subject })"
      />
    </td>
    <td class="subject">
      <span class="mono muted">{{ commit.hash.slice(0, 7) }}</span> {{ commit.subject
      }}<span v-if="commit.merge" class="bad">{{ " " + t("dialogs.redate.merge") }}</span>
    </td>
    <td class="when muted">{{ formatWhen(commit.authorTime) }}</td>
    <td class="when">{{ kept ? t("dialogs.redate.unchanged") : newTime ? formatWhen(newTime, true) : "" }}</td>
  </tr>
</template>

<style scoped>
td {
  padding: var(--s5) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s2) var(--s5);
}

tr.kept td {
  color: var(--text-muted);
}

.subject {
  max-width: 21.25rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  white-space: nowrap;
}

.bad {
  color: var(--danger);
}
</style>
