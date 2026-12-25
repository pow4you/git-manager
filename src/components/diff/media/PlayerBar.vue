<script setup lang="ts">
// Box: plays both versions of a sound or video as one: play, the position (the arrow
// keys go a frame on), and with `both` which one is heard.
import { PauseIcon, PlayIcon } from "@lucide/vue";
import type { Players } from "@/composables/usePlayers";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SwitchTabs from "@/components/ui/SwitchTabs.vue";

defineProps<{ players: Players; both?: boolean }>();
/** Most videos have 30 frames a second or fewer; the file does not say. */
const FRAME = 1 / 30;
const options = [
  { value: "old" as const, label: t("media.before"), title: t("media.listen") },
  { value: "new" as const, label: t("media.after"), title: t("media.listen") },
];

const clock = (s: number) => `${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, "0")}`;
</script>

<template>
  <div class="flex flex-wrap items-center gap-8">
    <Button icon class="p-5" :title="t(players.playing ? 'media.pause' : 'media.play')" :aria-label="t(players.playing ? 'media.pause' : 'media.play')" @click="players.toggle"><component :is="players.playing ? PauseIcon : PlayIcon" :size="14" aria-hidden="true" /></Button>
    <input type="range" min="0" :step="FRAME" :max="players.duration" :value="players.time" class="flex-1 min-w-[6rem] accent-accent" :aria-label="t('media.position')" :aria-valuetext="clock(players.time)" @input="players.seek(Number(($event.target as HTMLInputElement).value))" />
    <span class="text-12 text-muted tabular-nums">{{ clock(players.time) }} / {{ clock(players.duration) }}</span>
    <SwitchTabs v-if="both" :model-value="players.heard" :label="t('media.listen')" :options="options" @update:model-value="players.hear" />
  </div>
</template>
