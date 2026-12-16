<script setup lang="ts">
// Element: one option of a ui/Select, its label in the slot; a check marks the chosen one. The
// value may be "", and is also on the element as data-value (for scripts/doc-screenshots.mjs).
import { CheckIcon } from "lucide-vue-next";
import { SelectItem, SelectItemIndicator, SelectItemText } from "reka-ui";
import { toKey } from "./select";

defineProps<{ value: string; disabled?: boolean }>();
</script>

<template>
  <SelectItem
    :value="toKey(value)"
    :data-value="value"
    :disabled="disabled"
    class="flex items-center gap-8 py-5 pl-8 pr-13 rounded-8 cursor-default outline-none select-none data-highlighted:bg-bg-hover data-disabled:opacity-50"
  >
    <span class="inline-flex shrink-0 size-fold">
      <SelectItemIndicator><CheckIcon class="text-accent" :size="14" aria-hidden="true" /></SelectItemIndicator>
    </span>
    <SelectItemText><slot /></SelectItemText>
  </SelectItem>
</template>
