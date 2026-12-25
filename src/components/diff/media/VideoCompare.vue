<script setup lang="ts">
// Box: a video before and after, played together; or the only version there is.
import { reactive, watch } from "vue";
import type { Size } from "@/composables/useStage";
import { provideStage } from "@/composables/useStage";
import type { Which } from "@/composables/usePlayers";
import { usePlayers } from "@/composables/usePlayers";
import CompareBar from "./CompareBar.vue";
import CompareStage from "./CompareStage.vue";
import PlayerBar from "./PlayerBar.vue";

const props = defineProps<{ old: string | null; new: string | null; size: string; narrow: boolean }>();
const emit = defineEmits<{ broken: [] }>();

const START: Size = { w: 640, h: 360 };
const sizes = reactive<Record<Which, Size>>({ old: START, new: START });
const stage = provideStage(() => ({ w: Math.max(sizes.old.w, sizes.new.w), h: Math.max(sizes.old.h, sizes.new.h) }), () => props.narrow);
const players = usePlayers();
// The new one is heard, or the one that is seen alone.
watch(() => (stage.choice === "old" && props.old ? "old" : "new"), players.hear);

function loaded(which: Which, e: Event) {
  const video = e.target as HTMLVideoElement;
  sizes[which] = { w: video.videoWidth || START.w, h: video.videoHeight || START.h };
  // The other one's size counts only when there is one.
  if (which === "new" ? !players.durations.old : !players.durations.new) sizes[which === "new" ? "old" : "new"] = sizes[which];
  players.add(which, video);
}
</script>

<template>
  <div class="flex flex-col gap-8 min-h-0">
    <CompareBar v-if="old && $props.new" />
    <CompareStage :old="old ? sizes.old : null" :new="$props.new ? sizes.new : null">
      <template #old><video :src="old!" playsinline preload="auto" class="object-fill" @loadedmetadata="loaded('old', $event)" @error="emit('broken')" /></template>
      <template #new><video :src="$props.new!" playsinline preload="auto" class="object-fill" @loadedmetadata="loaded('new', $event)" @error="emit('broken')" /></template>
    </CompareStage>
    <PlayerBar :players="players" />
    <p class="m-0 text-12 text-muted">{{ size }}</p>
  </div>
</template>
