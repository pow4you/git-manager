<script setup lang="ts">
// Element: the text size in percent. Typed sizes count on Enter or when the field loses focus, so the
// text does not jump while typing; the arrows count at once. Slots as in SwitchRow.
import { t } from "@/i18n";
import { TEXT_SIZE, textSizeFrom } from "@/display";
import SettingRow from "../fields/SettingRow.vue";

const size = defineModel<number>({ required: true });

function take(e: Event) {
  const field = e.target as HTMLInputElement;
  const typed = textSizeFrom(field.value) ?? size.value;
  if (typed !== size.value) size.value = typed;
  // What was typed may not be what can be set.
  field.value = String(typed);
}
</script>

<template>
  <SettingRow div :label="t('settings.accessibility.textSize')" :hint="t('settings.accessibility.textSizeHint', { least: TEXT_SIZE.least, most: TEXT_SIZE.most })">
    <template #badge><slot name="badge" /></template>
    <slot />
    <input
      type="number"
      class="w-[4.5rem] py-5 px-8 select-text text-right text-inherit text-13 bg-bg border border-border rounded-8"
      :aria-label="t('settings.accessibility.textSize')"
      :min="TEXT_SIZE.least"
      :max="TEXT_SIZE.most"
      :step="TEXT_SIZE.step"
      :value="size"
      @change="take"
    />
    <span aria-hidden="true">%</span>
  </SettingRow>
</template>
