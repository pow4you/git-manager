<script setup lang="ts">
// Element: Move up and Move down, for a step.
import { t } from "@/i18n";
import { useReshape } from "./reshape";

defineProps<{ index: number }>();
const r = useReshape();
</script>

<template>
  <span class="moves">
    <button class="mini" :disabled="r.busy || index === 0" :title="t('dialogs.reshape.moveUp')" @click="r.move(index, index - 1)">
      &uarr;
    </button>
    <button
      class="mini"
      :disabled="r.busy || index === r.rows.length - 1"
      :title="t('dialogs.reshape.moveDown')"
      @click="r.move(index, index + 1)"
    >
      &darr;
    </button>
  </span>
</template>

<style scoped>
.moves {
  display: flex;
  gap: var(--s2);
}

.mini {
  padding: 0 var(--s5);
  font-size: var(--fs-sm);
}
</style>
