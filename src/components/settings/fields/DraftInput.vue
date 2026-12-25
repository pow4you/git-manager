<script setup lang="ts">
// Element: a text, number or date field edited as a draft and saved on Enter or when it loses
// focus. `num` makes a short number field; `mono` one for names and commands.
import type { Drafts } from "@/stores/settingsForm";
import { useAppVM } from "@/viewmodels/app";

const props = defineProps<{ field: keyof Drafts; num?: boolean; mono?: boolean; type?: string }>();
const form = useAppVM().form;

function input(e: Event) {
  const el = e.target as HTMLInputElement;
  const value = props.num ? (el.value === "" ? NaN : el.valueAsNumber) : el.value;
  form.drafts = { ...form.drafts, [props.field]: value };
}
</script>

<template>
  <input
    class="py-5 px-8 select-text font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8"
    :class="[props.mono && 'font-mono', !props.num && 'w-[16.25rem] max-w-full', props.num && 'w-[4.5rem] text-right']"
    :type="props.num ? 'number' : (props.type ?? 'text')"
    :value="form.drafts[props.field]"
    :spellcheck="props.mono ? 'false' : undefined"
    @input="input"
    @change="form.commitDrafts"
    @keydown.enter="form.commitDrafts"
  />
</template>
