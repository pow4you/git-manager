<script setup lang="ts">
// Element: the app's one search field, for narrowing a list or finding something: a search icon,
// the text, and × to clear it once there is any. Every search and filter field is this one.
//   autofocus  focused when it appears (pickers, palettes, bars that open for typing)
// Class and style go on the field's box; other attributes and listeners (@keydown, disabled) on
// the <input>, so callers handle keys as before.
import { SearchIcon, XIcon } from "@lucide/vue";
import { onMounted, ref, useAttrs } from "vue";
import { cn } from "@/cn";
import { t } from "@/i18n";
import IconButton from "./IconButton.vue";

defineOptions({ inheritAttrs: false });
const props = defineProps<{ placeholder: string; autofocus?: boolean }>();
const value = defineModel<string>({ required: true });
const attrs = useAttrs();
const input = ref<HTMLInputElement | null>(null);
onMounted(() => props.autofocus && input.value?.focus());

function clear() {
  value.value = "";
  input.value?.focus();
}

const BOX =
  "flex items-center gap-3 min-w-0 h-row pr-3 pl-5 border border-border rounded-8 bg-bg cursor-text focus-within:border-accent";

/** Class and style for the box (the caller's classes win, cn); the rest for the input. */
function split() {
  const { class: cls, style, ...rest } = attrs;
  return { box: { class: cn(BOX, cls as string), style }, input: rest };
}
</script>

<template>
  <label v-bind="split().box">
    <SearchIcon :size="13" aria-hidden="true" class="shrink-0 text-muted" />
    <input
      ref="input"
      v-model="value"
      v-bind="split().input"
      class="flex-1 min-w-0 p-0 border-0 bg-transparent text-12 focus-visible:outline-none"
      :placeholder="placeholder"
      :aria-label="placeholder"
      spellcheck="false"
    />
    <IconButton v-if="value" class="size-[1.125rem]" :title="t('common.clear')" @click="clear">
      <XIcon :size="12" aria-hidden="true" />
    </IconButton>
  </label>
</template>
