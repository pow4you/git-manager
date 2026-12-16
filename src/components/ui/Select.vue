<script setup lang="ts">
// Element: a choice from a list. Closed it is one of our buttons (ui/Button); open, the list sits
// over it with the chosen option under the pointer. Arrow keys, Home and End, and typing the first
// letters work as in a native select. Behaviour from Reka UI's Select; Escape goes through our layer
// stack (src/layers.ts), so it closes the list and not the view behind it. The options come as a list
// (options) or as SelectOption elements in the slot; one may be "" (none).
import { ChevronDownIcon } from "lucide-vue-next";
import { SelectContent, SelectRoot, SelectTrigger, SelectValue, SelectViewport } from "reka-ui";
import { ref } from "vue";
import { useEscapeLayer } from "@/layers";
import Button from "./Button.vue";
import SelectOption from "./SelectOption.vue";
import { fromKey, toKey } from "./select";

// Classes and attributes from the box (a width, say) go on the button.
defineOptions({ inheritAttrs: false });
defineProps<{ options?: { value: string; label: string; disabled?: boolean }[]; disabled?: boolean; label?: string }>();
const value = defineModel<string>({ required: true });

const open = ref(false);
useEscapeLayer(
  () => (open.value = false),
  () => open.value,
);
</script>

<template>
  <SelectRoot v-model:open="open" :model-value="toKey(value)" :disabled="disabled" @update:model-value="(k) => (value = fromKey(k))">
    <SelectTrigger as-child>
      <Button class="justify-between font-normal" :aria-label="label" v-bind="$attrs">
        <SelectValue class="truncate" />
        <ChevronDownIcon class="shrink-0 text-muted" :size="14" aria-hidden="true" />
      </Button>
    </SelectTrigger>
    <!-- Not portaled: the list stays inside what opened it (Settings, a dialog), so their own
         outside-click and focus rules count it as theirs. Reka places it fixed, so nothing clips it. -->
    <SelectContent class="z-50 p-5 bg-bg text-fg border border-border rounded-8 shadow-pop animate-drop">
      <SelectViewport>
        <SelectOption v-for="o in options" :key="o.value" :value="o.value" :disabled="o.disabled">{{ o.label }}</SelectOption>
        <slot />
      </SelectViewport>
    </SelectContent>
  </SelectRoot>
</template>
