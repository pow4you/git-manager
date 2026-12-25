<script setup lang="ts">
// Element: the zoom, in the corner of a picture: smaller, larger, and the percentage, which shows the
// whole picture again. With `pixels` also the pixel grid.
import { Grid3x3Icon, MinusIcon, PlusIcon } from "@lucide/vue";
import { useStage } from "@/composables/useStage";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";

defineProps<{ pixels?: boolean }>();
const stage = useStage();
</script>

<template>
  <span class="absolute right-8 bottom-8 flex items-center p-2 rounded-8 bg-bg border border-border">
    <Button v-if="pixels" icon variant="quiet" class="p-5" :pressed="stage.gridShown" :aria-pressed="stage.gridShown" :title="t('media.gridTitle')" :aria-label="t('media.grid')" @click="stage.toggleGrid"><Grid3x3Icon :size="14" aria-hidden="true" /></Button>
    <Button icon variant="quiet" class="p-5" :title="t('media.zoomOut')" :aria-label="t('media.zoomOut')" @click="stage.zoomOut"><MinusIcon :size="14" aria-hidden="true" /></Button>
    <Button variant="quiet" class="min-w-[3.25rem] py-2 px-2 text-12 tabular-nums" :title="t('media.fitTitle')" @click="stage.fit">{{ Math.round(stage.scale * 100) }} %</Button>
    <Button icon variant="quiet" class="p-5" :title="t('media.zoomIn')" :aria-label="t('media.zoomIn')" @click="stage.zoomIn"><PlusIcon :size="14" aria-hidden="true" /></Button>
  </span>
</template>
