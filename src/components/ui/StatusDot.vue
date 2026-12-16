<script setup lang="ts">
// Element: a small dot in the colour of a check or pipeline state; a turning ring while one runs
// or waits in line. A click (when `clickable`) opens it.
import { computed } from "vue";

const props = withDefaults(defineProps<{ state: string; title?: string; clickable?: boolean }>(), {
  title: undefined,
  clickable: false,
});
const emit = defineEmits<{ open: [] }>();

/** The colour family of a state, whichever forge named it. */
const tone = computed(() => {
  switch (props.state) {
    case "success":
      return "ok";
    case "failure":
      return "bad";
    case "pending":
    case "waiting":
      return "wait";
    case "running":
    case "queued":
      return "busy";
    default:
      return "off";
  }
});
</script>

<template>
  <span
    class="status-dot"
    :class="[tone, { clickable }]"
    :title="title"
    @click="clickable && ($event.stopPropagation(), emit('open'))"
  />
</template>

<style scoped>
.status-dot {
  flex: none;
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  box-sizing: border-box;
}

.clickable {
  cursor: pointer;
}

.ok {
  background: var(--ok);
}

.bad {
  background: var(--danger);
}

.wait {
  background: var(--warn);
}

.off {
  background: var(--text-muted);
  opacity: 0.5;
}

/* Running or queued: a ring with a gap that turns. */
.busy {
  border: 0.125rem solid var(--warn);
  border-right-color: transparent;
  animation: status-dot-turn var(--dur-loop) linear infinite;
}

@keyframes status-dot-turn {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .busy {
    animation: none;
  }
}
</style>
