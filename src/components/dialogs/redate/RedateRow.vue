<script setup lang="ts">
// Element: one commit: start here, its hash and subject (and whether it is a merge), its date now
// and its new date; muted when it keeps its date.
import { computed } from "vue";
import type { RedateCommit } from "@/api";
import { t } from "@/i18n";
import { formatWhen, shortSha } from "@/format";
import { useRedate } from "./redate";

const props = defineProps<{ commit: RedateCommit; index: number }>();
const r = useRedate();
const kept = computed(() => props.index < r.startIndex);
const newTime = computed(() => r.times[props.index - r.startIndex]);
const CELL = "py-5 px-8 border-b border-border";
</script>

<template>
  <tr>
    <td :class="[CELL, { 'text-muted': kept }]">
      <input
        v-model="r.startIndex"
        type="radio"
        :value="index"
        class="py-2 px-5 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8"
        :disabled="r.busy"
        :aria-label="t('dialogs.redate.startAt', { subject: commit.subject })"
      />
    </td>
    <td class="max-w-[21.25rem] truncate" :class="[CELL, { 'text-muted': kept }]">
      <span class="font-mono text-12 text-muted">{{ shortSha(commit.hash) }}</span> {{ commit.subject
      }}<span v-if="commit.merge" class="text-danger">{{ " " + t("dialogs.redate.merge") }}</span>
    </td>
    <td class="whitespace-nowrap text-muted" :class="CELL">{{ formatWhen(commit.authorTime) }}</td>
    <td class="whitespace-nowrap" :class="[CELL, { 'text-muted': kept }]">{{ kept ? t("dialogs.redate.unchanged") : newTime ? formatWhen(newTime, true) : "" }}</td>
  </tr>
</template>
