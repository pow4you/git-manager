<script setup lang="ts">
// Box: how far along the work is, while it takes a moment and no dialog shows it: a slim card that
// floats at the bottom of the window. It turns red and shakes when the work failed.
import { computed } from "vue";
import { useWorkVM } from "@/viewmodels/work";
import SectionBar from "./SectionBar.vue";

const work = useWorkVM();
const progress = computed(() => (work.now?.shown && !work.inDialog ? work.now : null));
</script>

<template>
  <Transition
    enter-from-class="opacity-0 translate-y-8"
    leave-to-class="opacity-0"
    enter-active-class="transition-[opacity,translate] duration-111 motion-reduce:transition-none"
    leave-active-class="transition-opacity duration-333"
  >
    <div
      v-if="progress"
      class="fixed z-10 bottom-13 inset-x-0 mx-auto flex items-center gap-13 w-[28rem] max-w-[90vw] py-5 px-13 bg-bg-subtle border rounded-8 shadow-pop text-12"
      :class="progress.over === 'failed' ? 'border-danger text-danger animate-shake motion-reduce:animate-none' : 'border-border text-muted'"
    >
      <span class="flex-none w-[11.5rem] truncate">{{ work.textOf(progress) }}</span>
      <SectionBar :progress="progress" class="flex-1 h-5" />
    </div>
  </Transition>
</template>
