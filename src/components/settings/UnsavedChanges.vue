<script setup lang="ts">
// Box: closing was tried with unsaved edits: where they are, and Save and close, Discard or Keep
// editing.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import { useUiStore } from "@/stores/ui";

const form = useSettingsFormStore();
const ui = useUiStore();
</script>

<template>
  <div v-if="ui.settingsBlocked && form.dirtyWhere.length" class="unsaved" role="alert">
    <div>
      <strong>{{ t("settings.unsaved.title") }}</strong>
      <ul>
        <li v-for="w in form.dirtyWhere" :key="w">{{ w }}</li>
      </ul>
    </div>
    <div class="actions">
      <button class="primary" @click="form.saveAndLeave">{{ t("settings.unsaved.saveAndClose") }}</button>
      <button @click="form.discardAndLeave">{{ t("settings.unsaved.discard") }}</button>
      <button @click="ui.settingsBlocked = false">{{ t("settings.unsaved.keepEditing") }}</button>
    </div>
  </div>
</template>

<style scoped>
.unsaved {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: var(--s13);
  margin: 0 0 var(--s13);
  padding: var(--s8) var(--s13);
  border: 0.0625rem solid var(--danger);
  border-radius: var(--radius);
  background: var(--diff-del);
}

ul {
  margin: var(--s5) 0 0;
  padding-left: var(--s21);
}

.actions {
  display: flex;
  gap: var(--s5);
  flex-shrink: 0;
}
</style>
