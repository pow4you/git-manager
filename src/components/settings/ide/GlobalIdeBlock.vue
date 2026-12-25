<script setup lang="ts">
// Box: the IDE for all repositories, and its custom command when that is chosen, with the
// placeholders it gets.
import { t } from "@/i18n";
import SettingNote from "../fields/SettingNote.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import CustomCommandRows from "./CustomCommandRows.vue";
import IdeSelect from "./IdeSelect.vue";
import MissingIdeNote from "./MissingIdeNote.vue";
import { useAppVM } from "@/viewmodels/app";

const settings = useAppVM();
const form = settings.form;
</script>

<template>
  <SettingsGroup :title="t('settings.ide.global')">
    <IdeSelect
      :label="t('settings.ide.opensIn')"
      :empty="t('settings.ide.automatic', { name: form.fallbackName })"
      :model-value="settings.values.ide?.id ?? ''"
      @update:model-value="form.setGlobalIde($event)"
    />
    <MissingIdeNote :choice="settings.values.ide" />
    <template v-if="settings.values.ide?.id === 'custom'">
      <CustomCommandRows scope="global" />
      <SettingNote class="my-8">
        <i18n-t keypath="settings.ide.commandHint">
          <template #repo><span class="font-mono">{repo}</span></template>
          <template #file><span class="font-mono">{file}</span></template>
          <template #line><span class="font-mono">{line}</span></template>
        </i18n-t>
      </SettingNote>
    </template>
  </SettingsGroup>
</template>
