<script setup lang="ts">
// Box: the IDE for all repositories, and its custom command when that is chosen, with which
// placeholders it gets and what is left out when only the repository is opened.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SubTitle from "../fields/SubTitle.vue";
import CustomCommandRows from "./CustomCommandRows.vue";
import IdeSelect from "./IdeSelect.vue";
import MissingIdeNote from "./MissingIdeNote.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
</script>

<template>
  <div class="pt-5 px-0 pb-8">
    <SubTitle>{{ t("settings.ide.global") }}</SubTitle>
    <IdeSelect
      :empty="t('settings.ide.automatic', { name: form.fallbackName })"
      :model-value="settings.values.ide?.id ?? ''"
      @update:model-value="form.setGlobalIde($event)"
    />
    <MissingIdeNote :choice="settings.values.ide" />
    <template v-if="settings.values.ide?.id === 'custom'">
      <CustomCommandRows scope="global" />
      <i18n-t keypath="settings.ide.commandHint" tag="p" class="text-12 text-muted">
        <template #repo><span class="font-mono text-12">{repo}</span></template>
        <template #file><span class="font-mono text-12">{file}</span></template>
        <template #line><span class="font-mono text-12">{line}</span></template>
      </i18n-t>
    </template>
  </div>
</template>

