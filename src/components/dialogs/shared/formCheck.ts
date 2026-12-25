import type { ComputedRef, InjectionKey, Ref } from "vue";
import { computed, inject, nextTick, onBeforeUnmount, provide, ref, watch } from "vue";
import { shake } from "@/dialogMotion";

/** What is wrong with a field, in words; nothing when it is fine. */
type Wrong = string | null | false | undefined;

const SHAKES: InjectionKey<Ref<number>> = Symbol("shakes");
/** Whether the field a control sits in has a problem; its edge is red then. */
export const FIELD_WRONG: InjectionKey<ComputedRef<boolean>> = Symbol("field wrong");

/**
 * The fields of a form that are not right, each with why. The button stays pressable: pressing it
 * asks `passes`, and the wrong fields shake, turn red and say what they need, with the cursor in
 * the first. `asked` is false until then, so an empty form does not start out red. Call it in the
 * dialog's setup; the words go to DialogField as `problem`.
 */
export function formCheck<K extends string>(check: (asked: boolean) => Record<K, Wrong>) {
  const asked = ref(false);
  const shakes = ref(0);
  provide(SHAKES, shakes);
  const wrong = computed(() => check(asked.value));

  function passes(): boolean {
    asked.value = true;
    if (!Object.values(wrong.value).some(Boolean)) {
      asked.value = false;
      return true;
    }
    shakes.value++;
    void nextTick(() => {
      const first = [...document.querySelectorAll<HTMLElement>('[aria-invalid="true"]')].find((el) => !el.closest("[inert]"));
      first?.focus();
    });
    return false;
  }
  return { wrong, passes };
}

/** Shakes `el` whenever the form was sent with this field wrong. */
export function useFieldShake(el: Ref<HTMLElement | null | undefined>, wrong: () => unknown) {
  const shakes = inject(SHAKES, null);
  if (shakes) watch(shakes, () => wrong() && el.value && shake(el.value), { flush: "post" });
}

/** Waits for a check that still runs; false when the dialog closed meanwhile. Call it in setup. */
export function useSettled(checking: Ref<boolean>) {
  let waiting: ((open: boolean) => void) | null = null;
  const tell = (open: boolean) => {
    waiting?.(open);
    waiting = null;
  };
  watch(checking, (now) => !now && tell(true));
  onBeforeUnmount(() => tell(false));
  return () => (checking.value ? new Promise<boolean>((done) => (waiting = done)) : Promise.resolve(true));
}
