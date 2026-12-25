<script setup lang="ts">
// Box: the thin bar on the toolbar's lower edge while something takes a moment, unless a dialog
// shows it.
import { useWorkVM } from "@/viewmodels/work";
import SectionBar from "./SectionBar.vue";

const work = useWorkVM();
</script>

<template>
  <div class="relative z-10 h-0">
    <Transition enter-from-class="opacity-0" leave-to-class="opacity-0" enter-active-class="transition-opacity duration-111" leave-active-class="transition-opacity duration-333">
      <SectionBar v-if="work.now?.shown && !work.inDialog" :progress="work.now" class="absolute inset-x-0 -top-3 h-5" />
    </Transition>
  </div>
</template>
