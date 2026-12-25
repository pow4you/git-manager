<script setup lang="ts">
// Box: Accessibility: text size and high contrast, colours for each kind of colour blindness (or one
// set for all), shapes in the graph, and sounds. What is not picked here is as the system has it;
// Reset goes back to that. Everything is saved at once.
import { t } from "@/i18n";
import type { ColorVision } from "@/gateway/app";
import { COLOR_VISIONS } from "@/display";
import { useAppVM } from "@/viewmodels/app";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SwitchRow from "../fields/SwitchRow.vue";
import ResetButton from "./ResetButton.vue";
import SystemBadge from "./SystemBadge.vue";
import TextSizeRow from "./TextSizeRow.vue";
import VisionCard from "./VisionCard.vue";

const app = useAppVM();

/** Without colours only the shapes tell nine lanes apart for sure, so they come on with it. */
function pick(colorVision: ColorVision) {
  app.pickLook(colorVision === "mono" ? { colorVision, laneShapes: true } : { colorVision });
}
</script>

<template>
  <section>
    <SectionTitle :hint="t('settings.accessibility.intro')">{{ t("settings.sections.accessibility") }}</SectionTitle>
    <SettingsGroup :title="t('settings.accessibility.reading')">
      <TextSizeRow :model-value="app.look.textScale" @update:model-value="app.pickLook({ textScale: $event })">
        <template #badge><SystemBadge v-if="app.fromSystem('textScale')" /></template>
        <ResetButton v-if="app.pickedHere('textScale')" @click="app.resetLook('textScale')" />
      </TextSizeRow>
      <SwitchRow
        :model-value="app.look.highContrast"
        :label="t('settings.accessibility.contrast')"
        :hint="t('settings.accessibility.contrastHint')"
        @update:model-value="app.pickLook({ highContrast: $event })"
      >
        <template #badge><SystemBadge v-if="app.fromSystem('highContrast')" /></template>
        <ResetButton v-if="app.pickedHere('highContrast')" @click.prevent="app.resetLook('highContrast')" />
      </SwitchRow>
    </SettingsGroup>
    <SettingsGroup :title="t('settings.accessibility.colors')" :hint="t('settings.accessibility.colorsHint')" bare>
      <template #aside>
        <SystemBadge v-if="app.fromSystem('colorVision')" />
        <ResetButton v-if="app.pickedHere('colorVision')" @click="app.resetLook('colorVision')" />
      </template>
      <div class="grid grid-cols-[repeat(auto-fill,minmax(12.5rem,1fr))] gap-8" role="radiogroup" :aria-label="t('settings.accessibility.colors')">
        <VisionCard v-for="v in COLOR_VISIONS" :key="v" :vision="v" :picked="app.look.colorVision === v" :shapes="app.look.laneShapes" @click="pick(v)" />
      </div>
    </SettingsGroup>
    <SettingsGroup :title="t('settings.accessibility.more')">
      <SwitchRow
        :model-value="app.look.laneShapes"
        :label="t('settings.accessibility.shapes')"
        :hint="t('settings.accessibility.shapesHint')"
        @update:model-value="app.pickLook({ laneShapes: $event })"
      >
        <template #badge><SystemBadge v-if="app.fromSystem('laneShapes')" /></template>
        <ResetButton v-if="app.pickedHere('laneShapes')" @click.prevent="app.resetLook('laneShapes')" />
      </SwitchRow>
      <SwitchRow
        :model-value="app.values.sounds"
        :label="t('settings.accessibility.sounds')"
        :hint="t('settings.accessibility.soundsHint')"
        @update:model-value="app.form.update({ sounds: $event })"
      />
    </SettingsGroup>
  </section>
</template>
