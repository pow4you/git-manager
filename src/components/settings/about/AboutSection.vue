<script setup lang="ts">
// Box: About: version, git, and where settings, logs and the undo log are kept.
import { computed, onMounted } from "vue";
import { t } from "@/i18n";
import { useAppVM } from "@/viewmodels/app";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const form = useAppVM().form;
onMounted(form.loadAbout);
const places = computed(() => [
  { label: t("settings.about.configDir"), path: form.about?.configDir },
  { label: t("settings.about.logDir"), path: form.about?.logDir },
  { label: t("settings.about.undoLog"), path: ".git/git-manager/" },
]);
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.about") }}</SectionTitle>
    <Skeleton v-if="!form.about" class="py-13" :label="t('diff.loading')" shape="facts" :n="5" />
    <template v-else>
      <SettingsGroup :title="t('settings.about.versions')">
        <SettingRow :label="t('settings.about.version')" div><span class="select-text">{{ form.about.version }}</span></SettingRow>
        <SettingRow :label="t('settings.about.git')" div><span class="select-text">{{ form.about.gitVersion }}</span></SettingRow>
      </SettingsGroup>
      <SettingsGroup :title="t('settings.about.places')">
        <SettingRow v-for="p in places" :key="p.label" :label="p.label" stacked><span class="font-mono text-12 text-muted select-text break-all">{{ p.path }}</span></SettingRow>
      </SettingsGroup>
    </template>
  </section>
</template>
