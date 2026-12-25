<script setup lang="ts">
// Box: a patch as git writes it, or (`between`) the difference between two patches, as a diff.
import { computed } from "vue";
import type { ShownText } from "@/api";
import { patchesLines, patchLines } from "@/codeLines";
import { t } from "@/i18n";
import CodeLines from "@/components/diff/CodeLines.vue";

const props = defineProps<{ shown: ShownText | null; between?: boolean }>();
const lines = computed(() => (props.between ? patchesLines : patchLines)(props.shown?.text ?? ""));
</script>

<template>
  <div class="overflow-auto border border-border rounded-8 py-5 text-12 select-text" tabindex="0">
    <p v-if="!shown" class="m-0 px-8 text-muted">{{ t("dialogs.changeHistory.loading") }}</p>
    <p v-else-if="!shown.text" class="m-0 px-8 text-muted">{{ t(between ? "dialogs.changeHistory.sameChange" : "dialogs.changeHistory.noChange") }}</p>
    <template v-else>
      <CodeLines :lines="lines" />
      <p v-if="shown.moreLines" class="m-0 px-8 text-muted">{{ t("dialogs.changeHistory.more", shown.moreLines) }}</p>
    </template>
  </div>
</template>
