<script setup lang="ts">
// Box: the Changes, History and Queue tabs, with one pill sliding to the active one.
import { computed } from "vue";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import { useRepoStore } from "@/stores/repo";
import { useUiStore } from "@/stores/ui";
import ViewTab from "./ViewTab.vue";

const ui = useUiStore();
const repo = useRepoStore();
const queue = useQueueStore();

const tab = computed(() => (ui.view === "queue" ? 2 : ui.view === "history" ? 1 : 0));
</script>

<template>
  <nav class="views" :class="{ 'no-tab': ui.view === 'settings' || ui.view === 'log' }" :style="{ '--tab': tab }">
    <ViewTab class="view" view="changes" :label="t('sidebar.tabs.changes')" :count="repo.files.length" />
    <ViewTab class="view" view="history" :label="t('sidebar.tabs.history')" />
    <ViewTab
      class="view"
      view="queue"
      :label="t('sidebar.tabs.queue')"
      :title="t('sidebar.tabs.queueTitle')"
      :count="queue.count"
    />
  </nav>
</template>

<style scoped>
/* Three tabs of a fixed, equal width: nothing in them (bold label, counters) can move them. */
.views {
  position: relative;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--s5);
  padding: var(--s8) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

/* One pill slides between the tabs instead of each tab lighting up on its own. It is one column
   wide: the row minus its side padding (2 x 0.625rem) and the two gaps (2 x 0.25rem), over 3.
   --tab (0, 1 or 2) moves it one column plus one gap per tab. */
.views::before {
  content: "";
  position: absolute;
  top: 0.5rem;
  bottom: 0.5rem;
  left: 0.625rem;
  width: calc((100% - 1.75rem) / 3);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
  transform: translateX(calc(var(--tab, 0) * (100% + 0.25rem)));
  transition:
    transform var(--dur) var(--ease-out),
    opacity var(--dur-fast) ease;
}

.views.no-tab::before {
  opacity: 0;
}

.view {
  min-width: 0;
}
</style>
