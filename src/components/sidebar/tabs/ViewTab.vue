<script setup lang="ts">
// Element: one view tab, bold while its view is shown, with a counter when there is one.
import type { MainView } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";
import CountPill from "@/components/ui/CountPill.vue";
import Button from "@/components/ui/Button.vue";

defineProps<{ view: MainView; label: string; title?: string; count?: number }>();
const ui = useUiStore();
</script>

<template>
  <Button
    variant="quiet"
    class="relative overflow-visible min-w-0 px-2 hover:enabled:bg-transparent hover:enabled:text-accent"
    :class="{ 'font-semibold': ui.view === view }"
    :title="title"
    @click="ui.show(view)"
  >
    {{ label }}<CountPill v-if="count" :count="count" />
  </Button>
</template>
