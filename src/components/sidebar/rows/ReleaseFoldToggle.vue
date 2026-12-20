<script setup lang="ts">
// Element: shows or hides the files of a release.
import { computed } from "vue";
import type { Release } from "@/api";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ release: Release }>();
const forge = useForgeVM();

const open = computed(() => forge.filesOpen(props.release));
const title = computed(() =>
  open.value
    ? t("forge.release.hideFiles")
    : t("forge.release.showFiles", { n: props.release.files.length }, props.release.files.length),
);
</script>

<template>
  <Button variant="quiet" class="toggle p-0 border-0 group/fold hover:enabled:bg-transparent" :aria-expanded="open" :title="title" @click.stop="forge.toggleFiles(release)" @pointerdown.stop>
    <FoldChevron class="group-hover/fold:text-fg" :open="open" />
  </Button>
</template>
