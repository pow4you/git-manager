<script setup lang="ts">
// Box: the IDE for this repository (or the default), its custom command when that is chosen, and a
// test that opens the repository in the one that applies.
import { SquareArrowOutUpRightIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import CustomCommandRows from "./CustomCommandRows.vue";
import IdeSelect from "./IdeSelect.vue";
import MissingIdeNote from "./MissingIdeNote.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
</script>

<template>
  <SettingsGroup :title="t('settings.ide.forRepo', { repo: form.repoName })">
    <IdeSelect :label="t('settings.ide.opensIn')" :empty="t('settings.ide.useDefault')" :model-value="form.repoChoice?.id ?? ''" @update:model-value="form.setRepoIde($event)" />
    <MissingIdeNote :choice="form.repoChoice" />
    <CustomCommandRows v-if="form.repoChoice?.id === 'custom'" scope="repo" />
    <SettingRow :label="t('settings.ide.try')" :hint="t('settings.ide.tryHint')" div>
      <Button :disabled="form.testing || !form.effective" @click="form.testIde">
        <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
        {{ form.testing ? t("settings.ide.opening") : t("settings.ide.test", { ide: form.effective?.name ?? t("settings.ideFallback") }) }}
      </Button>
    </SettingRow>
  </SettingsGroup>
</template>
