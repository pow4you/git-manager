<script setup lang="ts">
// Element: a text, number or date field edited as a draft and saved on Enter or when it loses
// focus. `num` makes a short number field.
import type { Drafts } from "@/stores/settingsForm";
import { useSettingsFormStore } from "@/stores/settingsForm";

const props = defineProps<{ field: keyof Drafts; num?: boolean; mono?: boolean; type?: string }>();
const form = useSettingsFormStore();

function input(e: Event) {
  const el = e.target as HTMLInputElement;
  const value = props.num ? (el.value === "" ? NaN : el.valueAsNumber) : el.value;
  form.drafts = { ...form.drafts, [props.field]: value };
}
</script>

<template>
  <input
    :class="{ num: props.num, mono: props.mono }"
    :type="props.num ? 'number' : (props.type ?? 'text')"
    :value="form.drafts[props.field]"
    :spellcheck="props.mono ? 'false' : undefined"
    @input="input"
    @change="form.commitDrafts"
    @keydown.enter="form.commitDrafts"
  />
</template>

<style scoped>
input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  user-select: text;
}

.num {
  width: 4.5rem;
  margin: 0 var(--s5);
}
</style>
