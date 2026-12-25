<script setup lang="ts">
// Box: Appearance: theme (System, Light or Dark), palette, row height and zoom, saved at once.
import type { Settings } from "@/gateway/app";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { DENSITIES } from "@/display";
import { shortcutLabel } from "@/shortcuts";
import { ZOOM_STEPS, zoomLabel } from "@/zoom";
import { useAppVM } from "@/viewmodels/app";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import PalettePicker from "./PalettePicker.vue";

const app = useAppVM();
const form = app.form;
const THEMES: Settings["theme"][] = ["system", "light", "dark"];
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.appearance") }}</SectionTitle>
    <SettingsGroup :title="t('settings.appearance.look')">
      <SettingRow :label="t('settings.appearance.theme')" div>
        <span class="inline-flex p-2 gap-2 border border-border rounded-8 bg-bg-subtle" role="radiogroup" :aria-label="t('settings.appearance.theme')">
          <Button v-for="th in THEMES" :key="th" variant="tab" role="radio" :aria-checked="app.values.theme === th" :active="app.values.theme === th" class="py-2 px-13" @click="form.update({ theme: th })">
            {{ t(`settings.appearance.themes.${th}`) }}
          </Button>
        </span>
      </SettingRow>
      <SettingRow :label="t('settings.appearance.palette')" stacked><PalettePicker /></SettingRow>
    </SettingsGroup>
    <SettingsGroup :title="t('settings.appearance.size')">
      <SettingRow :label="t('settings.appearance.zoom')" :hint="t('settings.appearance.zoomHint', { bigger: shortcutLabel('zoomIn'), smaller: shortcutLabel('zoomOut') })">
        <SettingSelect :model-value="String(app.values.zoom)" @update:model-value="form.update({ zoom: Number($event) })">
          <SelectOption v-for="z in ZOOM_STEPS" :key="z" :value="String(z)">{{ zoomLabel(z) }}</SelectOption>
        </SettingSelect>
      </SettingRow>
      <SettingRow :label="t('settings.appearance.density')">
        <SettingSelect :model-value="app.values.density" @update:model-value="form.update({ density: $event as Settings['density'] })">
          <SelectOption v-for="o in DENSITIES" :key="o" :value="o">{{ t(`settings.appearance.densities.${o}`) }}</SelectOption>
        </SettingSelect>
      </SettingRow>
    </SettingsGroup>
  </section>
</template>
