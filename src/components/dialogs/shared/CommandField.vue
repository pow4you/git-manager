<script setup lang="ts">
// Box: the field for a command that runs on commits: why it is refused, or that it can change
// something, with a terminal as the other way, and a hint of the dialog (slot).
import { SquareTerminalIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import DialogField from "./DialogField.vue";
import DialogInput from "./DialogInput.vue";
import FieldHint from "./FieldHint.vue";

const command = defineModel<string>({ required: true });
defineProps<{ problem?: string | null | false; guard: { warns: boolean; refused: boolean; openTerminal: () => unknown }; disabled?: boolean; autofocus?: boolean }>();
defineEmits<{ enter: [] }>();
</script>

<template>
  <DialogField :label="t('dialogs.runCommand.command')" :problem="problem">
    <DialogInput v-model="command" class="font-mono" :autofocus="autofocus" :disabled="disabled" :placeholder="t('dialogs.runCommand.placeholder')" @keydown.enter="$emit('enter')" />
    <FieldHint v-if="guard.warns && !problem">{{ t("dialogs.runCommand.warns") }}</FieldHint>
    <slot />
  </DialogField>
  <Button v-if="guard.warns || guard.refused" type="button" class="mb-8" :disabled="disabled" :title="t('dialogs.runCommand.terminalTitle')" @click="guard.openTerminal">
    <SquareTerminalIcon :size="14" aria-hidden="true" />{{ t("dialogs.runCommand.terminal") }}
  </Button>
</template>
