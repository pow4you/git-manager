import type { Ref } from "vue";
import { onBeforeUnmount, onMounted, ref } from "vue";

/** Whether an element is too narrow for two things next to each other: less than `em` times its text size. */
export function useNarrow(el: Ref<HTMLElement | null>, em = 34): Ref<boolean> {
  const narrow = ref(false);
  let watched: ResizeObserver | null = null;
  onMounted(() => {
    const look = () => el.value && (narrow.value = el.value.clientWidth < em * parseFloat(getComputedStyle(el.value).fontSize));
    look();
    watched = new ResizeObserver(look);
    watched.observe(el.value!);
  });
  onBeforeUnmount(() => watched?.disconnect());
  return narrow;
}
