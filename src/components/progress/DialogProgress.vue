<script setup lang="ts">
// Box: how far along the work of a busy dialog is, at the bottom of the dialog: in words where it is,
// and the bar. The card at the window's bottom stays away meanwhile. `failed` tells the dialog to
// shake.
import { computed, onBeforeUnmount, shallowRef, watch } from "vue";
import type { Progress } from "@/progress";
import { useWorkVM } from "@/viewmodels/work";
import SectionBar from "./SectionBar.vue";

const props = defineProps<{ busy?: boolean }>();
const emit = defineEmits<{ failed: [] }>();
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
const failed = computed(() => progress.value?.over === "failed");
watch(failed, (now) => now && emit("failed"));
// Only the dialog that has the work says so: another one may lie on top.
watch(mine, (p, before) => (p || before) && (work.inDialog = !!p), { immediate: true });
onBeforeUnmount(() => mine.value && (work.inDialog = false));
</script>

<template>
  <div v-if="progress" class="flex-none flex flex-col gap-5 pt-8 px-21 pb-13 border-t border-border animate-fade">
    <span class="flex justify-between gap-13 text-12" :class="failed ? 'text-danger' : 'text-muted'">
      <span class="truncate">{{ work.textOf(progress) }}</span>
      <span v-if="progress.detail" class="flex-none tabular-nums">{{ progress.detail }}</span>
    </span>
    <SectionBar :progress="progress" class="h-8" />
  </div>
</template>
