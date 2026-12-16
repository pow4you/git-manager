<script setup lang="ts">
// Box: the Changes, History and Queue tabs, with one pill sliding to the active one.
import { computed, ref, watch } from "vue";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import { useRepoStore } from "@/stores/repo";
import { useUiStore } from "@/stores/ui";
import ViewTab from "./ViewTab.vue";

const ui = useUiStore();
const repo = useRepoStore();
const queue = useQueueStore();

const tab = computed(() => (ui.view === "queue" ? 2 : ui.view === "history" ? 1 : 0));

// The pill glides only on its way to another tab. Its offset also changes with the window's width,
// and a resize must move it at once, not trail behind the tabs.
const sliding = ref(false);
watch(tab, () => (sliding.value = true));
function slid(e: TransitionEvent) {
  if (e.propertyName === "transform") sliding.value = false;
}
</script>

<template>
  <!-- Three tabs of a fixed, equal width: nothing in them (bold label, counters) can move them. -->
  <nav class="relative grid grid-cols-3 gap-5 p-8 border-b border-border">
    <!-- One pill slides between the tabs instead of each tab lighting up on its own. It is one
         column wide: the row minus its side padding (2 x 0.625rem) and the two gaps (2 x 0.25rem),
         over 3; it moves one column plus one gap per tab. -->
    <span
      class="absolute inset-y-8 left-[0.625rem] w-[calc((100%-1.75rem)/3)] border border-border rounded-8 bg-bg"
      :class="[
        sliding ? 'transition-[transform,opacity] duration-333' : 'transition-opacity',
        ui.view === 'settings' || ui.view === 'log' ? 'opacity-0' : '',
      ]"
      :style="{ transform: `translateX(calc(${tab} * (100% + 0.25rem)))` }"
      aria-hidden="true"
      @transitionend="slid"
      @transitioncancel="slid"
    />
    <ViewTab view="changes" :label="t('sidebar.tabs.changes')" :count="repo.files.length" />
    <ViewTab view="history" :label="t('sidebar.tabs.history')" />
    <ViewTab view="queue" :label="t('sidebar.tabs.queue')" :title="t('sidebar.tabs.queueTitle')" :count="queue.count" />
  </nav>
</template>
