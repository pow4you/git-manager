<script setup lang="ts">
// Box: one commit as a step: its line, its message when it gets one, the split note,
// and a mark when the conflict check expects it to stop. Dragged
// by the row; a row dropped on it takes its place.
import { startDrag, type DropDetail } from "@/drag";
import { t } from "@/i18n";
import { type ReshapeRow, useReshape } from "./reshape";
import StepLine from "./StepLine.vue";
import StepMessage from "./StepMessage.vue";

const props = defineProps<{ row: ReshapeRow; index: number }>();
const r = useReshape();

function grab(e: PointerEvent) {
  if (r.busy) return;
  startDrag(e, { tags: ["reshape-row"], id: props.row.hash, label: `${props.row.hash.slice(0, 7)} ${props.row.subject}` });
}

function onDrop(e: Event) {
  r.moveHash((e as CustomEvent<DropDetail>).detail.payload.id, props.index);
}
</script>

<template>
  <li
    :class="[row.action, { stops: r.stop?.hash === row.hash }]"
    data-accept="reshape-row"
    :data-drop-id="row.hash"
    :data-hint-reshape-row="t('dialogs.reshape.moveTo', { n: index + 1 })"
    @pointerdown="grab"
    @gm-drop="onDrop"
  >
    <StepLine :row="row" :index="index" />
    <p v-if="r.stop?.hash === row.hash" class="note stop">{{ t("dialogs.reshape.stopsHere", r.stop.files.length) }}</p>
    <StepMessage v-if="r.showsMessage(index)" :row="row" />
    <p v-if="row.action === 'split'" class="note muted">{{ t("dialogs.reshape.splitNote") }}</p>
  </li>
</template>

<style scoped>
li {
  display: grid;
  padding: var(--s5) var(--s8);
  background: var(--bg);
}

li + li {
  border-top: 0.0625rem solid var(--border);
}

li.stops {
  box-shadow: inset 0.1875rem 0 0 var(--danger);
}

.stop {
  color: var(--danger);
}

li.squash {
  padding-left: var(--s34);
}

.note {
  margin: var(--s5) 0 0 var(--s34);
  font-size: var(--fs-sm);
}
</style>
