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
</script>

<template>
  <div class="progress">
    <div class="bar"><div :style="{ width: `${progress.overall}%` }" /></div>
    <ol class="phases small">
      <li v-for="p in order" :key="p" :class="state(p)">
        {{ t(`dialogs.clone.phase.${p}`) + (state(p) === "now" && progress.percent ? ` ${progress.percent}%` : "") }}
      </li>
    </ol>
  </div>
</template>

<style scoped>
.progress {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  margin-top: var(--s8);
}

.bar {
  height: var(--s5);
  border-radius: var(--s3);
  background: var(--bg-hover);
  overflow: hidden;
}

.bar div {
  height: 100%;
  background: var(--accent);
  transition: width var(--dur) var(--ease-out);
}

.phases {
  display: flex;
  gap: var(--s13);
  margin: 0;
  padding: 0;
  list-style: none;
}

.small {
  font-size: var(--fs-sm);
}

.done,
.next {
  color: var(--text-muted);
}

.done::before {
  content: "✓ ";
}

.now {
  color: var(--text);
  font-weight: 500;
}
</style>
