<script setup lang="ts">
// Box: a column of the board that takes dropped blocks: the uncommitted changes (`OUT`) or a
// commit. Its content comes in the slot.
import { OUT, useReview } from "./review";

defineProps<{ target: number; hint: string }>();
const r = useReview();
</script>

<template>
  <section
    class="column"
    :class="{ out: target === OUT, pinned: target === OUT && r.scrolled }"
    data-accept="plan-unit"
    :data-hint-plan-unit="hint"
    @gm-drop="r.onDrop($event, target)"
  >
    <slot />
  </section>
</template>

<style scoped>
.column {
  flex: 0 0 22.5rem;
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  padding: var(--s8);
  overflow-y: auto;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-subtle);
  transition: box-shadow var(--dur);
}

/* Pinned at the left so it stays in view however many commits there are. The first shadow
   covers the board's padding strip, where scrolled columns would show. */
.column.out {

  position: sticky;
  left: 0;
  z-index: 1;
  flex-basis: 21.25rem;
  border-style: dashed;

  box-shadow: 0.25rem 0 0.75rem -0.25rem rgb(0 0 0 / 0.2);
}

.column.out.pinned {
  box-shadow: 0.25rem 0 0.75rem -0.25rem rgb(0 0 0 / 0.3);
}
</style>
