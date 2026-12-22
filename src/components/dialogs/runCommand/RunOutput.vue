<script setup lang="ts">
// Element: what a command printed, in a scrolling box that stays at the end while more comes,
// unless it was scrolled up.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";

const props = defineProps<{ text: string }>();
const box = ref<HTMLElement | null>(null);
watch(
  () => props.text,
  () => {
    const el = box.value;
    if (!el || el.scrollHeight - el.scrollTop - el.clientHeight > 8) return;
    void nextTick(() => (el.scrollTop = el.scrollHeight));
  },
);
</script>

<template>
  <pre
    ref="box"
    tabindex="0"
    role="log"
    :aria-label="t('dialogs.runCommand.output')"
    class="m-0 mb-8 p-8 h-[16rem] overflow-auto rounded-8 bg-bg-subtle border border-border font-mono text-12 whitespace-pre-wrap break-words select-text"
  >{{ text }}</pre>
</template>
