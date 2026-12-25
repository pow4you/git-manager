<script setup lang="ts">
// Box: how far along the work of a busy dialog is: the bar, and in words where it is. The bar under
// the toolbar stays away meanwhile.
import { computed, onBeforeUnmount, shallowRef, watch } from "vue";
import type { Progress } from "@/progress";
import { useWorkVM } from "@/viewmodels/work";
import SectionBar from "./SectionBar.vue";

const props = defineProps<{ busy?: boolean }>();
const work = useWorkVM();

/** The work this dialog started; it stays to the end, after the dialog is ready again. */
const mine = shallowRef<Progress | null>(null);
watch(
  () => [props.busy, work.now] as const,
  ([busy, now]) => {
    if (busy && now) mine.value = now;
    else if (now !== mine.value) mine.value = null;
  },
  { immediate: true },
);
const progress = computed(() => (mine.value?.shown ? mine.value : null));
watch(mine, (p) => (work.inDialog = !!p), { immediate: true });
onBeforeUnmount(() => (work.inDialog = false));
</script>

<template>
  <div v-if="progress" class="flex flex-col gap-5 px-21 pb-13 animate-fade">
    <SectionBar :progress="progress" class="h-8" />
    <span class="flex justify-between gap-13 text-12 text-muted">
      <span class="truncate">{{ work.textOf(progress) }}</span>
      <span v-if="progress.detail" class="flex-none tabular-nums">{{ progress.detail }}</span>
    </span>
  </div>
</template>
