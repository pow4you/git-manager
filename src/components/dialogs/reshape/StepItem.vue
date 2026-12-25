<script setup lang="ts">
// Box: one commit as a step: its message, whether the board was opened from it, whether it is pushed, its age and hash, what can happen
// to it (reword, squash into the one below, split, drop: pressed again it stays as it is) and Move
// up and down; under it its new message when it gets one, what it goes into, the split note, and a
// mark when the conflict check expects it to stop. A click on the message rewords it. Dragged by
// the row; a row dropped on it takes its place.
import { ArrowDownIcon, ArrowUpIcon, CloudIcon, GripVerticalIcon, ScissorsIcon } from "@lucide/vue";
import { computed, nextTick, ref } from "vue";
import type { StepAction } from "@/api";
import { startDrag, type DropDetail } from "@/drag";
import { t } from "@/i18n";
import { cn } from "@/cn";
import IconButton from "@/components/ui/IconButton.vue";
import { ICONS } from "@/menus/icons";
import DialogTextarea from "../shared/DialogTextarea.vue";
import { type ReshapeRow, useReshape } from "./reshape";
import { relativeTime, shortSha } from "@/format";

/** `index`: its place in the branch, 0 is the oldest. */
const props = defineProps<{ row: ReshapeRow; index: number }>();
const r = useReshape();
const el = ref<HTMLElement | null>(null);

const actions = [
  { id: "reword", icon: ICONS.reword },
  { id: "squash", icon: ICONS.squash },
  { id: "split", icon: ScissorsIcon },
  { id: "drop", icon: ICONS.delete },
] as const;
const into = computed(() => r.into(props.index));
/** The oldest commit has nothing to go into; it can still be taken back. */
const cannot = (a: StepAction) => a === "squash" && props.row.action !== "squash" && !into.value;

function choose(action: StepAction) {
  if (r.busy || cannot(action)) return;
  const row = props.row;
  row.action = row.action === action ? "pick" : action;
  if (row.action === "reword") void nextTick(() => el.value?.querySelector("textarea")?.focus());
}

/** A click on the message; one that is open already stays open. */
const edit = () => props.row.action === "pick" && choose("reword");

function grab(e: PointerEvent) {
  if (r.busy) return;
  startDrag(e, { tags: ["reshape-row"], id: props.row.hash, label: `${shortSha(props.row.hash)} ${props.row.subject}` });
}

function onDrop(e: Event) {
  r.moveHash((e as CustomEvent<DropDetail>).detail.payload.id, props.index);
}

const NOTE = "m-0 ml-21 text-12";
</script>

<template>
  <li
    ref="el"
    :class="
      cn(
        'grid grid-cols-1 gap-5 py-5 px-8 bg-bg [&+&]:border-t [&+&]:border-border',
        row.action === 'squash' && 'pl-34',
        r.stop?.hash === row.hash && 'shadow-[inset_0.1875rem_0_0_var(--danger)]',
      )
    "
    data-accept="reshape-row"
    :data-drop-id="row.hash"
    :data-hint-reshape-row="t('dialogs.reshape.moveHere')"
    @pointerdown="grab"
    @gm-drop="onDrop"
  >
    <div class="flex items-center gap-8 cursor-grab">
      <GripVerticalIcon class="flex-none text-muted" :size="14" aria-hidden="true" />
      <span
        class="flex-1 min-w-0 truncate cursor-text"
        :class="{ 'line-through text-muted': row.action === 'drop', 'text-muted': row.action === 'squash' }"
        :title="row.message"
        @click="edit"
        >{{ row.subject }}</span
      >
      <span v-if="r.start?.hash === row.hash" class="flex-none px-5 border border-border rounded-8 text-12 text-muted">{{ t("dialogs.reshape.startedHere") }}</span>
      <span v-if="r.isPushed(row)" class="flex-none text-muted" :title="t('dialogs.reshape.pushed')"><CloudIcon :size="14" aria-hidden="true" /></span>
      <span class="text-12 whitespace-nowrap text-muted">{{ relativeTime(row.time) }}</span>
      <span class="font-mono text-12 text-muted">{{ shortSha(row.hash) }}</span>
      <span class="flex flex-none gap-2">
        <IconButton
          v-for="a in actions"
          :key="a.id"
          type="button"
          :title="t(`dialogs.reshape.actions.${a.id}`)"
          :pressed="row.action === a.id"
          :aria-pressed="row.action === a.id"
          :class="row.action === a.id && 'text-pressed-text'"
          :disabled="r.busy || cannot(a.id)"
          @click="choose(a.id)"
        >
          <component :is="a.icon" :size="14" aria-hidden="true" />
        </IconButton>
      </span>
      <span class="flex flex-none">
        <IconButton type="button" :disabled="r.busy || index === r.rows.length - 1" :title="t('dialogs.reshape.moveUp')" @click="r.move(index, index + 1)">
          <ArrowUpIcon :size="14" aria-hidden="true" />
        </IconButton>
        <IconButton type="button" :disabled="r.busy || index === 0" :title="t('dialogs.reshape.moveDown')" @click="r.move(index, index - 1)">
          <ArrowDownIcon :size="14" aria-hidden="true" />
        </IconButton>
      </span>
    </div>
    <p v-if="r.stop?.hash === row.hash" :class="[NOTE, 'text-danger']">{{ t("dialogs.reshape.stopsHere", r.stop.files.length) }}</p>
    <p v-if="row.action === 'squash' && into" :class="[NOTE, 'text-muted truncate']">{{ t("dialogs.reshape.goesInto", { subject: into.subject }) }}</p>
    <DialogTextarea
      v-if="r.showsMessage(index)"
      v-model="row.draft"
      class="ml-21"
      rows="3"
      :disabled="r.busy"
      :aria-label="row.action === 'reword' ? t('dialogs.reshape.newMessage') : t('dialogs.reshape.combinedMessage')"
      :placeholder="row.action === 'reword' ? t('dialogs.reshape.newMessage') : t('dialogs.reshape.combinedMessage')"
      @input="row.touched = true"
    />
    <p v-if="row.action === 'split'" :class="[NOTE, 'text-muted']">{{ t("dialogs.reshape.splitNote") }}</p>
  </li>
</template>
