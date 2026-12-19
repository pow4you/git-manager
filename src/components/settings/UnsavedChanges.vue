<script setup lang="ts">
// Box: closing was tried with unsaved edits: where they are, and Save and close, Discard or Keep
// editing.
import { CheckIcon, PencilLineIcon, Undo2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import { useUiStore } from "@/stores/ui";
import Button from "@/components/ui/Button.vue";

const form = useSettingsFormStore();
const ui = useUiStore();
</script>

<template>
  <div
    v-if="ui.settingsBlocked && form.dirtyWhere.length"
    class="flex justify-between items-start gap-13 mt-0 mx-0 mb-13 py-8 px-13 border border-danger rounded-8 bg-diff-del"
    role="alert"
  >
    <div>
      <strong>{{ t("settings.unsaved.title") }}</strong>
      <ul class="mt-5 mx-0 mb-0 pl-21">
        <li v-for="w in form.dirtyWhere" :key="w">{{ w }}</li>
      </ul>
    </div>
    <div class="flex gap-5 shrink-0">
      <Button variant="primary" @click="form.saveAndLeave"><CheckIcon :size="14" aria-hidden="true" />{{ t("settings.unsaved.saveAndClose") }}</Button>
      <Button @click="form.discardAndLeave"><Undo2Icon :size="14" aria-hidden="true" />{{ t("settings.unsaved.discard") }}</Button>
      <Button @click="ui.settingsBlocked = false"><PencilLineIcon :size="14" aria-hidden="true" />{{ t("settings.unsaved.keepEditing") }}</Button>
    </div>
  </div>
</template>
