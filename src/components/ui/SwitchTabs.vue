<script setup lang="ts" generic="T extends string">
// Element: a switch between a few views, all of them in sight and the chosen one raised. The arrow
// keys move between them.
import Button from "./Button.vue";

const props = defineProps<{ label: string; options: { value: T; label: string; title?: string }[] }>();
const value = defineModel<T>({ required: true });

function move(e: KeyboardEvent, by: number) {
  const at = props.options.findIndex((o) => o.value === value.value);
  const next = (at + by + props.options.length) % props.options.length;
  value.value = props.options[next].value;
  (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
}
</script>

<template>
  <span
    class="switch-tabs inline-flex flex-wrap max-w-full p-2 gap-2 border border-border rounded-8 bg-bg-subtle"
    role="radiogroup"
    :aria-label="label"
    @keydown.left.prevent.stop="move($event, -1)"
    @keydown.right.prevent.stop="move($event, 1)"
  >
    <Button
      v-for="o in options"
      :key="o.value"
      variant="tab"
      role="radio"
      class="py-2 px-8"
      :title="o.title"
      :tabindex="o.value === value ? 0 : -1"
      :aria-checked="o.value === value"
      :active="o.value === value"
      @click="value = o.value"
      >{{ o.label }}</Button
    >
  </span>
</template>
