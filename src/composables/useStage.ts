import type { InjectionKey } from "vue";
import { computed, inject, onBeforeUnmount, provide, reactive, ref, watch } from "vue";

/** How the old and the new version of a picture or video are laid over or next to each other. */
export type CompareMode = "side" | "swipe" | "difference";
/** What the switch offers: without room for both next to each other, one of the two instead. */
export type Compared = "old" | "new" | CompareMode;

export interface Size {
  w: number;
  h: number;
}

const LEAST = 0.02;
const MOST = 64;
/** From this zoom on, a line around each pixel leaves some of the pixel to see. */
const GRID_FROM = 6;
const STEPS = [0.05, 0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64];

// Kept while the app runs, so the next file is compared the same way.
const mode = ref<CompareMode>("side");
/** The one to see when only one has room. */
const shown = ref<"old" | "new">("new");
const grid = ref(false);

/** What part of a picture is shown and how large, the same for both versions. */
function createStage(box: () => Size, narrow: () => boolean) {
  const pane = reactive<Size>({ w: 0, h: 0 });
  const scale = ref(1);
  const x = ref(0);
  const y = ref(0);
  /** Follows the pane until the user zooms. */
  const fitted = ref(true);
  /** Turned on, and near enough to see it. */
  const gridShown = computed(() => grid.value && scale.value >= GRID_FROM);
  /** Swipe: where the new version starts, in percent. */
  const amount = ref(50);

  const clamp = (s: number) => Math.min(MOST, Math.max(LEAST, s));
  /** The picture stays centred while it is smaller than the pane, and cannot be dragged out of it. */
  function place(nx: number, ny: number) {
    const along = (at: number, room: number, length: number) => (length <= room ? (room - length) / 2 : Math.min(0, Math.max(room - length, at)));
    x.value = along(nx, pane.w, box().w * scale.value);
    y.value = along(ny, pane.h, box().h * scale.value);
  }
  function fit() {
    const { w, h } = box();
    fitted.value = true;
    if (!w || !h || !pane.w || !pane.h) return;
    // A small picture is shown as it is, a large one whole.
    scale.value = clamp(Math.min(1, pane.w / w, pane.h / h));
    place(0, 0);
  }
  /** Zooms to `next`, with the point (`px`, `py`) of the pane staying where it is. */
  function zoomTo(next: number, px = pane.w / 2, py = pane.h / 2) {
    const s = clamp(next);
    const by = s / scale.value;
    scale.value = s;
    fitted.value = false;
    place(px - (px - x.value) * by, py - (py - y.value) * by);
  }
  const zoomIn = () => zoomTo(STEPS.find((s) => s > scale.value * 1.01) ?? MOST);
  const zoomOut = () => zoomTo([...STEPS].reverse().find((s) => s < scale.value * 0.99) ?? LEAST);
  function toggleGrid() {
    grid.value = !gridShown.value;
    if (grid.value && scale.value < GRID_FROM) zoomTo(8);
  }
  const pan = (dx: number, dy: number) => place(x.value + dx, y.value + dy);

  watch([() => pane.w, () => pane.h, () => box().w, () => box().h], () => (fitted.value ? fit() : pan(0, 0)));

  const choice = computed<Compared>({
    get: () => (mode.value === "side" && narrow() ? shown.value : mode.value),
    set: (to) => {
      if (to === "old" || to === "new") shown.value = to;
      mode.value = to === "old" || to === "new" ? "side" : to;
    },
  });

  // A pane tells its size; both have the same one.
  let watched: ResizeObserver | null = null;
  function measure(el: HTMLElement) {
    watched?.disconnect();
    watched = new ResizeObserver(() => Object.assign(pane, { w: el.clientWidth, h: el.clientHeight }));
    watched.observe(el);
  }
  onBeforeUnmount(() => watched?.disconnect());

  return reactive({
    box: computed(box),
    scale,
    x,
    y,
    mode,
    choice,
    narrow: computed(narrow),
    amount,
    gridShown,
    fit,
    zoomTo,
    zoomIn,
    zoomOut,
    toggleGrid,
    pan,
    measure,
  });
}

export type Stage = ReturnType<typeof createStage>;
const STAGE: InjectionKey<Stage> = Symbol("stage");

export function provideStage(box: () => Size, narrow: () => boolean): Stage {
  const stage = createStage(box, narrow);
  provide(STAGE, stage);
  return stage;
}

export function useStage(): Stage {
  const stage = inject(STAGE);
  if (!stage) throw new Error("useStage outside a comparison");
  return stage;
}
