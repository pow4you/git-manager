<script setup lang="ts">
// Box: a sound before and after as two waves on the same time line, with marks where they differ,
// played as one; or the only version there is. A click on a wave goes there.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import type WaveSurfer from "wavesurfer.js";
import type { Which } from "@/composables/usePlayers";
import { usePlayers } from "@/composables/usePlayers";
import type { Stretch } from "@/media/soundDiff";
import { soundDiff } from "@/media/soundDiff";
import { t } from "@/i18n";
import PlayerBar from "./PlayerBar.vue";

const props = defineProps<{ old: string | null; new: string | null; size: string }>();
const emit = defineEmits<{ broken: [] }>();

const players = usePlayers();
const box = ref<HTMLElement | null>(null);
const shown = computed(() => (["old", "new"] as const).filter((w) => props[w]));
const waves: Partial<Record<Which, WaveSurfer>> = {};
const changed = shallowRef<Stretch[] | null>(null);
let gone = false;

const share = (seconds: number) => `${players.duration ? (seconds / players.duration) * 100 : 0}%`;

async function draw(which: Which) {
  const { default: WaveSurfer } = await import("wavesurfer.js");
  const container = box.value?.querySelector<HTMLElement>(`[data-wave=${which}]`);
  if (!container || gone) return;
  const colour = (name: string) => getComputedStyle(container).getPropertyValue(name).trim();
  const wave = WaveSurfer.create({ container, height: 72, waveColor: colour("--text-muted"), progressColor: colour("--accent"), cursorColor: colour("--accent"), barWidth: 2, barGap: 1, barRadius: 1, normalize: false });
  waves[which] = wave;
  await wave.load(props[which]!);
  players.add(which, wave.getMediaElement()!);
  // The player seeks by itself on a click; the other one follows.
  wave.on("interaction", (to: number) => players.seek(to));
}

onMounted(async () => {
  try {
    await Promise.all(shown.value.map(draw));
    const [a, b] = [waves.old?.getDecodedData(), waves.new?.getDecodedData()];
    if (a && b && !gone) changed.value = soundDiff(a.getChannelData(0), b.getChannelData(0), a.sampleRate);
  } catch {
    if (!gone) emit("broken");
  }
});
onBeforeUnmount(() => {
  gone = true;
  for (const w of Object.values(waves)) w.destroy();
});
</script>

<template>
  <div ref="box" class="flex flex-col gap-8">
    <div v-for="w in shown" :key="w" class="flex flex-col gap-2">
      <span v-if="shown.length > 1" class="text-12 text-muted">{{ t(w === "old" ? "media.before" : "media.after") }}</span>
      <div class="relative border border-border rounded-8 overflow-hidden bg-bg-subtle">
        <span v-for="c in changed ?? []" :key="c.from" class="absolute inset-y-0" :class="w === 'old' ? 'bg-diff-del' : 'bg-diff-add'" :style="{ left: share(c.from), width: share(c.to - c.from) }" />
        <div :data-wave="w" class="relative" :style="{ width: players.durations[w] ? share(players.durations[w]) : '100%' }" />
      </div>
    </div>
    <PlayerBar :players="players" :both="shown.length > 1" />
    <p class="flex flex-wrap gap-x-13 m-0 text-12 text-muted" role="status">
      <span>{{ size }}</span><span v-if="changed">{{ t(changed.length ? "media.changedParts" : "media.same") }}</span>
    </p>
  </div>
</template>
