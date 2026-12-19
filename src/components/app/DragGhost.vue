<script setup lang="ts">
// The label that follows the pointer during a drag, with what dropping here would do.
import { drag } from "@/drag";
</script>

<template>
  <div
    v-if="drag.payload"
    class="fixed left-0 top-0 z-100 flex flex-col gap-px max-w-[20rem] py-5 px-8 border border-border rounded-8 bg-bg shadow-[0_0.25rem_0.875rem_rgb(0_0_0/18%)] pointer-events-none text-12"
    :style="{ transform: `translate(${drag.x + 14}px, ${drag.y + 10}px)` }">
    <span class="truncate font-semibold">{{ drag.payload.label }}</span>
    <span v-if="drag.hint" class="text-accent">{{ drag.hint }}</span>
  </div>
</template>

