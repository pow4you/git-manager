<script setup lang="ts">
// Element: the switch between a file's changed lines and how it looks, for documents and SVG
// pictures. Other pictures, sounds, videos and PDFs have no lines: they show at once.
import { computed } from "vue";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import SwitchTabs from "@/components/ui/SwitchTabs.vue";

const diff = useDiff();
const options = computed(() => [
  { value: "lines" as const, label: t("media.lines"), title: t("media.linesTitle") },
  { value: "preview" as const, label: t("media.preview"), title: t("media.previewTitle") },
]);
const view = computed({
  get: () => (diff.previewing ? "preview" : "lines"),
  set: (to: "lines" | "preview") => diff.showPreview(to === "preview"),
});
</script>

<template>
  <SwitchTabs v-if="diff.canPreview" v-model="view" class="flex-none" :label="t('media.viewLabel')" :options="options" />
</template>
