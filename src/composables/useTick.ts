import { onMounted, onUnmounted, ref } from "vue";

/** A value that changes every `ms` while the component is mounted, so relative times re-render. */
export function useTick(ms = 30_000) {
  const tick = ref(0);
  let timer: ReturnType<typeof setInterval> | undefined;
  onMounted(() => (timer = setInterval(() => tick.value++, ms)));
  onUnmounted(() => clearInterval(timer));
  return tick;
}
