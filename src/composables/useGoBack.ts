import { useEscapeLayer } from "@/layers";
import { useUiStore } from "@/stores/ui";

/** Escape goes back to the view a button or link led away from, once nothing on top of it (a menu,
 * a dialog, the file preview) is left to close. While there is text in the field being typed in,
 * the first Escape only leaves the field. */
export function useGoBack() {
  const ui = useUiStore();
  useEscapeLayer(
    () => {
      const field = document.activeElement;
      const typing = (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) && field.value !== "";
      if (typing) field.blur();
      else ui.goBack();
    },
    () => ui.canGoBack,
  );
}
