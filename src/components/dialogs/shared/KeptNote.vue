<script setup lang="ts">
// Element: says that the fields hold what was typed before the dialog was closed last time, with
// Start over to go back to a fresh dialog.
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import FieldHint from "./FieldHint.vue";

defineProps<{ busy?: boolean }>();
defineEmits<{ reset: [] }>();
</script>

<template>
  <FieldHint class="flex items-center gap-5">
    {{ t("dialogs.shared.kept") }}
    <Button variant="link" type="button" :disabled="busy" @click="$emit('reset')">{{ t("dialogs.shared.startOver") }}</Button>
  </FieldHint>
</template>
