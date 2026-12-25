<script setup lang="ts">
// Element: a labelled text field of an Accounts form. Attributes (type, placeholder, disabled...)
// go to the input. `problem` says in red what is wrong with it; the field shakes when the form is
// sent like that (formCheck).
import { ref } from "vue";
import FieldHint from "@/components/dialogs/shared/FieldHint.vue";
import { useFieldShake } from "@/components/dialogs/shared/formCheck";

defineOptions({ inheritAttrs: false });
const value = defineModel<string>({ required: true });
const props = defineProps<{ label: string; problem?: string | null | false }>();
const el = ref<HTMLElement | null>(null);
useFieldShake(el, () => props.problem);
</script>

<template>
  <label ref="el" class="grid grid-cols-[8.75rem_1fr] items-center gap-y-3 gap-x-8">
    {{ label }}
    <input v-model="value" class="py-5 px-8 select-text font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border rounded-8" :class="problem ? 'border-danger' : 'border-border'" :aria-invalid="!!problem || undefined" v-bind="$attrs" />
    <FieldHint v-if="problem" problem role="alert" class="col-start-2">{{ problem }}</FieldHint>
  </label>
</template>
