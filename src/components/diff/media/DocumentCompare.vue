<script setup lang="ts">
// Box: a document as it looks, before and after next to each other (with a switch when `narrow`), or
// the only version there is.
// Each is in the colours of the app, in a frame that runs no scripts and loads nothing (src/media/documents.ts).
import { computed, onMounted, onUnmounted, ref, shallowRef } from "vue";
import type { Which } from "@/composables/usePlayers";
import type { DocumentKind } from "@/media/kinds";
import { appColours, painted, renderDocument } from "@/media/documents";
import { t } from "@/i18n";
import Skeleton from "@/components/ui/Skeleton.vue";
import SwitchTabs from "@/components/ui/SwitchTabs.vue";

const props = defineProps<{ kind: DocumentKind; old: Uint8Array | null; new: Uint8Array | null; size: string; narrow: boolean }>();
const emit = defineEmits<{ broken: [] }>();
const pages = shallowRef<{ which: Which; title: string; html: string }[] | null>(null);

const shown = ref<Which>("new");
const one = computed(() => props.narrow && pages.value?.length === 2);
const options = computed(() => (pages.value ?? []).map((p) => ({ value: p.which, label: p.title })));

const colours = ref(appColours());
const looks = new MutationObserver(() => (colours.value = appColours()));
looks.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-palette", "data-contrast", "data-vision"] });
onUnmounted(() => looks.disconnect());

onMounted(async () => {
  try {
    const both = [["old", "media.before", props.old], ["new", "media.after", props.new]] as const;
    pages.value = await Promise.all(both.flatMap(([which, title, data]) => (data ? [renderDocument(props.kind, data).then((html) => ({ which, title: t(title), html }))] : [])));
  } catch {
    emit("broken");
  }
});
</script>

<template>
  <Skeleton v-if="!pages" :label="t('media.loading')" :n="9" />
  <div v-else class="flex flex-col gap-8 min-h-0">
    <SwitchTabs v-if="one" v-model="shown" class="self-start" :label="t('media.versionLabel')" :options="options" />
    <div class="flex flex-1 gap-8 min-h-0">
      <div v-for="p in pages" v-show="!one || p.which === shown" :key="p.which" class="flex flex-1 flex-col gap-2 min-w-0 min-h-0">
        <span v-if="pages.length > 1 && !one" class="text-12 text-muted">{{ p.title }}</span>
        <iframe class="flex-1 w-full min-h-0 border border-border rounded-8" :class="kind === 'word' ? 'bg-white' : 'bg-bg'" sandbox="" referrerpolicy="no-referrer" :srcdoc="painted(kind, p.html, colours)" :title="p.title" />
      </div>
    </div>
    <p class="m-0 text-12 text-muted">{{ size }}</p>
  </div>
</template>
