<script setup lang="ts">
// Box: Accessibility: text size and high contrast, colours for each kind of colour blindness (or one
// set for all), shapes in the graph, and sounds. What is not picked here is as the system has it;
// Reset goes back to that. Everything is saved at once.
import { t } from "@/i18n";
import type { ColorVision } from "@/gateway/app";
import { COLOR_VISIONS } from "@/display";
import { useAppVM } from "@/viewmodels/app";
import SectionTitle from "../fields/SectionTitle.vue";
import SubTitle from "../fields/SubTitle.vue";
import SwitchRow from "../fields/SwitchRow.vue";
import ResetButton from "./ResetButton.vue";
import SystemBadge from "./SystemBadge.vue";
import TextSizeRow from "./TextSizeRow.vue";
import VisionCard from "./VisionCard.vue";

const settings = useAppVM();
const form = settings.form;

/** Without colours only the shapes tell nine lanes apart for sure, so they come on with it. */
function pick(colorVision: ColorVision) {
  settings.pickLook(colorVision === "mono" ? { colorVision, laneShapes: true } : { colorVision });
}
const GROUP = "flex flex-col mb-21 px-13 border border-border rounded-8 divide-y divide-border";
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.accessibility") }}</SectionTitle>
    <p class="mt-0 mb-13 text-muted">{{ t("settings.accessibility.intro") }}</p>
    <SubTitle>{{ t("settings.accessibility.reading") }}</SubTitle>
    <div :class="GROUP">
      <TextSizeRow :model-value="settings.look.textScale" @update:model-value="settings.pickLook({ textScale: $event })">
        <template #badge><SystemBadge v-if="settings.fromSystem('textScale')" /></template>
        <ResetButton v-if="settings.pickedHere('textScale')" @click="settings.resetLook('textScale')" />
      </TextSizeRow>
      <SwitchRow
        :model-value="settings.look.highContrast"
        :label="t('settings.accessibility.contrast')"
        :hint="t('settings.accessibility.contrastHint')"
        @update:model-value="settings.pickLook({ highContrast: $event })"
      >
        <template #badge><SystemBadge v-if="settings.fromSystem('highContrast')" /></template>
        <ResetButton v-if="settings.pickedHere('highContrast')" @click.prevent="settings.resetLook('highContrast')" />
      </SwitchRow>
    </div>
    <SubTitle>
      <span class="flex items-center gap-8">
        {{ t("settings.accessibility.colors") }}
        <SystemBadge v-if="settings.fromSystem('colorVision')" />
        <ResetButton v-if="settings.pickedHere('colorVision')" @click="settings.resetLook('colorVision')" />
      </span>
    </SubTitle>
    <p class="mt-0 mb-13 text-muted">{{ t("settings.accessibility.colorsHint") }}</p>
    <div class="grid grid-cols-[repeat(auto-fill,minmax(12.5rem,1fr))] gap-8 mb-13" role="radiogroup" :aria-label="t('settings.accessibility.colors')">
      <VisionCard
        v-for="v in COLOR_VISIONS"
        :key="v"
        :vision="v"
        :picked="settings.look.colorVision === v"
        :shapes="settings.look.laneShapes"
        @click="pick(v)"
      />
    </div>
    <div :class="GROUP">
      <SwitchRow
        :model-value="settings.look.laneShapes"
        :label="t('settings.accessibility.shapes')"
        :hint="t('settings.accessibility.shapesHint')"
        @update:model-value="settings.pickLook({ laneShapes: $event })"
      >
        <template #badge><SystemBadge v-if="settings.fromSystem('laneShapes')" /></template>
        <ResetButton v-if="settings.pickedHere('laneShapes')" @click.prevent="settings.resetLook('laneShapes')" />
      </SwitchRow>
    </div>
    <SubTitle>{{ t("settings.accessibility.sound") }}</SubTitle>
    <div :class="GROUP">
      <SwitchRow
        :model-value="settings.values.sounds"
        :label="t('settings.accessibility.sounds')"
        :hint="t('settings.accessibility.soundsHint')"
        @update:model-value="form.update({ sounds: $event })"
      />
    </div>
  </section>
</template>
