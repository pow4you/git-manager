<script setup lang="ts">
// Element: shows or hides the files of a release.
import { computed } from "vue";
import type { Release } from "@/api";
import { t } from "@/i18n";
import { useReleaseFilesStore } from "@/stores/releaseFiles";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";

const props = defineProps<{ release: Release }>();
const files = useReleaseFilesStore();

const open = computed(() => files.isOpen(props.release));
const title = computed(() =>
  open.value
    ? t("forge.release.hideFiles")
    : t("forge.release.showFiles", { n: props.release.files.length }, props.release.files.length),
);
</script>

<template>
  <button class="toggle" :aria-expanded="open" :title="title" @click.stop="files.toggle(release)" @pointerdown.stop>
    <FoldChevron :open="open" />
  </button>
</template>

<style scoped>
.toggle {
  display: inline-flex;
  padding: 0;
  border: none;
  background: none;
}

.toggle:hover :deep(.fold) {
  color: var(--text);
}
</style>
