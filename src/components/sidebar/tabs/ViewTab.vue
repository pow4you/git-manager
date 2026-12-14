<script setup lang="ts">
// Element: one view tab, bold while its view is shown, with a counter when there is one.
import type { MainView } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";
import CountPill from "@/components/ui/CountPill.vue";

defineProps<{ view: MainView; label: string; title?: string; count?: number }>();
const ui = useUiStore();
</script>

<template>
  <button :class="{ active: ui.view === view }" :title="title" @click="ui.show(view)">
    {{ label }}<CountPill v-if="count" :count="count" />
  </button>
</template>

<style scoped>
button {
  position: relative;
  overflow: visible;
  padding-inline: var(--s2);
  white-space: nowrap;
  border-color: transparent;
  background: transparent;
}

button:hover:not(:disabled) {
  background: transparent;
  color: var(--accent);
}

button.active {
  font-weight: 600;
}
</style>
