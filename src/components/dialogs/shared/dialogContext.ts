import type { InjectionKey } from "vue";
import { inject, provide, ref } from "vue";
import { errorText } from "@/format";
import { useNoticesStore } from "@/stores/notices";

/**
 * The state of one open dialog, shared by the dialog box and its parts: `provide` in the dialog,
 * `use` in a part.
 */
export function dialogContext<T>(name: string) {
  const key: InjectionKey<T> = Symbol(name);
  return {
    provide(value: T): T {
      provide(key, value);
      return value;
    },
    use(): T {
      const value = inject(key);
      if (!value) throw new Error(`${name}: used outside its dialog`);
      return value;
    },
  };
}

/** `busy` while a dialog's action runs, and the error it ended with, shown in the dialog. */
export function dialogTask() {
  const busy = ref(false);
  const error = ref<string | null>(null);
  /** Runs `action`; false when it failed. An error of an earlier action goes when it did not. */
  async function run(action: () => Promise<unknown>): Promise<boolean> {
    busy.value = true;
    error.value = null;
    try {
      await action();
      useNoticesStore().clearError();
      return true;
    } catch (e) {
      error.value = errorText(e);
      return false;
    } finally {
      busy.value = false;
    }
  }
  return { busy, error, run };
}
