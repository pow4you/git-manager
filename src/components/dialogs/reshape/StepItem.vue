<script setup lang="ts">
// Box: one commit as a step: its line, its message when it gets one, and the split note. Dragged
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
    :class="row.action"
    data-accept="reshape-row"
    :data-drop-id="row.hash"
    :data-hint-reshape-row="t('dialogs.reshape.moveTo', { n: index + 1 })"
    @pointerdown="grab"
    @gm-drop="onDrop"
  >
    <StepLine :row="row" :index="index" />
    <StepMessage v-if="r.showsMessage(index)" :row="row" />
    <p v-if="row.action === 'split'" class="note muted">{{ t("dialogs.reshape.splitNote") }}</p>
  </li>
</template>

<style scoped>
li {
  display: grid;
  padding: 0.375rem 0.625rem;
  background: var(--bg);
}

li + li {
  border-top: 0.0625rem solid var(--border);
}

li.squash {
  padding-left: 1.75rem;
}

.note {
  margin: 0.25rem 0 0 2.25rem;
  font-size: 0.75rem;
}
</style>
