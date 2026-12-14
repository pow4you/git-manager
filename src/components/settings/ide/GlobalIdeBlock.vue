<script setup lang="ts">
// Box: the IDE for all repositories, and its custom command when that is chosen.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SubTitle from "../fields/SubTitle.vue";
import CommandHint from "./CommandHint.vue";
import CustomCommandRows from "./CustomCommandRows.vue";
import IdeSelect from "./IdeSelect.vue";
import MissingIdeNote from "./MissingIdeNote.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
</script>

<template>
  <div class="ide-block">
    <SubTitle>{{ t("settings.ide.global") }}</SubTitle>
    <IdeSelect
      :empty="t('settings.ide.automatic', { name: form.fallbackName })"
      :value="settings.values.ide?.id ?? ''"
      @change="form.setGlobalIde(($event.target as HTMLSelectElement).value)"
    />
    <MissingIdeNote :choice="settings.values.ide" />
    <template v-if="settings.values.ide?.id === 'custom'">
      <CustomCommandRows scope="global" />
      <CommandHint />
    </template>
  </div>
</template>

<style scoped>
.ide-block {
  padding: var(--s5) 0 var(--s8);
}
</style>
