<script setup lang="ts">
// Box: a PDF as a document: its pages below each other, as wide as there is room, to scroll through.
// Only the pages near what is seen are drawn, so a long one does not fill the memory. `top`: how far it
// is scrolled, shared with the other version.
import { nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import type { Pdf } from "@/media/pdf";
import { drawPage, pageShape } from "@/media/pdf";
import { t } from "@/i18n";

const props = defineProps<{ pdf: Pdf; title: string; shown: boolean }>();
const emit = defineEmits<{ broken: [] }>();
const top = defineModel<number>("top", { required: true });

/** Pixels a page is drawn wide: its widest on screen (52rem), sharp on a dense screen too. */
const WIDE = 832 * Math.min(2, window.devicePixelRatio || 1);

const box = ref<HTMLElement | null>(null);
/** Height by width of each page; the first one's until the others are known. */
const shapes = shallowRef<number[]>([]);
const sheets = () => [...(box.value?.querySelectorAll<HTMLElement>("[data-page]") ?? [])];

const near = new Set<number>();
async function draw(sheet: HTMLElement) {
  const n = Number(sheet.dataset.page);
  try {
    const canvas = await drawPage(props.pdf, n, { width: WIDE });
    if (!canvas || !near.has(n)) return;
    canvas.className = "block w-full h-full";
    sheet.replaceChildren(canvas);
  } catch {
    // Closed meanwhile, or this version is damaged.
    if (watched) emit("broken");
  }
}
let watched: IntersectionObserver | null = null;

onMounted(async () => {
  try {
    const first = await pageShape(props.pdf, 1);
    shapes.value = Array.from({ length: props.pdf.numPages }, () => first);
    await nextTick();
    if (!box.value) return;
    watched = new IntersectionObserver(
      (seen) => {
        for (const { target, isIntersecting } of seen) {
          const n = Number((target as HTMLElement).dataset.page);
          if (isIntersecting === near.has(n)) continue;
          if (isIntersecting) {
            near.add(n);
            void draw(target as HTMLElement);
          } else {
            near.delete(n);
            target.replaceChildren();
          }
        }
      },
      { root: box.value, rootMargin: "100% 0px" },
    );
    sheets().forEach((s) => watched!.observe(s));
    follow();
    const all = await Promise.all(shapes.value.map((_, i) => pageShape(props.pdf, i + 1)));
    if (watched && all.some((s) => s !== first)) shapes.value = all;
  } catch {
    if (box.value) emit("broken");
  }
});
onBeforeUnmount(() => {
  watched?.disconnect();
  watched = null;
  near.clear();
});

/** To where the other version is; a hidden one is taken along once it shows. */
function follow() {
  if (props.shown && box.value && Math.abs(box.value.scrollTop - top.value) > 1) box.value.scrollTop = top.value;
}
watch([top, () => props.shown], follow, { flush: "post" });
function scrolled() {
  // A shorter version stays at its end while the other goes on.
  const el = box.value;
  if (!el || !props.shown || (top.value > el.scrollTop && el.scrollTop >= el.scrollHeight - el.clientHeight - 1)) return;
  top.value = el.scrollTop;
}

defineExpose({
  /** Where page `n` starts; null when there is no such page. */
  topOf: (n: number) => {
    const sheet = sheets()[n - 1];
    return sheet ? sheet.offsetTop - sheets()[0].offsetTop : null;
  },
});
</script>

<template>
  <div ref="box" class="relative flex-1 min-h-0 overflow-y-auto border border-border rounded-8 bg-bg-subtle" role="region" tabindex="0" :aria-label="title" @scroll.passive="scrolled">
    <div class="flex flex-col gap-8 max-w-[52rem] mx-auto p-8">
      <div v-for="(shape, i) in shapes" :key="i" class="shrink-0 w-full bg-white border border-border" role="img" :data-page="i + 1" :aria-label="t('media.page', { n: i + 1, all: shapes.length })" :style="{ aspectRatio: `1 / ${shape}` }" />
    </div>
  </div>
</template>
