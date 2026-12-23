<script setup lang="ts">
// Element: one moment: what happened, when, and what is special about it (Undo is next here, it
// was undone, it came from outside the app). Click shows what the repository was like after it.
import { formatTime } from "@/format";
import type { Point } from "@/gateway/undo";
import { t } from "@/i18n";
import { pointTitle } from "@/timeline";
import Button from "@/components/ui/Button.vue";
import { useTimeline } from "./timeline";

defineProps<{ point: Point }>();
const d = useTimeline();
const MARK = "flex-none text-10 px-5 rounded-8 whitespace-nowrap";
</script>

<template>
  <Button
    variant="quiet"
    type="button"
    role="option"
    class="justify-start gap-8 w-full min-h-row py-0 px-8 border-0 rounded-none font-normal text-left focus-visible:-outline-offset-2"
    :class="d.chosen === point.id ? 'bg-bg-selected' : ''"
    :aria-selected="d.chosen === point.id"
    :title="pointTitle(point)"
    @click="d.chosen = point.id"
  >
    <span class="flex-none text-12 text-muted">{{ formatTime(point.time) }}</span>
    <span class="flex-1 min-w-0 truncate" :class="point.undone && 'line-through text-muted'">{{ pointTitle(point) }}</span>
    <span v-if="point.next" :class="MARK" class="bg-accent text-accent-contrast" :title="t('dialogs.timeline.nextTitle')">{{ t("dialogs.timeline.next") }}</span>
    <span v-else-if="point.undone" :class="MARK" class="bg-bg-subtle text-muted">{{ t("dialogs.timeline.undone") }}</span>
    <span v-else-if="point.kind === 'outside'" :class="MARK" class="bg-bg-subtle text-muted" :title="t('dialogs.timeline.outsideTitle')">
      {{ t("dialogs.timeline.outside") }}
    </span>
    <span v-if="point.files" class="flex-none text-12 text-muted" :title="t('dialogs.timeline.files', point.files)">±{{ point.files }}</span>
  </Button>
</template>
