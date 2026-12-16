<script setup lang="ts">
// Element: a section's title, with how to stage or unstage its lines. Stays on top while
// scrolling. A commit's file has a title only when it is a merge.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";

const props = defineProps<{ name: SectionName }>();
const diff = useDiff();
</script>

<template>
  <h3
    v-if="diff.section(props.name)?.title || !diff.readonly"
    class="sticky top-0 z-1 flex items-baseline gap-8 m-0 py-5 px-13 text-12 font-semibold bg-bg-subtle border-b border-border"
  >
    {{ diff.section(props.name)?.title }}
    <span class="text-muted font-normal">{{
      diff.lineStaging ? (props.name === "staged" ? t("diff.hintUnstage") : t("diff.hintStage")) : ""
    }}</span>
  </h3>
</template>
