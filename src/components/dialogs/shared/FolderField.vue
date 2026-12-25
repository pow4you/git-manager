<script setup lang="ts">
// Box: a folder path with Browse, which opens the system folder picker; `problem` marks the field
// red and says what is wrong under it. The slot goes under the path.
import { FolderOpenIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useAppVM } from "@/viewmodels/app";
import Button from "@/components/ui/Button.vue";
import DialogField from "./DialogField.vue";
import DialogInput from "./DialogInput.vue";

const props = defineProps<{ label: string; disabled?: boolean; pickerTitle?: string; problem?: string | null | false; placeholder?: string; autofocus?: boolean }>();
const emit = defineEmits<{ picked: [] }>();
const model = defineModel<string>({ required: true });

async function browse() {
  const folder = await useAppVM().pickFolder(props.pickerTitle ?? props.label, model.value);
  if (!folder) return;
  model.value = folder;
  emit("picked");
}
</script>

<template>
  <DialogField :label="label" :problem="problem">
    <span class="flex gap-5">
      <DialogInput
        v-model="model"
        class="flex-1 min-w-0"
        spellcheck="false"
        :disabled="disabled"
        :placeholder="placeholder"
        :autofocus="autofocus"
      />
      <Button type="button" :disabled="disabled" @click="browse"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("common.browse") }}</Button>
    </span>
    <slot />
  </DialogField>
</template>
