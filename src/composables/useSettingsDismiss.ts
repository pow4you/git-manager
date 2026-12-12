import { onBeforeUnmount, onMounted } from "vue";
import { useEscapeLayer } from "@/layers";
import { useDialogsStore } from "@/stores/dialogs";
import { useUiStore } from "@/stores/ui";

/** Settings closes on Escape or a click outside it (and outside the buttons that open it), unless
 * edits are unsaved: then the click does nothing else while they are pointed out. */
export function useSettingsDismiss() {
  const dialogs = useDialogsStore();
  const ui = useUiStore();
  let swallowClick = false;

  function onMouseDown(e: MouseEvent) {
    swallowClick = false;
    if (ui.view !== "settings" || dialogs.isOpen) return;
    const target = e.target as Element | null;
    if (!target || target.closest(".settings, [data-settings-toggle]")) return;
    if (!ui.closeSettings()) {
      e.preventDefault();
      e.stopPropagation();
      swallowClick = true;
    }
  }
  function onClick(e: MouseEvent) {
    if (!swallowClick) return;
    swallowClick = false;
    e.preventDefault();
    e.stopPropagation();
  }

  useEscapeLayer(ui.closeSettings, () => ui.view === "settings");
  onMounted(() => {
    document.addEventListener("mousedown", onMouseDown, true);
    document.addEventListener("click", onClick, true);
  });
  onBeforeUnmount(() => {
    document.removeEventListener("mousedown", onMouseDown, true);
    document.removeEventListener("click", onClick, true);
  });
}
