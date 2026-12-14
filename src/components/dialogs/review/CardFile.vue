<script setup lang="ts">
// Element: the block's file (folder muted), and its label when that says more than its symbol.
import { computed } from "vue";
import { type Card, fileName, folder, useReview } from "./review";

const props = defineProps<{ card: Card }>();
const r = useReview();
const unit = computed(() => r.unitOf(props.card));
</script>

<template>
  <div class="file" :title="unit.path">
    <span class="muted">{{ folder(unit.path) }}</span>{{ fileName(unit.path)
    }}<span v-if="unit.label !== unit.symbol" class="muted"> · {{ unit.label }}</span>
  </div>
</template>

<style scoped>
.file {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-sm);
}
</style>
