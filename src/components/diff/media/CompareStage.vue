<script setup lang="ts">
// Box: two versions of a picture or video, next to each other or on top of each other, or the only
// one there is. Slots `old` and `new` draw them; `difference` draws what is shown instead of both in
// that mode, and without it the new one is subtracted from the old one. `pixels`: with a pixel grid.
import { computed } from "vue";
import type { Size } from "@/composables/useStage";
import { useStage } from "@/composables/useStage";
import { t } from "@/i18n";
import StagePane from "./StagePane.vue";
import SwipeHandle from "./SwipeHandle.vue";
import ZoomPill from "./ZoomPill.vue";

defineProps<{ old?: Size | null; new?: Size | null; pixels?: boolean }>();
const slots = defineSlots<{ old?(): unknown; new?(): unknown; difference?(): unknown }>();
const stage = useStage();

/** Both next to each other; `old` or `new` alone without room for that. */
const side = computed(() => stage.choice === "side");
/** How the new version lies on the old one. */
const over = computed(() => {
  if (stage.mode === "swipe") return { clipPath: `inset(0 0 0 ${stage.amount}%)` };
  return stage.mode === "difference" && !slots.difference ? { mixBlendMode: "difference" as const } : {};
});
const replaced = computed(() => stage.mode === "difference" && !!slots.difference);
</script>

<template>
  <div class="see-through relative grid flex-1 min-h-[10rem] isolate border border-border rounded-8 overflow-hidden" :class="old && $props.new && side ? 'grid-cols-2 gap-px' : 'grid-cols-1'">
    <StagePane v-if="old" class="[grid-row:1] [grid-column:1]" :class="(replaced || ($props.new && stage.choice === 'new')) && 'invisible'" :size="old" :label="$props.new && side ? t('media.before') : undefined"><slot name="old" /></StagePane>
    <StagePane
      v-if="$props.new"
      class="[grid-row:1]"
      :class="[old && !side && '[grid-column:1]', old && side && 'outline outline-border', (replaced || (old && stage.choice === 'old')) && 'invisible']"
      :style="old && !side ? over : undefined"
      :size="$props.new"
      :label="old && side ? t('media.after') : undefined"
      ><slot name="new"
    /></StagePane>
    <StagePane v-if="old && $props.new && replaced" class="[grid-row:1] [grid-column:1]" :size="stage.box"><slot name="difference" /></StagePane>
    <SwipeHandle v-if="old && $props.new && stage.mode === 'swipe'" />
    <ZoomPill :pixels="pixels" />
  </div>
</template>
