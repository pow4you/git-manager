<script setup lang="ts">
// Element: gray boxes where content will be, while it loads; about its shape, so little moves when
// it arrives. Screen readers hear `label`, and pointing at it shows it. What loads at once shows no
// boxes: they come in after 111 ms.
//   lines   a paragraph
//   list    rows with a small box, a name and something short on the right
//   fields  names over input boxes
//   facts   names with their values
//   cards   columns of cards
import { computed } from "vue";

const props = withDefaults(defineProps<{ label: string; shape?: "lines" | "list" | "fields" | "facts" | "cards"; n?: number }>(), { shape: "lines", n: 3 });

const BOX = "block rounded-[0.25rem] bg-skeleton";
/** Uneven widths, the same every time. */
const WIDTHS = ["72%", "54%", "86%", "47%", "65%"];
const rows = computed(() => Array.from({ length: props.n }, (_, i) => WIDTHS[i % WIDTHS.length]));
</script>

<template>
  <div role="status" :title="label" class="cursor-progress animate-skeleton">
    <span class="sr-only">{{ label }}</span>
    <div v-if="shape === 'cards'" class="flex gap-13" aria-hidden="true">
      <div v-for="(_, i) in rows" :key="i" class="flex-1 flex flex-col gap-8 p-8 border border-border rounded-8">
        <span class="h-13 w-1/2" :class="BOX" />
        <span v-for="k in 3 - (i % 2)" :key="k" class="h-55" :class="BOX" />
      </div>
    </div>
    <div v-else class="flex flex-col" :class="shape === 'fields' ? 'gap-13' : shape === 'list' ? 'gap-13 py-5' : 'gap-8'" aria-hidden="true">
      <template v-for="(width, i) in rows" :key="i">
        <div v-if="shape === 'list'" class="flex items-center gap-8">
          <span class="flex-none size-13" :class="BOX" />
          <span class="flex-1"><span class="h-13" :class="BOX" :style="{ width }" /></span>
          <span class="flex-none h-13 w-55" :class="BOX" />
        </div>
        <div v-else-if="shape === 'fields'" class="flex flex-col gap-5">
          <span class="h-13 w-[5rem]" :class="BOX" />
          <span class="h-34" :class="BOX" />
        </div>
        <div v-else-if="shape === 'facts'" class="flex gap-21">
          <span class="flex-none h-13 w-[7rem]" :class="BOX" />
          <span class="flex-1"><span class="h-13" :class="BOX" :style="{ width }" /></span>
        </div>
        <span v-else class="h-13" :class="BOX" :style="{ width }" />
      </template>
    </div>
  </div>
</template>
