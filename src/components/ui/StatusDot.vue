<script setup lang="ts">
// Element: a small dot in the colour of a check or pipeline state; a turning ring while one runs
// or waits in line. A click (when `clickable`) opens it.
import { computed } from "vue";

const props = withDefaults(defineProps<{ state: string; title?: string; clickable?: boolean }>(), {
  title: undefined,
  clickable: false,
});
const emit = defineEmits<{ open: [] }>();

/** The colour of a state, whichever forge named it. Running or queued: a ring with a gap that turns. */
const tone = computed(() => {
  switch (props.state) {
    case "success":
      return "bg-ok";
    case "failure":
      return "bg-danger";
    case "pending":
    case "waiting":
      return "bg-warn";
    case "running":
    case "queued":
      return "border-2 border-warn border-r-transparent animate-spin motion-reduce:animate-none";
    default:
      return "bg-muted opacity-50";
  }
});
</script>

<template>
  <span
    class="status-dot shrink-0 size-8 rounded-full box-border"
    :class="[tone, { 'cursor-pointer': clickable }]"
    :title="title"
    @click="clickable && ($event.stopPropagation(), emit('open'))"
  />
</template>
