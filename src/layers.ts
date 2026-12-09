import { onBeforeUnmount, onMounted, watch } from "vue";

// Escape closes one layer at a time, the most recently opened first: a menu, then the dialog it
// sits in, then Settings. Each open menu, dialog or view registers itself here.

type Layer = { close: () => void };
const stack: Layer[] = [];

document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || e.defaultPrevented || e.isComposing) return;
  const top = stack[stack.length - 1];
  if (!top) return;
  e.preventDefault();
  e.stopPropagation();
  top.close();
});

function push(layer: Layer) {
  if (!stack.includes(layer)) stack.push(layer);
}

function remove(layer: Layer) {
  const i = stack.indexOf(layer);
  if (i >= 0) stack.splice(i, 1);
}

/**
 * Registers a layer while the component is mounted, or, with `open`, while `open()` is true.
 * `close` may decline (for example while a dialog is busy); the layer then stays on top.
 */
export function useEscapeLayer(close: () => void, open?: () => boolean) {
  const layer: Layer = { close };
  if (!open) {
    onMounted(() => push(layer));
  } else {
    watch(open, (o) => (o ? push(layer) : remove(layer)), { immediate: true });
  }
  onBeforeUnmount(() => remove(layer));
}
