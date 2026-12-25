<script setup lang="ts">
// Box: a picture before and after, with zoom, a pixel grid and what changed; or the only version
// there is. `old` and `new` are their addresses.
// `size`: how large the files are, for the line below.
import { computed, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import type { PixelDiff } from "@/media/pixels";
import type { Size } from "@/composables/useStage";
import { provideStage } from "@/composables/useStage";
import { t } from "@/i18n";
import { newest } from "@/newest";
import CompareBar from "./CompareBar.vue";
import CompareStage from "./CompareStage.vue";

const props = defineProps<{ old: string | null; new: string | null; size?: string; narrow: boolean }>();
const emit = defineEmits<{ broken: [] }>();

const pictures = shallowRef<{ old: HTMLImageElement | null; new: HTMLImageElement | null }>({ old: null, new: null });
// An SVG without a size of its own has none to tell.
const sizeOf = (i: HTMLImageElement | null): Size | null => i && { w: i.naturalWidth || 512, h: i.naturalHeight || 512 };
const sizes = computed(() => ({ old: sizeOf(pictures.value.old), new: sizeOf(pictures.value.new) }));
const stage = provideStage(() => ({ w: Math.max(sizes.value.old?.w ?? 0, sizes.value.new?.w ?? 0), h: Math.max(sizes.value.old?.h ?? 0, sizes.value.new?.h ?? 0) }), () => props.narrow);

const loads = newest();
async function load(url: string | null) {
  if (!url) return null;
  const img = new Image();
  img.src = url;
  await img.decode();
  return img;
}
/** What differs; null before it is known or when the pictures are too large. */
const diff = shallowRef<PixelDiff | null>(null);
const compared = ref(false);
function forget() {
  if (diff.value) URL.revokeObjectURL(diff.value.url);
  diff.value = null;
  compared.value = false;
}

watch(
  () => [props.old, props.new],
  async () => {
    const current = loads.begin();
    // What was found is about the pictures before.
    compared.value = false;
    try {
      const [a, b] = await Promise.all([load(props.old), load(props.new)]);
      if (!current()) return;
      forget();
      pictures.value = { old: a, new: b };
      if (!a || !b) return;
      const { pixelDiff } = await import("@/media/pixels");
      const found = await pixelDiff(a, b);
      if (!current()) return found && URL.revokeObjectURL(found.url);
      diff.value = found;
      compared.value = true;
    } catch {
      if (current()) emit("broken");
    }
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  loads.drop();
  forget();
});

const percent = new Intl.NumberFormat(undefined, { style: "percent", maximumSignificantDigits: 2 });
const verdict = computed(() => {
  if (!compared.value) return "";
  if (!diff.value) return t("media.tooManyPixels");
  return diff.value.share ? t("media.changedShare", { share: percent.format(diff.value.share) }) : t("media.same");
});
const pixels = (s: Size | null) => s && t("media.pixels", { w: s.w, h: s.h });
const dimensions = computed(() => [...new Set([pixels(sizes.value.old), pixels(sizes.value.new)].filter(Boolean))].join(" → "));
/** Large pixels are drawn as squares, not blurred. */
const drawn = computed(() => (stage.scale > 1.5 ? "[image-rendering:pixelated]" : ""));
</script>

<template>
  <div class="flex flex-col gap-8 min-h-0">
    <CompareBar v-if="old && $props.new" />
    <CompareStage :old="sizes.old" :new="sizes.new" pixels>
      <template #old><img :src="pictures.old?.src" alt="" draggable="false" :class="drawn" /></template>
      <template #new><img :src="pictures.new?.src" alt="" draggable="false" :class="drawn" /></template>
      <template v-if="compared" #difference>
        <img v-if="diff" :src="diff.url" alt="" draggable="false" :class="drawn" />
      </template>
    </CompareStage>
    <p class="flex flex-wrap gap-x-13 m-0 text-12 text-muted tabular-nums" role="status">
      <span>{{ size }}</span><span>{{ dimensions }}</span><span>{{ verdict }}</span>
    </p>
  </div>
</template>
