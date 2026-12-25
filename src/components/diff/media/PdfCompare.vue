<script setup lang="ts">
// Box: a PDF as a document, before and after next to each other (with a switch when `narrow`), or the
// only version there is. Both scroll together, and it opens at the first page that changed.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import type { Which } from "@/composables/usePlayers";
import type { Pdf } from "@/media/pdf";
import { drawPage, openPdf } from "@/media/pdf";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import Skeleton from "@/components/ui/Skeleton.vue";
import SwitchTabs from "@/components/ui/SwitchTabs.vue";
import PdfPages from "./PdfPages.vue";

const props = defineProps<{ old: Uint8Array | null; new: Uint8Array | null; size: string; narrow: boolean }>();
const emit = defineEmits<{ broken: [] }>();

/** For finding changed pages: small, but words still differ. */
const ROUGH = 0.6;
/** So many pages are looked at for changes. */
const LOOKED_AT = 100;

const versions = shallowRef<{ which: Which; title: string; pdf: Pdf }[] | null>(null);
const parts = ref<InstanceType<typeof PdfPages>[]>([]);
const shown = ref<Which>("new");
const one = computed(() => props.narrow && versions.value?.length === 2);
const options = computed(() => (versions.value ?? []).map((v) => ({ value: v.which, label: v.title })));

const top = ref(0);
const changed = ref<number[]>([]);
const looked = ref(false);
let gone = false;

const topOf = (n: number) => Math.max(...parts.value.map((p) => p.topOf(n) ?? -1));
/** To the next page that changed, from the start again after the last. */
function next() {
  top.value = Math.max(0, topOf(changed.value.find((n) => topOf(n) > top.value + 1) ?? changed.value[0]));
}
const verdict = computed(() => {
  if (changed.value.length) return t("media.changedPages", { pages: changed.value.join(", ") });
  return looked.value ? t("media.same") : "";
});

async function look() {
  const [a, b] = versions.value ?? [];
  if (!a || !b) return;
  const { share } = await import("@/media/pixels");
  const pages = Math.max(a.pdf.numPages, b.pdf.numPages);
  for (let n = 1; n <= Math.min(pages, LOOKED_AT) && !gone; n++) {
    const [x, y] = await Promise.all([drawPage(a.pdf, n, { scale: ROUGH }), drawPage(b.pdf, n, { scale: ROUGH })]);
    if (x && y && !share(x, y)) continue;
    changed.value = [...changed.value, n];
    // Not when it was scrolled meanwhile.
    if (changed.value.length === 1 && !top.value) next();
  }
  looked.value = pages <= LOOKED_AT;
}

const close = () => versions.value?.forEach((v) => void v.pdf.loadingTask.destroy());
onMounted(async () => {
  try {
    const both = [["old", "media.before", props.old], ["new", "media.after", props.new]] as const;
    versions.value = await Promise.all(both.flatMap(([which, title, data]) => (data ? [openPdf(data).then((pdf) => ({ which, title: t(title), pdf }))] : [])));
    if (gone) return close();
    await look();
  } catch {
    if (!gone) emit("broken");
  }
});
onBeforeUnmount(() => {
  gone = true;
  close();
});
</script>

<template>
  <Skeleton v-if="!versions" :label="t('media.loading')" :n="9" />
  <div v-else class="flex flex-col gap-8 min-h-0">
    <SwitchTabs v-if="one" v-model="shown" class="self-start" :label="t('media.versionLabel')" :options="options" />
    <div class="flex flex-1 gap-8 min-h-0">
      <!-- Not v-show: it shows the pages only after they were scrolled to where the other version is. -->
      <div v-for="v in versions" :key="v.which" class="flex-1 flex-col gap-2 min-w-0 min-h-0" :class="!one || v.which === shown ? 'flex' : 'hidden'">
        <span v-if="versions.length > 1 && !one" class="text-12 text-muted">{{ v.title }}</span>
        <PdfPages ref="parts" v-model:top="top" :pdf="v.pdf" :title="v.title" :shown="!one || v.which === shown" @broken="emit('broken')" />
      </div>
    </div>
    <p class="flex flex-wrap items-center gap-x-13 m-0 text-12 text-muted tabular-nums" role="status">
      <span>{{ size }}</span><span>{{ verdict }}</span>
      <Button v-if="changed.length" variant="link" @click="next">{{ t("media.nextChange") }}</Button>
    </p>
  </div>
</template>
