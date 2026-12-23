<script setup lang="ts">
// Box: a staged block on the Absorb board, dragged by the card: its symbol, its file, how many
// lines, why it is there, and Move to; its lines unfold.
import { computed, ref } from "vue";
import type { Block } from "@/api";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import { STAGED, useAbsorb } from "./absorb";

const props = defineProps<{ unit: Block; place: string }>();
const a = useAbsorb();
const open = ref(false);
const others = computed(() => a.targets.filter((c) => c.hash !== props.place));

function grab(e: PointerEvent) {
  if (!a.busy) startDrag(e, { tags: ["absorb-card"], id: props.unit.id, label: `${props.unit.symbol} · ${props.unit.path}` });
}
</script>

<template>
  <article class="card grid gap-3 py-5 px-8 border border-border rounded-8 bg-bg cursor-grab" @pointerdown="grab">
    <div class="flex items-center gap-5 min-w-0">
      <Button variant="quiet" icon :aria-expanded="open" :aria-label="t('dialogs.absorb.lines')" :title="t('dialogs.absorb.lines')" @click="open = !open">
        <FoldChevron :open="open" />
      </Button>
      <span class="flex-none max-w-[50%] truncate font-mono font-semibold text-12" :title="unit.label">{{ unit.symbol }}</span>
      <span class="flex-1 min-w-0 truncate text-12 text-muted" :title="unit.path">{{ unit.path }}</span>
      <span class="flex-none text-10 font-mono"
        ><span class="text-ok">+{{ unit.added }}</span> <span class="text-danger">-{{ unit.removed }}</span></span
      >
      <!-- Always shows "Move to": choosing moves the block, it does not change this. -->
      <Select class="max-w-[10rem] py-px px-5 text-10" model-value="" :disabled="a.busy" @update:model-value="(v: string) => a.move(unit.id, v)">
        <SelectOption value="" disabled>{{ t("dialogs.absorb.moveTo") }}</SelectOption>
        <SelectOption v-for="c in others" :key="c.hash" :value="c.hash">{{ c.subject }}</SelectOption>
        <SelectOption v-if="place !== STAGED" :value="STAGED">{{ t("dialogs.absorb.leaveStaged") }}</SelectOption>
      </Select>
    </div>
    <p class="reason m-0 text-12 text-muted">{{ a.reasonOf(unit) }}</p>
    <div v-if="open" class="max-h-[14rem] overflow-auto py-2 font-mono text-12 bg-bg-subtle rounded-8 cursor-default">
      <div class="w-max min-w-full">
        <div v-for="(l, i) in unit.lines" :key="i" class="px-5 whitespace-pre" :class="l.kind === '+' ? 'bg-diff-add' : 'bg-diff-del'">{{ l.kind }}{{ l.text }}</div>
      </div>
      <p v-if="unit.moreLines" class="m-0 px-5 text-muted">{{ t("dialogs.absorb.moreLines", unit.moreLines) }}</p>
    </div>
  </article>
</template>
