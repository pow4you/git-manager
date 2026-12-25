<script setup lang="ts">
// Element: one set of colours to pick: its lanes as a line of dots (with their shapes, when those are
// on), its name and who it is for. A radio button.
import { t } from "@/i18n";
import type { ColorVision } from "@/gateway/app";
import Button from "@/components/ui/Button.vue";
import { dotPath } from "@/components/history/graph/geometry";

defineProps<{ vision: ColorVision; picked: boolean; shapes: boolean }>();
const LANES = Array.from({ length: 9 }, (_, i) => i);
</script>

<template>
  <Button
    variant="quiet"
    role="radio"
    :aria-checked="picked"
    class="flex-col items-start justify-start gap-3 h-auto p-13 text-left whitespace-normal border-border aria-checked:border-accent aria-checked:shadow-[0_0_0_0.0625rem_var(--accent)]"
  >
    <svg :data-vision="vision" viewBox="0 0 144 16" class="w-full h-21 mb-5" aria-hidden="true">
      <g v-for="i in LANES" :key="i" :transform="`translate(${8 + i * 16} 8)`">
        <path v-if="i < 8" d="M0 0H16" :stroke="`var(--lane-${i})`" stroke-width="2.5" />
        <path :d="dotPath(i, 5, shapes)" :fill="`var(--lane-${i})`" />
      </g>
    </svg>
    <strong class="font-semibold">{{ t(`settings.accessibility.visions.${vision}`) }}</strong>
    <span class="font-normal text-muted">{{ t(`settings.accessibility.visionHints.${vision}`) }}</span>
  </Button>
</template>
