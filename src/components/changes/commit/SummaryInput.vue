<script setup lang="ts">
// Element: the first line of the commit message. The Commit action (branch picker, search) puts
// the cursor here.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";
import { useChangesVM } from "@/viewmodels/changes";

const changes = useChangesVM();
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
