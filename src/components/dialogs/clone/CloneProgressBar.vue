<script setup lang="ts">
// Element: how far the clone is: the bar, then its phases (connecting, receiving, resolving,
// checking out) with the current one's percent.
import { computed } from "vue";
import { phaseOf, type ClonePhase } from "@/cloneOptions";
import type { CloneProgress } from "@/api";
import { t } from "@/i18n";

const props = defineProps<{ progress: CloneProgress; phases?: ClonePhase[] }>();
const order = computed<ClonePhase[]>(() => props.phases ?? ["connect", "receive", "resolve", "checkout"]);
const current = computed(() => phaseOf(props.progress.phase));
const state = (p: ClonePhase) => {
  const i = order.value.indexOf(p);
  const at = order.value.indexOf(current.value);
  return i < at ? "done" : i === at ? "now" : "next";
};
const LOOK = { done: "text-muted before:content-['✓_']", now: "text-fg font-medium", next: "text-muted" };
</script>

<template>
  <div class="flex flex-col gap-5 mt-8">
    <div class="h-5 rounded-[var(--s3)] bg-bg-hover overflow-hidden">
      <div class="h-full bg-accent transition-[width] duration-333" :style="{ width: `${progress.overall}%` }" />
    </div>
    <ol class="flex gap-13 m-0 p-0 list-none text-12">
      <li v-for="p in order" :key="p" :class="LOOK[state(p)]">
        {{ t(`dialogs.clone.phase.${p}`) + (state(p) === "now" && progress.percent ? ` ${progress.percent}%` : "") }}
      </li>
    </ol>
  </div>
</template>
