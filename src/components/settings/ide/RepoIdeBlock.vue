<script setup lang="ts">
// Box: the IDE for this repository (or the default), and its custom command when that is chosen.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SubTitle from "../fields/SubTitle.vue";
import CustomCommandRows from "./CustomCommandRows.vue";
import IdeSelect from "./IdeSelect.vue";
import MissingIdeNote from "./MissingIdeNote.vue";

const form = useSettingsFormStore();
</script>

<template>
  <div class="ide-block">
    <SubTitle>{{ t("settings.ide.forRepo", { repo: form.repoName }) }}</SubTitle>
    <IdeSelect
      :empty="t('settings.ide.useDefault')"
      :model-value="form.repoChoice?.id ?? ''"
      @update:model-value="form.setRepoIde($event)"
    />
    <MissingIdeNote :choice="form.repoChoice" />
    <CustomCommandRows v-if="form.repoChoice?.id === 'custom'" scope="repo" />
  </div>
</template>

<style scoped>
.ide-block {
  padding: var(--s5) 0 var(--s8);
}
</style>
