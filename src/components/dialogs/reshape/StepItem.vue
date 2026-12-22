<script setup lang="ts">
// Box: one commit as a step: its line (handle, what happens to the commit: keep, reword, squash
// into the previous one, split or drop; its hash, subject and age; Move up and down), its new
// message when it gets one (reworded, or others squashed into it), the split note, and a mark
// when the conflict check expects it to stop. Dragged by the row; a row dropped on it takes its
// place.
import { startDrag, type DropDetail } from "@/drag";
import { t } from "@/i18n";
import { cn } from "@/cn";
import Button from "@/components/ui/Button.vue";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { ACTIONS, type ReshapeRow, useReshape } from "./reshape";
import { relativeTime, shortSha } from "@/format";

const props = defineProps<{ row: ReshapeRow; index: number }>();
const r = useReshape();

function grab(e: PointerEvent) {
  if (r.busy) return;
  startDrag(e, { tags: ["reshape-row"], id: props.row.hash, label: `${shortSha(props.row.hash)} ${props.row.subject}` });
}

function onDrop(e: Event) {
  r.moveHash((e as CustomEvent<DropDetail>).detail.payload.id, props.index);
}

const MOVE = "py-0 px-5 text-12";
const NOTE = "mt-5 mr-0 mb-0 ml-34 text-12";
</script>

<template>
  <li
    :class="
      cn(
        'grid py-5 px-8 bg-bg [&+&]:border-t [&+&]:border-border',
        row.action === 'squash' && 'pl-34',
        r.stop?.hash === row.hash && 'shadow-[inset_0.1875rem_0_0_var(--danger)]',
      )
    "
    data-accept="reshape-row"
    :data-drop-id="row.hash"
    :data-hint-reshape-row="t('dialogs.reshape.moveTo', { n: index + 1 })"
    @pointerdown="grab"
    @gm-drop="onDrop"
  >
    <div class="flex items-center gap-8">
      <span class="cursor-grab font-mono select-none text-muted" :title="t('dialogs.reshape.dragTitle')">::</span>
      <Select v-model="row.action" class="w-[10.5rem] py-2 px-5" :disabled="r.busy">
        <SelectOption v-for="a in ACTIONS" :key="a" :value="a">{{ t(`dialogs.reshape.actions.${a}`) }}</SelectOption>
      </Select>
      <span class="font-mono text-12 text-muted">{{ shortSha(row.hash) }}</span>
      <span class="flex-1 min-w-0 truncate" :class="{ 'line-through text-muted': row.action === 'drop' }" :title="row.message">{{ row.subject }}</span>
      <span class="text-12 whitespace-nowrap text-muted">{{ relativeTime(row.time) }}</span>
      <span class="flex gap-2">
        <Button :class="MOVE" :disabled="r.busy || index === 0" :title="t('dialogs.reshape.moveUp')" @click="r.move(index, index - 1)">
          &uarr;
        </Button>
        <Button
          :class="MOVE"
          :disabled="r.busy || index === r.rows.length - 1"
          :title="t('dialogs.reshape.moveDown')"
          @click="r.move(index, index + 1)"
        >
          &darr;
        </Button>
      </span>
    </div>
    <p v-if="r.stop?.hash === row.hash" :class="[NOTE, 'text-danger']">{{ t("dialogs.reshape.stopsHere", r.stop.files.length) }}</p>
    <textarea
      v-if="r.showsMessage(index)"
      v-model="row.draft"
      class="w-[calc(100%-2.25rem)] mt-5 mr-0 mb-2 ml-34 py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8 resize-y select-text"
      rows="3"
      :disabled="r.busy"
      :placeholder="row.action === 'reword' ? t('dialogs.reshape.newMessage') : t('dialogs.reshape.combinedMessage')"
      @input="row.touched = true"
    />
    <p v-if="row.action === 'split'" :class="[NOTE, 'text-muted']">{{ t("dialogs.reshape.splitNote") }}</p>
  </li>
</template>
