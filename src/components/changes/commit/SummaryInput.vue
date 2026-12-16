<script setup lang="ts">
// Element: the first line of the commit message. The Commit action (branch picker, search) puts
// the cursor here.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useUiStore } from "@/stores/ui";

const changes = useChangesStore();
const ui = useUiStore();
const input = ref<HTMLInputElement | null>(null);

watch(
  () => ui.commitFocus,
  () => void nextTick(() => input.value?.focus()),
);
</script>

<template>
  <input
    ref="input"
    v-model="changes.summary"
    class="summary py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] font-semibold text-inherit bg-bg border border-border rounded-8 select-text"
    :placeholder="t('changes.summary')"
    :disabled="changes.busy"
  />
</template>
