<script setup lang="ts">
// Element: › at the end of a branch row in the picker: opens the branch menu beside it.
import { ChevronRightIcon } from "lucide-vue-next";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { usePickerStore } from "@/stores/picker";

const props = defineProps<{ branch: Branch }>();
const picker = usePickerStore();

function open(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  picker.openBranchMenu(props.branch, box.right + 4, box.top);
}
</script>

<template>
  <button class="arrow" :title="t('toolbar.branch.menu')" :aria-label="t('toolbar.branch.menu')" @click.stop="open">
    <ChevronRightIcon :size="13" aria-hidden="true" />
  </button>
</template>

<style scoped>
/* Hidden until the row is highlighted; the row shows it. */
.arrow {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 1.125rem;
  height: 1.125rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
  visibility: hidden;
}

.arrow:hover {
  color: var(--text);
  background: var(--bg);
}
</style>
