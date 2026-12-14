<script setup lang="ts">
// Element: the gear beside the picker's search field: Group by folder, Show recent, Show tags.
import { SettingsIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { usePickerStore } from "@/stores/picker";

const picker = usePickerStore();

function open(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  picker.openOptionsMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <button class="gear quiet icon" :title="t('toolbar.branch.options.title')" :aria-label="t('toolbar.branch.options.title')" @click="open">
    <SettingsIcon :size="14" aria-hidden="true" />
  </button>
</template>

<style scoped>
.gear {
  width: 1.75rem;
  color: var(--text-muted);
}

.gear:hover {
  color: var(--text);
}
</style>
