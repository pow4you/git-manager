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
    class="column flex-[0_0_15rem] flex flex-col gap-5 p-8 overflow-y-auto border rounded-8 bg-bg-subtle"
    :class="[bad ? 'border-danger' : 'border-border', { 'out border-dashed': target === 'out' }]"
    data-accept="resplit-card"
    :data-hint-resplit-card="hint"
    @gm-drop="onDrop"
  >
    <slot />
  </section>
</template>
