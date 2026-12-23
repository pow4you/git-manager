<script setup lang="ts">
// Element: a patch as git writes it, or (`between`) the difference between two patches, with added
// and removed lines coloured.
import { computed } from "vue";
import type { ShownText } from "@/api";
import { t } from "@/i18n";

const props = defineProps<{ shown: ShownText | null; between?: boolean }>();
const lines = computed(() => props.shown?.text.replace(/\n$/, "").split("\n") ?? []);
const lineColor = (line: string) =>
  /^(\+\+\+|---) /.test(line) ? "text-muted" : line.startsWith("+") ? "bg-diff-add" : line.startsWith("-") ? "bg-diff-del" : "text-muted";
</script>

<template>
  <div class="overflow-auto border border-border rounded-8 py-5 font-mono text-12 select-text" tabindex="0">
    <p v-if="!shown" class="m-0 px-8 font-sans text-muted">{{ t("dialogs.changeHistory.loading") }}</p>
    <p v-else-if="!shown.text" class="m-0 px-8 font-sans text-muted">{{ t(between ? "dialogs.changeHistory.sameChange" : "dialogs.changeHistory.noChange") }}</p>
    <div v-else class="w-max min-w-full">
      <div v-for="(line, i) in lines" :key="i" class="px-8 whitespace-pre" :class="lineColor(line)">{{ line || " " }}</div>
      <p v-if="shown.moreLines" class="m-0 px-8 font-sans text-muted">{{ t("dialogs.changeHistory.more", shown.moreLines) }}</p>
    </div>
  </div>
</template>
