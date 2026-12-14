<script setup lang="ts">
// Box: a column of the board; cards are dropped on it (`target`), its content comes in the slot.
// Dashed for the commits left out, red when its branch does not apply.
import type { DropDetail } from "@/drag";
import { type MoveTarget, useResplit } from "./resplit";

const props = defineProps<{ target: Exclude<MoveTarget, "new">; hint: string; bad?: boolean }>();
const r = useResplit();

function onDrop(e: Event) {
  r.moveTo((e as CustomEvent<DropDetail>).detail.payload.id, props.target);
}
</script>

<template>
  <section
    class="column"
    :class="{ out: target === 'out', bad }"
    data-accept="resplit-card"
    :data-hint-resplit-card="hint"
    @gm-drop="onDrop"
  >
    <slot />
  </section>
</template>

<style scoped>
.column {
  flex: 0 0 15rem;
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  padding: var(--s8);
  overflow-y: auto;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

.column.out {
  border-style: dashed;
}

.column.bad {
  border-color: var(--danger);
}
</style>
